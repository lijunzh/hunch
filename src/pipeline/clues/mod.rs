//! Finds the clues in a name, such as `1080p`, `S01E05` and years. All readers start from them.
//!
//! Nothing in here knows which one reads the name afterwards.

pub(super) mod clutter;
pub(super) mod folder_years;
mod matching;
mod rule_registry;
pub(crate) mod zone_rules;

use crate::matcher::span::{MatchSpan, Property};
use crate::priority;
use crate::properties::subtitle_language::language_name;
use crate::tokenizer::{self, TokenStream};
use crate::zone_map::ZoneMap;
use matching::MatchContext;
use rule_registry::{LegacyMatcherFn, SegmentScope, TomlRule};

/// The endings of sound files. Not `mka` and `ac3`, which are more often the sound of a video
/// beside them.
pub(super) const SOUND_ENDINGS: &[&str] = &[
    "aac", "aif", "aiff", "ape", "dff", "dsf", "flac", "m4a", "m4b", "mp3", "oga", "ogg", "opus",
    "wav", "wma", "wv",
];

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
            has_anchors: true,
            year: None,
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
            for segment in &token_stream.segments {
                let is_dir = segment.kind == tokenizer::SegmentKind::Directory;

                // Skip directory segments for filename-only rules.
                if is_dir && rule.scope == SegmentScope::FilenameOnly {
                    continue;
                }

                // Directory matches get a priority penalty so filename wins in conflicts.
                let effective_priority =
                    matching::effective_priority_for_segment(rule.priority, is_dir);

                let tokens = token_stream.segment_tokens(segment);
                matching::match_tokens_in_segment(
                    &MatchContext {
                        input,
                        tokens,
                        rule_set: rule.rules,
                        property: rule.property,
                        priority: effective_priority,
                        zone_map,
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
