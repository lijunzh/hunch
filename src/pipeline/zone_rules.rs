//! Zone-based disambiguation rules.
//!
//! Post-matching disambiguation that handles cross-property semantics.
//! `language_disambiguation` and `source_in_title_context` use
//! neighbor-based context analysis (token_context module) instead of
//! fragile positional heuristics.
//!
//! ## Rule inventory (7 active)
//!
//! | Rule | Phase | Context signal |
//! |------|-------|----------------|
//! | `title_words_before_marker` | Pass 1 | Position before the year or episode that ends the title |
//! | `language_disambiguation` | Pass 1 | Neighbor roles + duplicate detection |
//! | `source_in_title_context` | Pass 1 | Neighbor roles (title words vs tech) |
//! | `uhd_bluray_promotion` | Pass 1 | Co-occurrence (semantic) |
//! | `subtitle_source_conflict` | Pass 1 | Same-span priority comparison |
//! | `language_inside_tech_span` | Pass 1 | Byte-range containment |
//! | `language_inside_subtitle_span` | Pass 1 | Byte-range containment |
//! | `source_subsumption` | Pass 1 | Subsumption table (semantic) |
//! | `other_release_group_adjacency` | Pass 2 | Adjacency to release group |

use log::trace;

use crate::matcher::span::{MatchSpan, Property, Source};
use crate::tokenizer::TokenStream;
use crate::zone_map::ZoneMap;

use super::token_context;

/// Structure-aware disambiguation using neighbor context.
///
/// `language_disambiguation` and `source_in_title_context` use the
/// `token_context` module to classify ambiguous matches based on their
/// neighbors' roles (title word vs tech token), replacing the old
/// positional heuristics ("first half of title zone", "before the anchor").
pub fn apply_zone_rules(
    input: &str,
    zone_map: &ZoneMap,
    token_stream: &TokenStream,
    matches: &mut Vec<MatchSpan>,
) {
    let fn_start = crate::filename_start(input);
    let initial_count = matches.len();

    title_word_before_year(fn_start, zone_map, token_stream, matches);
    title_words_before_marker(fn_start, zone_map, token_stream, matches);
    filename_episode_beats_directory(fn_start, token_stream, matches);

    // ── vr_angle_is_not_an_episode ────────────────────────────────────
    // `VR.180` / `VR.360` name a field of view; the number inside must
    // not also read as season 1 episode 80.
    let vr_spans: Vec<(usize, usize)> = matches
        .iter()
        .filter(|m| m.property == Property::Other && m.value == "Virtual Reality")
        .map(|m| (m.start, m.end))
        .collect();
    if !vr_spans.is_empty() {
        matches.retain(|m| {
            !(matches!(m.property, Property::Season | Property::Episode)
                && vr_spans.iter().any(|(s, e)| m.start >= *s && m.end <= *e))
        });
    }

    // ── language_disambiguation ────────────────────────────────────────
    // Check each language match's actual neighbor context:
    //   - Surrounded by title words? → drop (it's a title word)
    //   - Surrounded by tech tokens? → keep (it's a language label)
    //   - Duplicate exists in tech context? → drop (redundant)
    //   - After a " - " separator or in brackets? → keep (metadata slot)
    {
        let in_tech =
            token_context::values_in_tech_context(Property::Language, matches, token_stream);
        let drop_positions: Vec<usize> = matches
            .iter()
            .filter(|m| m.property == Property::Language)
            .filter(|m| {
                token_context::is_in_title_context(m, matches, token_stream)
                    || token_context::has_duplicate_in_tech_context(m, &in_tech)
            })
            .map(|m| m.start)
            .collect();
        matches.retain(|m| m.property != Property::Language || !drop_positions.contains(&m.start));
    }

    trace!(
        "zone rules: {} match(es) after language filtering (was {})",
        matches.len(),
        initial_count
    );

    // ── source_in_title_context ───────────────────────────────
    // When multiple sources exist, drop the one(s) surrounded by title words.
    // This replaces the fragile "before anchor = title word" heuristic.
    let source_count = matches
        .iter()
        .filter(|m| m.property == Property::Source && m.start >= fn_start)
        .count();
    if source_count > 1 {
        let drop_positions: Vec<usize> = matches
            .iter()
            .filter(|m| m.property == Property::Source && m.start >= fn_start)
            .filter(|m| token_context::is_in_title_context(m, matches, token_stream))
            .map(|m| m.start)
            .collect();
        matches.retain(|m| m.property != Property::Source || !drop_positions.contains(&m.start));
    }

    // ── ancestor_source_yields_to_filename (#212 bug 3) ─────────────
    // Source matches from ancestor-path segments (e.g. `tv/`, `Blu-ray/`,
    // `WEB-DL/`) are organisational hints, not authoritative metadata.
    // When the filename itself carries an explicit source marker (e.g.
    // `WEB-DL`, `BDRip`, `HDTV`), that match wins and any conflicting
    // ancestor-path matches are dropped.
    //
    // Example: `/Volumes/media/tv/Show.WEB-DL.mkv` previously yielded
    // `source: ["TV", "Web"]`. After this rule: `source: "Web"`.
    //
    // Ancestor-only sources (no filename source) are preserved — e.g.
    // `/Volumes/Blu-ray/Movie.mkv` still detects `source: "Blu-ray"`.
    {
        let filename_sources: Vec<String> = matches
            .iter()
            .filter(|m| m.property == Property::Source && m.start >= fn_start)
            .map(|m| m.value.to_string())
            .collect();
        if !filename_sources.is_empty() {
            let before = matches.len();
            // An ancestor match that agrees with the filename stays: it adds
            // no second value, and it keeps the folder's `WEB-DL` claimed so
            // its `DL` half can't become a release group.
            matches.retain(|m| {
                !(m.property == Property::Source
                    && m.start < fn_start
                    && !filename_sources.contains(&m.value.to_string()))
            });
            if matches.len() < before {
                trace!(
                    "zone rules: dropped {} ancestor-path Source match(es) in favor of filename source",
                    before - matches.len()
                );
            }
        }
    }

    // ── uhd_bluray_promotion ──────────────────────────────────────────
    // When UHD/4K/2160p appears alongside Blu-ray, promote the source
    // to "Ultra HD Blu-ray" and drop the redundant Other:"Ultra HD".
    // Promotion and cleanup are atomic (no ordering dependency).
    let has_uhd_signal = matches.iter().any(|m| {
        m.start >= fn_start
            && ((m.property == Property::Other && m.value == "Ultra HD")
                || (m.property == Property::ScreenSize && m.value == "2160p"))
    });
    if has_uhd_signal {
        for m in matches.iter_mut() {
            if m.start >= fn_start && m.property == Property::Source && m.value == "Blu-ray" {
                m.value = "Ultra HD Blu-ray".into();
            }
        }
    }
    // Drop redundant Ultra HD Other when the source already carries UHD
    // (either via promotion above or from a direct TOML pattern match).
    let source_has_uhd = matches
        .iter()
        .any(|m| m.property == Property::Source && m.value.contains("Ultra HD"));
    if source_has_uhd {
        matches.retain(|m| !(m.property == Property::Other && m.value == "Ultra HD"));
    }

    // ── other_release_group_adjacency → see apply_post_release_group_rules()
    // HQ/HR/FanSub adjacency check depends on release group positions,
    // which are only available after Pass 2 extraction.

    // ── subtitle_source_conflict ──────────────────────────────────────
    // When SubtitleLanguage and Source occupy the exact same span (e.g.,
    // `tc` matching both Telecine and Traditional Chinese), keep the
    // higher-priority SubtitleLanguage and drop the Source.
    // Also: "TC" for Telecine is extremely rare and almost always a CJK
    // subtitle indicator. If SubtitleLanguage is already detected (e.g.,
    // from BIG5 or .tc.ass), drop any Source=Telecine match.
    {
        let has_sub_lang = matches
            .iter()
            .any(|m| m.property == Property::SubtitleLanguage);
        let sub_spans: Vec<(usize, usize, i32)> = matches
            .iter()
            .filter(|m| m.property == Property::SubtitleLanguage)
            .map(|m| (m.start, m.end, m.priority))
            .collect();
        matches.retain(|m| {
            if m.property != Property::Source {
                return true;
            }
            // Drop Telecine when subtitle language is already known.
            if m.value == "Telecine" && has_sub_lang {
                return false;
            }
            // Drop Source when SubtitleLanguage occupies the exact same span.
            !sub_spans
                .iter()
                .any(|(ss, se, sp)| m.start == *ss && m.end == *se && *sp >= m.priority)
        });
    }

    // ── language_inside_tech_span ─────────────────────────────────────

    // ── language_inside_subtitle_span ─────────────────────────────────
    // When a short language token (e.g., "FR", "SWE") falls inside a wider
    // subtitle_language span (e.g., "FR Sub", "SWE Sub"), drop the language
    // match — the token is part of a subtitle marker, not an audio language.
    {
        let sub_spans: Vec<(usize, usize)> = matches
            .iter()
            .filter(|m| m.property == Property::SubtitleLanguage)
            .map(|m| (m.start, m.end))
            .collect();

        if !sub_spans.is_empty() {
            matches.retain(|m| {
                if m.property != Property::Language {
                    return true;
                }
                !sub_spans
                    .iter()
                    .any(|(ss, se)| m.start >= *ss && m.end <= *se)
            });
        }
    }

    // ── source_subsumption ────────────────────────────────────────────
    // When both a generic source (TV, HD) and a specific source (HDTV,
    // HD-DVD) exist, drop the generic one since the specific subsumes it.
    {
        let source_values: Vec<(usize, String)> = matches
            .iter()
            .filter(|m| m.property == Property::Source)
            .map(|m| (m.start, m.value.to_string()))
            .collect();
        if source_values.len() > 1 {
            // Subsumption pairs: if specific exists, drop generic.
            const SUBSUMPTIONS: &[(&str, &str)] = &[
                ("TV", "HDTV"),
                ("TV", "Ultra HDTV"),
                ("TV", "Digital TV"),
                ("HD", "HD-DVD"),
                ("HD", "HD Camera"),
            ];
            let values: Vec<&str> = source_values.iter().map(|(_, v)| v.as_str()).collect();
            let to_drop: Vec<&str> = SUBSUMPTIONS
                .iter()
                .filter(|(_, specific)| values.contains(specific))
                .map(|(generic, _)| *generic)
                .collect();
            if !to_drop.is_empty() {
                matches.retain(|m| {
                    !(m.property == Property::Source && to_drop.contains(&m.value.as_ref()))
                });
            }
        }
    }
    let tech_spans: Vec<(usize, usize)> = matches
        .iter()
        .filter(|m| {
            matches!(
                m.property,
                Property::Source
                    | Property::VideoCodec
                    | Property::AudioCodec
                    | Property::ScreenSize
                    | Property::StreamingService
            )
        })
        .map(|m| (m.start, m.end))
        .collect();

    if !tech_spans.is_empty() {
        matches.retain(|m| {
            if !matches!(m.property, Property::Language | Property::SubtitleLanguage) {
                return true;
            }
            !tech_spans
                .iter()
                .any(|(ts, te)| m.start >= *ts && m.end <= *te)
        });
    }
}

/// Leading articles that can't be a whole title on their own.
const LONE_ARTICLES: &[&str] = &["the", "a", "an"];

/// `title_word_before_year`: give a vocabulary word back to the title when
/// it is the title.
///
/// In `The.Collector.2009`, `opus.2025` or `F1.2024` the only
/// words before the year are a vocabulary hit (edition, other, audio codec,
/// film number), optionally after a lone article. Claiming the word would
/// leave the title empty or just "The", so the word is the title
/// (guessit #652/#784 behave the same way).
///
/// The rule fires only when the year is the first anchor (nothing
/// technical precedes it) and the word sits directly before the year:
/// an edition or other word after a lone article (`The.Collector`; a bare
/// `Extended.2019` or `3D.2019` keeps its property), an audio codec
/// spelled as a plain word whatever precedes it (`Something.Opus.2025`,
/// but not `Movie.AAC2.0.2008`), or a film number that opens the filename
/// (`F1.The.Movie.2025`, which is the title's first word). Mixed-case
/// `xXx` is handled in `other.toml`, where only upper-case `XXX` is Other.
fn title_word_before_year(
    fn_start: usize,
    zone_map: &ZoneMap,
    token_stream: &TokenStream,
    matches: &mut Vec<MatchSpan>,
) {
    let Some(year) = zone_map.year.as_ref() else {
        return;
    };
    // The year must be the tech-zone boundary: no Tier 1/2 anchor before it.
    if zone_map.title_zone.end != year.start {
        return;
    }
    let Some(segment) = token_stream.segments.last() else {
        return;
    };
    let tokens: Vec<_> = token_stream
        .segment_tokens(segment)
        .iter()
        .filter(|t| t.start >= fn_start && t.end <= year.start)
        .collect();
    if tokens.iter().any(|t| t.in_brackets) {
        return;
    }

    let drop: Vec<(usize, usize, Property)> = matches
        .iter()
        .filter(|m| {
            matches!(
                m.property,
                Property::Edition | Property::Other | Property::AudioCodec | Property::Film
            ) && m.start >= fn_start
                && m.end <= year.start
        })
        .filter(|m| {
            let before: Vec<_> = tokens.iter().filter(|t| t.end <= m.start).collect();
            let after_empty = !tokens.iter().any(|t| t.start >= m.end);
            let lone_article = before.len() == 1
                && LONE_ARTICLES.contains(&before[0].text.to_lowercase().as_str());
            // A plain word (`Opus`), not a codec spelling like `AAC2.0`.
            let plain_word = tokens
                .iter()
                .filter(|t| t.start >= m.start && t.end <= m.end)
                .all(|t| t.text.chars().all(char::is_alphabetic));
            match m.property {
                Property::Film => before.is_empty(),
                Property::AudioCodec => after_empty && plain_word,
                _ => after_empty && lone_article,
            }
        })
        .map(|m| (m.start, m.end, m.property))
        .collect();

    if !drop.is_empty() {
        trace!("zone rules: title_word_before_year gives back {:?}", drop);
        matches.retain(|m| !drop.contains(&(m.start, m.end, m.property)));
    }
}

/// `title_words_before_marker`: what stands before the marker that ends the
/// title is title, however technical it looks.
///
/// - Before a film's year: `Part II`, `2.0` in `Evangelion.2.0.You.Can.Not`,
///   and digits guessed to be an episode (`Blade.Runner.2049.2017` is not
///   S20E49). Channels written onto a codec (`AAC2.0`) stay channels.
/// - Before the year in a folder name: `Part`, so that `Dune Part Two (2024)/`
///   doesn't make its film a second part.
/// - Before a season or episode: an edition. `Hellsing Ultimate - 06` is a
///   series called that; series have no editions.
fn title_words_before_marker(
    fn_start: usize,
    zone_map: &ZoneMap,
    token_stream: &TokenStream,
    matches: &mut Vec<MatchSpan>,
) {
    let folder_years: Vec<(usize, usize)> = token_stream
        .segments
        .iter()
        .filter(|seg| seg.end <= fn_start)
        .filter_map(|seg| {
            let in_seg = |m: &&MatchSpan| m.start >= seg.start && m.end <= seg.end;
            let year = matches
                .iter()
                .filter(in_seg)
                .find(|m| m.property == Property::Year)?;
            Some((seg.start, year.start))
        })
        .collect();
    matches.retain(|m| {
        m.property != Property::Part
            || !folder_years
                .iter()
                .any(|&(start, year)| start <= m.start && m.end <= year)
    });

    if let Some(year_start) = year_that_ends_title(zone_map) {
        let codecs: Vec<(usize, usize)> = matches
            .iter()
            .filter(|m| m.property == Property::AudioCodec)
            .map(|m| (m.start, m.end))
            .collect();
        matches.retain(|m| {
            if m.start < fn_start || m.end > year_start {
                return true;
            }
            match m.property {
                Property::Part => false,
                // `AAC2.0` is one token with both values; `DD.5.1` has a
                // separator between them.
                Property::AudioChannels => codecs
                    .iter()
                    .any(|&(start, end)| start <= m.start && m.start <= end + 1),
                Property::Season | Property::Episode => m.source != Source::Heuristic,
                _ => true,
            }
        });
    }

    let first_episode = matches
        .iter()
        .filter(|m| {
            m.start >= fn_start
                && m.source != Source::Heuristic
                && matches!(m.property, Property::Season | Property::Episode)
        })
        .map(|m| m.start)
        .min();
    if let Some(marker) = first_episode {
        matches.retain(|m| {
            !(m.property == Property::Edition && m.start >= fn_start && m.end <= marker)
        });
    }
}

/// Where the year starts, if it is the first thing after the title.
pub(crate) fn year_that_ends_title(zone_map: &ZoneMap) -> Option<usize> {
    zone_map
        .year
        .as_ref()
        .map(|year| year.start)
        .filter(|&start| start == zone_map.title_zone.end)
}

/// `filename_episode_beats_directory`: one season/episode, not a merge.
///
/// When both the filename and a parent directory name an episode
/// (`Show.S02E03/Show.S01E09.mkv`, a `Show.S01E01-E10.Pack/` folder holding
/// `Show.S01E05.mkv`), the filename's numbers describe the file and the
/// directory's are dropped. A directory that names only a season
/// (`Show.S01/`, `Season 2/`) is untouched, so season-from-folder plus
/// episode-from-file still combines.
///
/// The exception is a sample or proof file inside a single-episode
/// release folder (`Westworld.S02E03.720p/sample/Westworld.S01E01.sample.mkv`):
/// such files often carry a placeholder number, and the release folder
/// names the episode they belong to. A sample inside a multi-episode pack
/// keeps its own number. guessit 4.5 behaves the same way.
fn filename_episode_beats_directory(
    fn_start: usize,
    token_stream: &TokenStream,
    matches: &mut Vec<MatchSpan>,
) {
    let is_ep = |m: &MatchSpan| matches!(m.property, Property::Season | Property::Episode);
    let file_has_episode = matches
        .iter()
        .any(|m| m.property == Property::Episode && m.start >= fn_start);
    let dir_episodes: Vec<&MatchSpan> = matches
        .iter()
        .filter(|m| m.property == Property::Episode && m.end <= fn_start)
        .collect();
    if !file_has_episode || dir_episodes.is_empty() {
        return;
    }

    let mut dir_values: Vec<&str> = dir_episodes.iter().map(|m| m.value.as_ref()).collect();
    dir_values.sort_unstable();
    dir_values.dedup();
    let mut file_values: Vec<&str> = matches
        .iter()
        .filter(|m| m.property == Property::Episode && m.start >= fn_start)
        .map(|m| m.value.as_ref())
        .collect();
    file_values.sort_unstable();
    file_values.dedup();
    // Folder and file agree (`Show.S06E09.../show.s06e09.avi`): nothing to
    // resolve, and the folder's matches still shape its title.
    if dir_values == file_values {
        return;
    }
    let dir_single_episode = dir_values.len() == 1;

    let is_sample = matches.iter().any(|m| {
        m.property == Property::Other
            && m.start >= fn_start
            && matches!(m.value.as_ref(), "Sample" | "Proof")
    }) || token_stream.segments.iter().any(|seg| {
        seg.end <= fn_start
            && token_stream
                .segment_tokens(seg)
                .iter()
                .any(|t| t.text.eq_ignore_ascii_case("sample"))
    });

    // Directory episode matches live in the segment that carries them;
    // keep any season that comes from a season-only directory.
    let dir_episode_segments: Vec<(usize, usize)> = token_stream
        .segments
        .iter()
        .filter(|seg| seg.end <= fn_start)
        .filter(|seg| {
            dir_episodes
                .iter()
                .any(|m| m.start >= seg.start && m.end <= seg.end)
        })
        .map(|seg| (seg.start, seg.end))
        .collect();
    let in_episode_dir = |m: &MatchSpan| {
        dir_episode_segments
            .iter()
            .any(|(s, e)| m.start >= *s && m.end <= *e)
    };

    if is_sample && dir_single_episode {
        // Keep the file's SxxExx span claimed (so it doesn't leak into the
        // title) but give it the folder's numbers.
        trace!("zone rules: sample in a single-episode folder, folder's episode wins");
        let dir_season = matches
            .iter()
            .find(|m| m.property == Property::Season && in_episode_dir(m))
            .map(|m| m.value.clone());
        let dir_episode = dir_episodes[0].value.clone();
        for m in matches.iter_mut().filter(|m| m.start >= fn_start) {
            match m.property {
                Property::Episode => m.value = dir_episode.clone(),
                Property::Season => {
                    if let Some(season) = &dir_season {
                        m.value = season.clone();
                    }
                }
                _ => {}
            }
        }
        let mut seen: Vec<(Property, String)> = Vec::new();
        matches.retain(|m| {
            if !is_ep(m) {
                return true;
            }
            let key = (m.property, m.value.to_string());
            if seen.contains(&key) {
                return m.start >= fn_start;
            }
            seen.push(key);
            true
        });
    } else {
        trace!("zone rules: filename's episode wins over the folder's");
        matches.retain(|m| !(is_ep(m) && in_episode_dir(m)));
    }
}

/// Post-release-group zone rules.
///
/// These rules depend on release group positions, which are only available
/// after Pass 2 extraction. Called from the pipeline after release_group
/// has been extracted.
pub fn apply_post_release_group_rules(matches: &mut Vec<MatchSpan>) {
    // ── other_release_group_adjacency ─────────────────────────────────
    let rg_spans: Vec<(usize, usize)> = matches
        .iter()
        .filter(|m| m.property == Property::ReleaseGroup)
        .map(|m| (m.start, m.end))
        .collect();

    if !rg_spans.is_empty() {
        const AMBIGUOUS_OTHER: &[&str] = &["High Quality", "High Resolution", "Fan Subtitled"];
        // Max gap (in bytes) to consider "adjacent" — covers separator chars.
        const ADJACENCY_GAP: usize = 2;
        matches.retain(|m| {
            if m.property != Property::Other || !AMBIGUOUS_OTHER.contains(&m.value.as_ref()) {
                return true;
            }
            // Drop if overlapping or immediately adjacent to any release group span.
            !rg_spans.iter().any(|(rs, re)| {
                m.start < re.saturating_add(ADJACENCY_GAP)
                    && m.end.saturating_add(ADJACENCY_GAP) > *rs
            })
        });
    }
}
