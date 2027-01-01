//! Cross-file invariance analysis for year and episode disambiguation.
//!
//! Extends the basic title invariance detection in `context.rs` with
//! number classification: year-like numbers that stay the same across
//! siblings are title content, numbers that vary are metadata (episodes,
//! years). Sequential variant numbers provide episode evidence.
//!
//! See `InvarianceReport` for the unified result.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use super::context::{
    SEPS, TRIM_CHARS, UnclaimedGap, find_invariant_text, find_unclaimed_gaps, strip_extension_pos,
};
use crate::matcher::span::{MatchSpan, Property};
use crate::properties::episodes::{episode_number, episode_pair, leading_number};

// ── InvarianceReport: unified cross-file analysis ─────────────────────────
// Phase 1 of #52/#53: structs + analysis logic.
// Wired into the pipeline in Phase 2.

/// Unified cross-file analysis result.
///
/// Produced by [`analyze_invariance`] from a target file + siblings.
/// Each field is independently optional — partial results are fine.
#[derive(Debug, Clone, Default)]
pub(crate) struct InvarianceReport {
    /// Invariant title text (existing functionality from `find_invariant_text`).
    pub title: Option<String>,
    /// Byte offset where the invariant title starts in the target input.
    pub title_start: Option<usize>,
    /// Year signals: which year-like numbers are invariant (title) vs variant.
    pub year_signals: Vec<YearSignal>,
    /// Episode signals: which bare numbers form sequences across siblings.
    pub episode_signals: Vec<EpisodeSignal>,
}

/// A year-like number classified by cross-file analysis.
#[derive(Debug, Clone)]
pub(crate) struct YearSignal {
    /// Byte offset in the target file.
    pub start: usize,
    /// Byte offset end (exclusive) in the target file.
    pub end: usize,
    /// The 4-digit value.
    pub value: u32,
    /// `true` if this number is the same across all siblings at this position.
    /// Invariant → title content. Variant → release year or other metadata.
    pub is_invariant: bool,
}

/// A bare number classified by cross-file analysis.
#[derive(Debug, Clone)]
pub(crate) struct EpisodeSignal {
    /// Byte offset in the target file.
    pub start: usize,
    /// Byte offset end (exclusive) in the target file.
    pub end: usize,
    /// The numeric value in the target file.
    pub value: u32,
    /// How many episodes the file has from there: 2 for `205-206`.
    pub count: u32,
    /// Whether sibling values at this position form a sequence (e.g., 3,4,5).
    pub is_sequential: bool,
    /// Number of digits (helps distinguish 3-digit decomposition from absolute).
    pub digit_count: usize,
}

/// A bare number found in an unclaimed gap.
#[derive(Debug, Clone)]
struct NumberInGap {
    /// Byte offset in the original input string.
    start: usize,
    /// Byte offset end (exclusive).
    end: usize,
    /// The numeric value.
    value: u32,
    /// Number of digits in the original string.
    digit_count: usize,
    /// Which gap index this number was found in.
    gap_idx: usize,
    /// Position within the gap (for alignment across siblings).
    idx_within_gap: usize,
}

/// One file's Pass 1 results plus everything cross-file analysis derives from
/// them alone.
///
/// Derived once per file, so a batch can compare each file with all the
/// others without repeating this work for every pair.
pub(crate) struct FileAnalysis<'a> {
    /// The raw input string.
    input: &'a str,
    /// The byte offset of the leaf name.
    filename_start: usize,
    /// Resolved matches from Pass 1.
    matches: &'a [MatchSpan],
    /// The gaps that may hold the title (see [`title_candidate_gaps`]).
    title_gaps: Vec<UnclaimedGap>,
    /// Bare numbers in any unclaimed gap.
    numbers: Vec<NumberInGap>,
    /// An unclaimed three-digit number, including a possible codec number.
    has_three_digits: bool,
    /// The slot that the episode reader could count through with corroborating siblings.
    padded_candidate: Option<std::ops::Range<usize>>,
    /// Whether this is a trailer, a featurette or another extra.
    is_extra: bool,
}

impl<'a> FileAnalysis<'a> {
    pub(crate) fn new(input: &'a str, matches: &'a [MatchSpan], is_extra: bool) -> Self {
        let gaps = find_unclaimed_gaps(input, matches);
        let (numbers, has_three_digits) = extract_numbers_from_gaps(input, &gaps);
        let filename_start = crate::filename_start(input);
        Self {
            input,
            filename_start,
            matches,
            title_gaps: title_candidate_gaps(&gaps, input, matches),
            numbers,
            has_three_digits,
            padded_candidate: None,
            is_extra,
        }
    }

    pub(super) fn clear_filename_gaps(&mut self) {
        self.title_gaps.clear();
        self.numbers.clear();
        self.has_three_digits = false;
    }

    /// A subtitle track number cannot corroborate an episode in a sibling either.
    pub(super) fn ignore_track_number(&mut self) {
        self.numbers.retain(|n| n.start < self.filename_start);
        self.has_three_digits = false;
    }

    pub(crate) fn has_three_digits(&self) -> bool {
        !self.is_extra && self.has_three_digits
    }

    /// The year in `2 (2012)` or `2.2012`, but not in `05 - Low Tide (2012)`.
    fn year_after(&self, number: &NumberInGap) -> Option<&str> {
        let rest = self.input[number.end..].trim_start_matches(TRIM_CHARS);
        let start = self.input.len() - rest.len();
        self.matches
            .iter()
            .find(|m| m.property == Property::Year && m.start == start)
            .map(|m| m.value.as_str())
    }

    pub(crate) fn set_padded_candidate(&mut self, candidate: Option<std::ops::Range<usize>>) {
        self.padded_candidate = candidate;
    }
}

/// Regex for finding bare numbers in gap text.
static GAP_NUMBER: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"\d+").expect("GAP_NUMBER regex is valid"));

/// Perform unified cross-file invariance analysis.
///
/// Analyzes the target file against siblings to produce:
/// - Title (invariant text)
/// - Year signals (invariant vs variant year-like numbers)
/// - Episode signals (sequential variant numbers)
///
/// Falls back gracefully: if no siblings, returns an empty report.
pub(crate) fn analyze_invariance(
    target: &FileAnalysis<'_>,
    siblings: &[&FileAnalysis<'_>],
) -> InvarianceReport {
    if siblings.is_empty() {
        return InvarianceReport::default();
    }
    let episodes = episodes_beside_extras(target, siblings);
    let siblings = episodes.as_deref().unwrap_or(siblings);

    // 1. Title: invariant text in *pre-anchor* gaps only.
    //
    //    A gap qualifies as a title candidate only when it precedes the
    //    first content anchor (Season/Episode/Year) in the filename.
    //    Rationale: titles structurally appear *before* the
    //    season/episode/year identifier; text that's invariant *after*
    //    that identifier is per-episode-title commonality, not show
    //    title. Without this filter, files like
    //    `Show/S01E10 - Pups Save Ryder's Robot.mkv` and
    //    `Show/S01E11 - Pups and the Ghost Pirate.mkv` would yield an
    //    invariance title of `"Pups"` (the common prefix of two
    //    episode-title strings) and clobber the correct `"Show"` from
    //    the parent directory. (#244 follow-up bug A)
    let all_gap_refs: Vec<&[UnclaimedGap]> = std::iter::once(target)
        .chain(siblings.iter().copied())
        .map(|f| f.title_gaps.as_slice())
        .collect();
    let (title, title_start) = match find_invariant_text(&all_gap_refs) {
        Some((start, text)) => (Some(text), Some(start)),
        None => (None, None),
    };

    // 2. Classify bare numbers by cross-file comparison.
    let mut year_signals = classify_year_signals(target, siblings);
    let mut episode_signals = classify_episode_signals(target, siblings);

    // 2b. A number right behind the title that no sibling sequence makes an
    //     episode is part of the title: `Room 18` and `Room 45` are two films,
    //     not `Room` with episodes 18 and 45. Then no shared title is claimed
    //     and each name is read alone. A zero-padded number anywhere in the
    //     same position (`Dark Harbor 03` beside `Dark Harbor 17`) marks the
    //     group as episodes, so the shared title stays.
    let (title, title_start) = match (title, title_start) {
        (Some(text), Some(start)) => {
            let end = find_title_end_in_input(target.input, start, &text);
            let rest = &target.input[end..];
            let skipped = rest.trim_start_matches(|c: char| SEPS.contains(&c));
            let number_start = target.input.len() - skipped.len();
            // `target.numbers` holds only the numbers nothing else has read, so
            // a year (`2016`) or a size (`720p`) behind the title is not here.
            let is_sequence = episode_signals
                .iter()
                .any(|s| s.start == number_start && s.is_sequential);
            let gap_idx = target
                .numbers
                .iter()
                .find(|n| n.start == number_start)
                .map(|n| n.gap_idx);
            let group_padded = skipped.starts_with('0')
                || gap_idx.is_some_and(|g| {
                    std::iter::once(target)
                        .chain(siblings.iter().copied())
                        .any(|f| {
                            f.numbers
                                .iter()
                                .any(|m| m.gap_idx == g && is_zero_padded(m))
                        })
                });
            if gap_idx.is_some() && !is_sequence && !group_padded {
                (None, None)
            } else {
                (Some(text), Some(start))
            }
        }
        other => other,
    };

    // 3. Also check Year matches claimed by Pass 1 — they're not in unclaimed
    //    gaps, so classify_year_signals misses them. If a Year match opens the
    //    name and has the same value across all siblings, it's title content.
    let claimed_year_signals = classify_claimed_year_signals(target, siblings);
    year_signals.extend(claimed_year_signals);

    // 3b. Also check Season+Episode from digit decomposition.
    //     Pass 1 may decompose "501" → S5E01, claiming the span.
    //     If raw values (501, 502, 503) form a sequence across siblings,
    //     create an episode signal with the raw (undecomposed) value.
    let claimed_ep_signals = classify_claimed_decomposed_episodes(target, siblings);
    episode_signals.extend(claimed_ep_signals);
    episode_signals.extend(classify_season_number(target, siblings));

    // 4. Expand title to include adjacent invariant years.
    //    E.g., "2001.A.Space.Odyssey" → title="A Space Odyssey", but "2001" is
    //    an invariant year at position 0..4. If it's immediately before the
    //    title position in the input, prepend it.
    let (title, title_start) =
        expand_title_with_invariant_years(target.input, title, title_start, &year_signals);

    InvarianceReport {
        title,
        title_start,
        year_signals,
        episode_signals,
    }
}

/// The siblings without the extras, if they and the target are numbered like
/// episodes of one show: `Dark Harbor 05.mkv`, `Dark Harbor 06.mkv`.
///
/// `Dark Harbor-trailer.mkv` has no number, which says nothing about theirs.
/// It still counts beside a single film and beside names that may be films:
///
/// - `Room 18.mkv`, `Room 19.mkv`: no number starts with a zero.
/// - `Night Ferry 01 (2010).mkv`: a year is behind the number.
fn episodes_beside_extras<'a, 'b>(
    target: &FileAnalysis<'_>,
    siblings: &[&'a FileAnalysis<'b>],
) -> Option<Vec<&'a FileAnalysis<'b>>> {
    if target.is_extra || !siblings.iter().any(|s| s.is_extra) {
        return None;
    }
    let episodes: Vec<_> = siblings.iter().copied().filter(|s| !s.is_extra).collect();
    fn file_name<'n>(file: &FileAnalysis<'n>) -> &'n str {
        &file.input[crate::filename_start(file.input)..]
    }

    // `Dark Harbor ` of `Dark Harbor 05` and `Dark Harbor 06`.
    let shared = episodes.iter().fold(file_name(target), |shared, other| {
        let same = shared.chars().zip(file_name(other).chars());
        let len = same.take_while(|(a, b)| a == b).map(|(a, _)| a.len_utf8());
        &shared[..len.sum()]
    });
    let show = shared.trim_end_matches(|c: char| c.is_ascii_digit());
    if !show.contains(char::is_alphabetic) {
        return None;
    }

    let mut numbers = Vec::new();
    let mut has_zero = false;
    for file in std::iter::once(target).chain(episodes.iter().copied()) {
        let rest = &file_name(file)[show.len()..];
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        let start = file.input.len() - rest.len();
        let has_year_behind = file
            .matches
            .iter()
            .any(|m| m.property == Property::Year && m.start > start);
        // Not the 05 of `The 05th Wave`.
        if has_year_behind || rest[digits..].starts_with(char::is_alphanumeric) {
            return None;
        }
        numbers.push(rest[..digits].parse().ok()?);
        has_zero |= digits > 1 && rest.starts_with('0');
    }
    (has_zero && is_sequential_set(&numbers)).then_some(episodes)
}

/// Filter `gaps` to those eligible to contribute a title via invariance.
///
/// A gap qualifies when it ends **at or before** the start of the first
/// content anchor (Season / Episode / Year) in the filename. Anything
/// after the first such anchor is post-title territory — release-group
/// noise, episode titles, language tags, etc. — where cross-file
/// commonality reflects naming convention, not show identity.
///
/// Files with **no** content anchor in the filename pass all gaps
/// through unchanged: the whole filename body is title territory (e.g.
/// `Movie.Name.2020.mkv` only has a Year, but `Movie.Name.mkv` has none
/// and the entire stem is fair game).
///
/// Path-prefix gaps were already excluded structurally by
/// [`find_unclaimed_gaps`].
fn title_candidate_gaps(
    gaps: &[UnclaimedGap],
    input: &str,
    matches: &[MatchSpan],
) -> Vec<UnclaimedGap> {
    let fn_start = crate::filename_start(input);
    let first_anchor = matches
        .iter()
        .filter(|m| {
            m.start >= fn_start
                && matches!(
                    m.property,
                    Property::Season | Property::Episode | Property::Year
                )
        })
        .map(|m| m.start)
        .min();

    match first_anchor {
        Some(anchor) => gaps
            .iter()
            .filter(|g| find_gap_end_in_input(input, g) <= anchor)
            .cloned()
            .collect(),
        None => gaps.to_vec(),
    }
}

/// Expand the title to include adjacent invariant year-like numbers.
///
/// When a year like "2001" is invariant (title content), it may have been
/// claimed by Pass 1's year matcher and thus excluded from unclaimed gaps.
/// This function checks if any invariant year is immediately before or after
/// the title text in the input, and expands the title to include it.
fn expand_title_with_invariant_years(
    input: &str,
    title: Option<String>,
    title_start: Option<usize>,
    year_signals: &[YearSignal],
) -> (Option<String>, Option<usize>) {
    let title_text = match title.as_deref() {
        Some(t) => t,
        None => return (title, title_start),
    };

    // Use the pre-computed title position instead of searching with input.find(),
    // which can match the wrong occurrence for short or repeated title strings.
    let title_start_pos = match title_start {
        Some(s) => s,
        None => return (title, title_start),
    };
    let title_end = find_title_end_in_input(input, title_start_pos, title_text);

    let mut expanded_start = title_start_pos;
    let mut expanded_end = title_end;

    // Sort invariant year signals by position to ensure stable expansion
    // when multiple years appear on the same side of the title.
    let mut sorted_signals: Vec<&YearSignal> =
        year_signals.iter().filter(|ys| ys.is_invariant).collect();
    sorted_signals.sort_by_key(|ys| ys.start);

    for ys in sorted_signals {
        // Check if this invariant year is immediately before the title
        // (separated only by separators/whitespace).
        if ys.end <= expanded_start {
            let between = &input[ys.end..expanded_start];
            if between.chars().all(|c| SEPS.contains(&c)) {
                expanded_start = ys.start;
            }
        }

        // Check if this invariant year is immediately after the title.
        if ys.start >= expanded_end {
            let between = &input[expanded_end..ys.start];
            if between.chars().all(|c| SEPS.contains(&c)) {
                expanded_end = ys.end;
            }
        }
    }

    if expanded_start == title_start_pos && expanded_end == title_end {
        return (Some(title_text.to_string()), Some(expanded_start));
    }

    // Rebuild the title from the expanded range, normalizing separators.
    let raw = &input[expanded_start..expanded_end];
    let normalized: String = raw
        .chars()
        .map(|c| if SEPS.contains(&c) { ' ' } else { c })
        .collect();
    (Some(normalized.trim().to_string()), Some(expanded_start))
}

/// A bare number written with more digits than its value needs (`03`).
fn is_zero_padded(n: &NumberInGap) -> bool {
    n.digit_count > n.value.to_string().len()
}

/// Find the end byte offset of the title text within the original input.
///
/// Since the title text is normalized (separators → spaces), we scan forward
/// from `title_start`, matching non-separator content characters.
fn find_title_end_in_input(input: &str, title_start: usize, title_text: &str) -> usize {
    let mut pos = title_start;
    let mut title_chars = title_text.chars().filter(|c| !c.is_whitespace()).peekable();

    for ch in input[title_start..].chars() {
        if title_chars.peek().is_none() {
            break;
        }
        pos += ch.len_utf8();
        if !SEPS.contains(&ch) && !TRIM_CHARS.contains(&ch) {
            title_chars.next();
        }
    }
    pos
}
/// Extract bare numbers from unclaimed gaps in an input string.
fn extract_numbers_from_gaps(input: &str, gaps: &[UnclaimedGap]) -> (Vec<NumberInGap>, bool) {
    let mut numbers = Vec::new();
    let mut has_three_digits = false;

    for (gap_idx, gap) in gaps.iter().enumerate() {
        let gap_end = find_gap_end_in_input(input, gap);
        let gap_slice = &input[gap.start..gap_end];

        let mut idx_within_gap = 0;
        for m in GAP_NUMBER.find_iter(gap_slice) {
            let abs_start = gap.start + m.start();
            let abs_end = gap.start + m.end();
            let digit_str = m.as_str();

            let Ok(value) = digit_str.parse::<u32>() else {
                continue;
            };
            // Keep three-digit evidence even for numbers filtered out below.
            has_three_digits |= digit_str.len() == 3;

            if crate::CODEC_NUMBERS.contains(&value) {
                // A standalone 128 can complete a sequence even without a
                // zero-padded episode. Keep ignoring labels like AES-128.
                let before = &input[..abs_start];
                let after = &input[abs_end..];

                let label = before
                    .rsplit(|c: char| !c.is_alphanumeric())
                    .find(|s| !s.is_empty());

                if digit_str != "128"
                    || before.ends_with(char::is_alphanumeric)
                    || after.starts_with(char::is_alphanumeric)
                    || label.is_some_and(|s| s.eq_ignore_ascii_case("aes"))
                {
                    continue;
                }
            }
            numbers.push(NumberInGap {
                start: abs_start,
                end: abs_end,
                value,
                digit_count: digit_str.len(),
                gap_idx,
                idx_within_gap,
            });
            idx_within_gap += 1;
        }
    }

    (numbers, has_three_digits)
}

/// Find the end byte offset of a gap in the original input.
fn find_gap_end_in_input(input: &str, gap: &UnclaimedGap) -> usize {
    let scan_end = strip_extension_pos(input);
    let mut pos = gap.start;
    let mut content_chars = 0;
    let target_chars = gap.text.chars().filter(|c| !c.is_whitespace()).count();

    for ch in input[gap.start..scan_end].chars() {
        pos += ch.len_utf8();
        if !SEPS.contains(&ch) && !TRIM_CHARS.contains(&ch) {
            content_chars += 1;
        }
        if content_chars >= target_chars {
            break;
        }
    }
    pos
}

/// Classify year-like numbers as invariant (title) or variant (metadata).
fn classify_year_signals(
    target: &FileAnalysis<'_>,
    siblings: &[&FileAnalysis<'_>],
) -> Vec<YearSignal> {
    let mut signals = Vec::new();

    for tn in &target.numbers {
        if tn.digit_count != 4 || !(1920..=2039).contains(&tn.value) {
            continue;
        }

        let mut all_same = true;
        let mut found_in_all = true;

        for sib in siblings {
            let aligned = sib
                .numbers
                .iter()
                .find(|sn| sn.gap_idx == tn.gap_idx && sn.idx_within_gap == tn.idx_within_gap);
            match aligned {
                Some(sn) => {
                    if sn.value != tn.value {
                        all_same = false;
                    }
                }
                None => {
                    found_in_all = false;
                    break;
                }
            }
        }

        if found_in_all {
            signals.push(YearSignal {
                start: tn.start,
                end: tn.end,
                value: tn.value,
                is_invariant: all_same,
            });
        }
    }

    signals
}

/// Classify Year matches from Pass 1 that are invariant across siblings.
///
/// This catches year-like numbers that Pass 1 already claimed (e.g., "2001"
/// matched as Year by the year matcher). If every sibling has a Year match
/// with the same value, and the year opens the name (`2001.A.Space.Odyssey`),
/// it is title content, not release metadata.
///
/// A shared year anywhere else is no such sign: every episode of
/// `Show (2008)` carries the show's year.
fn classify_claimed_year_signals(
    target: &FileAnalysis<'_>,
    siblings: &[&FileAnalysis<'_>],
) -> Vec<YearSignal> {
    use crate::matcher::span::Property;

    let mut signals = Vec::new();
    let name_start = crate::filename_start(target.input);

    // Find a Year match that opens the target's name.
    for tm in target.matches {
        if tm.property != Property::Year || tm.start != name_start {
            continue;
        }
        let target_value: u32 = match tm.value.parse() {
            Ok(v) => v,
            Err(_) => continue,
        };

        // Check if every sibling has a Year match with the same value.
        let mut all_same = true;
        let mut found_in_all = true;

        for sib in siblings {
            let sib_year = sib.matches.iter().find(|m| m.property == Property::Year);
            match sib_year {
                Some(sy) => {
                    if let Ok(sv) = sy.value.parse::<u32>() {
                        if sv != target_value {
                            all_same = false;
                        }
                    } else {
                        found_in_all = false;
                        break;
                    }
                }
                None => {
                    found_in_all = false;
                    break;
                }
            }
        }

        if found_in_all {
            signals.push(YearSignal {
                start: tm.start,
                end: tm.end,
                value: target_value,
                is_invariant: all_same,
            });
        }
    }

    signals
}

/// Detect 3-digit digit decomposition matches that should be absolute episodes.
///
/// Pass 1 decomposes "501" → Season=5+Episode=01 at the same span. If the raw
/// numbers (501, 502, 503) form a sequence across siblings, this is really an
/// absolute episode, not a season+episode decomposition.
fn classify_claimed_decomposed_episodes(
    target: &FileAnalysis<'_>,
    siblings: &[&FileAnalysis<'_>],
) -> Vec<EpisodeSignal> {
    use crate::matcher::span::Property;

    let mut signals = Vec::new();

    // Find Season+Episode pairs from decomposition (same span, priority ≤0).
    for tm in target.matches {
        if tm.property != Property::Season || tm.priority > 0 {
            continue;
        }
        // Find the corresponding Episode match at the same span.
        let ep_match = target.matches.iter().find(|m| {
            m.property == Property::Episode
                && m.start == tm.start
                && m.end == tm.end
                && m.priority <= 0
        });
        let ep_match = match ep_match {
            Some(m) => m,
            None => continue,
        };

        // Reconstruct the raw number: season * 100 + episode.
        let season: u32 = match tm.value.parse() {
            Ok(v) => v,
            Err(_) => continue,
        };
        let episode: u32 = match ep_match.value.parse() {
            Ok(v) => v,
            Err(_) => continue,
        };
        let raw_value = season * 100 + episode;

        // Collect raw values from siblings at similar decomposition positions.
        let mut values: Vec<u32> = vec![raw_value];
        let mut found_in_all = true;

        for sib in siblings {
            // Find a Season+Episode decomposition pair in the sibling.
            let sib_season = sib
                .matches
                .iter()
                .find(|m| m.property == Property::Season && m.priority <= 0);
            let sib_season = match sib_season {
                Some(s) => s,
                None => {
                    found_in_all = false;
                    break;
                }
            };
            let sib_ep = sib.matches.iter().find(|m| {
                m.property == Property::Episode
                    && m.start == sib_season.start
                    && m.end == sib_season.end
                    && m.priority <= 0
            });
            let sib_ep = match sib_ep {
                Some(e) => e,
                None => {
                    found_in_all = false;
                    break;
                }
            };

            let ss: u32 = match sib_season.value.parse() {
                Ok(v) => v,
                Err(_) => {
                    found_in_all = false;
                    break;
                }
            };
            let se: u32 = match sib_ep.value.parse() {
                Ok(v) => v,
                Err(_) => {
                    found_in_all = false;
                    break;
                }
            };
            values.push(ss * 100 + se);
        }

        if !found_in_all {
            continue;
        }

        // Check if values vary and form a sequence.
        let all_same = values.iter().all(|v| *v == values[0]);
        if all_same {
            continue;
        }

        let is_sequential = is_sequential_set(&values);
        if is_sequential {
            signals.push(EpisodeSignal {
                start: tm.start,
                end: tm.end,
                value: raw_value,
                count: 1,
                is_sequential: true,
                digit_count: 3,
            });
        }
    }

    signals
}

/// Decide by the files beside it whether the number in `Season 2/205.mkv` has
/// the season in it (episode 5) or counts the episodes through (episode 205).
///
/// Pass 1 splits it, except in season 1. The other files correct that:
///
/// - `Season 2/199.mkv` can't be split, so `Season 2/205.mkv` isn't either.
///   `200` says nothing: shows number a pilot or a special like that, too.
/// - `Season 1/102.mkv` is split if the numbers in the folder begin at 101. In
///   a show that counts through they begin at 1, or anywhere if only the
///   latest episodes are there.
fn classify_season_number(
    target: &FileAnalysis<'_>,
    siblings: &[&FileAnalysis<'_>],
) -> Option<EpisodeSignal> {
    let first_of_pair = |name: &str| {
        let (first, last, span) = episode_pair(name)?;
        let digits = (span.len() - 1) / 2;
        Some((span.start..span.start + digits, last - first + 1))
    };
    let (number, count) = first_of_pair(target.input)
        .or_else(|| episode_number(target.input).map(|number| (number, 1)))?;
    let value: u32 = target.input[number.clone()].parse().ok()?;
    let (season, episode) = (value / 100, value % 100);
    let read = target.matches.iter().find(|m| {
        m.property == Property::Episode && m.start <= number.start && number.end <= m.end
    })?;
    if season == 0 || episode == 0 {
        return None;
    }

    // Siblings may come without their folder (`hunch --context`).
    let fn_start = crate::filename_start(target.input);
    let folder = &target.input[..fn_start];
    // `Dark Harbor ` in `Dark Harbor 205.mkv`, empty in `205.mkv`.
    let show = &target.input[fn_start..number.start];
    let others: Vec<u32> = siblings
        .iter()
        .filter_map(|sib| {
            let sib_start = crate::filename_start(sib.input);
            let (sib_folder, sib_name) = sib.input.split_at(sib_start);
            let sib_number = if show.is_empty() {
                leading_number(sib_name)
                    .or_else(|| first_of_pair(sib_name).map(|(number, _)| number))?
            } else {
                let digits = sib_name.strip_prefix(show)?;
                let len = digits.bytes().take_while(u8::is_ascii_digit).count();
                show.len()..show.len() + len
            };
            (sib_folder.is_empty() || sib_folder == folder).then_some(&sib_name[sib_number])
        })
        .filter_map(|n| n.parse().ok())
        .filter(|n| n % 100 != 0)
        .collect();
    let all_split = others.iter().all(|n| n / 100 == season);

    let is_split = read.value.parse() == Ok(episode);
    let is_season_1 = season == 1
        && target
            .matches
            .iter()
            .any(|m| m.property == Property::Season)
        && target
            .matches
            .iter()
            .filter(|m| m.property == Property::Season)
            .all(|m| m.start < number.start && m.value == "1");
    let value = if is_split && !all_split {
        value
    } else if is_season_1
        && all_split
        && !others.is_empty()
        && (value == 101 || others.contains(&101))
    {
        episode
    } else {
        return None;
    };
    Some(EpisodeSignal {
        start: number.start,
        end: read.end,
        value,
        count,
        is_sequential: true,
        digit_count: number.len(),
    })
}

/// Classify bare numbers as episode signals based on cross-file patterns.
fn classify_episode_signals(
    target: &FileAnalysis<'_>,
    siblings: &[&FileAnalysis<'_>],
) -> Vec<EpisodeSignal> {
    let mut signals = Vec::new();

    for tn in &target.numbers {
        if tn.digit_count == 4 && (1920..=2039).contains(&tn.value) {
            continue;
        }

        let mut values: Vec<u32> = vec![tn.value];
        let mut years_by_number = HashMap::new();
        let mut years = HashSet::new();
        // A film and its subtitles can repeat the same number and year.
        let mut record_year = |number, year| {
            let Some(year) = year else { return false };
            match years_by_number.insert(number, year) {
                Some(previous) => previous == year,
                None => years.insert(year),
            }
        };
        let mut distinct_years = record_year(tn.value, target.year_after(tn));
        let mut found_in_all = true;

        for sib in siblings {
            let aligned = sib
                .numbers
                .iter()
                .find(|sn| sn.gap_idx == tn.gap_idx && sn.idx_within_gap == tn.idx_within_gap);
            match aligned {
                Some(sn) => {
                    if distinct_years {
                        distinct_years = record_year(sn.value, sib.year_after(sn));
                    }
                    values.push(sn.value);
                }
                None => {
                    found_in_all = false;
                    break;
                }
            }
        }

        if !found_in_all {
            continue;
        }

        let all_same = values.iter().all(|v| *v == values[0]);
        if all_same {
            continue;
        }

        let is_sequential = is_sequential_set(&values);

        // `Night Ferry 2 (2012)` and `Night Ferry 3 (2014)` each have their
        // own year right after the number. Episodes can share a show's year.
        if is_sequential && distinct_years {
            continue;
        }

        signals.push(EpisodeSignal {
            start: tn.start,
            end: tn.end,
            value: tn.value,
            count: 1,
            is_sequential,
            digit_count: tn.digit_count,
        });
    }

    signals
}

/// The names of one show may count through 099 to 101 even with missing
/// episodes. Confirm a shared three-digit numbering slot once per directory,
/// rather than comparing the same siblings for every file of a large pack.
/// Extras neither corroborate nor receive these signals.
pub(crate) fn padded_episode_signals(files: &[&FileAnalysis<'_>]) -> Vec<Option<EpisodeSignal>> {
    let mut signals = vec![None; files.len()];
    let aligned: Option<Vec<_>> = files
        .iter()
        .enumerate()
        .filter(|(_, file)| !file.is_extra)
        .map(|(i, file)| {
            let span = file.padded_candidate.as_ref()?;
            let number = file.input[span.clone()].parse::<u32>().ok()?;
            Some((i, *file, span, number))
        })
        .collect();
    let Some(aligned) = aligned else {
        return signals;
    };
    if aligned.len() < 2 || !aligned.iter().any(|(_, _, _, number)| *number < 100) {
        return signals;
    }
    let (_, first, span, _) = aligned[0];
    let prefix = &first.input[first.filename_start..span.start];
    // Siblings from --context can be bare file names; if they do carry a path,
    // all such paths have to name the same directory.
    let folder = aligned.iter().find_map(|(_, file, _, _)| {
        let folder = &file.input[..file.filename_start];
        (!folder.is_empty()).then_some(folder)
    });
    if aligned.iter().any(|(_, file, span, _)| {
        let other = &file.input[file.filename_start..span.start];
        (file.filename_start > 0 && Some(&file.input[..file.filename_start]) != folder)
            || !(other == prefix || other.eq_ignore_ascii_case(prefix))
    }) {
        return signals;
    }
    for (index, _, span, number) in aligned {
        if number >= 100 {
            signals[index] = Some(EpisodeSignal {
                start: span.start,
                end: span.end,
                value: number,
                count: 1,
                is_sequential: true,
                digit_count: 3,
            });
        }
    }
    signals
}

/// Check if a set of values forms a sequential pattern.
fn is_sequential_set(values: &[u32]) -> bool {
    if values.len() < 2 {
        return false;
    }
    let mut sorted: Vec<u32> = values.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    if sorted.len() < 2 {
        return false;
    }
    let min = sorted[0];
    let max = sorted[sorted.len() - 1];
    (max - min) as usize == sorted.len() - 1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matcher::span::Property;

    fn make_match_at(start: usize, end: usize, property: Property, value: &str) -> MatchSpan {
        MatchSpan::new(start, end, property, value)
    }

    #[test]
    fn numbering_guard_ignores_aes_128() {
        for label in ["AES-128", "aes_128"] {
            let name = format!("Dark Harbor 128 {label}.mkv");
            let file = FileAnalysis::new(&name, &[], false);

            assert_eq!(file.numbers.len(), 1, "{name}");
            assert_eq!(file.numbers[0].start, name.find("128").unwrap());
        }
    }

    #[test]
    fn is_sequential_basic() {
        assert!(is_sequential_set(&[3, 4, 5]));
        assert!(is_sequential_set(&[1, 2]));
        assert!(is_sequential_set(&[501, 502, 503]));
    }

    #[test]
    fn is_sequential_out_of_order() {
        assert!(is_sequential_set(&[5, 3, 4]));
    }

    #[test]
    fn is_sequential_gaps_not_sequential() {
        assert!(!is_sequential_set(&[1, 3, 5]));
        assert!(!is_sequential_set(&[1, 10]));
    }

    #[test]
    fn is_sequential_full_u32_range_does_not_overflow() {
        assert!(!is_sequential_set(&[0, u32::MAX]));
    }

    #[test]
    fn is_sequential_single_value() {
        assert!(!is_sequential_set(&[5]));
    }

    #[test]
    fn is_sequential_all_same() {
        assert!(!is_sequential_set(&[5, 5, 5]));
    }

    #[test]
    fn year_invariant_detected() {
        let target_input = "2001.A.Space.Odyssey.1080p.mkv";
        let sib_input = "2001.A.Space.Odyssey.720p.mkv";

        let target_matches = vec![make_match_at(21, 26, Property::ScreenSize, "1080p")];
        let sib_matches = vec![make_match_at(21, 25, Property::ScreenSize, "720p")];

        let report = analyze_invariance(
            &FileAnalysis::new(target_input, &target_matches, false),
            &[&FileAnalysis::new(sib_input, &sib_matches, false)],
        );

        let year_2001: Vec<_> = report
            .year_signals
            .iter()
            .filter(|y| y.value == 2001)
            .collect();
        assert!(!year_2001.is_empty(), "should detect 2001 as year signal");
        assert!(
            year_2001[0].is_invariant,
            "2001 should be invariant (title content)"
        );
    }

    #[test]
    fn year_variant_detected() {
        let target_input = "Movie.2023.1080p.mkv";
        let sib_input = "Movie.2024.1080p.mkv";

        let target_matches = vec![make_match_at(11, 16, Property::ScreenSize, "1080p")];
        let sib_matches = vec![make_match_at(11, 16, Property::ScreenSize, "1080p")];

        let report = analyze_invariance(
            &FileAnalysis::new(target_input, &target_matches, false),
            &[&FileAnalysis::new(sib_input, &sib_matches, false)],
        );

        let year_signals: Vec<_> = report
            .year_signals
            .iter()
            .filter(|y| (2023..=2024).contains(&y.value))
            .collect();
        assert!(!year_signals.is_empty(), "should detect year signal");
        assert!(
            !year_signals[0].is_invariant,
            "year should be variant (metadata)"
        );
    }

    #[test]
    fn episode_sequential_detected() {
        let target = "Show.03.720p.mkv";
        let sib = "Show.04.720p.mkv";

        let target_matches = vec![make_match_at(9, 13, Property::ScreenSize, "720p")];
        let sib_matches = vec![make_match_at(9, 13, Property::ScreenSize, "720p")];

        let report = analyze_invariance(
            &FileAnalysis::new(target, &target_matches, false),
            &[&FileAnalysis::new(sib, &sib_matches, false)],
        );

        assert!(
            !report.episode_signals.is_empty(),
            "should detect episode signal"
        );
        let ep = &report.episode_signals[0];
        assert_eq!(ep.value, 3);
        assert!(ep.is_sequential, "episodes should be sequential");
        assert_eq!(ep.digit_count, 2);
    }

    #[test]
    fn episode_three_digit_sequential() {
        let target = "Show.501.720p.mkv";
        let sib1 = "Show.502.720p.mkv";
        let sib2 = "Show.503.720p.mkv";

        let target_matches = vec![make_match_at(9, 13, Property::ScreenSize, "720p")];
        let sib1_matches = vec![make_match_at(9, 13, Property::ScreenSize, "720p")];
        let sib2_matches = vec![make_match_at(9, 13, Property::ScreenSize, "720p")];

        let report = analyze_invariance(
            &FileAnalysis::new(target, &target_matches, false),
            &[
                &FileAnalysis::new(sib1, &sib1_matches, false),
                &FileAnalysis::new(sib2, &sib2_matches, false),
            ],
        );

        assert!(
            !report.episode_signals.is_empty(),
            "should detect 3-digit episode"
        );
        let ep = &report.episode_signals[0];
        assert_eq!(ep.value, 501);
        assert!(ep.is_sequential);
        assert_eq!(ep.digit_count, 3);
    }

    #[test]
    fn no_siblings_empty_report() {
        let target = "Movie.2024.1080p.mkv";
        let matches = vec![make_match_at(11, 16, Property::ScreenSize, "1080p")];

        let report = analyze_invariance(&FileAnalysis::new(target, &matches, false), &[]);

        assert!(report.title.is_none());
        assert!(report.year_signals.is_empty());
        assert!(report.episode_signals.is_empty());
    }

    #[test]
    fn invariant_number_not_episode() {
        let target = "Show.42.720p.mkv";
        let sib = "Show.42.1080p.mkv";

        let target_matches = vec![make_match_at(8, 12, Property::ScreenSize, "720p")];
        let sib_matches = vec![make_match_at(8, 13, Property::ScreenSize, "1080p")];

        let report = analyze_invariance(
            &FileAnalysis::new(target, &target_matches, false),
            &[&FileAnalysis::new(sib, &sib_matches, false)],
        );

        assert!(
            report.episode_signals.is_empty(),
            "invariant number should not produce episode signal, got: {:?}",
            report.episode_signals
        );
    }
}
