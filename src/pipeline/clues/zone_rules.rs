//! Zone-based disambiguation rules.
//!
//! Post-matching disambiguation that handles cross-property semantics.
//! `language_disambiguation` and `source_in_title_context` use
//! neighbor-based context analysis (token_context module) instead of
//! fragile positional heuristics.
//!
//! ## Rule inventory
//!
//! | Rule | Phase | Context signal |
//! |------|-------|----------------|
//! | `title_words` | Pass 1 | Ordinary words before the end of the title (own module) |
//! | `title_words_before_marker` | Pass 1 | Position before the year or episode that ends the title |
//! | `language_inside_tech_span` | Pass 1 | Byte-range containment |
//! | `language_disambiguation` | Pass 1 | Neighbor roles + duplicate detection |
//! | `source_in_title_context` | Pass 1 | Neighbor roles (title words vs tech) |
//! | `uhd_bluray_promotion` | Pass 1 | Co-occurrence (semantic) |
//! | `subtitle_source_conflict` | Pass 1 | Same-span priority comparison |
//! | `language_inside_subtitle_span` | Pass 1 | Byte-range containment |
//! | `source_subsumption` | Pass 1 | Subsumption table (semantic) |
//! | `other_release_group_adjacency` | Pass 2 | Adjacency to release group |

use log::trace;
use std::sync::LazyLock;

use crate::matcher::span::{MatchSpan, Property, Source};
use crate::tokenizer::TokenStream;
use crate::zone_map::ZoneMap;

use super::title_words::title_words;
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
    title_words_that_look_like_cuts(input, fn_start, zone_map, token_stream, matches);
    title_words(input, fn_start, zone_map, token_stream, matches);
    tv_is_not_a_source(input, fn_start, zone_map, token_stream, matches);
    episode_title_words(input, fn_start, matches);
    complete_seasons(input, token_stream, matches);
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

    // Before `language_disambiguation`, which would take the "DL" for a second
    // mention of the language and drop the real one: `MULTi.1080p.WEB-DL`.
    language_inside_tech_span(matches, Property::Language);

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
            // In the folder too, which says the same as the file.
            if m.property == Property::Source && m.value == "Blu-ray" {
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

    // After `subtitle_source_conflict`, which decides whether "TC" is telecine
    // or Traditional Chinese subtitles.
    language_inside_tech_span(matches, Property::SubtitleLanguage);
}

/// `language_inside_tech_span`: the "DL" in `WEB-DL` is not "dual language".
///
/// It drops matches of `property` that lie inside a tag.
fn language_inside_tech_span(matches: &mut Vec<MatchSpan>, property: Property) {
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
    matches.retain(|m| {
        m.property != property
            || !tech_spans
                .iter()
                .any(|(ts, te)| m.start >= *ts && m.end <= *te)
    });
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

/// `title_words_that_look_like_cuts`: `Ultimate`, `Uncut` and `Final Cut` are
/// words as well.
///
/// Before the year, a cut comes last: `Film Extended (2003)`. It's part of the
/// title when more of the title follows (`Uncut Gems`), when nothing or only
/// `The` stands before it (`The Final Cut (2004)`), or when `&` leads up to it
/// (`Bigger, Longer & Uncut`). The same goes for a folder with a year.
///
/// In an episode's title it comes last too: `Swan Song (Extended)`, but not
/// `The Ultimate Rescue`. A tag in capitals may also come first:
/// `S05E20.EXTENDED.Low.Tide`.
fn title_words_that_look_like_cuts(
    input: &str,
    fn_start: usize,
    zone_map: &ZoneMap,
    token_stream: &TokenStream,
    matches: &mut Vec<MatchSpan>,
) {
    if !matches.iter().any(|m| m.property == Property::Edition) {
        return;
    }
    // Titles that a year ends: of the file, and of folders.
    let mut titles: Vec<(usize, usize)> = token_stream
        .segments
        .iter()
        .filter(|seg| seg.end <= fn_start)
        .filter_map(|seg| {
            let in_seg = |m: &&MatchSpan| m.start >= seg.start && m.end <= seg.end;
            let mut years = matches.iter().filter(in_seg);
            let year = years.find(|m| m.property == Property::Year)?;
            Some((after_groups(input, seg.start), year.start))
        })
        .collect();
    let name_start = after_groups(input, fn_start);
    let year = year_that_ends_title(zone_map);
    titles.extend(year.map(|year| (name_start, year)));

    // The end of the marker that an episode's title follows.
    let episode = matches
        .iter()
        .filter(|m| {
            m.start >= fn_start
                && m.source != Source::Heuristic
                && matches!(
                    m.property,
                    Property::Season | Property::Episode | Property::Date
                )
        })
        .map(|m| m.end)
        .max();

    let mut words_of_title = Vec::new();
    let mut with_article = Vec::new();
    for (index, m) in matches.iter().enumerate() {
        if m.property != Property::Edition {
            continue;
        }
        let title = titles
            .iter()
            .find(|&&(start, end)| start <= m.start && m.end <= end);
        let after_episode = episode.filter(|&end| end <= m.start);
        let is_word = if let Some(&(start, end)) = title {
            let before = unmatched_text(input, start, m.start, matches);
            let after = unmatched_text(input, m.end, end, matches);
            if ends_with_article(&before) && has_words(before_article(&before)) {
                // `Film The Final Cut (1982)`: the article belongs to the cut.
                with_article.push(index);
            }
            // One bare tag before a year stays a tag, as in guessit:
            // `Extended.2019`.
            let is_bare = before.is_empty() && !input[m.start..m.end].contains([' ', '.', '_']);
            let stands_alone = !has_words(before_article(&before)) && !is_bare;
            has_words(&after) || stands_alone || leads_on(&before)
        } else if let Some(start) = after_episode {
            let next_tag = matches
                .iter()
                .filter(|t| t.start >= m.end && t.property != Property::Edition)
                .map(|t| t.start)
                .min();
            let before = unmatched_text(input, start, m.start, matches);
            let after = unmatched_text(input, m.end, next_tag.unwrap_or(input.len()), matches);
            let is_the_whole_title =
                ends_with_article(&before) && !has_words(before_article(&before));
            is_the_whole_title
                || (has_words(&after)
                    && !is_group(input, m.end, &after)
                    && !is_in_capitals(&input[m.start..m.end]))
        } else if m.start >= name_start && year.is_none() && episode.is_none() {
            // Without a year the name may be nothing but the cut, so more of
            // the title must follow, or `The` stand before it.
            let before = unmatched_text(input, name_start, m.start, matches);
            let title_end = zone_map.title_zone.end.max(m.end);
            let after = unmatched_text(input, m.end, title_end, matches);
            !has_words(before_article(&before)) && (ends_with_article(&before) || has_words(&after))
        } else {
            false
        };
        if is_word {
            words_of_title.push(index);
        }
    }

    for index in with_article {
        if !words_of_title.contains(&index) {
            let start = matches[index].start;
            let article = input[..start].to_lowercase().rfind("the");
            matches[index].start = article.unwrap_or(start);
        }
    }
    let mut index = 0;
    matches.retain(|m| {
        let keep = !words_of_title.contains(&index);
        if !keep {
            trace!("zone rules: {:?} is a word of the title", m.value);
        }
        index += 1;
        keep
    });
}

/// `tv_is_not_a_source`: a bare "TV" says how a file was recorded only where
/// tags stand, as in `Show.S01E05.TV.XviD`.
///
/// It doesn't in the title (`Reality TV - S01E05`), nor in a folder such as
/// `tv/` or `TV Shows/`, which says where files are kept. A release folder,
/// `Show.S01.TV.XviD/`, has a season, an episode or a codec.
fn tv_is_not_a_source(
    input: &str,
    fn_start: usize,
    zone_map: &ZoneMap,
    token_stream: &TokenStream,
    matches: &mut Vec<MatchSpan>,
) {
    let marker = matches
        .iter()
        .filter(|m| m.start >= fn_start && m.source != Source::Heuristic)
        .filter(|m| {
            matches!(
                m.property,
                Property::Season | Property::Episode | Property::Date
            )
        })
        .map(|m| m.start)
        .min();
    let title_end = marker
        .or(year_that_ends_title(zone_map))
        .unwrap_or(fn_start);
    let release_folders: Vec<(usize, usize)> = token_stream
        .segments
        .iter()
        .filter(|seg| seg.end <= fn_start)
        .map(|seg| (seg.start, seg.end))
        .filter(|&(start, end)| {
            matches.iter().any(|m| {
                let is_release = matches!(
                    m.property,
                    Property::Season
                        | Property::Episode
                        | Property::VideoCodec
                        | Property::AudioCodec
                );
                is_release && start <= m.start && m.end <= end
            })
        })
        .collect();
    matches.retain(|m| {
        let is_bare_tv = m.property == Property::Source
            && input
                .get(m.start..m.end)
                .is_some_and(|text| text.eq_ignore_ascii_case("tv"));
        let is_tag = if m.start < fn_start {
            let in_folder = |&(start, end): &(usize, usize)| start <= m.start && m.end <= end;
            release_folders.iter().any(in_folder)
        } else {
            m.start >= title_end
        };
        !is_bare_tv || is_tag
    });
}

/// `episode_title_words`: in `Show - S01E05 - Ferry Cat.mkv` nothing is a tag,
/// so "Cat" isn't Catalan.
///
/// This is how media servers name files. It holds when a dash sets off the
/// title and the name has no resolution, codec or other source. Words in
/// capitals (`Low Tide GERMAN`) or in brackets are still tags.
fn episode_title_words(input: &str, fn_start: usize, matches: &mut Vec<MatchSpan>) {
    // `Final Cut` is a cut, not a final episode.
    let cuts: Vec<(usize, usize)> = matches
        .iter()
        .filter(|m| m.property == Property::Edition)
        .map(|m| (m.start, m.end))
        .collect();
    matches.retain(|m| {
        m.property != Property::EpisodeDetails
            || !cuts
                .iter()
                .any(|&(start, end)| start <= m.start && m.end <= end)
    });

    // A name can't run into the extension: `Away From Home.mkv`.
    let extension = matches.iter().find(|m| m.is_extension).map(|m| m.start);
    matches.retain(|m| {
        m.property != Property::Website || extension.is_none_or(|start| m.end <= start)
    });

    let in_name = |m: &&MatchSpan| m.start >= fn_start && !m.is_extension;
    let is_bare_tv = |m: &MatchSpan| input[m.start..m.end].eq_ignore_ascii_case("tv");
    let has_tags = matches.iter().filter(in_name).any(|m| match m.property {
        Property::ScreenSize | Property::VideoCodec | Property::AudioCodec => true,
        // "WEB-DL" is a tag, the "Web" in "Web of Lies" is not.
        Property::Source => is_in_capitals(&input[m.start..m.end]) && !is_bare_tv(m),
        _ => false,
    });
    let marker = matches
        .iter()
        .filter(in_name)
        .filter(|m| m.source != Source::Heuristic)
        .filter(|m| {
            matches!(
                m.property,
                Property::Season | Property::Episode | Property::Date
            )
        })
        .map(|m| m.end)
        .max();
    let Some(start) = marker.filter(|&end| !has_tags && input[end..].starts_with(" - ")) else {
        return;
    };
    matches.retain(|m| {
        let is_word_like = matches!(
            m.property,
            Property::Language
                | Property::Other
                | Property::Edition
                | Property::Source
                | Property::Country
                | Property::StreamingService
        );
        if m.start < start || m.is_extension || !is_word_like {
            return true;
        }
        let is_tag = is_in_capitals(&input[m.start..m.end]) && !is_bare_tv(m);
        is_tag || in_brackets(input, start, m.start)
    });

    // A year that ends the title belongs to it: `Night Boat to 1984`, but not
    // `2015 - Low Tide`, `Low Tide (2016)` or `Low Tide GERMAN 2016`.
    let in_title = |m: &&MatchSpan| m.start >= start && !m.is_extension;
    let is_after_episode = matches
        .iter()
        .filter(in_name)
        .any(|m| matches!(m.property, Property::Episode | Property::Date));
    let has_other_tags = matches.iter().filter(in_title).any(|m| {
        !matches!(
            m.property,
            Property::Year | Property::SubtitleLanguage | Property::EpisodeDetails | Property::Part
        )
    });
    if !is_after_episode || has_other_tags {
        return;
    }
    let name_end = matches
        .iter()
        .filter(in_title)
        .filter(|m| m.property == Property::SubtitleLanguage)
        .map(|m| m.start)
        .chain(extension)
        .min()
        .unwrap_or(input.len());
    matches.retain(|m| {
        let ends_name = |end| input[end..name_end].trim_matches(['.', ' ']).is_empty();
        m.property != Property::Year || m.start < start || m.end > name_end || !ends_name(m.end)
    });
}

/// `complete_seasons`: "Complete" right after a season is a tag, even in a name
/// without others: `Show Seasons 1 & 2 - Complete`.
pub(crate) fn complete_seasons(
    input: &str,
    token_stream: &TokenStream,
    matches: &mut Vec<MatchSpan>,
) {
    static COMPLETE: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(
            r"(?i)^[\s._-]+[\[(]?(?P<tag>complete(?:[\s._-]+(?:series|seasons?|collection|pack))?)[\s._-]*(?:$|[\[\])(])",
        )
        .expect("COMPLETE regex is valid")
    });
    for segment in &token_stream.segments {
        let extension = matches.iter().find(|m| m.is_extension).map(|m| m.start);
        let end = extension.map_or(segment.end, |start| start.min(segment.end));
        let in_segment = |m: &&MatchSpan| segment.start <= m.start && m.end <= end;
        let has_episode = matches
            .iter()
            .filter(in_segment)
            .any(|m| m.property == Property::Episode);
        let season_end = matches
            .iter()
            .filter(in_segment)
            .filter(|m| m.property == Property::Season)
            .map(|m| m.end)
            .max();
        let Some(start) = season_end.filter(|_| !has_episode) else {
            continue;
        };
        let Some(tag) = COMPLETE
            .captures(&input[start..end])
            .and_then(|c| c.name("tag"))
        else {
            continue;
        };
        let (tag_start, tag_end) = (start + tag.start(), start + tag.end());
        matches.retain(|m| m.start < tag_start || tag_end < m.end || m.property != Property::Other);
        matches.push(MatchSpan::new(
            tag_start,
            tag_end,
            Property::Other,
            "Complete",
        ));
    }
}

/// Whether a word has capitals beyond the first letter, as tags do: `EXTENDED`,
/// `LiMiTED`, `BluRay`, but not `Final Cut`.
pub(crate) fn is_in_capitals(text: &str) -> bool {
    text.split(|c: char| !c.is_alphanumeric())
        .any(|word| word.chars().filter(|c| c.is_uppercase()).count() >= 2)
}

/// Whether `position` is inside a bracket that opens after `start`.
pub(super) fn in_brackets(input: &str, start: usize, position: usize) -> bool {
    let before = &input[start..position];
    let open = before.rfind(['(', '[', '{']);
    open.is_some_and(|open| !before[open..].contains([')', ']', '}']))
}

/// Where the text after leading `[Group]` brackets starts.
pub(crate) fn after_groups(input: &str, start: usize) -> usize {
    let mut rest = &input[start..];
    while let Some((_, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
        rest = after.trim_start_matches([' ', '.', '_', '-']);
    }
    input.len() - rest.len()
}

/// The text between two positions that no match explains.
pub(super) fn unmatched_text(
    input: &str,
    start: usize,
    end: usize,
    matches: &[MatchSpan],
) -> String {
    let text = input.get(start..end).unwrap_or_default();
    let is_free = |i: usize| !matches.iter().any(|m| m.start <= i && i < m.end);
    let free = text.char_indices().filter(|(i, _)| is_free(start + i));
    let free: String = free.map(|(_, c)| c).collect();
    free.trim_matches([' ', '.', '_', '-', '(', ')', '[', ']', '{', '}'])
        .to_string()
}

/// Whether there are words, other than those that name a cut:
/// `Criterion_Edition`.
fn has_words(text: &str) -> bool {
    text.split(|c: char| !c.is_alphanumeric() && c != '\'')
        .filter(|word| word.chars().any(char::is_alphabetic))
        .any(|word| !matches!(word.to_lowercase().as_str(), "cut" | "edition" | "version"))
}

fn ends_with_article(text: &str) -> bool {
    before_article(text).len() < text.len()
}

/// `Film The` without its last `The`.
pub(crate) fn before_article(text: &str) -> &str {
    let last = text.rsplit([' ', '.', '_']).next().unwrap_or_default();
    if last.eq_ignore_ascii_case("the") {
        &text[..text.len() - last.len()]
    } else {
        text
    }
}

/// Whether the text leads on to another word: `Bigger, Longer &`.
fn leads_on(text: &str) -> bool {
    let last = text.rsplit([' ', '.', '_']).next().unwrap_or_default();
    last.eq_ignore_ascii_case("and") || text.ends_with(['&', ','])
}

/// Whether `text`, which follows `end`, is a release group: `Extended-GRP`.
/// The group isn't known yet at this point.
pub(super) fn is_group(input: &str, end: usize, text: &str) -> bool {
    input[end..].starts_with('-') && !text.contains([' ', '.', '_'])
}

/// Where the year starts, if it is the first thing after the title.
pub(crate) fn year_that_ends_title(zone_map: &ZoneMap) -> Option<usize> {
    zone_map
        .year
        .as_ref()
        .map(|year| year.start)
        .filter(|&start| start == zone_map.title_zone.end)
}

/// Where the words start that a dash sets off from a film's year, as in
/// `Film (2017) - The Long Night`: another title, or a version of the film.
/// Brackets may stand between them: `Film (2017) {imdb-tt1234567} - Words`.
pub(crate) fn words_after_year(
    input: &str,
    zone_map: &ZoneMap,
    matches: &[MatchSpan],
) -> Option<usize> {
    static DASH: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"^[)\]]?(?:[\s._]*[\[({][^\[\](){}/\\]*[\])}])*[\s._][-–—][\s._]")
            .expect("DASH regex is valid")
    });
    let fn_start = crate::filename_start(input);
    year_that_ends_title(zone_map).filter(|&start| start > fn_start)?;
    let is_show = matches.iter().any(|m| {
        m.start >= fn_start
            && matches!(
                m.property,
                Property::Season | Property::Episode | Property::Date
            )
    });
    let year_end = zone_map.year.as_ref()?.end;
    let dash = DASH.find(input.get(year_end..)?).filter(|_| !is_show)?;
    Some(year_end + dash.end())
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
pub(crate) fn filename_episode_beats_directory(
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
