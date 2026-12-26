//! Finds the clues in a name, such as `1080p`, `S01E05` and years. Both cores start from them.
//!
//! Nothing in here knows which core reads the name afterwards.

pub(super) mod clutter;
pub(super) mod folder_years;
mod matching;
mod rule_registry;
mod title_words;
mod token_context;
pub(crate) mod zone_rules;

use log::{debug, trace};

use crate::matcher::engine;
use crate::matcher::span::{MatchSpan, Property};
use crate::priority;
use crate::properties::part;
use crate::properties::screen_size;
use crate::properties::subtitle_language::language_name;
use crate::tokenizer::{self, TokenStream};
use crate::zone_map::{self, TitleYear, ZoneMap};
use matching::MatchContext;
use rule_registry::{LegacyMatcherFn, SegmentScope, TomlRule};

/// The endings of sound files. Not `mka` and `ac3`, which are more often the sound of a video
/// beside them.
pub(super) const SOUND_ENDINGS: &[&str] = &[
    "aac", "aif", "aiff", "ape", "dff", "dsf", "flac", "m4a", "m4b", "mp3", "oga", "ogg", "opus",
    "wav", "wma", "wv",
];

/// What Pass 1 finds in a name: the matches, its tokens and its zones.
pub(super) type Clues<'a> = (Vec<MatchSpan>, TokenStream<'a>, ZoneMap);

/// A number claimed by an episode is no year: `Season 20/2005` or `Ep 2012`.
/// A separate occurrence of the same year still counts.
pub(super) fn drop_episode_years(matches: &mut Vec<MatchSpan>) {
    let claimed: Vec<_> = matches
        .iter()
        .filter(|year| year.property == Property::Year)
        .filter(|year| {
            matches.iter().any(|ep| {
                ep.property == Property::Episode
                    && ep.start <= year.start
                    && year.end <= ep.end
                    && (ep.value == year.value || (ep.start == year.start && ep.end == year.end))
            })
        })
        .map(|year| year.start)
        .collect();
    matches.retain(|m| m.property != Property::Year || !claimed.contains(&m.start));
}

/// Returns true if a `[start, end)` byte range overlaps any of the
/// `title_years` ranges.
///
/// Hoisted out of [`Finder::pass1`] so the boundary semantics can be
/// pinned by unit tests directly. Uses **half-open interval** logic
/// (`m.start < ty.end && m.end > ty.start`):
///
/// - Touching ranges do NOT overlap (`m.end == ty.start` is NOT overlap;
///   `m.start == ty.end` is NOT overlap). This matches Rust's `Range<usize>`
///   convention used everywhere else in the matcher.
/// - The match must have at least one byte inside `[ty.start, ty.end)`
///   for the predicate to return true.
/// - An empty `title_years` slice always returns false (vacuous "any").
///
/// Used by year disambiguation: when the title contains year-like numbers
/// (e.g., "Blade Runner 2049"), those byte ranges are recorded as
/// `title_years` so we don't ALSO extract them as the release year.
pub(super) fn match_overlaps_any_title_year(
    match_start: usize,
    match_end: usize,
    title_years: &[TitleYear],
) -> bool {
    title_years
        .iter()
        .any(|ty| match_start < ty.end && match_end > ty.start)
}

/// The rules and matchers that find the clues.
pub(super) struct Finder {
    /// TOML-driven rule sets registered in [`rule_registry::build_toml_rules`].
    toml_rules: Vec<TomlRule>,
    /// Legacy matchers registered in [`rule_registry::build_legacy_matchers`].
    legacy_matchers: Vec<LegacyMatcherFn>,
}

impl Finder {
    pub(super) fn new() -> Self {
        Self {
            toml_rules: rule_registry::build_toml_rules(),
            legacy_matchers: rule_registry::build_legacy_matchers(),
        }
    }

    /// Run Pass 1: tokenize → zone map → match → conflict resolve → zone disambiguate.
    ///
    /// Returns the resolved tech matches, token stream, and zone map.
    /// This is the reusable core that `run_with_context()` calls on both
    /// the target file and each sibling.
    pub(super) fn pass1<'a>(&self, input: &'a str) -> Clues<'a> {
        // Step 1: Tokenize.
        let token_stream = tokenizer::tokenize(input);
        debug!(
            "step 1: tokenized into {} segment(s), {} total token(s)",
            token_stream.segments.len(),
            token_stream
                .segments
                .iter()
                .map(|s| s.token_range.len())
                .sum::<usize>()
        );

        // Step 1b: Build zone map (anchor detection + year disambiguation).
        let zone_map = zone_map::build_zone_map(input, &token_stream);
        debug!(
            "step 1b: zone map — has_anchors={}, title_zone={}..{}, year={:?}",
            zone_map.has_anchors,
            zone_map.title_zone.start,
            zone_map.title_zone.end,
            zone_map.year.as_ref().map(|y| y.value)
        );

        // Step 2: Match — TOML rules against tokens + legacy matchers against raw input.
        // NOTE: release_group is NOT included here — it runs in Pass 2.
        let mut all_matches = self.match_all(input, &token_stream, &zone_map);
        debug!(
            "step 2: matching produced {} raw match(es)",
            all_matches.len()
        );
        for m in &all_matches {
            trace!(
                "  raw match: {:?}={} at {}..{} (pri={})",
                m.property, m.value, m.start, m.end, m.priority
            );
        }

        // Step 2a: Name cropped pictures by their class, before the zone rules
        // that look for 2160p.
        screen_size::classify_dimensions(input, &mut all_matches);

        // Step 2b: Year disambiguation using ZoneMap.
        //
        // The `match_overlaps_any_title_year` helper returns false for an
        // empty `title_years` slice, so we don't need a separate
        // `!is_empty()` guard — the retain becomes a no-op for year
        // matches when there's nothing to compare against. Removing the
        // guard also eliminates a mutation hot spot (no `!` to delete).
        if let Some(ref yi) = zone_map.year {
            all_matches.retain(|m| {
                if m.property != Property::Year {
                    return true;
                }
                !match_overlaps_any_title_year(m.start, m.end, &yi.title_years)
            });
        }
        drop_episode_years(&mut all_matches);
        folder_years::drop_years_in_folder_titles(input, &mut all_matches);

        // Step 3: Resolve overlapping conflicts.
        let pre_resolve_count = all_matches.len();
        engine::resolve_conflicts(&mut all_matches);
        debug!(
            "step 3: conflict resolution — {} → {} match(es)",
            pre_resolve_count,
            all_matches.len()
        );

        // Step 4: Zone-based disambiguation.
        let pre_zone_count = all_matches.len();
        zone_rules::apply_zone_rules(input, &zone_map, &token_stream, &mut all_matches);
        debug!(
            "step 4: zone disambiguation — {} → {} match(es)",
            pre_zone_count,
            all_matches.len()
        );

        // Step 4b: Mark Part reclaimable when an Episode is present so
        // the standard title absorption flow handles anime titles
        // containing "Part N" (see #128 Debt #3, principled replacement
        // for an earlier post-hoc title-absorption corrector).
        part::mark_reclaimable_when_episode_present(&mut all_matches);

        for m in &all_matches {
            trace!(
                "  resolved: {:?}={} at {}..{}",
                m.property, m.value, m.start, m.end
            );
        }

        (all_matches, token_stream, zone_map)
    }

    /// Everything that could be a clue, wherever it stands. What the rules for file names find in
    /// folders comes second: it only tells where a folder's title ends, as in `Dark Harbor US/`.
    pub(super) fn find_all(
        &self,
        input: &str,
        tokens: &TokenStream,
    ) -> (Vec<MatchSpan>, Vec<MatchSpan>) {
        // Without a zone for the title, nothing is left out.
        let zone_map = &ZoneMap {
            title_zone: 0..0,
            tech_zone: 0..input.len(),
            has_anchors: true,
            year: None,
            dir_zones: Vec::new(),
        };
        let matches = self.match_all(input, tokens, zone_map);
        let mut of_folders = Vec::new();
        let is_folder = |s: &&tokenizer::PathSegment| s.kind == tokenizer::SegmentKind::Directory;
        let of_files = |rule: &&TomlRule| rule.scope == SegmentScope::FilenameOnly;
        for rule in self.toml_rules.iter().filter(of_files) {
            for segment in tokens.segments.iter().filter(is_folder) {
                let context = MatchContext {
                    input,
                    tokens: tokens.segment_tokens(segment),
                    rule_set: rule.rules,
                    property: rule.property,
                    priority: matching::effective_priority_for_segment(rule.priority, true),
                    zone_map,
                    dir_zone: None,
                };
                matching::match_tokens_in_segment(&context, &mut of_folders);
            }
        }
        (matches, of_folders)
    }

    /// Run all matchers: TOML token rules + legacy raw-string matchers.
    fn match_all(
        &self,
        input: &str,
        token_stream: &TokenStream,
        zone_map: &ZoneMap,
    ) -> Vec<MatchSpan> {
        let mut matches = Vec::new();

        // TOML rules: segment-aware matching.
        // Each rule set declares its SegmentScope:
        //   FilenameOnly  → skip directory segments entirely
        //   AllSegments   → match dirs too, but with a priority penalty
        for rule in &self.toml_rules {
            for (seg_idx, segment) in token_stream.segments.iter().enumerate() {
                let is_dir = segment.kind == tokenizer::SegmentKind::Directory;

                // Skip directory segments for filename-only rules.
                if is_dir && rule.scope == SegmentScope::FilenameOnly {
                    continue;
                }

                // Directory matches get a priority penalty so filename wins in conflicts.
                let effective_priority =
                    matching::effective_priority_for_segment(rule.priority, is_dir);

                // Use per-directory zone map for directory segments.
                let dir_zone = if is_dir {
                    matching::find_dir_zone_for_segment(&zone_map.dir_zones, seg_idx)
                } else {
                    None
                };

                let tokens = token_stream.segment_tokens(segment);
                matching::match_tokens_in_segment(
                    &MatchContext {
                        input,
                        tokens,
                        rule_set: rule.rules,
                        property: rule.property,
                        priority: effective_priority,
                        zone_map,
                        dir_zone,
                    },
                    &mut matches,
                );
            }
        }

        // Legacy matchers: run against raw input.
        for matcher in &self.legacy_matchers {
            matches.extend(matcher(input));
        }

        // Extension → Container: emit directly from the tokenizer's extension
        // field. This is PATH A for container detection (see container.toml).
        // Priority 10 beats all other container matches.
        if let Some(ext) = &token_stream.extension {
            let ext_start = input.len() - ext.len();
            matches.push(
                MatchSpan::new(ext_start, input.len(), Property::Container, ext.as_ref())
                    .with_extension()
                    .with_priority(priority::EXTENSION),
            );
        }

        // `FR-SUB` gives the code in the name, next to rules that give "French".
        for m in &mut matches {
            if m.property == Property::SubtitleLanguage
                && let Some(name) = language_name(&m.value)
            {
                m.value = name.into();
            }
        }
        matches
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---- match_overlaps_any_title_year ----
    //
    // These tests pin the half-open interval boundaries directly.
    // The original code used `m.start < ty.end && m.end > ty.start`
    // and 5 boundary mutants survived because no test exercised the
    // touching/equal cases. Each test below is named for the mutation
    // it kills.

    fn ty(start: usize, end: usize) -> TitleYear {
        TitleYear {
            value: 2049, // arbitrary; not under test here
            start,
            end,
        }
    }

    #[test]
    fn overlap_empty_title_years_returns_false() {
        // Vacuous "any": no ranges to compare against.
        // (The early-return guard at the call site relies on this.)
        assert!(!match_overlaps_any_title_year(0, 100, &[]));
    }

    #[test]
    fn overlap_match_fully_inside_title_year_returns_true() {
        // Sanity: the obvious overlap case.
        // ty=[10,14), match=[11,13) — fully contained.
        assert!(match_overlaps_any_title_year(11, 13, &[ty(10, 14)]));
    }

    #[test]
    fn overlap_match_fully_contains_title_year_returns_true() {
        // ty=[10,14), match=[5,20) — match strictly larger.
        assert!(match_overlaps_any_title_year(5, 20, &[ty(10, 14)]));
    }

    #[test]
    fn overlap_match_disjoint_before_returns_false() {
        // ty=[10,14), match=[0,5) — no overlap, gap of 5.
        // Pins `<` against `==`/`<=` and `>` against `<`.
        assert!(!match_overlaps_any_title_year(0, 5, &[ty(10, 14)]));
    }

    #[test]
    fn overlap_match_disjoint_after_returns_false() {
        // ty=[10,14), match=[20,25) — no overlap, gap of 6.
        // Pins `>` against `==`/`>=`.
        assert!(!match_overlaps_any_title_year(20, 25, &[ty(10, 14)]));
    }

    #[test]
    fn overlap_match_touching_at_left_returns_false() {
        // ty=[10,14), match=[5,10) — touching but NOT overlapping.
        // m.end (10) == ty.start (10), so `m.end > ty.start` is false.
        // This kills `>` -> `>=` (which would falsely return true).
        // This kills `>` -> `==` (false at 10>0 vs 10==0).
        assert!(!match_overlaps_any_title_year(5, 10, &[ty(10, 14)]));
    }

    #[test]
    fn overlap_match_touching_at_right_returns_false() {
        // ty=[10,14), match=[14,20) — touching but NOT overlapping.
        // m.start (14) == ty.end (14), so `m.start < ty.end` is false.
        // This kills `<` -> `<=` (which would falsely return true).
        // This kills `<` -> `==` (15<14 false vs 15==14 false; but 14==14 differs).
        assert!(!match_overlaps_any_title_year(14, 20, &[ty(10, 14)]));
    }

    #[test]
    fn overlap_match_one_byte_inside_at_right_edge_returns_true() {
        // ty=[10,14), match=[13,20) — one byte (index 13) inside.
        // m.start (13) < ty.end (14) → true; m.end (20) > ty.start (10) → true.
        // Pins `<` against `==` (13==14 false vs 13<14 true).
        assert!(match_overlaps_any_title_year(13, 20, &[ty(10, 14)]));
    }

    #[test]
    fn overlap_match_one_byte_inside_at_left_edge_returns_true() {
        // ty=[10,14), match=[5,11) — one byte (index 10) inside.
        // m.end (11) > ty.start (10) → true; m.start (5) < ty.end (14) → true.
        // Pins `>` against `==` (11==10 false vs 11>10 true).
        assert!(match_overlaps_any_title_year(5, 11, &[ty(10, 14)]));
    }

    #[test]
    fn overlap_with_multiple_title_years_returns_true_if_any_match() {
        // Three ranges; only the third overlaps.
        let years = vec![ty(0, 4), ty(10, 14), ty(20, 24)];
        assert!(match_overlaps_any_title_year(22, 23, &years));
    }

    #[test]
    fn overlap_with_multiple_title_years_returns_false_if_none_match() {
        // Three ranges; match sits in the gap between two.
        let years = vec![ty(0, 4), ty(10, 14), ty(20, 24)];
        assert!(!match_overlaps_any_title_year(15, 19, &years));
    }
}
