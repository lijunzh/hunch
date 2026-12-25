//! Title extraction — positional rule ("whatever's left" after other matchers).
//!
//! Split into submodules:
//! - `clean` — string cleaning (separators, brackets, casing)
//! - `secondary` — episode_title, film_title, alternative_title, media_type
//!
//! ## Why this lives in Rust (not `src/rules/`)
//!
//! Title is the *residual* extractor: it can't be expressed as a
//! pattern because its definition is "the substring no other property
//! claimed". The cleanup phase then applies algorithmic post-processing
//! (separator normalization, bracket stripping, casing rules) that's
//! pure logic, not vocabulary, and depends on every other matcher's
//! output spans.

mod clean;
mod secondary;
mod strategies;

pub(crate) use secondary::path_hints_episode;
pub use secondary::{
    extract_alternative_titles, extract_episode_title, extract_film_title, infer_media_type,
    split_absolute_number, split_at_show_folder, split_double_titles, titles_after_year,
};
pub use strategies::{TitleConfidence, TitleExtraction};

use crate::FILENAME_SEPS as SEPS;
use crate::matcher::span::{MatchSpan, Property};
use crate::properties::episodes::numbered_film;
use crate::tokenizer::TokenStream;
use crate::zone_map::ZoneMap;
use clean::{clean_dashed_title, is_likely_extension};
pub(crate) use clean::{
    clean_title, clean_title_before_year, clean_title_with_part, is_abbreviated, is_generic_dir,
    is_numbered, is_season_name, pick_better_casing, strip_marker_before_number,
};
use strategies::{StrategyContext, TitleStrategy};

/// Characters we strip from title boundaries.
const BRACKETS: &[char] = &['(', ')', '[', ']', '{', '}'];

/// Whether a property is a technical metadata property (not a title word).
pub(crate) fn is_tech_property(p: Property) -> bool {
    matches!(
        p,
        Property::VideoCodec
            | Property::AudioCodec
            | Property::Source
            | Property::ScreenSize
            | Property::AudioChannels
            | Property::AudioProfile
            | Property::VideoProfile
            | Property::FrameRate
            | Property::ColorDepth
            | Property::StreamingService
            | Property::Edition
            | Property::Other
            // A leading `www.site.tld - ` prefix: skip it like tech.
            | Property::Website
    )
}

/// Extract title from the input string by finding the gap before the first
/// recognized match. This is a post-processing step, not a `PropertyMatcher`.
///
/// The `zone_map` is used for year-as-title disambiguation (e.g., "2001" in
/// "2001.A.Space.Odyssey.1968" is a title word, not the release year).
///
/// Reclaimable matches (marked by TOML `requires_nearby`) are transparent
/// to the title boundary: they don't stop the title, and if absorbed into
/// the title span they are removed from `matches`.
/// Extract title from the input string by finding the gap before the first
/// recognized match. This is a post-processing step, not a `PropertyMatcher`.
///
/// The `zone_map` is used for year-as-title disambiguation (e.g., "2001" in
/// "2001.A.Space.Odyssey.1968" is a title word, not the release year).
///
/// to the title boundary: they don't stop the title, and if absorbed into
/// the title span they are removed from `matches`.
///
/// Returns a [`TitleExtraction`] pairing the title span with a confidence
/// score that the pipeline uses to decide whether cross-file context
/// (invariance, ancestor fallback) should override this title.
pub fn extract_title(
    input: &str,
    matches: &[MatchSpan],
    zone_map: &ZoneMap,
    _token_stream: &TokenStream,
) -> Option<TitleExtraction> {
    // In `01 - Night Ferry (2017)` the title starts behind the number.
    let is_episode = matches
        .iter()
        .any(|m| matches!(m.property, Property::Season | Property::Episode));
    let filename_start = numbered_film(input)
        .filter(|_| !is_episode)
        .unwrap_or_else(|| crate::filename_start(input));
    let filename = &input[filename_start..];

    if is_dvd_file(filename) {
        let ctx = StrategyContext {
            input,
            matches,
            filename_start,
        };
        let title = strategies::ParentDir.try_extract(&ctx)?;
        return Some(TitleExtraction::new(
            title,
            strategies::ParentDir.confidence(),
        ));
    }

    // Title boundary: first non-extension match in the filename.
    // Reclaimable matches are skipped ONLY if there's title content before
    // them (e.g., "Pacific.Rim.3D" → skip 3D, absorb into title).
    // If a reclaimable match starts at the filename beginning, it's treated
    // normally (e.g., "3D.2019" → 3D is Other, not title content).
    let first_match_in_filename = matches
        .iter()
        .filter(|m| {
            m.start >= filename_start
                && !m.is_extension
                && (!m.reclaimable || m.start == filename_start)
        })
        .min_by_key(|m| m.start);

    let title_end_abs = match first_match_in_filename {
        Some(m) => m.start,
        None => {
            let ext_start = filename.rfind('.').unwrap_or(filename.len());
            if ext_start < filename.len() {
                let candidate_ext = &filename[ext_start + 1..];
                if is_likely_extension(&candidate_ext.to_lowercase()) {
                    filename_start + ext_start
                } else {
                    filename_start + filename.len()
                }
            } else {
                filename_start + filename.len()
            }
        }
    };

    if title_end_abs <= filename_start {
        return handle_empty_title(
            input,
            filename_start,
            filename,
            matches,
            zone_map,
            first_match_in_filename,
        );
    }

    if let Some(year) = first_match_in_filename
        && is_bracketed_year(input, filename_start, year)
        && let Some(title) = title_after_bracketed_year(input, filename_start, year, matches)
    {
        return Some(title);
    }

    let raw_title = &input[filename_start..title_end_abs];

    // Truncate at structural separators (" - ", "--", "("). A dash before an
    // episode, date or year marker is part of the title instead, and so is a
    // single dash before anything else. The exception is a show's folder,
    // where the text after the dash is the episode's name.
    let ends_at_marker = first_match_in_filename.is_some_and(|m| ends_title(m.property));
    let dashed_end = if ends_at_marker {
        dashed_title_end(raw_title)
    } else if in_folder_of_show(input, matches, filename_start, raw_title) {
        None
    } else {
        single_dash_title_end(raw_title)
    };
    let structural_sep_offset = dashed_end.or_else(|| find_first_structural_separator(raw_title));
    let title_end_abs = structural_sep_offset
        .map(|offset| filename_start + offset)
        .unwrap_or(title_end_abs);
    let raw_title = &input[filename_start..title_end_abs];

    // Confidence classification for the residual extractor.
    //
    // Strong: the title was bounded by an explicit author-placed marker
    //   - a structural separator (" - ", "(", "--")
    //   - a content property (Year, Season, Episode, Part, ...)
    //   The file is self-describing.
    //
    // Weak: the title is just "the bytes before the first tech token"
    //   or "the bytes before the extension" — no deliberate marker. A
    //   filename like `Special.720p.mkv` extracts "Special" as a Weak
    //   title, and the pipeline will prefer ancestor fallback if any.
    let confidence = if structural_sep_offset.is_some() {
        TitleConfidence::Strong
    } else {
        match first_match_in_filename {
            Some(m) if !is_tech_property(m.property) => TitleConfidence::Strong,
            _ => TitleConfidence::Weak,
        }
    };

    let year_ends_title = first_match_in_filename.is_some_and(|m| m.property == Property::Year);
    let cleaned = if year_ends_title {
        clean_title_before_year(raw_title)
    } else if dashed_end.is_some() {
        clean_dashed_title(raw_title)
    } else {
        clean_title(raw_title)
    };
    let is_before_number = first_match_in_filename.is_some_and(|m| {
        matches!(m.property, Property::Episode | Property::AbsoluteEpisode)
            && m.start == title_end_abs
            && input[m.start..].starts_with(|c: char| c.is_ascii_digit())
    });
    let cleaned = if is_before_number {
        strip_marker_before_number(&cleaned)
    } else {
        cleaned
    };

    if cleaned.is_empty() {
        let ctx = StrategyContext {
            input,
            matches,
            filename_start,
        };
        if let Some(title) = strategies::run_fallback_ladder(&ctx) {
            return Some(title);
        }
        return None;
    }

    // Prefer parent dir casing when titles match case-insensitively.
    if has_parent_dir(input)
        && let Some(parent_match) = strategies::ParentDir.try_extract(&StrategyContext {
            input,
            matches,
            filename_start,
        })
        && parent_match.value.to_lowercase() == cleaned.to_lowercase()
        && parent_match.value != cleaned
    {
        let best = pick_better_casing(&cleaned, &parent_match.value);
        if best != cleaned {
            return Some(TitleExtraction::new(
                MatchSpan::new(filename_start, title_end_abs, Property::Title, best),
                confidence,
            ));
        }
    }

    // Abbreviated filenames fall back to parent directory.
    if is_abbreviated(&cleaned)
        && has_parent_dir(input)
        && let Some(parent_title) = strategies::ParentDir.try_extract(&StrategyContext {
            input,
            matches,
            filename_start,
        })
        && !is_above_library(input, &parent_title)
    {
        return Some(TitleExtraction::new(
            parent_title,
            strategies::ParentDir.confidence(),
        ));
    }

    Some(TitleExtraction::new(
        MatchSpan::new(filename_start, title_end_abs, Property::Title, cleaned),
        confidence,
    ))
}

/// The files of every DVD have the same names: `VIDEO_TS.VOB`, `VTS_01_1.VOB`.
pub(crate) fn is_dvd_file(filename: &str) -> bool {
    let (stem, _) = crate::tokenizer::split_extension(filename);
    let stem = stem.to_lowercase();
    stem == "video_ts"
        || stem.strip_prefix("vts_").is_some_and(|numbers| {
            numbers.len() == 4 && numbers.bytes().all(|b| b.is_ascii_digit() || b == b'_')
        })
}

/// Remove reclaimable matches that fall within the title span.
///
/// Called after title extraction. Any reclaimable match whose byte range
/// overlaps with the title is considered absorbed into the title.
pub fn absorb_reclaimable(title: &MatchSpan, matches: &mut Vec<MatchSpan>) {
    matches.retain(|m| {
        if !m.reclaimable {
            return true;
        }
        // Drop if this match falls within the title span.
        !(m.start >= title.start && m.end <= title.end)
    });
    // The number in `1936.S02E05` is the show's name now, so it's no year, and
    // neither is the same number in its folders.
    let is_show = matches
        .iter()
        .any(|m| matches!(m.property, Property::Season | Property::Episode));
    let is_year = |m: &MatchSpan| m.property == Property::Year;
    let is_title = |m: &MatchSpan| is_year(m) && (m.start, m.end) == (title.start, title.end);
    if is_show && matches.iter().any(is_title) {
        matches.retain(|m| !is_year(m) || m.value != title.value);
    }
}

/// Handle the case where title_end_abs <= filename_start (empty title zone).
fn handle_empty_title(
    input: &str,
    filename_start: usize,
    filename: &str,
    matches: &[MatchSpan],
    zone_map: &ZoneMap,
    first_match_in_filename: Option<&MatchSpan>,
) -> Option<TitleExtraction> {
    // Year-as-title via ZoneMap: e.g., "2001" in "2001.A.Space.Odyssey.1968".
    // Not the episode in `Season 20/2005 - Low Tide (2009).mkv`.
    if first_match_in_filename.is_none_or(|m| m.property != Property::Episode)
        && let Some(ref yi) = zone_map.year
        && let Some(ty) = yi.title_years.iter().find(|ty| ty.start == filename_start)
        && let Some(title) =
            extract_title_after_position(input, ty.end, filename_start, filename, matches)
    {
        // Year-anchored title is a structural marker.
        return Some(TitleExtraction::new(title, TitleConfidence::Strong));
    }
    // Fallback: first match is a Year at filename start.
    if let Some(first_m) = first_match_in_filename
        && first_m.property == Property::Year
        && first_m.start == filename_start
        && let Some(title) =
            extract_title_after_position(input, first_m.end, filename_start, filename, matches)
    {
        return Some(TitleExtraction::new(title, TitleConfidence::Strong));
    }
    // Leading tech tokens at filename start (e.g., "h265 - HEVC Riddick...").
    if let Some(title) = title_after_tags(input, filename_start, matches, is_tech_property) {
        // Bounded by tech only — weak (residual extraction).
        return Some(TitleExtraction::new(title, TitleConfidence::Weak));
    }
    // Single short word with no path/extension → treat as title, unless the
    // whole number has already been recognized as an episode.
    if !input.contains(['/', '\\'])
        && !input.contains('.')
        && input.len() <= 10
        && !first_match_in_filename.is_some_and(|m| {
            m.property == Property::Episode && input.bytes().all(|b| b.is_ascii_digit())
        })
    {
        let cleaned = clean_title(input);
        if !cleaned.is_empty() {
            return Some(TitleExtraction::new(
                MatchSpan::new(0, input.len(), Property::Title, cleaned),
                TitleConfidence::Weak,
            ));
        }
    }
    // Unclaimed bracket content: when everything is in brackets and one
    // bracket group isn't claimed by any matcher, it's likely the title.
    // E.g., [DBD-Raws][4K_HDR][ready.player.one][2160P][...].mkv
    let ctx = StrategyContext {
        input,
        matches,
        filename_start,
    };
    if let Some(title) = strategies::UnclaimedBracket.try_extract(&ctx) {
        return Some(TitleExtraction::new(
            title,
            strategies::UnclaimedBracket.confidence(),
        ));
    }
    let number_of_show = first_match_in_filename.and_then(|m| number_of_show(input, m, matches));
    if let Some(title) = strategies::ParentDir
        .try_extract(&ctx)
        .filter(|title| number_of_show.is_none() || !is_above_library(input, title))
    {
        let confidence = strategies::ParentDir.confidence();
        return Some(TitleExtraction::new(title, confidence));
    }
    // `GERMAN Night Ferry 1080p`, if no folder has the title.
    let is_tag = |p| is_tech_property(p) || p == Property::Language;
    title_after_tags(input, filename_start, matches, is_tag)
        .or(number_of_show)
        .map(|title| TitleExtraction::new(title, TitleConfidence::Weak))
}

/// Whether a title comes from a folder above the downloads or the library, like
/// "sam" in `/home/sam/Downloads/47.S02E05.mkv`. That isn't the show's folder.
///
/// A TV folder can also be a part of the show, as in `Dark Harbor/TV/S02/`. It
/// is the library in `TV Shows/1936/Season 2/1936.S02E05.mkv`, where the show's
/// folder is in it.
pub(crate) fn is_above_library(input: &str, title: &MatchSpan) -> bool {
    let (folders, filename) = input[title.end..].split_at(crate::filename_start(input) - title.end);
    let mut folders = folders.split(['/', '\\']).peekable();
    while let Some(folder) = folders.next() {
        let holds_show = folders
            .peek()
            .is_some_and(|next| !next.is_empty() && filename.starts_with(next));
        match folder.to_lowercase().as_str() {
            "download" | "downloads" => return true,
            "tv" | "tv shows" | "tvshows" if holds_show => return true,
            _ => {}
        }
    }
    false
}

/// Whether a file or folder name that begins at `start` begins with this year
/// in round brackets: `(2019) Dark Harbor`.
pub(crate) fn is_bracketed_year(input: &str, start: usize, year: &MatchSpan) -> bool {
    year.property == Property::Year
        && input[start..year.start] == *"("
        && input[year.end..].starts_with(')')
}

/// A tag in square brackets at `start`, as in `[BDRip] Dark Harbor S02`.
pub(crate) fn is_bracketed_tag(input: &str, start: usize, tag: &MatchSpan) -> bool {
    input[start..tag.start] == *"[" && input[tag.end..].starts_with(']')
}

/// The title in `(2019) Dark Harbor.mkv`. In a show's folder it is the
/// episode's.
fn title_after_bracketed_year(
    input: &str,
    filename_start: usize,
    year: &MatchSpan,
    matches: &[MatchSpan],
) -> Option<TitleExtraction> {
    let ctx = StrategyContext {
        input,
        matches,
        filename_start,
    };
    if is_in_show(input, filename_start, matches)
        && let Some(title) = strategies::ParentDir.try_extract(&ctx)
    {
        // With `--batch`, other files can know the title behind a folder `dh`.
        // A number is a whole title, like `24`.
        let is_short_form =
            is_abbreviated(&title.value) && title.value.contains(char::is_alphabetic);
        let confidence = if is_short_form {
            TitleConfidence::Weak
        } else {
            TitleConfidence::Strong
        };
        return Some(TitleExtraction::new(title, confidence));
    }
    let filename = &input[filename_start..];
    extract_title_after_position(input, year.end + 1, filename_start, filename, matches)
        .map(|title| TitleExtraction::new(title, TitleConfidence::Strong))
}

/// Whether a file is in a season's folder or the specials, or in some folder of
/// a TV library without an episode number of its own.
pub(crate) fn is_in_show(input: &str, filename_start: usize, matches: &[MatchSpan]) -> bool {
    let is_marker = |m: &&MatchSpan| matches!(m.property, Property::Season | Property::Episode);
    let folders = input[..filename_start].trim_end_matches(['/', '\\']);
    let folder = folders[crate::filename_start(folders)..].to_lowercase();
    match folder.as_str() {
        "specials" | "special" | "extras" | "extra" => true,
        season if is_numbered(season) => true,
        "tv" | "tv shows" | "tvshows" | "television" | "series" | "anime" | "donghua" => false,
        _ => {
            let mut markers = matches.iter().filter(is_marker);
            markers.clone().any(|m| m.start < filename_start)
                || (path_hints_episode(input) && markers.next().is_none())
        }
    }
}

/// The number that a show is named after, if nothing else is the title and the
/// season or the episode is right behind it: `1936.S02E05`, `1936 Season 2`. Not
/// a number alone, as in `1957 - 12 Angry Men`.
pub(crate) fn number_of_show(
    input: &str,
    year: &MatchSpan,
    matches: &[MatchSpan],
) -> Option<MatchSpan> {
    let next = matches
        .iter()
        .filter(|m| m.start >= year.end)
        .min_by_key(|m| m.start)?;
    let is_show = year.property == Property::Year
        && matches!(next.property, Property::Season | Property::Episode)
        && input[next.start..next.end].contains(char::is_alphabetic)
        && !input[year.end..next.start].contains(char::is_alphanumeric);
    is_show.then(|| MatchSpan::new(year.start, year.end, Property::Title, &year.value))
}

/// The title after the tags that a filename starts with, up to the next match.
fn title_after_tags(
    input: &str,
    filename_start: usize,
    matches: &[MatchSpan],
    is_tag: impl Fn(Property) -> bool,
) -> Option<MatchSpan> {
    let mut tags_end = filename_start;
    // Small gaps between the tags are separators.
    while let Some(tag) = matches.iter().find(|m| {
        let gap = if tags_end == filename_start { 0 } else { 3 };
        let follows = tags_end <= m.start && m.start <= tags_end + gap;
        follows && tags_end < m.end && !m.is_extension && is_tag(m.property)
    }) {
        tags_end = tag.end;
    }
    let filename = &input[filename_start..];
    (tags_end > filename_start)
        .then(|| extract_title_after_position(input, tags_end, filename_start, filename, matches))
        .flatten()
}

/// Extract title from position `start` to the next match in the filename.
fn extract_title_after_position(
    input: &str,
    start: usize,
    filename_start: usize,
    filename: &str,
    matches: &[MatchSpan],
) -> Option<MatchSpan> {
    let next_match = matches
        .iter()
        .filter(|m| m.start > start && !m.is_extension)
        .min_by_key(|m| m.start);
    // Up to the extension, which is no part of `2012 - The Long Night.mkv`.
    let extension = matches.iter().find(|m| m.is_extension).map(|m| m.start);
    let title_end = next_match
        .map(|m| m.start)
        .or(extension)
        .unwrap_or(filename_start + filename.len());
    if title_end > start {
        let raw = &input[start..title_end];
        let cleaned = clean_title(raw);
        if !cleaned.is_empty() {
            return Some(MatchSpan::new(start, title_end, Property::Title, cleaned));
        }
    }
    None
}

fn has_parent_dir(input: &str) -> bool {
    input.contains('/') || input.contains('\\')
}

/// Return the byte offset of the **first** structural separator in `raw`,
/// or `None` if the input has no separator that qualifies (or one occurs
/// inside the leading 3 bytes — too short to be a real title prefix).
///
/// "Structural separators" are the punctuation patterns release-naming
/// conventions use to split a title from its trailing metadata: `" ("`,
/// `" - "`, `"--"`, and their `_`/`.`-flanked equivalents.
///
/// # Semantics: first wins
///
/// **All current callers want this**: a parenthesized year, alt-title,
/// or `" - "` segment marks the *end* of the canonical title; everything
/// after it is metadata or a sub-title. So the function returns the
/// EARLIEST qualifying offset (`min` over per-separator `find` results).
///
/// # When NOT to use this
///
/// Some inputs legitimately contain `" - "` *inside* the title:
///
/// - Anime multi-segment releases:
///   `[Group] Show - Sub-arc Part 2 - 13 [tags].mkv` — here the first
///   `" - "` separates two title segments, NOT title from metadata.
/// - Spider-style hyphenated names that survive `normalize_separators`
///   are a separate concern (they keep the `-`, no surrounding spaces).
///
/// In those cases the caller already knows the boundary structurally
/// (e.g. an Episode `MatchSpan` after the title) and should compute the
/// trim point directly rather than asking this function. See
/// [`dashed_title_end`] and `strategies::AfterBracketGroup`, which trims
/// trailing separators by hand instead. See also #124 / #127.
pub(crate) fn find_first_structural_separator(raw: &str) -> Option<usize> {
    // The earliest hit across any separator wins.
    [first_of(raw, DASHES), first_of(raw, OTHER_SEPARATORS)]
        .into_iter()
        .flatten()
        .min()
}

/// Dashes that may split a title from what follows, or sit inside it.
pub(crate) const DASHES: &[&str] = &[" - ", "_-_", ".-."];

/// Structural separators that are never part of a title.
const OTHER_SEPARATORS: &[&str] = &[" (", "_(", ".(", "--"];

/// The first of `separators` in `raw` with a real title before it.
fn first_of(raw: &str, separators: &[&str]) -> Option<usize> {
    /// Minimum length the title prefix must have for a separator to count.
    /// Guards against pathological inputs like `"a - b"` where `" - "`
    /// at offset 1 would yield an empty title.
    const MIN_TITLE_LEN: usize = 3;

    separators
        .iter()
        .filter_map(|sep| {
            let mut found = raw.match_indices(sep).map(|(pos, _)| pos);
            found.find(|&pos| pos >= MIN_TITLE_LEN && !words_follow_bracket(&raw[pos..]))
        })
        .min()
}

/// Whether a bracket is inside a title: `You Are (Not) Alone`. Another title or
/// a country comes last: `Night Ferry (Nachtfähre)`.
pub(crate) fn words_follow_bracket(raw: &str) -> bool {
    clean::BRACKET_IN_TITLE.is_match(raw)
}

/// Whether everything before a match of this property is the title.
///
/// `Show - Subtitle - S01E01` and `Film - Subtitle (2002)` name the whole
/// work before the marker. Before a technical tag the text can be anything:
/// `Echec et Mort - Hard to Kill - Steven Seagal 1080p` lists another title
/// and an actor.
pub(crate) fn ends_title(p: Property) -> bool {
    matches!(
        p,
        Property::Season
            | Property::Episode
            | Property::AbsoluteEpisode
            | Property::Date
            | Property::Year
    )
}

/// Where a title with a dash inside it ends, or `None` if `raw` has no such
/// dash. `raw` is the text before a match that [`ends_title`].
pub(crate) fn dashed_title_end(raw: &str) -> Option<usize> {
    let end = first_of(raw, OTHER_SEPARATORS).unwrap_or(raw.len());
    // The dash before the marker itself is not inside the title.
    let title = raw[..end].trim_end_matches([' ', '.', '_', '-']);
    first_of(title, DASHES).map(|_| title.len())
}

/// [`dashed_title_end`] for a title with exactly one dash. Without an episode
/// or year after it, one dash sets off a subtitle: `Film - Subtitle 1080p`.
/// More list other titles or people: `Echec et Mort - Hard to Kill - Steven
/// Seagal 1080p`.
pub(crate) fn single_dash_title_end(raw: &str) -> Option<usize> {
    let end = dashed_title_end(raw)?;
    let dashes: usize = DASHES.iter().map(|d| raw[..end].matches(d).count()).sum();
    (dashes == 1).then_some(end)
}

/// The title that the folders of `path` give, the closest one first. It keeps
/// its dashes: `Dark Harbor - Night Shift (2015)/`.
pub(crate) fn title_of_folders(path: &str, matches: &[MatchSpan]) -> Option<String> {
    let folder = folder_with_title(path, path.len(), matches)?;
    let title = clean_dashed_title(&path[folder.start..folder.end]);
    Some(title).filter(|title| !title.is_empty())
}

/// The title of the closest folder that has one.
pub(crate) fn folder_with_title(
    input: &str,
    filename_start: usize,
    matches: &[MatchSpan],
) -> Option<MatchSpan> {
    let context = StrategyContext {
        input,
        matches,
        filename_start,
    };
    let folder = strategies::ParentDir.try_extract(&context);
    folder.filter(|_| has_parent_dir(input))
}

/// Clean the name of an extra: `Making.Of` → "Making Of". Dashes stay.
pub(crate) fn clean_bonus_title(raw: &str) -> String {
    clean::clean_title_preserve_dashes(raw)
}

/// Whether the file is in a season's folder, or in a folder named like the
/// text before the first dash: `Show/Show - Low Tide.mkv`.
pub(crate) fn in_folder_of_show(
    input: &str,
    matches: &[MatchSpan],
    filename_start: usize,
    raw_title: &str,
) -> bool {
    let in_season_folder = matches
        .iter()
        .any(|m| m.property == Property::Season && m.start < filename_start);
    let Some(dash) = first_of(raw_title, DASHES).filter(|_| filename_start > 0) else {
        return in_season_folder;
    };
    let folder = &input[crate::filename_start(&input[..filename_start - 1])..filename_start - 1];
    let show = clean_title(&raw_title[..dash]).to_lowercase();
    in_season_folder || clean_title(folder).to_lowercase() == show
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokenizer;
    use crate::zone_map;

    fn test_zone_map(input: &str) -> ZoneMap {
        let ts = tokenizer::tokenize(input);
        zone_map::build_zone_map(input, &ts)
    }

    fn test_ts(input: &str) -> tokenizer::TokenStream<'_> {
        tokenizer::tokenize(input)
    }

    // ── find_first_structural_separator ──────────────────────────
    //
    // These tests pin the "first wins" semantic. They exist so that
    // anyone tempted to change `min` to `max` (or to add an EpisodeAware
    // mode without a use case) reads this comment first. See the rustdoc
    // on the function for the rationale.

    #[test]
    fn first_separator_wins_picks_earliest_offset() {
        // " - " at offset 4 wins over " (" at offset 12.
        assert_eq!(
            find_first_structural_separator("Show - Subtitle (2020)"),
            Some(4)
        );
    }

    #[test]
    fn first_separator_skips_too_short_prefix() {
        // "a - b": " - " at offset 1 < MIN_TITLE_LEN, so None.
        assert_eq!(find_first_structural_separator("a - b"), None);
        // "abc - d": offset 3 ≥ MIN_TITLE_LEN, accepted.
        assert_eq!(find_first_structural_separator("abc - d"), Some(3));
    }

    #[test]
    fn first_separator_returns_none_on_separatorless_input() {
        assert_eq!(
            find_first_structural_separator("PlainTitleNoSeparator"),
            None
        );
    }

    #[test]
    fn first_separator_caveat_anime_multi_segment() {
        // KNOWN LIMITATION (documented on the function): for anime-style
        // multi-segment titles, the FIRST " - " is INSIDE the title, not at
        // the boundary. Callers facing this case must NOT use this function.
        // This test pins the limitation so a future "fix" doesn't silently
        // break `strategies::AfterBracketGroup`'s anime-episode branch.
        let raw = "Enen no Shouboutai - San no Shou Part 2";
        assert_eq!(
            find_first_structural_separator(raw),
            Some(18),
            "function returns the first \" - \"; AfterBracketGroup must \
             bypass it on the anime-episode branch (#124 / #127)"
        );
    }

    #[test]
    fn test_title_before_year() {
        let input = "The.Matrix.1999.1080p.mkv";
        let matches = vec![MatchSpan::new(11, 15, Property::Year, "1999")];
        let zm = test_zone_map(input);
        let ts = test_ts(input);
        let title = extract_title(input, &matches, &zm, &ts).unwrap();
        assert_eq!(title.span.value, "The Matrix");
    }

    #[test]
    fn test_title_no_matches() {
        let input = "JustATitle.mkv";
        let zm = test_zone_map(input);
        let ts = test_ts(input);
        let title = extract_title(input, &[], &zm, &ts).unwrap();
        assert_eq!(title.span.value, "JustATitle");
    }

    #[test]
    fn test_title_with_path() {
        let input = "/movies/dir/The.Movie.2020.mkv";
        let matches = vec![MatchSpan::new(22, 26, Property::Year, "2020")];
        let zm = test_zone_map(input);
        let ts = test_ts(input);
        let title = extract_title(input, &matches, &zm, &ts).unwrap();
        assert_eq!(title.span.value, "The Movie");
    }

    #[test]
    fn test_abbreviated_fallback() {
        let input = "Movies/Alice in Wonderland DVDRip.XviD-DiAMOND/dmd-aw.avi";
        let matches = vec![MatchSpan::new(27, 34, Property::Source, "DVD")];
        let zm = test_zone_map(input);
        let ts = test_ts(input);
        let title = extract_title(input, &matches, &zm, &ts);
        assert!(title.is_some());
        assert_eq!(title.unwrap().span.value, "Alice in Wonderland");
    }

    #[test]
    fn test_infer_episode() {
        let matches = vec![
            MatchSpan::new(0, 5, Property::Season, "1"),
            MatchSpan::new(5, 10, Property::Episode, "3"),
        ];
        assert_eq!(infer_media_type("Show.S01E03.mkv", &matches), "episode");
    }

    #[test]
    fn test_reclaimable_absorbed_into_title() {
        let input = "Harold.And.Kumar.3D.Christmas.mkv";
        let reclaimable_3d = MatchSpan::new(17, 19, Property::Other, "3D").with_reclaimable();
        let mut matches = vec![reclaimable_3d];
        let zm = test_zone_map(input);
        let ts = test_ts(input);
        let title = extract_title(input, &matches, &zm, &ts).unwrap();
        assert_eq!(title.span.value, "Harold And Kumar 3D Christmas");
        // Absorb should remove the reclaimable match.
        absorb_reclaimable(&title.span, &mut matches);
        assert!(matches.is_empty(), "reclaimable 3D should be absorbed");
    }

    #[test]
    fn test_confident_3d_stops_title() {
        // When 3D is NOT reclaimable (confident), it sets the title boundary.
        let input = "Pacific.Rim.3D.2013.BluRay.mkv";
        let confident_3d = MatchSpan::new(12, 14, Property::Other, "3D");
        let year = MatchSpan::new(15, 19, Property::Year, "2013");
        let matches = vec![confident_3d, year];
        let zm = test_zone_map(input);
        let ts = test_ts(input);
        let title = extract_title(input, &matches, &zm, &ts).unwrap();
        assert_eq!(title.span.value, "Pacific Rim");
    }

    #[test]
    fn test_infer_movie() {
        let matches = vec![MatchSpan::new(0, 4, Property::Year, "2024")];
        assert_eq!(infer_media_type("Movie.2024.mkv", &matches), "movie");
    }

    #[test]
    fn test_movie_dir_suppresses_heuristic_episode() {
        // "Movie 10" in a movie/ directory: bare number is a franchise number,
        // not an episode. Path context should win over heuristic episode.
        let matches = vec![
            MatchSpan::new(52, 56, Property::Episode, "10")
                .with_priority(crate::priority::HEURISTIC),
        ];
        assert_eq!(
            infer_media_type(
                "movie/Japanese/Detective Conan/Detective.Conan.Movie.10.mkv",
                &matches
            ),
            "movie"
        );
    }

    #[test]
    fn test_movie_dir_keeps_strong_episode() {
        // SxxExx in a movie/ directory: strong signal overrides path context.
        let matches = vec![
            MatchSpan::new(0, 6, Property::Season, "1"),
            MatchSpan::new(0, 6, Property::Episode, "3").with_priority(crate::priority::STRUCTURAL),
        ];
        assert_eq!(
            infer_media_type("movie/Show.S01E03.mkv", &matches),
            "episode"
        );
    }
}
