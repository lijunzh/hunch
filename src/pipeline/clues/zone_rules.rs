//! Rules that settle what a clue means from what is around it: `Complete` behind a season, an
//! episode in both the file's name and a folder's, tags next to the release group. And the small
//! questions about a title's edges that several readers ask.

use log::trace;
use std::sync::LazyLock;

use crate::matcher::span::{MatchSpan, Property};
use crate::tokenizer::TokenStream;
use crate::zone_map::ZoneMap;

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

/// Where the text after leading `[Group]` brackets starts.
pub(crate) fn after_groups(input: &str, start: usize) -> usize {
    let mut rest = &input[start..];
    while let Some((_, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
        rest = after.trim_start_matches([' ', '.', '_', '-']);
    }
    input.len() - rest.len()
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
        // The folder's episode spans stay, with the file's numbers, so that the
        // folder's title still ends in front of them (`Dark Harbor Ep 15-21/16 - Fog.mkv`).
        // A season in the folder stays only when the file's own name has none
        // (`Dark Harbor S01E14-26/… - 15 - Fog.mkv` is season 1, episode 15).
        let own_episode: Option<String> = file_values.first().map(|v| (*v).to_string());
        let file_has_season = matches
            .iter()
            .any(|m| m.property == Property::Season && m.start >= fn_start);
        matches.retain_mut(|m| {
            if !is_ep(m) || !in_episode_dir(m) {
                return true;
            }
            match (m.property, own_episode.as_deref()) {
                (Property::Episode, Some(value)) => {
                    value.clone_into(&mut m.value);
                    true
                }
                (Property::Season, _) => !file_has_season,
                _ => false,
            }
        });
        trace!("zone rules: filename's episode wins over the folder's");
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
