//! Reads films and shows, alone or with the files beside them: first the clues ([`Reader::pass1`]),
//! then the release group, the title and what is left ([`pass2`]).
//!
//! Two cores can tell the title from the tags. Everything else is the same for both.

mod context;
mod invariance;
mod pass2_helpers;
mod proper_count;

use std::borrow::Cow;

use log::{debug, trace};

use super::clues::{Finder, clutter, folder_years, zone_rules};
use super::limit_input;
use super::reading::films;
use crate::hunch_result::HunchResult;
use crate::matcher::span::{MatchSpan, Property};
use crate::priority;
use crate::properties::bonus;
use crate::properties::episodes::{closest_season_start, is_title_of_folder};
use crate::properties::extras;
use crate::properties::release_group;
use crate::properties::subtitle_language::{language_ending, without_flags};
use crate::properties::title;
use crate::properties::title::{TitleConfidence, TitleExtraction};
use crate::tokenizer::TokenStream;
use crate::zone_map::ZoneMap;

/// Which core tells the title of a film or show from the tags.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Reader {
    /// The one of hunch 2.13, as a way back for one release.
    Classic,
    /// The one that users get ([`films`]), with what the caller says the name is.
    New(Option<films::Given>),
}

/// What Pass 1 finds: the matches, the tokens and where the title is.
type Clues<'a> = (Vec<MatchSpan>, TokenStream<'a>, Layout);

/// Where the title and the tags are in a name.
struct Layout {
    zones: ZoneMap,
    /// Only the new core has it.
    division: Option<films::Division>,
}

impl Reader {
    fn pass1<'a>(self, finder: &Finder, input: &'a str) -> Clues<'a> {
        match self {
            Reader::Classic => {
                let (matches, tokens, zones) = finder.pass1(input);
                let division = None;
                (matches, tokens, Layout { zones, division })
            }
            Reader::New(given) => {
                let (matches, tokens, division) = films::pass1(finder, input, given);
                let zones = division.zones(input);
                let division = Some(division);
                (matches, tokens, Layout { zones, division })
            }
        }
    }
}

/// A title supplied to [`pass2`] from outside the file itself.
///
/// Two cross-file sources can produce a hint:
///   - **Invariance**: sibling consensus on filename content
///     (`source = "invariance"`, `position = Some(byte_offset)` from the
///     [`InvarianceReport`](invariance::InvarianceReport)).
///   - **Ancestor fallback**: a title cached from a parent directory
///     during batch ‑r traversal (`source = "fallback"`, `position = None`
///     because the text usually doesn't appear verbatim in the input).
///
/// The pipeline disambiguates between the two before constructing the
/// hint (invariance preferred). Pass2 then weighs this hint against the
/// file's own extraction via [`pick_final_title`].
///
/// Replaces the previous `(title_override, last_resort_title)` pair and
/// the `filename_has_bracket` / `is_path_dir_name` ad-hoc heuristics.
struct TitleHint {
    /// The title text.
    value: String,
    /// Byte offset of `value` in `input`, when known.
    position: Option<usize>,
    /// Where the hint came from (debug/trace logs only).
    source: &'static str,
}

/// A path as it is read: cut to size, without the flags of a subtitle file and
/// what people add to the title of a video.
struct Prepared<'a> {
    path: Cow<'a, str>,
    /// The path of a video with what was taken away.
    before: Option<String>,
}

/// What the words around a video's title still say about it.
const ABOUT_VIDEO: &[Property] = &[
    Property::ScreenSize,
    Property::VideoCodec,
    Property::VideoProfile,
    Property::ColorDepth,
    Property::FrameRate,
    Property::AspectRatio,
    Property::AudioCodec,
    Property::AudioProfile,
    Property::AudioChannels,
    Property::AudioBitRate,
    Property::Source,
    Property::StreamingService,
    Property::Language,
    Property::SubtitleLanguage,
    Property::Edition,
    Property::Other,
    Property::Website,
    Property::Size,
    Property::Country,
    Property::EpisodeCount,
    Property::Date,
    Property::Part,
    Property::Cd,
    Property::Disc,
    Property::Crc,
    Property::ImdbId,
    Property::TmdbId,
    Property::TvdbId,
];

/// Read a name by itself.
pub(super) fn read(finder: &Finder, reader: Reader, input: &str) -> HunchResult {
    let input = prepare(finder, reader, input, std::iter::empty());
    let (mut matches, token_stream, zone_map) = reader.pass1(finder, &input.path);
    let path = &*input.path;
    let result = pass2(path, &mut matches, &zone_map, &token_stream, None, None);
    with_what_was_said(finder, reader, result, &input)
}

/// The clues in a name with the release group and the other tags that only [`pass2`] finds.
pub(super) fn tags(finder: &Finder, reader: Reader, path: &str) -> Vec<MatchSpan> {
    let (mut tags, tokens, zones) = reader.pass1(finder, path);
    let _ = pass2(path, &mut tags, &zones, &tokens, None, None);
    tags
}

/// Read a name with those beside it and a title from the folders above, if there are any.
pub(super) fn read_with_siblings(
    finder: &Finder,
    reader: Reader,
    input: &str,
    siblings: &[&str],
    fallback_title: Option<&str>,
) -> HunchResult {
    if siblings.is_empty() && fallback_title.is_none() {
        return read(finder, reader, input);
    }

    // No siblings but a fallback title: skip invariance, run pass1
    // and let pass2 weigh the fallback against the file's own
    // extraction by confidence.
    if siblings.is_empty() {
        let input = prepare(finder, reader, input, std::iter::empty());
        let (mut matches, ts, zm) = reader.pass1(finder, &input.path);
        let hint = fallback_title.map(|fb| TitleHint {
            value: fb.to_string(),
            position: None,
            source: "fallback",
        });
        let result = pass2(&input.path, &mut matches, &zm, &ts, hint, None);
        return with_what_was_said(finder, reader, result, &input);
    }

    let inputs = prepare_all(finder, reader, &[&[input], siblings].concat());
    let (input, siblings) = (&*inputs[0].path, &inputs[1..]);
    let target = reader.pass1(finder, input);
    let sibling_passes: Vec<_> = siblings
        .iter()
        .map(|s| reader.pass1(finder, &s.path))
        .collect();
    let analyses: Vec<_> = siblings
        .iter()
        .zip(&sibling_passes)
        .map(|(s, pass)| analyze(&s.path, pass))
        .collect();
    let result = finish_with_siblings(
        input,
        &target,
        &analyze(input, &target),
        &analyses.iter().collect::<Vec<_>>(),
        fallback_title,
    );
    with_what_was_said(finder, reader, result, &inputs[0])
}

/// Read all files of one directory, each with the others beside it.
pub(super) fn read_batch(
    finder: &Finder,
    reader: Reader,
    inputs: &[&str],
    fallback_title: Option<&str>,
) -> Vec<HunchResult> {
    if let [input] = inputs {
        return vec![read_with_siblings(
            finder,
            reader,
            input,
            &[],
            fallback_title,
        )];
    }

    let inputs = prepare_all(finder, reader, inputs);
    let passes: Vec<_> = inputs
        .iter()
        .map(|input| reader.pass1(finder, &input.path))
        .collect();
    let analyses: Vec<_> = inputs
        .iter()
        .zip(&passes)
        .map(|(input, pass)| analyze(&input.path, pass))
        .collect();

    (0..inputs.len())
        .map(|i| {
            let siblings: Vec<_> = analyses[..i].iter().chain(&analyses[i + 1..]).collect();
            let result = finish_with_siblings(
                &inputs[i].path,
                &passes[i],
                &analyses[i],
                &siblings,
                fallback_title,
            );
            with_what_was_said(finder, reader, result, &inputs[i])
        })
        .collect()
}

fn prepare<'a>(
    finder: &Finder,
    reader: Reader,
    input: &'a str,
    beside: impl Iterator<Item = &'a str>,
) -> Prepared<'a> {
    let path = without_flags(limit_input(input));
    match clutter::without_clutter(&path, beside, |name| reader.pass1(finder, name).0) {
        Some(cleaned) => Prepared {
            path: Cow::Owned(cleaned.path),
            before: Some(cleaned.before),
        },
        None => Prepared { path, before: None },
    }
}

/// The paths of one directory as they are read, each with the others beside it.
fn prepare_all<'a>(finder: &Finder, reader: Reader, inputs: &[&'a str]) -> Vec<Prepared<'a>> {
    let others = |at| inputs[..at].iter().chain(&inputs[at + 1..]).copied();
    let numbered = inputs.iter().enumerate();
    numbered
        .map(|(at, input)| prepare(finder, reader, input, others(at)))
        .collect()
}

/// Add what the words taken from a video's name say about its picture, sound and
/// languages: `Low Tide Full Movie HD 1080p`.
fn with_what_was_said(
    finder: &Finder,
    reader: Reader,
    mut result: HunchResult,
    input: &Prepared<'_>,
) -> HunchResult {
    let Some(before) = &input.before else {
        return result;
    };
    let start = crate::filename_start(before);
    let (matches, ..) = reader.pass1(finder, before);
    let is_missing = |m: &&MatchSpan| {
        let is_known = result.all(m.property).iter().any(|value| *value == m.value);
        // A film's video has the date of its upload.
        let is_about = ABOUT_VIDEO.contains(&m.property)
            && (m.property != Property::Date || result.is_episode())
            // `Part II` that is in the title is no part.
            && (m.property != Property::Part || !input.path.contains(&before[m.start..m.end]));
        m.start >= start && is_about && !is_known
    };
    let missing: Vec<_> = matches.iter().filter(is_missing).cloned().collect();
    for m in missing {
        result.set(m.property, m.value);
    }
    result
}

/// Compare a file with its siblings, then run Pass 2 on it.
///
/// The analysis covers title, year and episode signals. Invariance gaps
/// are filename-scoped (see `find_unclaimed_gaps`), so any title found
/// here came from actual filename content shared across siblings, not
/// from path-prefix accidents.
fn finish_with_siblings(
    input: &str,
    (matches, token_stream, layout): &Clues<'_>,
    target: &invariance::FileAnalysis<'_>,
    siblings: &[&invariance::FileAnalysis<'_>],
    fallback_title: Option<&str>,
) -> HunchResult {
    let report = invariance::analyze_invariance(target, siblings);

    debug!(
        "cross-file context: {} sibling(s), title={:?}, {} year signal(s), {} episode signal(s)",
        siblings.len(),
        report.title,
        report.year_signals.len(),
        report.episode_signals.len(),
    );
    for ys in &report.year_signals {
        trace!(
            "  [YEAR] {} at {}..{} invariant={}",
            ys.value, ys.start, ys.end, ys.is_invariant
        );
    }
    for es in &report.episode_signals {
        trace!(
            "  [EPISODE] {} at {}..{} sequential={} digits={}",
            es.value, es.start, es.end, es.is_sequential, es.digit_count
        );
    }

    // Pick the title hint to pass to pass2.
    //
    //    Two cross-file signals exist; both can potentially override
    //    a Weak extraction. Invariance (sibling consensus on actual
    //    filename content) is more authoritative than ancestor
    //    fallback (a parent-dir-derived guess), so it takes priority
    //    when both are present.
    //
    //    Pass2 then resolves the final title by comparing this hint
    //    against the file's own extraction confidence (see
    //    [`pick_final_title`]). The pipeline never overrides Strong
    //    extractions — a self-describing file always wins, because
    //    second-guessing explicit author markup is exactly the bug
    //    `filename_has_bracket` was patching around.
    let title_hint = match (report.title.as_ref(), fallback_title) {
        (Some(inv), _) => Some(TitleHint {
            value: inv.clone(),
            position: report.title_start,
            source: "invariance",
        }),
        (None, Some(fb)) => Some(TitleHint {
            value: fb.to_string(),
            position: None,
            source: "fallback",
        }),
        (None, None) => None,
    };

    let mut matches = matches.clone();
    pass2(
        input,
        &mut matches,
        layout,
        token_stream,
        title_hint,
        Some(&report),
    )
}

/// Run Pass 2: positional extraction (release group, title, episode title, etc.).
///
/// When `title_override` is `Some(...)`, the provided title is used directly
/// instead of running the standard positional title extractor. This is the
/// hook for cross-file invariance detection (`run_with_context`).
///
/// When `report` is `Some(...)`, year and episode signals from cross-file
/// analysis are applied to disambiguate year-in-title numbers and confirm
/// episode evidence.
fn pass2(
    input: &str,
    all_matches: &mut Vec<MatchSpan>,
    layout: &Layout,
    token_stream: &TokenStream,
    title_hint: Option<TitleHint>,
    report: Option<&invariance::InvarianceReport>,
) -> HunchResult {
    let zone_map = &layout.zones;
    // The new core counts episodes first, once the files beside it had their say.
    let mut division = layout.division.clone();
    if let Some(division) = &mut division {
        if let Some(report) = report {
            pass2_helpers::apply_invariance_signals(input, all_matches, report);
            for year in report.year_signals.iter().filter(|year| year.is_invariant) {
                *division = division.with_number_in_front(input, year.start..year.end);
            }
        }
        films::count_episodes(input, division, all_matches);
    }

    // Step 5: Trailers, featurettes and other extras.
    bonus::end_title_at_tags(input, all_matches);
    let extra = extras::mark(input, zone_map, all_matches);
    let bonus_title = all_matches
        .iter()
        .find(|m| extra.is_some() && m.property == Property::BonusTitle)
        .map(|m| m.start..m.end);

    // Step 5a: Release group (post-resolution — can see claimed positions).
    let mut rg_matches = release_group::find_matches(input, all_matches, zone_map, token_stream);
    rg_matches.retain(|m| {
        !all_matches.iter().any(|title| {
            title.property == Property::BonusTitle && m.start < title.end && title.start < m.end
        })
    });
    // Always log — the `debug!` macro lazily evaluates its args only
    // when debug-level logging is enabled, so the empty-list case
    // costs nothing in release builds. Removing the previous
    // `if !rg_matches.is_empty()` guard eliminates a mutant whose
    // only effect was to gate the log line (equivalent mutation).
    debug!(
        "step 5a: release group — found {:?}",
        rg_matches
            .iter()
            .map(|m| m.value.as_str())
            .collect::<Vec<_>>()
    );
    all_matches.extend(rg_matches);

    // Step 5a.1: Zone rules that depend on release group positions.
    zone_rules::apply_post_release_group_rules(all_matches);

    // Step 5a.2: Cross-file year/episode disambiguation.
    // When an InvarianceReport is available, use its signals to:
    //   - Suppress Year matches for invariant year-like numbers (they're title content)
    //   - Inject episode matches for sequential variant numbers
    if let Some(report) = report.filter(|_| division.is_none()) {
        pass2_helpers::apply_invariance_signals(input, all_matches, report);
    }

    // Step 5b: Film or episode, before the title: a number that is no episode
    // belongs to the title.
    let media_type = if extra.is_some() {
        "extra"
    } else {
        // The year of a folder like `Added 2024/` says nothing about the file.
        let mut own_matches = all_matches.clone();
        folder_years::keep_own_year(input, false, &mut own_matches);
        let looks_like = title::infer_media_type(input, &own_matches);
        let given = layout.division.as_ref().and_then(|division| division.given);
        given.map_or(looks_like, |given| given.settle(looks_like))
    };
    if media_type == "movie" {
        // The bare number in `Movie.10` is the film's. Clear markers (SxxExx)
        // stay.
        all_matches
            .retain(|m| !(m.property == Property::Episode && m.priority <= priority::HEURISTIC));
    }

    // Step 5c: Title extraction.
    //
    // The pipeline orchestrates between three possible title sources:
    //   1. The file's own pass2 extraction (with declared
    //      `TitleConfidence`).
    //   2. A cross-file `title_hint` (invariance OR ancestor
    //      fallback, already disambiguated by the caller).
    //
    // [`pick_final_title`] applies the precedence:
    //   - Strong extraction always wins (file is self-describing).
    //   - Otherwise, hint wins if present.
    //   - Otherwise, weak extraction is used.
    //   - Otherwise, no title.
    let owner_title = extra.as_ref().and_then(|extra| extra.title.clone());
    let extraction = match owner_title {
        Some(title) => Some(TitleExtraction::new(
            MatchSpan::new(0, 0, Property::Title, title),
            TitleConfidence::Weak,
        )),
        None => match &division {
            Some(division) => films::title(input, all_matches, division),
            None => title::extract_title(input, all_matches, zone_map, token_stream),
        },
    };
    // What the names of a film's extras share is not its title.
    let title_hint = title_hint.filter(|hint| bonus_title.is_none() || hint.source == "fallback");
    // Nor is what `Room 237 (2012)/Room 237.mkv` shares with its trailer.
    let is_confirmed = extraction
        .as_ref()
        .is_some_and(|own| is_title_of_folder(input, &own.span.value));
    let title_hint = title_hint.filter(|_| !is_confirmed);
    if let Some(final_title) = pick_final_title(input, extraction, title_hint.as_ref()) {
        debug!(
            "step 5c: title → {:?} at {}..{}",
            final_title.value, final_title.start, final_title.end
        );
        // Reclaimables inside the title span (e.g. `Part N` in anime
        // titles, or `3D` in `Pacific.Rim.3D`) get absorbed.
        match division {
            Some(_) => films::drop_year_of_title(&final_title, all_matches),
            None => title::absorb_reclaimable(&final_title, all_matches),
        }
        all_matches.push(final_title);
    }
    // Film title: when -fNN- marker exists, split franchise from movie title.
    if let Some((film_title, adjusted_title)) =
        title::extract_film_title(input, all_matches, token_stream)
    {
        all_matches.retain(|m| m.property != Property::Title);
        all_matches.push(film_title);
        all_matches.push(adjusted_title);
    }

    // Step 5d: Episode title.
    // Not the language of `S01E05.en`.
    let fn_start = crate::filename_start(input);
    let is_language = |m: &MatchSpan| {
        language_ending(&input[fn_start..]).is_some_and(|end| m.start >= fn_start + end)
    };
    if let Some(ep_title) =
        title::extract_episode_title(input, all_matches, token_stream).filter(|m| !is_language(m))
    {
        debug!("step 5d: episode title — \"{}\"", ep_title.value);
        // Remove release_group if it overlaps with the episode title.
        // Plex-dash format (`Show - S01E01 - Episode Title.mkv`) triggers
        // last-word fallback release_group extraction on the final word of
        // the episode title (e.g., "Ninja" from "Rising Ninja"). Fixes #38.
        let ep_start = ep_title.start;
        let ep_end = ep_title.end;
        all_matches.retain(|m| {
            if m.property != Property::ReleaseGroup {
                return true;
            }
            // Drop RG if it's fully inside or substantially overlaps the episode title.
            !pass2_helpers::release_group_overlaps_episode_title(m.start, m.end, ep_start, ep_end)
        });
        all_matches.push(ep_title);
    }

    // Step 5e: Alternative title(s).
    let alt_titles = title::extract_alternative_titles(input, all_matches, token_stream);
    for alt_title in alt_titles {
        all_matches.push(alt_title);
    }
    let after_year = title::titles_after_year(input, all_matches, zone_map);
    all_matches.extend(after_year);
    title::split_at_show_folder(input, all_matches);
    title::split_double_titles(all_matches);
    title::split_absolute_number(input, all_matches);

    // Of the years in folders, only the title's own counts. The titles above
    // still need the others, to end there.
    folder_years::keep_own_year(input, extra.is_some(), all_matches);

    // Outer season markers still end folder titles, but only the closest season counts.
    if media_type == "episode"
        && fn_start != 0
        && let Some(start) = closest_season_start(input, all_matches)
    {
        all_matches.retain(|m| m.property != Property::Season || m.start >= start);
    }

    let proper_count = proper_count::compute_proper_count(input, all_matches);

    // Step 5f: Strip video/audio tech properties from subtitle containers.
    // Files like .ass, .srt, .sub should not carry video_codec, color_depth, etc.
    pass2_helpers::strip_tech_from_subtitle_containers(all_matches);

    // Step 5g: `UHD.BluRay.1080p` is a 1080p file from a UHD disc.
    pass2_helpers::drop_resolution_words(input, all_matches);

    // Step 6: Build result.
    debug!(
        "step 6: building result from {} final match(es), media_type={}",
        all_matches.len(),
        media_type
    );
    let mut result = HunchResult::from_matches(all_matches);
    result.set(Property::MediaType, media_type);
    if proper_count > 0 {
        result.set(Property::ProperCount, proper_count.to_string());
    }

    // Step 7: Compute confidence. Only a title the siblings agree on
    // counts as cross-file evidence; an inherited one is a guess.
    let siblings_agree_on_title = report.is_some_and(|r| r.title.is_some());
    let confidence =
        pass2_helpers::compute_confidence(&result, siblings_agree_on_title, all_matches);
    result.set_confidence(confidence);
    debug!("step 7: confidence = {:?}", confidence);

    result
}

/// What comparing a file with the others in its folder needs from Pass 1.
fn analyze<'a>(
    input: &'a str,
    (matches, _, layout): &'a Clues<'_>,
) -> invariance::FileAnalysis<'a> {
    // As in Pass 2, which marks the extra for good.
    let mut own_matches = matches.clone();
    bonus::end_title_at_tags(input, &mut own_matches);
    // `trailer.mkv` and `trailer.en.srt` are extras by their folder, which
    // `hunch --context` leaves out.
    let name = &input[crate::filename_start(input)..];
    let is_trailer = match name.split('.').collect::<Vec<_>>()[..] {
        [stem, _] => stem.eq_ignore_ascii_case("trailer"),
        [stem, language, _] => stem.eq_ignore_ascii_case("trailer") && language.len() <= 3,
        _ => false,
    };
    let is_extra = is_trailer || extras::mark(input, &layout.zones, &mut own_matches).is_some();
    invariance::FileAnalysis::new(input, matches, is_extra)
}

/// Pick the final title from the file's own extraction and an optional
/// cross-file [`TitleHint`].
///
/// Precedence (highest first):
/// 1. **Strong extraction.** The file declared its own title via an
///    explicit structural marker (bracket group, year/episode anchor,
///    structural separator). The author is self-describing; second-
///    guessing them is exactly the bug `filename_has_bracket` was
///    patching around. Hint is ignored.
/// 2. **Hint.** No strong self-description was found. The cross-file
///    signal (invariance OR ancestor fallback, already prioritized by
///    the caller) wins.
/// 3. **Weak extraction.** No hint either. Use whatever residual title
///    the file produced.
/// 4. **Nothing.** Pass2 produced no title; no hint exists.
///
/// When the hint wins, this function locates its byte span in `input`
/// (using `hint.position` if available, then a verbatim `find`, finally
/// falling back to a zero-width span at offset 0 when the text doesn't
/// appear literally — e.g. a normalized fallback like `"Paw Patrol"`
/// against an input like `"Paw Patrol/SP/Special.720p.mkv"` *will* be
/// found, but normalized titles often won't).
fn pick_final_title(
    input: &str,
    extraction: Option<TitleExtraction>,
    hint: Option<&TitleHint>,
) -> Option<MatchSpan> {
    match (extraction, hint) {
        // Strong extraction beats any hint.
        (Some(ex), _) if ex.confidence == TitleConfidence::Strong => {
            trace!(
                "title decision: STRONG extraction wins ({:?}); hint discarded",
                ex.span.value
            );
            Some(ex.span)
        }
        // No strong self-description — use the hint when present.
        (ex, Some(h)) => {
            trace!(
                "title decision: hint wins (source={}, value={:?}); extraction was {:?}",
                h.source,
                h.value,
                ex.as_ref().map(|e| (&e.span.value, e.confidence))
            );
            Some(hint_to_match(input, h))
        }
        // No hint, use weak extraction if any.
        (Some(ex), None) => {
            trace!(
                "title decision: weak extraction wins ({:?}); no hint available",
                ex.span.value
            );
            Some(ex.span)
        }
        (None, None) => {
            trace!("title decision: no extraction, no hint — no title");
            None
        }
    }
}

/// Materialize a [`TitleHint`] into a [`MatchSpan`], locating its byte
/// span in `input` if possible.
fn hint_to_match(input: &str, hint: &TitleHint) -> crate::matcher::span::MatchSpan {
    use crate::matcher::span::{MatchSpan, Property};

    let value = hint.value.as_str();
    let position = hint.position.or_else(|| input.find(value));
    if let Some(start) = position {
        let (start, end) =
            pass2_helpers::compute_override_title_span(start, value.len(), input.len());
        MatchSpan::new(start, end, Property::Title, value)
    } else {
        // Title text not in input verbatim — emit a zero-width span.
        MatchSpan::new(0, 0, Property::Title, value)
    }
}
