//! Release group extraction (post-resolution, v0.3).
//!
//! Release groups typically appear at the end of the filename, after a "-".
//! Example: `Movie.2024.1080p.BluRay.x264-GROUP.mkv` -> "GROUP"
//!
//! ## Why this lives in Rust (not `src/rules/`)
//!
//! Positional context (start vs end of filename) drives priority among
//! ~9 fallback patterns; the *first* match wins, not the longest. That
//! ordering is logic, not vocabulary.
//!
//! ## v0.3 change: Two-pass pipeline
//!
//! Release group now runs AFTER conflict resolution (Pass 2), so it can
//! check resolved match positions instead of maintaining a 130+ token
//! exclusion list. `is_known_token` is replaced by `is_position_claimed`.
//!
//! Also handles:
//! - Groups before `[website]`: `-FtS.[site.com].mkv`
//! - Groups with `@`: `HiS@SiLUHD`
//! - Bracket prefix groups: `[SubGroup] Anime`
//! - Compound bracket groups: `(Tigole) [QxR]`
//! - `-by.Group[Suffix]` patterns
//!
//! ## Module structure
//! - `mod.rs` — regex patterns + find_matches (matching logic)
//! - `validation.rs` — position-based validation + helpers

mod validation;

use regex::{Captures, Regex};

use crate::matcher::span::{MatchSpan, Property};
use crate::pipeline::clues::zone_rules::{is_in_capitals, words_after_year, year_that_ends_title};
use crate::properties::extras::ending_after_tags;
use crate::properties::subtitle_language::{language_ending, language_name};
use crate::properties::title::is_theatrical_film_tag;
use crate::tokenizer::{ENDINGS, TokenStream};
use crate::zone_map::ZoneMap;
use std::sync::LazyLock;
use validation::{
    expand_group_backwards, is_hex_crc, is_position_claimed, is_rejected_group,
    strip_trailing_metadata,
};

// ── Regex patterns ────────────────────────────────────────────────────────

/// Matches `-GROUP` at the end with optional bracket suffix. A subtitle file
/// may name its language and flags after it, and come without its extension:
/// `-GROUP.pt-BR.srt`, `-GROUP.en.forced`.
static RELEASE_GROUP_END: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)-(?P<group>[A-Za-z0-9@µ!]+)(?:\[(?P<suffix>[A-Za-z0-9]+)\])?(?:\.(?:sample|proof|nfo|srt|sub|subs|proper|repack|real|dubbed|hebsubs|nlsubs|swesub|hardcoded|forced|foreign|default|[a-z]{2,3}(?:-(?:[a-z]{2}|hans|hant|latn|cyrl|419))?))*(?:\.(?P<ext>[a-z0-9]{2,5}))?$")
        .unwrap()
});

/// Matches `-by.GROUP[SUFFIX]` pattern.
static RELEASE_GROUP_BY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)-by\.(?P<group>[A-Za-z][A-Za-z0-9]+)(?:\[(?P<suffix>[A-Za-z0-9]+)\])?")
        .unwrap()
});

/// Matches `-GROUP` before a `[website]` suffix.
static RELEASE_GROUP_BEFORE_BRACKET: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"-(?P<group>[A-Za-z0-9@µ!]+)\s*\.?\s*\[").unwrap());

/// Matches `.GROUP.[website]` (dot-separated before bracket).
static RELEASE_GROUP_DOT_BEFORE_BRACKET: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\.(?P<group>[A-Za-z][A-Za-z0-9@µ!]+)\.\[").unwrap());

/// Matches `-[GROUP]` at end: `x264-[2Maverick].mp4`.
static RELEASE_GROUP_DASH_BRACKET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"-\[(?P<group>[A-Za-z0-9][A-Za-z0-9 _.!&-]{0,30})\](?:\.(?P<ext>[a-z0-9]{2,5}))?$")
        .unwrap()
});

/// Release group in brackets at the start: `[GROUP] Title`.
static RELEASE_GROUP_START_BRACKET: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\[(?P<group>[A-Za-z][A-Za-z0-9 _.!&-]{0,30})\]\s*").unwrap());

/// Release group in brackets at the end: `Title [GROUP].ext`.
static RELEASE_GROUP_END_BRACKET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\[(?P<group>[A-Za-z][A-Za-z0-9 _.!&-]{0,30})\](?:\.(?P<ext>[a-z0-9]{2,5}))?$")
        .unwrap()
});

/// Space-separated group at end: `x264.dxva EuReKA.mkv`.
static RELEASE_GROUP_SPACE_END: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\s(?P<group>[A-Za-z][A-Za-z0-9]{1,15})$").unwrap());

/// Last token after dots as fallback: `720p.YIFY` or `HDTV.SC`.
static RELEASE_GROUP_LAST_DOT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\.(?P<group>[A-Za-z][A-Za-z0-9]{1,15})$").unwrap());

// ── Matching logic (post-resolution) ───────────────────────────────────────────

/// Heuristic: reject first-bracket candidates that look like natural-language
/// titles rather than release groups.
///
/// Release groups are usually short and formatted (`DBD-Raws`, `EMBER`,
/// `TxxZ&POPGO&MGRT`). Titles are often multi-word phrases with regular words
/// and spaces (`Kimetsu no Yaiba Mugen Ressha Hen`).
fn looks_like_natural_language_title(candidate: &str) -> bool {
    let trimmed = candidate.trim();
    if trimmed.is_empty() {
        return false;
    }

    if trimmed.contains(['&', '/', '@']) {
        return false;
    }

    let words: Vec<&str> = trimmed
        .split_whitespace()
        .filter(|word| !word.is_empty())
        .collect();

    if words.len() < 4 {
        return false;
    }

    if words.iter().any(|word| {
        word.contains('-')
            || word
                .chars()
                .any(|c| !c.is_alphanumeric() && c != '\'' && c != '!')
            || word.chars().all(|c| c.is_ascii_uppercase())
    }) {
        return false;
    }

    words.iter().filter(|word| word.len() >= 2).count() >= 4
}

/// The name up to its group if tags follow that: `x264-GRP.IMAX.HDR`.
///
/// Only with a tag before the group, too. Behind an episode or a year alone, the
/// word is title: `S01E05.Spider-Man.1080p`.
fn group_before_tags<'a>(
    filename: &'a str,
    filename_start: usize,
    resolved: &[MatchSpan],
) -> Option<&'a str> {
    let is_tag = |start: usize, end: usize| {
        is_position_claimed(filename_start + start, filename_start + end, resolved)
    };
    let mut name = filename;
    while let Some(dot) = name.rfind('.') {
        // `WEB-DL` is a tag, `x264-GRP` is one and a group.
        let last_word = name.rfind(['.', '-']).unwrap_or(dot);
        if !is_tag(dot + 1, name.len()) || !is_tag(last_word + 1, name.len()) {
            break;
        }
        name = &name[..dot];
    }
    let group_start = filename_start + name.rfind('-')?;
    let has_tag = resolved.iter().any(|m| {
        let is_tag = matches!(
            m.property,
            Property::ScreenSize | Property::Source | Property::VideoCodec | Property::AudioCodec
        );
        is_tag && filename_start <= m.start && m.end <= group_start
    });
    (has_tag && name.len() < filename.len()).then_some(name)
}

/// Where a streaming subtitle's episode id or compact locale begins. Only
/// consider names with a service in the opening bracket, an episode and no
/// video release tags, so a group that looks like an id can still be a group.
fn streaming_subtitle_suffix(
    filename: &str,
    filename_start: usize,
    extension: Option<&str>,
    resolved: &[MatchSpan],
) -> Option<usize> {
    let prefix_end = filename.strip_prefix('[')?.find(']')? + 1;
    if !extension.is_none_or(|ending| ENDINGS.subtitles.has(ending))
        || !resolved.iter().any(|m| {
            m.property == Property::StreamingService
                && filename_start < m.start
                && m.end <= filename_start + prefix_end
        })
        || !resolved
            .iter()
            .any(|m| m.property == Property::Episode && filename_start <= m.start)
        || resolved.iter().any(|m| {
            filename_start <= m.start
                && matches!(
                    m.property,
                    Property::ScreenSize
                        | Property::Source
                        | Property::VideoCodec
                        | Property::AudioCodec
                )
        })
    {
        return None;
    }

    // `language_ending` already handles `en-US`. Also recognize a compact
    // locale (`deDE`) right behind brackets, with a known lowercase language.
    let compact = filename.rsplit_once('.').filter(|(before, tag)| {
        before.ends_with(']')
            && matches!(tag.as_bytes(), [a, b, c, d]
                if a.is_ascii_lowercase() && b.is_ascii_lowercase()
                    && c.is_ascii_uppercase() && d.is_ascii_uppercase())
            && language_name(&tag[..2]).is_some()
    });
    let name = compact.map_or(filename, |(before, _)| before);
    // A long, interleaved id like [GPWUK4XQ9], rather than a short group
    // or an uppercase group name with a year following it.
    if let Some((before, id)) = name
        .strip_suffix(']')
        .and_then(|stem| stem.rsplit_once('['))
        && id.len() >= 9
        && id
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        && id
            .bytes()
            .zip(id.bytes().skip(1))
            .any(|(a, b)| a.is_ascii_digit() && b.is_ascii_uppercase())
    {
        return Some(filename_start + before.len());
    }
    compact.map(|(before, _)| filename_start + before.len())
}

/// Find release group matches using resolved tech match positions.
///
/// This runs in Pass 2 of the pipeline, AFTER conflict resolution.
/// Instead of `is_known_token`, it checks whether candidate positions
/// are already claimed by resolved matches.
pub fn find_matches(
    input: &str,
    resolved: &[MatchSpan],
    zone_map: &ZoneMap,
    token_stream: &TokenStream,
) -> Vec<MatchSpan> {
    let mut matches = Vec::new();
    // A rule of a style has found it already.
    if resolved
        .iter()
        .any(|m| m.property == Property::ReleaseGroup)
    {
        return matches;
    }

    let filename_start = input.rfind(['/', '\\']).map(|i| i + 1).unwrap_or(0);
    // `Film.2017.1080p-GRP-trailer.mkv`: the group is before the ending.
    // Only the tokenizer decides what an extension is, so that `Night.Ferry.2017`
    // doesn't end in one.
    let extension = token_stream.extension.as_ref().map_or(0, |e| e.len() + 1);
    let name_end = ending_after_tags(input, resolved).unwrap_or(input.len() - extension);
    let filename = &input[filename_start..name_end];
    // `Night Ferry (2017).en.forced`: a language right behind a tag is no group.
    let filename = language_ending(filename)
        .filter(|&end| {
            filename[..end].ends_with([')', ']'])
                || resolved.iter().any(|m| m.end == filename_start + end)
        })
        .map_or(filename, |end| &filename[..end]);
    let cleaned_filename = strip_trailing_metadata(filename);
    // An extension the tokenizer doesn't know, `-GRP.cb7`, but not the tag in
    // `Spider-Man.1080p`.
    let ends_in_tag = |cap: &Captures| {
        cap.name("ext").is_some_and(|ext| {
            is_position_claimed(
                filename_start + ext.start(),
                filename_start + ext.end(),
                resolved,
            )
        })
    };

    // A group follows something that marks a release: a year, an episode or a
    // tag. Without any of them, the word after a hyphen is title, `Spider-Man`,
    // unless it stands out in capitals: `Night Ferry-GRP`.
    let ends_title = |name_start: usize, group_start: usize, value: &str| {
        let is_marked = resolved.iter().any(|m| {
            m.property != Property::Website && name_start <= m.start && m.end <= group_start
        });
        let before = input.get(name_start..group_start).unwrap_or_default();
        let stands_out = is_in_capitals(value) && before.contains(char::is_lowercase);
        !is_marked && !stands_out
    };

    // 1. `-by.GROUP[SUFFIX]` pattern (before generic `-GROUP` to avoid conflict).
    if let Some(cap) = RELEASE_GROUP_BY.captures(filename)
        && let Some(group) = cap.name("group")
    {
        let mut value = group.as_str().to_string();
        let abs_start = filename_start + group.start();
        let mut abs_end = filename_start + group.end();

        if let Some(suffix) = cap.name("suffix") {
            value = format!("{}[{}]", value, suffix.as_str());
            abs_end = filename_start + suffix.end() + 1; // +1 for closing ]
        }

        if !is_rejected_group(&value, abs_start, abs_end, resolved) {
            matches.push(
                MatchSpan::new(abs_start, abs_end, Property::ReleaseGroup, value)
                    .with_priority(crate::priority::HEURISTIC),
            );
        }
    }

    // 2. `-GROUP` at end with optional bracket suffix.
    if matches.is_empty() {
        let untagged = group_before_tags(filename, filename_start, resolved);
        let candidates = [Some(cleaned_filename.as_str()), Some(filename), untagged];
        for fname in candidates.into_iter().flatten() {
            if !matches.is_empty() {
                break;
            }
            if let Some(cap) = RELEASE_GROUP_END.captures(fname)
                && !ends_in_tag(&cap)
                && let Some(group) = cap.name("group")
            {
                let mut value = group.as_str().to_string();
                let mut start = group.start();

                let before_group = &fname[..start.saturating_sub(1)];
                let expanded =
                    expand_group_backwards(before_group, &value, filename_start, resolved);
                if expanded != value {
                    start = start.saturating_sub(expanded.len() - value.len());
                    value = expanded;
                }

                if let Some(suffix) = cap.name("suffix") {
                    value = format!("{}[{}]", value, suffix.as_str());
                }

                let abs_start = filename_start + start;
                let abs_end = cap
                    .name("suffix")
                    .map(|s| filename_start + s.end() + 1)
                    .unwrap_or(filename_start + group.end());

                if !is_rejected_group(&value, abs_start, abs_end, resolved)
                    && !ends_title(filename_start, abs_start, group.as_str())
                {
                    matches.push(
                        MatchSpan::new(abs_start, abs_end, Property::ReleaseGroup, value)
                            .with_priority(crate::priority::HEURISTIC),
                    );
                }
            }
        }
    }

    // A name before the year is title: `T-34 [2018]` has no group `34`.
    let title_end = year_that_ends_title(zone_map).unwrap_or(0);
    let in_title = |group_end: usize| filename_start + group_end <= title_end;

    // 3. `-GROUP[website]` or `-GROUP.[website]`.
    if matches.is_empty()
        && let Some(cap) = RELEASE_GROUP_BEFORE_BRACKET.captures(filename)
        && let Some(group) = cap.name("group")
        && !in_title(group.end())
        && !ends_title(
            filename_start,
            filename_start + group.start(),
            group.as_str(),
        )
    {
        let value = group.as_str();
        let abs_start = filename_start + group.start();
        let abs_end = filename_start + group.end();
        if !is_rejected_group(value, abs_start, abs_end, resolved) {
            matches.push(
                MatchSpan::new(abs_start, abs_end, Property::ReleaseGroup, value)
                    .with_priority(crate::priority::POSITIONAL),
            );
        }
    }

    // 3b. `.GROUP.[website]` (dot-separated before bracket).
    if matches.is_empty()
        && let Some(cap) = RELEASE_GROUP_DOT_BEFORE_BRACKET.captures(filename)
        && let Some(group) = cap.name("group")
        && !in_title(group.end())
    {
        let value = group.as_str();
        let abs_start = filename_start + group.start();
        let abs_end = filename_start + group.end();
        if !is_rejected_group(value, abs_start, abs_end, resolved) {
            matches.push(
                MatchSpan::new(abs_start, abs_end, Property::ReleaseGroup, value)
                    .with_priority(crate::priority::POSITIONAL),
            );
        }
    }

    // 3c. `[GROUP]` at start (anime/fansub style).
    // Runs before compound bracket detection so that CJK fansub patterns
    // like `[Prejudice-Studio] Title - 01 [metadata]` correctly pick up
    // the first bracket as the release group. (#91)
    if matches.is_empty()
        && let Some(cap) = RELEASE_GROUP_START_BRACKET.captures(filename)
        && let Some(group) = cap.name("group")
    {
        let value = group.as_str().trim();
        let abs_start = filename_start + group.start();
        let abs_end = filename_start + group.end();
        if !is_rejected_group(value, abs_start, abs_end, resolved)
            && !is_hex_crc(value)
            && !looks_like_natural_language_title(value)
        {
            matches.push(
                MatchSpan::new(abs_start, abs_end, Property::ReleaseGroup, value)
                    .with_priority(crate::priority::HEURISTIC),
            );
        }
    }

    // 3d. Compound bracket merging using tokenizer's bracket model.
    // Catches `(Tigole) [QxR]`, `(JBENT)[TAoE]` patterns.
    if matches.is_empty()
        && let Some(compound) =
            find_compound_bracket_group_from_tokenstream(token_stream, filename_start, resolved)
    {
        matches.push(compound);
    }

    // 4. `-[GROUP]` at end.
    if matches.is_empty()
        && let Some(cap) = RELEASE_GROUP_DASH_BRACKET.captures(filename)
        && !ends_in_tag(&cap)
        && let Some(group) = cap.name("group")
    {
        let value = group.as_str().trim();
        let abs_start = filename_start + group.start();
        let abs_end = filename_start + group.end();
        if !value.contains('/')
            && !is_rejected_group(value, abs_start, abs_end, resolved)
            && !is_hex_crc(value)
        {
            matches.push(
                MatchSpan::new(abs_start, abs_end, Property::ReleaseGroup, value)
                    .with_priority(crate::priority::POSITIONAL),
            );
        }
    }

    // 5. `[GROUP]` at end.
    if matches.is_empty()
        && let Some(cap) = RELEASE_GROUP_END_BRACKET.captures(filename)
        && !ends_in_tag(&cap)
        && let Some(group) = cap.name("group")
    {
        let value = group.as_str().trim();
        let abs_start = filename_start + group.start();
        let abs_end = filename_start + group.end();
        if !value.contains('/')
            && !is_rejected_group(value, abs_start, abs_end, resolved)
            && !is_hex_crc(value)
        {
            matches.push(
                MatchSpan::new(abs_start, abs_end, Property::ReleaseGroup, value)
                    .with_priority(crate::priority::POSITIONAL),
            );
        }
    }

    // `Film (2017) - The Long Night` ends in a word, not in a group. A group
    // follows tags, or is a single word in capitals.
    let words = words_after_year(input, zone_map, resolved);
    let is_word = |start: usize, value: &str| {
        words.filter(|&words| words <= start).is_some_and(|words| {
            let has_tags = resolved.iter().any(|m| {
                let is_tag = matches!(
                    m.property,
                    Property::ScreenSize
                        | Property::Source
                        | Property::VideoCodec
                        | Property::AudioCodec
                );
                is_tag && words <= m.start && m.end <= start
            });
            !has_tags && !(words == start && is_in_capitals(value))
        })
    };

    // 6. Space-separated at end (requires tech zone anchors).
    if matches.is_empty()
        && zone_map.has_anchors
        && let Some(cap) = RELEASE_GROUP_SPACE_END.captures(filename)
        && let Some(group) = cap.name("group")
    {
        let value = group.as_str();
        let abs_start = filename_start + group.start();
        let abs_end = filename_start + group.end();
        if !is_rejected_group(value, abs_start, abs_end, resolved)
            && value.len() >= 3
            && !is_word(abs_start, value)
        {
            matches.push(
                MatchSpan::new(abs_start, abs_end, Property::ReleaseGroup, value)
                    .with_priority(crate::priority::POSITIONAL - 2),
            );
        }
    }

    // 7. Last dot-segment as fallback (requires tech zone anchors).
    //    Also tries to merge preceding dot-segments (e.g., `YTS.LT` → "YTS.LT").
    if matches.is_empty()
        && zone_map.has_anchors
        && let Some(cap) = RELEASE_GROUP_LAST_DOT.captures(filename)
        && let Some(group) = cap.name("group")
    {
        let value = group.as_str();
        let abs_start = filename_start + group.start();
        let abs_end = filename_start + group.end();
        if !is_rejected_group(value, abs_start, abs_end, resolved) && !is_word(abs_start, value) {
            // Try merging backwards: check if preceding dot-segment is also
            // unclaimed and non-tech (e.g., `YTS.LT` → "YTS.LT").
            let mut merged_value = value.to_string();
            let mut merged_start = abs_start;
            let before = &filename[..group.start().saturating_sub(1)]; // text before the dot
            if let Some(dot) = before.rfind('.') {
                let prev_seg = &before[dot + 1..];
                let prev_abs_start = filename_start + dot + 1;
                let prev_abs_end = filename_start + dot + 1 + prev_seg.len();
                // `Dark.Harbor-E01.Fog`: the words around an episode are titles.
                let holds_episode = resolved.iter().any(|m| {
                    m.property == Property::Episode
                        && prev_abs_start <= m.start
                        && m.end <= prev_abs_end
                });
                if !prev_seg.is_empty()
                    && !holds_episode
                    && prev_seg.chars().next().is_some_and(|c| c.is_alphabetic())
                    && !is_rejected_group(prev_seg, prev_abs_start, prev_abs_end, resolved)
                {
                    merged_value = format!("{}.{}", prev_seg, value);
                    merged_start = prev_abs_start;
                }
            }
            matches.push(
                MatchSpan::new(merged_start, abs_end, Property::ReleaseGroup, merged_value)
                    .with_priority(crate::priority::POSITIONAL - 1),
            );
        }
    }

    // 7a. `[1080p][ABC-Raws][Night Ferry]`: a name with a hyphen behind a tag.
    if matches.is_empty()
        && let Some((start, end)) =
            hyphenated_group_behind_tags(input, filename_start, name_end, token_stream, resolved)
    {
        matches.push(
            MatchSpan::new(start, end, Property::ReleaseGroup, &input[start..end])
                .with_priority(crate::priority::HEURISTIC),
        );
    }

    // 7b. Mid-filename bracket group containing a single non-tech word.
    // E.g., `[HorribleSubs]` in `Show!.Name.2.-.10.(2016).[HorribleSubs][WEBRip]..[HD.720p]`.
    if matches.is_empty() {
        for bg in &token_stream.bracket_groups {
            if bg.open < filename_start || bg.kind != crate::tokenizer::BracketKind::Square {
                continue;
            }
            let content = bg.content.trim();
            // Single word, no separators, not a CRC, not tech.
            if content.is_empty()
                || content.contains([' ', '.', '-', '_', '/'])
                || is_hex_crc(content)
            {
                continue;
            }
            let abs_start = bg.open + 1;
            let abs_end = bg.close;
            if !is_rejected_group(content, abs_start, abs_end, resolved)
                && content.len() >= 3
                && content.chars().next().is_some_and(|c| c.is_alphabetic())
            {
                matches.push(
                    MatchSpan::new(abs_start, abs_end, Property::ReleaseGroup, content)
                        .with_priority(crate::priority::POSITIONAL - 2),
                );
                break;
            }
        }
    }

    // 8. Check parent directory for release group.
    if filename_start > 0 {
        let parent = &input[..filename_start.saturating_sub(1)];
        let parent_name = parent.rsplit(['/', '\\']).next().unwrap_or("");
        if let Some(cap) = RELEASE_GROUP_END.captures(parent_name)
            && let Some(group) = cap.name("group")
        {
            let value = group.as_str();
            let abs_start = parent.len() - parent_name.len() + group.start();
            let abs_end = parent.len() - parent_name.len() + group.end();
            let parent_start = parent.len() - parent_name.len();
            if !is_rejected_group(value, abs_start, abs_end, resolved)
                && !ends_title(parent_start, abs_start, value)
            {
                let filename_is_abbreviated = !zone_map.has_anchors && filename.len() < 20;

                if matches.is_empty() || filename_is_abbreviated {
                    if filename_is_abbreviated {
                        matches.clear();
                    }
                    let mut parent_value = value.to_string();
                    if let Some(suffix) = cap.name("suffix") {
                        parent_value = format!("{}[{}]", parent_value, suffix.as_str());
                    }
                    matches.push(
                        MatchSpan::new(0, 0, Property::ReleaseGroup, parent_value)
                            .with_priority(crate::priority::POSITIONAL - 1),
                    );
                }
            }
        }
    }

    // 9. Merge `-GROUP [BRACKET]` when Step 2 found a dash-group
    // but missed an adjacent bracket suffix (separated by space).
    // E.g., `-0SEC [GloDLS].mkv` → "0SEC [GloDLS]" (was just "0SEC").
    if matches.len() == 1 {
        let rg = &matches[0];
        // Find bracket groups that immediately follow the release group.
        let fn_bracket_groups: Vec<_> = token_stream
            .bracket_groups
            .iter()
            .filter(|bg| bg.open >= filename_start)
            .collect();

        for bg in &fn_bracket_groups {
            // Adjacent if bracket starts within 3 bytes of group end.
            if bg.open > rg.end && bg.open <= rg.end + 3 {
                let bracket_content = &bg.content;
                // Skip multi-word content — that's likely a title, not a suffix.
                // E.g., `[Saki Zenkoku Hen]` is a title, `[GloDLS]` is a suffix.
                if bracket_content.is_empty()
                    || bracket_content.contains('.')
                    || bracket_content.contains(' ')
                    || is_rejected_group(bracket_content, bg.open + 1, bg.close, resolved)
                    || is_hex_crc(bracket_content)
                    || is_theatrical_film_tag(bracket_content)
                {
                    continue;
                }
                // CJK fansub guard: if the very next bracket after this candidate
                // contains a claimed match (e.g., an episode), this candidate is
                // a title — not a release-group suffix. So it is when a second
                // title stands between them: `[Group][Titel][Title][05]`.
                let next_bg_is_claimed = fn_bracket_groups.iter().any(|nbg| {
                    nbg.open > bg.close
                        && nbg.open <= bg.close + 1
                        && resolved
                            .iter()
                            .any(|m| m.start >= nbg.open && m.end <= nbg.close + 1)
                });
                if next_bg_is_claimed || leads_to_episode(token_stream, bg.close, resolved) {
                    break;
                }
                let merged = format!("{} [{}]", rg.value, bracket_content);
                matches[0] = MatchSpan::new(rg.start, bg.close + 1, Property::ReleaseGroup, merged)
                    .with_priority(rg.priority);
                break;
            }
        }
    }

    // A group consisting only of the subtitle's id/language isn't a group.
    // If it includes an earlier candidate, leave the ambiguous group alone.
    if !matches.is_empty()
        && let Some(start) = streaming_subtitle_suffix(
            filename,
            filename_start,
            token_stream.extension.as_deref(),
            resolved,
        )
    {
        matches.retain(|m| m.start < start);
    }
    matches
}

/// The group in `[1080p][ABC-Raws][Night Ferry][01]` or `[1080p][ABC-Raws] Night Ferry`.
///
/// A hyphen alone doesn't make it a group, `[1080p][Spider-Man][01]`: something
/// behind it has to be the title.
fn hyphenated_group_behind_tags(
    input: &str,
    name_start: usize,
    name_end: usize,
    token_stream: &TokenStream,
    resolved: &[MatchSpan],
) -> Option<(usize, usize)> {
    let mut at = name_start;
    for bracket in &token_stream.bracket_groups {
        if bracket.open < name_start {
            continue;
        }
        let (start, end) = (bracket.open + 1, bracket.close);
        if bracket.open != at || bracket.kind != crate::tokenizer::BracketKind::Square {
            return None;
        }
        at = end + 1;
        if is_position_claimed(start, end, resolved) {
            continue;
        }
        let name = &input[start..end];
        if start == name_start + 1
            || !name.contains('-')
            || name.contains([' ', '.', '_', '/'])
            || is_rejected_group(name, start, end, resolved)
        {
            return None;
        }
        let behind = input.get(at..name_end)?;
        let title = match behind.strip_prefix('[') {
            Some(inside) => at + 1..at + 1 + inside.find(']')?,
            None => at..at + behind.find('[').unwrap_or(behind.len()),
        };
        let is_title = input[title.clone()].contains(char::is_alphabetic)
            && !is_position_claimed(title.start, title.end, resolved);
        return is_title.then_some((start, end));
    }
    None
}

/// Whether the brackets right after `close` run up to one with the episode.
fn leads_to_episode(token_stream: &TokenStream, mut close: usize, resolved: &[MatchSpan]) -> bool {
    for bracket in &token_stream.bracket_groups {
        if bracket.open != close + 1 {
            continue;
        }
        let holds_episode = resolved.iter().any(|m| {
            m.property == Property::Episode && bracket.open <= m.start && m.end <= bracket.close + 1
        });
        if holds_episode {
            return true;
        }
        close = bracket.close;
    }
    false
}

/// Detect compound bracket groups using the tokenizer's bracket model.
///
/// Looks for adjacent bracket pairs at the end of the filename where
/// the last non-tech word from each forms a valid group name.
/// E.g., `(1080p BluRay x265 Tigole) [QxR]` → "Tigole QxR".
fn find_compound_bracket_group_from_tokenstream(
    token_stream: &TokenStream,
    filename_start: usize,
    resolved: &[MatchSpan],
) -> Option<MatchSpan> {
    // Get bracket groups in the filename portion.
    let fn_brackets: Vec<_> = token_stream
        .bracket_groups
        .iter()
        .filter(|bg| bg.open >= filename_start)
        .collect();

    if fn_brackets.len() < 2 {
        return None;
    }

    // Check the last two bracket groups for compound pattern.
    let last = fn_brackets[fn_brackets.len() - 1];
    let second_last = fn_brackets[fn_brackets.len() - 2];

    // They should be adjacent (within a few bytes).
    if last.open > second_last.close + 4 {
        return None;
    }

    // Extract last non-tech word from each.
    let name1 = extract_last_non_tech_word(second_last.content, second_last.open + 1, resolved);
    let name2 = extract_last_non_tech_word(last.content, last.open + 1, resolved);

    match (name1, name2) {
        (Some((n1, _, _)), Some((n2, _, _))) if !n1.is_empty() && !n2.is_empty() => {
            let merged = format!("{} {}", n1, n2);
            Some(
                MatchSpan::new(
                    second_last.open,
                    last.close + 1,
                    Property::ReleaseGroup,
                    merged,
                )
                .with_priority(crate::priority::POSITIONAL),
            )
        }
        _ => None,
    }
}

/// Extract the last non-tech word from bracket content.
///
/// Given content like `1080p AMZN Webrip x265 10bit EAC3 5.1 - JBENT`,
/// returns `("JBENT", abs_start, abs_end)`.
fn extract_last_non_tech_word(
    content: &str,
    content_abs_start: usize,
    resolved: &[MatchSpan],
) -> Option<(String, usize, usize)> {
    // Split on spaces, dots, hyphens, and find the last unclaimed word.
    let words: Vec<&str> = content.split([' ', '.', '-', '_']).collect();

    for word in words.iter().rev() {
        let word = word.trim();
        if word.is_empty() || word.chars().all(|c| c.is_ascii_digit() || c == '.') {
            continue;
        }

        // Find position of this word in content.
        if let Some(pos) = content.rfind(word) {
            let abs_start = content_abs_start + pos;
            let abs_end = abs_start + word.len();

            if !is_rejected_group(word, abs_start, abs_end, resolved) {
                return Some((word.to_string(), abs_start, abs_end));
            }
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokenizer;

    fn test_find(input: &str) -> Vec<MatchSpan> {
        test_find_with_resolved(input, Vec::new())
    }

    fn test_find_with_resolved(input: &str, resolved: Vec<MatchSpan>) -> Vec<MatchSpan> {
        let ts = tokenizer::tokenize(input);
        // Every name in these tests has tags.
        let zm = ZoneMap {
            title_zone: 0..0,
            has_anchors: true,
            year: None,
        };
        find_matches(input, &resolved, &zm, &ts)
    }

    #[test]
    fn test_group_at_end() {
        let m = test_find("Movie.2024.1080p.BluRay.x264-SPARKS.mkv");
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].value, "SPARKS");
    }

    #[test]
    fn test_group_no_extension() {
        let m = test_find("Movie.2024.1080p.BluRay.x264-YTS");
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].value, "YTS");
    }

    #[test]
    fn test_no_false_positive_codec() {
        // x264 is a Tier 2 token → rejected.
        let m = test_find("Movie-x264.mkv");
        assert!(m.is_empty(), "x264 should not be a release group");
    }

    #[test]
    fn test_group_with_at() {
        let m = test_find("Movie.BDRip.720p-HiS@SiLUHD.mkv");
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].value, "HiS@SiLUHD");
    }

    #[test]
    fn test_group_before_bracket_website() {
        let m = test_find("Movie.x264-FtS.[sharethefiles.com].mkv");
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].value, "FtS");
    }

    #[test]
    fn test_group_from_parent_dir() {
        let m = test_find("movies/Movie.DVDRip.XviD-DiAMOND/somefile.avi");
        assert!(m.iter().any(|x| x.value == "DiAMOND"));
    }

    #[test]
    fn test_group_with_crc() {
        let m = test_find("[SubGroup] Anime - 01 [1080p][DEADBEEF].mkv");
        assert!(m.is_empty() || m.iter().all(|x| !x.value.is_empty()));
    }

    #[test]
    fn test_fansub_not_group() {
        let m = test_find("XViD.Fansub");
        assert!(
            m.is_empty(),
            "Fansub should not be detected as release group"
        );
    }

    #[test]
    fn test_position_claimed_rejects_codec() {
        let resolved = vec![MatchSpan::new(6, 10, Property::VideoCodec, "H.264")];
        let m = test_find_with_resolved("Movie-x264.mkv", resolved);
        assert!(
            m.is_empty(),
            "x264 should be rejected (claimed by VideoCodec)"
        );
    }

    #[test]
    fn test_by_group_pattern() {
        let m = test_find("Some.Title.XViD-by.Artik[SEDG].avi");
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].value, "Artik[SEDG]");
    }
}
