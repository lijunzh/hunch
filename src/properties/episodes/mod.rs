//! Season / episode detection.
//!
//! Supports S01E02, 1x03, Season/Saison, Episode, 3/4-digit decomposition,
//! anime-style, path-based seasons, and Roman numeral seasons.
//!
//! ## Why this lives in Rust (not `src/rules/`)
//!
//! Sequential parsing with range expansion (S01E02-04 → [2, 3, 4]),
//! cross-pattern span deduplication, and anime-numbering edge cases.
//! Multiple regex variants emit different output meanings (season vs
//! episode vs both).
//!
//! The main `find_matches` orchestrates pattern groups in priority order:
//! 1. SxxExx family (structural: S01E02, S03-E01, etc.)
//! 2. NxN compact notation (1x03, 5x44x45)
//! 3. Season patterns (word-based, ranges, roman numerals, paths)
//! 4. Episode standalone (E01, "Episode 1", anime-style, versioned)
//! 5. Digit decomposition (101→S1E01)  ⚠️ HEURISTIC — see note below
//! 6. Post-processing (absolute episodes, week detection)
//!
//! ## Fragile heuristics
//!
//! Groups 1–2 are **structural patterns** — unambiguous, context-free.
//! Groups 3–4 are **vocabulary patterns** — keyword-driven, low risk.
//! Group 5 (digit decomposition) and parts of Group 4 (anime detection
//! via `filename.starts_with('[')`) are **fragile heuristics** that
//! guess based on position and format conventions. These should be
//! superseded by cross-file context when available (see
//! `pipeline/videos/invariance.rs`).
//! Until then, they run at low priority as last-resort fallbacks.

mod multilingual;
mod patterns;
#[cfg(test)]
mod tests;

use crate::matcher::span::{MatchSpan, Property, Source};
use crate::matcher::word_lists::{self, Words};
use log::trace;
use patterns::*;
use serde::Deserialize;
use std::sync::LazyLock;

/// Check that a THREE_DIGIT match is followed by a separator or end-of-string.
fn three_digit_trailing_ok(input: &str, end: usize) -> bool {
    end >= input.len() || matches!(input.as_bytes()[end], b'.' | b'-' | b'_' | b' ')
}

// ── Helpers ──

/// Match a simple season+episode pair from a regex with named groups `season` and `episode`.
fn match_season_episode(re: &Regex, input: &str, priority: i32, matches: &mut Vec<MatchSpan>) {
    for cap in re.captures_iter(input) {
        let full = cap.get(0).expect("group 0 always present");
        let season = parse_num(&cap, "season");
        let episode = parse_num(&cap, "episode");
        matches.push(
            MatchSpan::new(full.start(), full.end(), Property::Season, season)
                .with_priority(priority),
        );
        matches.push(
            MatchSpan::new(full.start(), full.end(), Property::Episode, episode)
                .with_priority(priority),
        );
    }
}

/// Match a season-only value from a regex with named group `season`.
fn match_season(re: &Regex, input: &str, priority: i32, matches: &mut Vec<MatchSpan>) {
    for cap in re.captures_iter(input) {
        let full = cap.get(0).expect("group 0 always present");
        let season = parse_num(&cap, "season");
        matches.push(
            MatchSpan::new(full.start(), full.end(), Property::Season, season)
                .with_priority(priority),
        );
    }
}

/// Match an episode-only value from a regex with named group `episode`.
fn match_episode(re: &Regex, input: &str, priority: i32, matches: &mut Vec<MatchSpan>) {
    for cap in re.captures_iter(input) {
        let full = cap.get(0).expect("group 0 always present");
        let episode = parse_num(&cap, "episode");
        matches.push(
            MatchSpan::new(full.start(), full.end(), Property::Episode, episode)
                .with_priority(priority),
        );
    }
}

/// The span of a marker without the character its `end` group matched.
fn marker_span(cap: &regex::Captures) -> std::ops::Range<usize> {
    let full = cap.get(0).expect("group 0 always present");
    full.start()..cap.name("end").map_or(full.end(), |end| end.start())
}

/// Whether a number after a dash or an `x` belongs to a tag or a year, and
/// can't end a run of episodes: `S01E05-1080`, `1x05-x264`.
fn is_tag_number(n: u32) -> bool {
    matches!(n, 264..=266 | 480 | 540 | 576 | 720 | 1080 | 1440 | 2160)
        || (1900..=2099).contains(&n)
}

/// A list of episodes without a last number that belongs to a tag:
/// `-E06-1080` → `-E06`.
fn without_tag_number(list: &str) -> &str {
    let number_start = list.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    let is_bare = list[..number_start].ends_with(['-', '+']);
    let number: u32 = list[number_start..].parse().unwrap_or(0);
    if is_bare && is_tag_number(number) {
        &list[..number_start - 1]
    } else {
        list
    }
}

/// Whether a match overlaps a date.
fn in_date(input: &str, span: &std::ops::Range<usize>) -> bool {
    let dates = crate::properties::date::find_matches(input);
    dates
        .iter()
        .any(|date| date.start < span.end && span.start < date.end)
}

/// Whether a match is a whole checksum: `[E52832E9]`.
fn is_checksum(input: &str, span: &std::ops::Range<usize>) -> bool {
    span.len() == 8
        && input[..span.start].ends_with(['[', '('])
        && input[span.end..].starts_with([']', ')'])
}

/// `Show - 05`. When several numbers follow a dash, the ones that stand alone
/// count: not the 100 in `Show - 100 Nights Walk - 05`.
fn match_anime_episode(input: &str, matches: &mut Vec<MatchSpan>) {
    let stands_alone = |cap: &regex::Captures| {
        cap.name("episode")
            .is_some_and(|number| STANDS_ALONE.is_match(&input[number.end()..]))
    };
    // `Season 1 - 4` is a run of seasons, `- 2049 (2017)` is part of a title,
    // and so is the number in `- 10 Years Later (2017)`: a number without a
    // leading zero, then words, then the year of a film.
    let in_season = |start: usize| {
        let mut seasons = matches.iter().filter(|m| m.property == Property::Season);
        seasons.any(|m| m.start <= start && start < m.end)
    };
    let is_title = |cap: &regex::Captures| {
        cap.name("episode").is_some_and(|number| {
            let n: u32 = number.as_str().parse().unwrap_or(0);
            let rest = &input[number.end()..];
            (1900..=2099).contains(&n)
                || SIZE_OR_RATE.is_match(&input[number.start()..])
                || in_season(number.start())
                || (!number.as_str().starts_with('0') && WORDS_THEN_YEAR.is_match(rest))
        })
    };
    let mut caps = ANIME_EPISODE.captures_iter(input);
    caps.retain(|cap| !is_title(cap));
    if caps.len() > 1 && caps.iter().any(stands_alone) {
        caps.retain(stands_alone);
    }
    for cap in caps {
        let full = cap.get(0).expect("group 0 always present");
        let episode = parse_num(&cap, "episode");
        matches.push(
            MatchSpan::new(full.start(), full.end(), Property::Episode, episode)
                .with_priority(crate::priority::KEYWORD),
        );
    }
}

/// `[Group] Show 05 [1080p]`, `[Group] Show (01-12) [1080p]`.
///
/// Only for names that start with a group. A single number needs a leading
/// zero, because titles end in numbers too: `[Group] Apollo 13 [1080p]`.
fn match_number_before_tags(re: &regex::Regex, input: &str, matches: &mut Vec<MatchSpan>) {
    let fn_start = crate::filename_start(input);
    let filename = &input[fn_start..];
    let Some(title_start) = filename.strip_prefix('[').and_then(|f| f.find(']')) else {
        return;
    };
    let offset = fn_start + title_start + 2;
    let Some(cap) = re.captures(&input[offset..]) else {
        return;
    };
    let first = cap.name("start").expect("start always present");
    let last = cap.name("end").unwrap_or(first);
    let start: u32 = first.as_str().parse().unwrap_or(0);
    let end: u32 = last.as_str().parse().unwrap_or(0);
    let is_run = end > start && !(1900..=2099).contains(&start);
    let is_padded = start == end && start > 0 && first.as_str().starts_with('0');
    if is_run || is_padded {
        let used = matches.len();
        matches.extend(episode_range(
            start,
            end,
            offset + first.start(),
            offset + last.end(),
            crate::priority::VOCABULARY,
            used,
        ));
    }
}

fn has_property(matches: &[MatchSpan], property: Property) -> bool {
    matches.iter().any(|m| m.property == property)
}

/// The lists in `src/words/seasons.toml`, which says what each is for.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Seasons {
    pub(crate) season: Words,
    season_in_front: Words,
    season_behind: Words,
    season_of: Words,
    episode_in_front: Words,
    episode_behind: Words,
    of: Words,
    other_parts: Words,
    units: Words,
}

pub(crate) static SEASONS: LazyLock<Seasons> =
    LazyLock::new(|| word_lists::load(include_str!("../../words/seasons.toml")));

/// Most matches the episode runs in one name may expand to.
///
/// Real runs reach a little over 1,000 (`E0001-E1200`). Without a limit, a few
/// dozen bytes such as `E1-9999E1-9999` cost seconds, because later steps
/// compare the matches with each other.
const MAX_EXPANDED_EPISODES: usize = 2_000;

/// The episodes from `start` to `end`, or only those two when the whole run
/// would take the name past [`MAX_EXPANDED_EPISODES`]. `used` is the number of
/// matches the name already has.
fn expand_run(start: u32, end: u32, used: usize) -> Vec<u32> {
    let len = end.saturating_sub(start) as usize + 1;
    if used + len <= MAX_EXPANDED_EPISODES {
        (start..=end).collect()
    } else {
        vec![start, end]
    }
}

/// Parse multi-episode suffixes like "-E05", "+E06", "E07".
///
/// `used` is the number of matches the name already has.
fn parse_multi_episodes(first_ep: u32, rest: &str, used: usize) -> Vec<u32> {
    let mut episodes = vec![first_ep];
    let mut last_ep = first_ep;
    let mut pending_range = false;
    let mut after_dash = false;

    // Each piece is one number, or the characters between two numbers.
    for piece in rest.split_inclusive(|c: char| !c.is_ascii_digit()) {
        let number = piece.trim_end_matches(|c: char| !c.is_ascii_digit());
        if !number.is_empty() {
            let n: u32 = number.parse().unwrap_or(0);
            // A bare year at the end is not a range endpoint.
            if after_dash && piece == number && last_ep < 1000 && (1920..=2029).contains(&n) {
                break;
            }
            if pending_range && n > last_ep {
                // The run's first episode is already in the list.
                let run = expand_run(last_ep, n, used + episodes.len());
                episodes.extend(&run[1..]);
            } else {
                episodes.push(n);
            }
            last_ep = n;
            pending_range = false;
        }
        after_dash = piece.ends_with('-');
        if after_dash {
            pending_range = true;
        }
    }
    episodes
}

fn episode_range(
    start: u32,
    end: u32,
    span_start: usize,
    span_end: usize,
    priority: i32,
    used: usize,
) -> Vec<MatchSpan> {
    expand_run(start, end, used)
        .into_iter()
        .map(|ep| {
            MatchSpan::new(span_start, span_end, Property::Episode, ep.to_string())
                .with_priority(priority)
        })
        .collect()
}

fn parse_num(cap: &regex::Captures, name: &str) -> String {
    cap.name(name)
        .map(|m| {
            let s = m.as_str();
            // Strip leading zeros for clean output.
            let n: u32 = s.parse().unwrap_or(0);
            n.to_string()
        })
        .unwrap_or_default()
}

fn roman_to_int(s: &str) -> Option<u32> {
    let upper = s.to_uppercase();
    let mut total = 0u32;
    let mut prev = 0u32;
    for c in upper.chars().rev() {
        let val = match c {
            'I' => 1,
            'V' => 5,
            'X' => 10,
            'L' => 50,
            'C' => 100,
            'D' => 500,
            'M' => 1000,
            _ => return None,
        };
        if val < prev {
            total -= val;
        } else {
            total += val;
        }
        prev = val;
    }
    if total == 0 { None } else { Some(total) }
}

// ── Main orchestrator ──────────────────────────────────────────────────

/// Scan for season/episode patterns (e.g., `S01E02`, `1x03`, `Ep 5`) and return matches.
pub fn find_matches(input: &str) -> Vec<MatchSpan> {
    let mut matches = Vec::new();

    // High confidence: structural markers (always run)
    try_sxxexx_family(input, &mut matches);

    // CJK fansub Latin-ordinal season+episode: `[4th - 01]` etc.
    // Runs early because it's an explicit structural marker (carries
    // BOTH season and episode), not a heuristic. Only runs if the
    // SxxExx family didn't already produce a match — SxxExx wins on
    // overlap (rare in practice; CJK fansubs rarely use both).
    if matches.is_empty() {
        try_nth_dash_episode(input, &mut matches);
    }

    // Medium-high: compact notation (only if no SxxExx found)
    if matches.is_empty() {
        try_nxn(input, &mut matches);
    }

    // Season patterns: word-based, ranges, roman, paths
    try_season_patterns(input, &mut matches, input.len());

    // Other languages and CJK: `Staffel 2`, `Folge 5`, `5-й сезон`,
    // `第二季`, `第3集`. Structural markers, so they run before the
    // standalone heuristics below.
    multilingual::find(input, &mut matches);
    add_closer_season(input, &mut matches);

    // Episode standalone: E01, "Episode 1", anime, versioned, Cap.NNN
    try_episode_standalone(input, &mut matches);

    // CJK fansub bracket episode: [Group][Title][01][1080P]...
    if !has_property(&matches, Property::Episode) {
        try_cjk_bracket_episode(input, &mut matches);
    }

    // CJK cumulative-episode marker: `[总第67]` → absolute_episode=67.
    // Runs unconditionally (independent of Episode detection) because
    // it produces AbsoluteEpisode, not Episode — the two coexist by
    // design (e.g. season 4 episode 1 = cumulative episode 67).
    try_cjk_cumulative_episode(input, &mut matches);

    // `Season 2/01.mp4`, `庆余年第二季/01.mp4`: a filename that is only a
    // number, under a folder that names the season, is the episode. So is the
    // number in `Season 2/03.Low.Tide.mkv`.
    let specials = specials_folder(input);
    if !has_property(&matches, Property::Episode) {
        if specials.is_some() || has_property(&matches, Property::Season) {
            try_bare_number_filename(input, &mut matches);
        }
        if !has_property(&matches, Property::Episode) {
            try_number_and_title(input, &mut matches);
        }
    }
    read_number_in_season_folder(input, &mut matches);
    read_pair_in_season_folder(input, &mut matches);

    // Low confidence: digit decomposition (only if nothing found)
    // Dated shows don't number their episodes that way: `2024.03.15.The.240.Boats`.
    if !has_property(&matches, Property::Season)
        && !has_property(&matches, Property::Episode)
        && crate::properties::date::find_matches(input).is_empty()
    {
        try_digit_decomposition(input, &mut matches);
    }

    // Post-processing
    detect_absolute_episodes(input, &mut matches);

    // `Show/Specials/02.mkv`: media servers keep specials as season 0. Without
    // an episode number the folder may as well hold a film's extras.
    // A named season wins, but a pack's season range does not name one.
    if let Some((start, end)) = specials
        && has_property(&matches, Property::Episode)
        && !has_own_season(input, start, &matches)
    {
        matches.push(
            MatchSpan::new(start, end, Property::Season, "0")
                .with_path_based()
                .with_priority(crate::priority::POSITIONAL),
        );
    }

    // Week detection
    for cap in WEEK.captures_iter(input) {
        let full = cap.get(0).expect("group 0 always present");
        let week = parse_num(&cap, "week");
        matches.push(
            MatchSpan::new(full.start(), full.end(), Property::Week, week)
                .with_priority(crate::priority::VOCABULARY),
        );
    }

    // A file whose own name gives no episode, inside a folder that names a pack's
    // range (`Show - 01 ~ 12/… - 02.mkv`, `Show S01E14-26/… - 15 - Fog.mkv`):
    // read the file's name on its own, so that its own number still counts and
    // the folder's numbers give way (see `filename_episode_beats_directory`).
    let fn_start = crate::filename_start(input);
    let mut dir_episodes: Vec<&str> = matches
        .iter()
        .filter(|m| m.property == Property::Episode && m.end <= fn_start)
        .map(|m| m.value.as_ref())
        .collect();
    dir_episodes.sort_unstable();
    dir_episodes.dedup();
    let own_episode = matches
        .iter()
        .any(|m| m.property == Property::Episode && m.start >= fn_start);
    if dir_episodes.len() > 1 && !own_episode && fn_start > 0 {
        for mut m in find_matches(&input[fn_start..]) {
            if m.property == Property::Episode {
                m.start += fn_start;
                m.end += fn_start;
                matches.push(m);
            }
        }
    }

    matches
}

// ── Group 1: SxxExx family ───────────────────────────────────────────

/// S01E02, S01E02-E05, S03-E01, S06xE01, S03-X01.
fn try_sxxexx_family(input: &str, matches: &mut Vec<MatchSpan>) {
    // S01E01-S01E21 full range (must come before SxxExx to win).
    for cap in SXXEXX_TO_SXXEXX.captures_iter(input) {
        let full = cap.get(0).expect("group 0 always present");
        let s1: u32 = parse_num(&cap, "s1").parse().unwrap_or(0);
        let s2: u32 = parse_num(&cap, "s2").parse().unwrap_or(0);
        let e1: u32 = parse_num(&cap, "e1").parse().unwrap_or(0);
        let e2: u32 = parse_num(&cap, "e2").parse().unwrap_or(0);
        if s1 == s2 && e2 >= e1 {
            matches.push(
                MatchSpan::new(full.start(), full.end(), Property::Season, s1.to_string())
                    .with_priority(crate::priority::STRUCTURAL),
            );
            let used = matches.len();
            matches.extend(episode_range(e1, e2, full.start(), full.end(), 5, used));
        }
    }

    // S01E02 (highest priority, with multi-episode support).
    for cap in SXXEXX.captures_iter(input) {
        let full = marker_span(&cap);
        let ep_rest = without_tag_number(cap.name("ep_rest").map_or("", |m| m.as_str()));
        let season: u32 = cap
            .name("season")
            .expect("season group always present")
            .as_str()
            .parse()
            .unwrap_or(0);
        let ep_start: u32 = cap
            .name("ep_start")
            .expect("ep_start group always present")
            .as_str()
            .parse()
            .unwrap_or(0);

        matches.push(
            MatchSpan::new(full.start, full.end, Property::Season, season.to_string())
                .with_priority(crate::priority::HEURISTIC),
        );

        if ep_rest.is_empty() {
            matches.push(
                MatchSpan::new(
                    full.start,
                    full.end,
                    Property::Episode,
                    ep_start.to_string(),
                )
                .with_priority(crate::priority::STRUCTURAL),
            );
        } else {
            for ep in &parse_multi_episodes(ep_start, ep_rest, matches.len()) {
                matches.push(
                    MatchSpan::new(full.start, full.end, Property::Episode, ep.to_string())
                        .with_priority(crate::priority::STRUCTURAL),
                );
            }
        }
    }

    // S03-E01 (dash separated).
    if matches.is_empty() {
        match_season_episode(
            &SXX_DASH_EXX,
            input,
            crate::priority::STRUCTURAL - 1,
            matches,
        );
    }
    // S06xE01.
    if matches.is_empty() {
        match_season_episode(&SXX_X_EXX, input, crate::priority::STRUCTURAL - 1, matches);
    }
    // S03-X01 for bonus.
    if matches.is_empty() {
        match_season_episode(
            &SXX_DASH_XXX,
            input,
            crate::priority::STRUCTURAL - 1,
            matches,
        );
    }
}

// ── Group 2: NxN compact notation ──────────────────────────────────

/// 1x03, 5x44x45, 4x05-06.
fn try_nxn(input: &str, matches: &mut Vec<MatchSpan>) {
    for cap in NXN.captures_iter(input) {
        let mut full = marker_span(&cap);
        let season: u32 = cap
            .name("season")
            .expect("season group always present")
            .as_str()
            .parse()
            .unwrap_or(0);
        let ep_start: u32 = cap
            .name("ep_start")
            .expect("ep_start group always present")
            .as_str()
            .parse()
            .unwrap_or(0);

        // `1998x1080` is a resolution, because a year has at most 366 episodes,
        // `2017x264` is a codec, and `2008x12.13` is a date.
        if season > 99 && (ep_start > 366 || is_tag_number(ep_start) || in_date(input, &full)) {
            continue;
        }

        // `2.0x2`, `5.1x2`: audio channels, and how many times.
        if full.len() == 3
            && CHANNELS_BEFORE
                .captures(&input[..full.start])
                .is_some_and(|c| {
                    matches!(
                        (&c["main"], season),
                        ("1" | "2" | "5", 0) | ("2" | "5" | "6" | "7", 1)
                    )
                })
        {
            continue;
        }

        let mut ep_end = cap.name("ep2").and_then(|m| m.as_str().parse::<u32>().ok());
        if ep_end.is_some_and(is_tag_number) {
            ep_end = None;
            // `-x264` is a tag of its own, which others need to see.
            let first_end = cap.name("ep_start").map_or(full.end, |m| m.end());
            if input[first_end..].starts_with(['-']) {
                full.end = first_end;
            }
        }

        matches.push(
            MatchSpan::new(full.start, full.end, Property::Season, season.to_string())
                .with_priority(crate::priority::PATTERN),
        );

        match ep_end {
            Some(end) if end > ep_start => {
                let used = matches.len();
                matches.extend(episode_range(ep_start, end, full.start, full.end, 3, used));
            }
            Some(end) => {
                matches.push(
                    MatchSpan::new(
                        full.start,
                        full.end,
                        Property::Episode,
                        ep_start.to_string(),
                    )
                    .with_priority(crate::priority::PATTERN),
                );
                matches.push(
                    MatchSpan::new(full.start, full.end, Property::Episode, end.to_string())
                        .with_priority(crate::priority::PATTERN),
                );
            }
            None => {
                matches.push(
                    MatchSpan::new(
                        full.start,
                        full.end,
                        Property::Episode,
                        ep_start.to_string(),
                    )
                    .with_priority(crate::priority::PATTERN),
                );
            }
        }
    }
}

// ── Group 3: Season patterns ───────────────────────────────────────

/// Start of the path component containing the innermost season marker.
pub(crate) fn closest_season_start(input: &str, matches: &[MatchSpan]) -> Option<usize> {
    let last = matches
        .iter()
        .filter(|m| m.property == Property::Season)
        .map(|m| m.start)
        .max()?;
    Some(crate::filename_start(&input[..last]))
}

/// A pack's range can win the pattern search before a closer season is read.
fn add_closer_season(input: &str, matches: &mut Vec<MatchSpan>) {
    let mut seasons = matches.iter().filter(|m| m.property == Property::Season);
    let Some(first) = seasons.next() else {
        return;
    };
    if seasons.all(|m| m.value == first.value) {
        return;
    }
    let Some(closest) = closest_season_start(input, matches) else {
        return;
    };
    // If the folder already identifies an episode, the filename needs
    // another episode marker, not merely a season, to override it.
    if matches.iter().any(|m| {
        m.property == Property::Episode && crate::filename_start(&input[..m.start]) == closest
    }) {
        return;
    }
    let mut end = input.len();
    for (offset, _) in input.rmatch_indices(['/', '\\']) {
        if offset < closest {
            break;
        }
        let mut seasons = Vec::new();
        let part = &input[offset..end];
        let lone_s_before = if end == input.len() && S_ONLY.captures(part).is_some() {
            filename_episode_start(input, matches).map_or(part.len(), |start| start - offset)
        } else {
            part.len()
        };
        try_season_patterns(part, &mut seasons, lone_s_before);
        if !seasons.is_empty() {
            for mut season in seasons {
                season.start += offset;
                season.end += offset;
                matches.push(season);
            }
            break;
        }
        end = offset + 1;
    }
}

/// A lone S7 behind an episode's number can belong to its title, not the season.
fn filename_episode_start(input: &str, matches: &[MatchSpan]) -> Option<usize> {
    let fn_start = crate::filename_start(input);
    let mut marked = matches.to_vec();
    try_episode_standalone(input, &mut marked);
    let explicit = marked
        .iter()
        .filter(|m| m.property == Property::Episode && m.start >= fn_start)
        .map(|m| m.start)
        .min();
    let numbered = episode_number(input).map(|number| number.start);
    // In a season folder, a two-digit number behind a name can count its episodes.
    let bare = NUMBER_AFTER_NAME
        .captures_iter(&input[fn_start..])
        .filter_map(|cap| cap.name("number"))
        .find(|number| {
            let range = fn_start + number.start()..fn_start + number.end();
            number.as_str().len() == 2
                && !in_date(input, &range)
                && !NO_EPISODE_NUMBER.is_match(&input[range.end..])
                && !is_measure(number.as_str(), &input[range.end..])
        })
        .map(|number| fn_start + number.start());
    explicit.into_iter().chain(numbered).chain(bare).min()
}

/// Season ranges, concatenated, word-based, roman, path-based.
fn try_season_patterns(input: &str, matches: &mut Vec<MatchSpan>, lone_s_before: usize) {
    // Multi-season S-prefixed patterns (must come before single season).
    if !has_property(matches, Property::Season) {
        try_s_prefix_ranges(input, matches);
    }

    // Word-based season patterns.
    if !has_property(matches, Property::Season) {
        try_season_words(input, matches);
    }

    // Season from path directory.
    if !has_property(matches, Property::Season) {
        for cap in SEASON_DIR.captures_iter(input) {
            let full = cap.get(0).expect("group 0 always present");
            let season = parse_num(&cap, "season");
            matches.push(
                MatchSpan::new(full.start(), full.end(), Property::Season, season)
                    .with_path_based()
                    .with_priority(crate::priority::POSITIONAL),
            );
        }
    }

    // `Show/Series 1/`. Behind a show, because `Series 7/` can be a film.
    if !has_property(matches, Property::Season)
        && let Some(number) = SERIES_DIR.captures(input).and_then(|c| c.name("season"))
        && let Ok(season) = number.as_str().parse::<u32>()
    {
        matches.push(
            MatchSpan::new(
                number.start(),
                number.end(),
                Property::Season,
                season.to_string(),
            )
            .with_path_based()
            .with_priority(crate::priority::POSITIONAL),
        );
    }

    // S01-only (without episode).
    if !has_property(matches, Property::Season) {
        for cap in S_ONLY.captures_iter(input) {
            let full = cap.get(0).expect("group 0 always present");
            if full.start() >= lone_s_before {
                break;
            }
            let rest = &input[full.end()..];
            let next_char = rest.as_bytes().first().copied();
            if matches!(next_char, Some(b'0'..=b'9')) {
                continue;
            }
            if let Some(c) = next_char
                && (c == b'E' || c == b'e' || c == b'x' || c == b'X')
                && rest.len() > 1
                && rest.as_bytes()[1].is_ascii_digit()
            {
                continue;
            }
            let season = parse_num(&cap, "season");
            matches.push(
                MatchSpan::new(full.start(), full.end(), Property::Season, season)
                    .with_priority(crate::priority::VOCABULARY),
            );
        }
    }
}

/// Whether this can be the name of a pack of episodes: no path, no file extension.
fn can_be_pack(input: &str) -> bool {
    crate::filename_start(input) == 0 && crate::tokenizer::split_extension(input).1.is_none()
}

/// S01-S10, S01-10, S01.to.S04, S01S02S03, S01-02-03, etc.
fn try_s_prefix_ranges(input: &str, matches: &mut Vec<MatchSpan>) {
    // S01-S10 range.
    if let Some(cap) = S_RANGE.captures(input) {
        let full = cap.get(0).expect("group 0 always present");
        let s1: u32 = parse_num(&cap, "s1").parse().unwrap_or(0);
        let s2: u32 = parse_num(&cap, "s2").parse().unwrap_or(0);
        for s in s1..=s2 {
            matches.push(
                MatchSpan::new(full.start(), full.end(), Property::Season, s.to_string())
                    .with_priority(crate::priority::VOCABULARY),
            );
        }
        return;
    }

    // S01.to.S04 range.
    if let Some(cap) = S_TO_S.captures(input) {
        let full = cap.get(0).expect("group 0 always present");
        let s1: u32 = parse_num(&cap, "s1").parse().unwrap_or(0);
        let s2: u32 = parse_num(&cap, "s2").parse().unwrap_or(0);
        for s in s1..=s2 {
            matches.push(
                MatchSpan::new(full.start(), full.end(), Property::Season, s.to_string())
                    .with_priority(crate::priority::VOCABULARY),
            );
        }
        return;
    }

    // S01-09 range in the name of a pack. In a file, `S01-05` can be an episode,
    // and in `S02-05.12.2019` the second number starts a date.
    if can_be_pack(input)
        && let Some(cap) = S_DASH_RANGE.captures(input)
        && let Some(second) = cap.name("s2")
        && let dates = crate::properties::date::find_matches(input)
        && !dates.iter().any(|date| date.start == second.start())
    {
        let span = marker_span(&cap);
        let s1: u32 = parse_num(&cap, "s1").parse().unwrap_or(0);
        let s2: u32 = parse_num(&cap, "s2").parse().unwrap_or(0);
        for s in s1..=s2 {
            matches.push(
                MatchSpan::new(span.start, span.end, Property::Season, s.to_string())
                    .with_priority(crate::priority::VOCABULARY),
            );
        }
        if s1 <= s2 {
            return;
        }
    }

    // S01S02S03 concatenated.
    static S_NUM_RE: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"(?i)S(\d{1,3})").unwrap());
    if let Some(cap) = S_CONCAT.captures(input) {
        let full = cap.get(0).expect("group 0 always present");
        let text = &input[full.start()..full.end()];
        for num_cap in S_NUM_RE.captures_iter(text) {
            if let Ok(s) = num_cap[1].parse::<u32>() {
                matches.push(
                    MatchSpan::new(full.start(), full.end(), Property::Season, s.to_string())
                        .with_priority(crate::priority::VOCABULARY),
                );
            }
        }
        return;
    }

    // S01-02-03 (S prefix + dash/space separated numbers).
    if let Some(cap) = S_MULTI_NUM.captures(input) {
        let full = cap.get(0).expect("group 0 always present");
        let seasons_str = cap.name("seasons").unwrap().as_str();
        let nums: Vec<u32> = seasons_str
            .split(|c: char| !c.is_ascii_digit())
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse().ok())
            .collect();
        for s in &nums {
            matches.push(
                MatchSpan::new(full.start(), full.end(), Property::Season, s.to_string())
                    .with_priority(crate::priority::VOCABULARY),
            );
        }
    }
}

/// "Season 1", "Saison VII", "Season 1-3", "Season 1&3", "Season 1.2.3~5", etc.
fn try_season_words(input: &str, matches: &mut Vec<MatchSpan>) {
    // Season 1 to 3, Saison 1~3 (word-based range).
    if let Some(cap) = SEASON_RANGE_WORD.captures(input) {
        let full = cap.get(0).expect("group 0 always present");
        let s1: u32 = parse_num(&cap, "s1").parse().unwrap_or(0);
        let s2: u32 = parse_num(&cap, "s2").parse().unwrap_or(0);
        if s2 > s1 {
            for s in s1..=s2 {
                matches.push(
                    MatchSpan::new(full.start(), full.end(), Property::Season, s.to_string())
                        .with_priority(crate::priority::VOCABULARY),
                );
            }
            return;
        }
    }

    // Season 1.3 and 5, Season 1.3&5.
    if let Some(cap) = SEASON_LIST_AND.captures(input) {
        let full = cap.get(0).expect("group 0 always present");
        let nums_str = cap.name("nums").unwrap().as_str();
        let last: u32 = parse_num(&cap, "last").parse().unwrap_or(0);
        let mut nums: Vec<u32> = nums_str
            .split(|c: char| !c.is_ascii_digit())
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse().ok())
            .collect();
        nums.push(last);
        for s in &nums {
            matches.push(
                MatchSpan::new(full.start(), full.end(), Property::Season, s.to_string())
                    .with_priority(crate::priority::VOCABULARY),
            );
        }
        return;
    }

    // Season 1.2.3~5 (discrete prefix + range end).
    if let Some(cap) = SEASON_MULTI_RANGE.captures(input) {
        let full = cap.get(0).expect("group 0 always present");
        let prefix_str = cap.name("prefix").unwrap().as_str();
        let end: u32 = parse_num(&cap, "end").parse().unwrap_or(0);
        let prefix_nums: Vec<u32> = prefix_str
            .split(|c: char| !c.is_ascii_digit())
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse().ok())
            .collect();
        for s in &prefix_nums {
            matches.push(
                MatchSpan::new(full.start(), full.end(), Property::Season, s.to_string())
                    .with_priority(crate::priority::VOCABULARY),
            );
        }
        if let Some(&last) = prefix_nums.last() {
            for s in (last + 1)..=end {
                matches.push(
                    MatchSpan::new(full.start(), full.end(), Property::Season, s.to_string())
                        .with_priority(crate::priority::VOCABULARY),
                );
            }
        }
        return;
    }

    // Season 1-3, Season 1&3, Season 1.3.4 (generic multi-season).
    if let Some(cap) = SEASON_MULTI.captures(input) {
        let full = cap.get(0).expect("group 0 always present");
        let seasons_str = cap.name("seasons").unwrap().as_str();
        let nums: Vec<u32> = seasons_str
            .split(|c: char| !c.is_ascii_digit())
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse().ok())
            .collect();
        // The separator between the last two numbers.
        let before_last = seasons_str.trim_end_matches(|c: char| c.is_ascii_digit());
        let last_sep = before_last
            .trim_end_matches(|c: char| !c.is_ascii_digit())
            .len();
        let last_sep_is_range = before_last[last_sep..].contains(['-', '~']);

        if last_sep_is_range && nums.len() >= 2 {
            let range_start = nums[nums.len() - 2];
            let range_end = nums[nums.len() - 1];
            for s in &nums[..nums.len() - 2] {
                matches.push(
                    MatchSpan::new(full.start(), full.end(), Property::Season, s.to_string())
                        .with_priority(crate::priority::VOCABULARY),
                );
            }
            if range_end > range_start {
                for s in range_start..=range_end {
                    matches.push(
                        MatchSpan::new(full.start(), full.end(), Property::Season, s.to_string())
                            .with_priority(crate::priority::VOCABULARY),
                    );
                }
            }
        } else {
            for s in &nums {
                matches.push(
                    MatchSpan::new(full.start(), full.end(), Property::Season, s.to_string())
                        .with_priority(crate::priority::VOCABULARY),
                );
            }
        }
        return;
    }

    // `2nd Season`, before the words that expect the number after them.
    match_season(&ORDINAL_SEASON, input, 2, matches);
    if has_property(matches, Property::Season) {
        return;
    }

    // Standalone: Season N, Saison N.
    match_season(&SEASON_ONLY, input, 2, matches);
    if has_property(matches, Property::Season) {
        return;
    }

    // Roman numeral: Season VII.
    for cap in SEASON_ROMAN.captures_iter(input) {
        let full = cap.get(0).expect("group 0 always present");
        let roman_str = cap
            .name("season")
            .expect("season group always present")
            .as_str();
        if let Some(num) = roman_to_int(roman_str) {
            matches.push(
                MatchSpan::new(full.start(), full.end(), Property::Season, num.to_string())
                    .with_priority(crate::priority::KEYWORD),
            );
        }
    }
}

// ── Group 4: Episode standalone ───────────────────────────────────

/// E01, "Episode 1", anime-style, versioned, Cap.NNN.
fn try_episode_standalone(input: &str, matches: &mut Vec<MatchSpan>) {
    // E01, Ep01, E02-E03.
    if !has_property(matches, Property::Episode) {
        for cap in EP_ONLY.captures_iter(input) {
            let full = marker_span(&cap);
            if is_checksum(input, &full) {
                continue;
            }
            let ep_start: u32 = parse_num(&cap, "ep_start").parse().unwrap_or(0);
            let ep_rest = cap.name("ep_rest").map(|m| m.as_str()).unwrap_or("");

            // Extend match end for space-separated zero-padded episodes:
            // E01 02 03 → episodes [1, 2, 3]
            let mut extended_end = full.end;
            let mut extra_eps: Vec<u32> = Vec::new();
            let remaining = &input[full.end..];
            let mut pos = 0;
            while pos < remaining.len() && remaining.as_bytes()[pos] == b' ' {
                let num_start = pos + 1;
                if num_start < remaining.len() && remaining.as_bytes()[num_start] == b'0' {
                    let num_end = remaining[num_start..]
                        .find(|c: char| !c.is_ascii_digit())
                        .map(|p| num_start + p)
                        .unwrap_or(remaining.len());
                    if num_end > num_start
                        && let Ok(n) = remaining[num_start..num_end].parse::<u32>()
                    {
                        extra_eps.push(n);
                        extended_end = full.end + num_end;
                        pos = num_end;
                        continue;
                    }
                }
                break;
            }

            // A lone E separated from a year-like number can end a movie
            // title (e.g. `Quiet E 2008`). Joined E2012, Ep 2012, explicit
            // versions, ranges and season context remain episode markers.
            let number = cap.name("ep_start").expect("episode group always present");
            let marker = &input[full.start..number.start()];
            if number.as_str().len() == 4
                && (1920..=2039).contains(&ep_start)
                && marker.trim_end().eq_ignore_ascii_case("e")
                && marker.len() > 1
                && full.end == number.end()
                && extra_eps.is_empty()
                && !has_property(matches, Property::Season)
            {
                continue;
            }

            if ep_rest.is_empty() && extra_eps.is_empty() {
                matches.push(
                    MatchSpan::new(
                        full.start,
                        full.end,
                        Property::Episode,
                        ep_start.to_string(),
                    )
                    .with_priority(crate::priority::KEYWORD),
                );
            } else if !extra_eps.is_empty() {
                // Space-separated zero-padded episodes: E01 02 03
                matches.push(
                    MatchSpan::new(
                        full.start,
                        extended_end,
                        Property::Episode,
                        ep_start.to_string(),
                    )
                    .with_priority(crate::priority::KEYWORD),
                );
                for ep in &extra_eps {
                    matches.push(
                        MatchSpan::new(full.start, extended_end, Property::Episode, ep.to_string())
                            .with_priority(crate::priority::KEYWORD),
                    );
                }
            } else {
                for ep in &parse_multi_episodes(ep_start, ep_rest, matches.len()) {
                    matches.push(
                        MatchSpan::new(full.start, full.end, Property::Episode, ep.to_string())
                            .with_priority(crate::priority::KEYWORD),
                    );
                }
            }
        }
    }

    // "Episode 1" / "Episodes 1-12".
    if !has_property(matches, Property::Episode) {
        for cap in EPISODE_WORD.captures_iter(input) {
            // `Episode 4 - 5.1` is one episode and a tag.
            let ep_end = cap
                .name("ep_end")
                .filter(|end| !SIZE_OR_RATE.is_match(&input[end.start()..]));
            let last = ep_end.or(cap.name("episode"));
            let full = cap.get(0).expect("group 0 always present").start()
                ..last.expect("episode always present").end();
            let ep_start: u32 = parse_num(&cap, "episode").parse().unwrap_or(0);
            // `10 Eps 2015` and `All Eps 2015` count nothing, and `eps1.4_low.tide` is a title.
            let is_digit = |c: char| c.is_ascii_digit();
            let (before, behind) = (&input[..full.start], &input[full.end..]);
            if input[full.clone()]
                .get(..3)
                .is_some_and(|word| word.eq_ignore_ascii_case("eps"))
                && (ep_start > 999
                    || before
                        .trim_end_matches([' ', '.', '_', '-'])
                        .ends_with(is_digit)
                    || behind
                        .strip_prefix('.')
                        .is_some_and(|b| b.starts_with(is_digit)))
            {
                continue;
            }
            // `The Quiet Episode 2012` is a film from 2012. With a season or
            // a range the number is an episode.
            if (1920..=2039).contains(&ep_start)
                && ep_end.is_none()
                && !has_property(matches, Property::Season)
            {
                continue;
            }
            if let Some(end) = ep_end.and_then(|m| m.as_str().parse::<u32>().ok()) {
                if end > ep_start {
                    let used = matches.len();
                    matches.extend(episode_range(ep_start, end, full.start, full.end, 2, used));
                }
            } else {
                matches.push(
                    MatchSpan::new(
                        full.start,
                        full.end,
                        Property::Episode,
                        ep_start.to_string(),
                    )
                    .with_priority(crate::priority::KEYWORD),
                );
            }
        }
    }

    // `1of4`, `1 of 4`.
    if !has_property(matches, Property::Episode)
        && let Some(cap) = EPISODE_OF.captures(input)
        && let (Some(episode), Some(count)) = (cap.name("episode"), cap.name("count"))
    {
        let number = |m: regex::Match| m.as_str().parse::<u32>().unwrap_or(0);
        let word = cap
            .name("word")
            .map_or(String::new(), |w| w.as_str().to_lowercase());
        let is_other_part = SEASONS.other_parts.has(&word);
        // `Film (2017) 1 of 2` is half of a film.
        let is_half_film =
            number(count) == 2 && !crate::properties::year::find_matches(input).is_empty();
        if !is_other_part
            && !is_half_film
            && number(count) > 1
            && (1..=number(count)).contains(&number(episode))
        {
            matches.push(
                MatchSpan::new(
                    episode.start(),
                    count.end(),
                    Property::Episode,
                    number(episode).to_string(),
                )
                .with_priority(crate::priority::KEYWORD),
            );
        }
    }

    // Anime-style range: `Show - 01-02`.
    if !has_property(matches, Property::Episode) {
        for cap in ANIME_RANGE.captures_iter(input) {
            let full = cap.get(0).expect("group 0 always present");
            let start: u32 = parse_num(&cap, "start").parse().unwrap_or(0);
            let end: u32 = parse_num(&cap, "end").parse().unwrap_or(0);
            // `24-7` goes down, and `1999-2003` is a span of years.
            if end <= start || (1900..=2099).contains(&start) {
                continue;
            }
            let used = matches.len();
            matches.extend(episode_range(
                start,
                end,
                full.start(),
                full.end(),
                crate::priority::VOCABULARY,
                used,
            ));
        }
    }

    // Anime-style: `Show - 03`.
    if !has_property(matches, Property::Episode) {
        match_number_before_tags(&SPACED_RUN_BEFORE_TAGS, input, matches);
    }
    if !has_property(matches, Property::Episode) {
        match_anime_episode(input, matches);
    }
    // Not the number in `.-.10.Years.Later.2017`, which is part of a title.
    let is_title = DOTTED_ANIME_EPISODE.captures(input).is_some_and(|cap| {
        let number = cap.name("episode").expect("episode always present");
        !number.as_str().starts_with('0') && WORDS_THEN_YEAR.is_match(&input[number.end()..])
    });
    if !is_title && !has_property(matches, Property::Episode) {
        match_episode(&DOTTED_ANIME_EPISODE, input, 1, matches);
    }
    if !has_property(matches, Property::Episode) {
        match_number_before_tags(&NUMBER_BEFORE_TAGS, input, matches);
    }

    // Bare episode after dots: `Show.05.Title`.
    // The day in `Show.2024.03.15.Guest` is not one, and `Movie.15` is a film. In
    // the name of a pack, an episode comes behind the season: not the 02 in
    // `Season.02.DVDRip`, nor the 19 in `Station.19.S02`.
    let is_misplaced = |start: usize| {
        let mut seasons = matches.iter().filter(|m| m.property == Property::Season);
        can_be_pack(input)
            && has_property(matches, Property::Season)
            && !seasons.any(|m| m.end <= start)
    };
    if !is_title
        && !has_property(matches, Property::Episode)
        && let Some(cap) = BARE_EPISODE.captures(input)
        && let full = cap.get(0).expect("group 0 always present")
        && !in_date(input, &full.range())
        && !is_misplaced(full.start())
        && (has_property(matches, Property::Season)
            || !input[..full.start()].to_lowercase().ends_with("movie"))
    {
        let episode = parse_num(&cap, "episode");
        matches.push(
            MatchSpan::new(full.start(), full.end(), Property::Episode, episode)
                .with_priority(crate::priority::HEURISTIC),
        );
    }

    // Versioned episode: `Show.07v4`.
    if !has_property(matches, Property::Episode)
        && let Some(cap) = VERSIONED_EPISODE.captures(input)
    {
        let full = cap.get(0).expect("group 0 always present");
        let episode = parse_num(&cap, "episode");
        matches.push(
            MatchSpan::new(full.start(), full.end(), Property::Episode, episode)
                .with_priority(crate::priority::VOCABULARY),
        );
    }

    // Leading episode: `01 - Ep Name`, or a padded number with no dash.
    let has_season = has_property(matches, Property::Season);
    let is_film = !has_season && numbered_film(input).is_some();
    if !has_property(matches, Property::Episode) && !is_film {
        let fn_start = crate::filename_start(input);
        let filename = &input[fn_start..];
        let episode = LEADING_EPISODE
            .captures(filename)
            .and_then(|cap| cap.name("episode"))
            .or_else(|| {
                LEADING_PADDED_EPISODE
                    .captures(filename)
                    .and_then(|cap| cap.name("episode"))
                    .filter(|number| {
                        let rest = &filename[number.end()..];
                        has_season
                            || (!WORDS_THEN_YEAR.is_match(rest)
                                && !crate::properties::year::find_matches(rest)
                                    .iter()
                                    .any(|year| rest[..year.start].contains(char::is_alphabetic)))
                    })
            });
        if let Some(ep_match) = episode {
            let ep_num: u32 = ep_match.as_str().parse().unwrap_or(0);
            if (1..=999).contains(&ep_num) {
                let abs_start = fn_start + ep_match.start();
                let abs_end = fn_start + ep_match.end();
                matches.push(
                    MatchSpan::new(abs_start, abs_end, Property::Episode, ep_num.to_string())
                        .with_priority(crate::priority::DEFAULT),
                );
            }
        }
    }

    // Spanish Cap.NNN: [Cap.102] → S1E02.
    if !has_property(matches, Property::Episode) {
        for cap in CAP_PATTERN.captures_iter(input) {
            let full = cap.get(0).expect("group 0 always present");
            let num1: u32 = cap.name("num1").unwrap().as_str().parse().unwrap_or(0);
            if num1 == 0 {
                continue;
            }
            let ep1 = num1 % 100;
            if ep1 == 0 {
                continue;
            }

            if let Some(num2_match) = cap.name("num2") {
                let num2: u32 = num2_match.as_str().parse().unwrap_or(0);
                let ep2 = num2 % 100;
                if ep2 > ep1 {
                    let used = matches.len();
                    matches.extend(episode_range(ep1, ep2, full.start(), full.end(), 3, used));
                } else {
                    matches.push(
                        MatchSpan::new(
                            full.start(),
                            full.end(),
                            Property::Episode,
                            ep1.to_string(),
                        )
                        .with_priority(crate::priority::PATTERN),
                    );
                }
            } else {
                matches.push(
                    MatchSpan::new(full.start(), full.end(), Property::Episode, ep1.to_string())
                        .with_priority(crate::priority::PATTERN),
                );
            }
        }
    }
}

// ── Group 4b: CJK fansub bracket episode ────────────────────────────

/// Fansub: `[Group][Title][01][1080P]`, `[Group] Title [01] [1080P]`.
/// Detects 1-3 digit numbers, or ranges of them, in brackets of their own.
fn try_cjk_bracket_episode(input: &str, matches: &mut Vec<MatchSpan>) {
    let fn_start = crate::filename_start(input);
    let filename = &input[fn_start..];

    // Only apply to filenames starting with `[` (CJK fansub style).
    if !filename.starts_with('[') {
        return;
    }

    for cap in BRACKET_EPISODE.captures_iter(filename) {
        let Some(first) = cap.name("episode") else {
            continue;
        };
        let last = cap.name("end").unwrap_or(first);
        let start: u32 = first.as_str().parse().unwrap_or(0);
        let end: u32 = last.as_str().parse().unwrap_or(0);
        // Skip `[0]`, `[24-7]`, and values that look like resolutions.
        if start == 0 || end < start || matches!(start, 480 | 720) {
            continue;
        }
        let used = matches.len();
        matches.extend(episode_range(
            start,
            end,
            fn_start + first.start(),
            fn_start + last.end(),
            crate::priority::VOCABULARY,
            used,
        ));
    }
}

// (Group 4c, CJK ordinal markers `第N話`/`第N集`, moved to multilingual.rs.)

// ── Group 4d: CJK fansub Latin-ordinal season+episode ─────────────

/// CJK fansub Latin-ordinal season+episode: `[4th - 01]`, `[2nd - 12]`,
/// `[4th - 01v2]`. Common in Chinese fansub releases that bracket the
/// English ordinal season label alongside the episode number.
///
/// Both season and episode are emitted at structural priority — this
/// is an explicit marker, not a heuristic.
///
/// Examples:
/// - `[晚街与灯][Re Zero ...][4th - 01][总第67]...mkv` → season=4, episode=1
/// - `[Group][Title][2nd - 12v2][...]` → season=2, episode=12
fn try_nth_dash_episode(input: &str, matches: &mut Vec<MatchSpan>) {
    for cap in NTH_DASH_EPISODE.captures_iter(input) {
        let full = cap.get(0).expect("group 0 always present");
        let season = parse_num(&cap, "season");
        let episode = parse_num(&cap, "episode");
        matches.push(
            MatchSpan::new(full.start(), full.end(), Property::Season, season)
                .with_priority(crate::priority::STRUCTURAL),
        );
        matches.push(
            MatchSpan::new(full.start(), full.end(), Property::Episode, episode)
                .with_priority(crate::priority::STRUCTURAL),
        );
    }
}

// ── Group 4e: CJK cumulative-episode marker ───────────────────

/// CJK cumulative-episode marker: `[总第67]` → absolute_episode=67.
///
/// `总第` literally means "cumulative episode" in Chinese. This is a
/// common Chinese fansub convention for tagging the absolute episode
/// number of a multi-season series alongside the per-season number
/// (e.g. season 4 episode 1 = cumulative episode 67).
///
/// Emits [`Property::AbsoluteEpisode`] independently of regular Episode
/// detection — the two are designed to coexist.
fn try_cjk_cumulative_episode(input: &str, matches: &mut Vec<MatchSpan>) {
    for cap in CJK_CUMULATIVE_EPISODE.captures_iter(input) {
        let full = cap.get(0).expect("group 0 always present");
        let abs_ep = parse_num(&cap, "absolute_episode");
        matches.push(MatchSpan::new(
            full.start(),
            full.end(),
            Property::AbsoluteEpisode,
            abs_ep,
        ));
    }
}

// ── Group 5: Digit decomposition (⚠️ HEURISTIC) ────────────────────

/// 3/4-digit decomposition: 101→S1E01, 2401→S24E01.
///
/// ⚠️ **Fragile heuristic** — this guesses season/episode
/// from bare numbers using digit splitting. It's a last-resort fallback
/// that only runs when no structural patterns (SxxExx, NxN) matched.
///
/// The `is_anime_style` check (`filename.starts_with('[')`) is also
/// fragile — it assumes bracket-prefixed filenames are anime.
///
/// **Principled fix:** Use cross-file context (`pipeline/videos/invariance.rs`) to
/// detect episode numbering patterns across siblings instead of guessing
/// from digit positions in a single filename.
fn try_digit_decomposition(input: &str, matches: &mut Vec<MatchSpan>) {
    let fn_start = crate::filename_start(input);
    let filename = &input[fn_start..];
    // ⚠️ Fragile: assumes bracket-prefix = anime. Should use context instead.
    let is_anime_style = filename.starts_with('[') || filename.contains('_');

    for cap in THREE_DIGIT.captures_iter(input) {
        let num_m = cap.name("num").unwrap();
        if num_m.start() < fn_start + 5 || !three_digit_trailing_ok(input, num_m.end()) {
            continue;
        }
        let num_str = num_m.as_str();
        let num: u32 = num_str.parse().unwrap_or(0);
        if num == 0 {
            continue;
        }
        // Skip year-like and codec-related numbers. Those up to 2099 are in
        // titles (`Night.Ferry.2049`); a season 20 has no 40 episodes. But a show
        // that counts through can (`[Group] Show - 2049`).
        let counts_through = is_anime_style && input[..num_m.start()].trim_end().ends_with('-');
        let last_year = if counts_through { 2039 } else { 2099 };
        if num_str.len() == 4 && (1920..=last_year).contains(&num) {
            continue;
        }
        if crate::CODEC_NUMBERS.contains(&num) {
            continue;
        }
        // The height in `1920 x 1080`.
        if matches!(num, 1080 | 2160) {
            continue;
        }
        if is_in_folder_title(input, num_m.end()) {
            continue;
        }
        // `es-419` is Latin American Spanish.
        if input[..num_m.start()].to_lowercase().ends_with("es-") {
            continue;
        }

        if is_anime_style {
            // Anime: emit as absolute episode (no season decomposition).
            trace!(
                "[HEURISTIC] digit decomposition: {} → Episode={} (anime-style)",
                num, num
            );
            matches.push(
                MatchSpan::new(
                    num_m.start(),
                    num_m.end(),
                    Property::Episode,
                    num.to_string(),
                )
                .with_priority(crate::priority::DEFAULT)
                .with_source(Source::Heuristic),
            );
            break;
        } else {
            // Scene: decompose e.g. 501 → S5E01.
            let (season, episode) = (num / 100, num % 100);
            if season == 0 || episode == 0 || season > 30 || episode > 99 {
                continue;
            }
            trace!(
                "[HEURISTIC] digit decomposition: {} → S{:02}E{:02}",
                num, season, episode
            );
            matches.push(
                MatchSpan::new(
                    num_m.start(),
                    num_m.end(),
                    Property::Season,
                    season.to_string(),
                )
                .with_priority(crate::priority::DEFAULT)
                .with_source(Source::Heuristic),
            );
            matches.push(
                MatchSpan::new(
                    num_m.start(),
                    num_m.end(),
                    Property::Episode,
                    episode.to_string(),
                )
                .with_priority(crate::priority::DEFAULT)
                .with_source(Source::Heuristic),
            );
            break;
        }
    }
}

// ── Group 6: Post-processing ──────────────────────────────────────

/// Detect absolute episode numbers when both S/E markers and standalone
/// number ranges coexist.
fn detect_absolute_episodes(input: &str, matches: &mut Vec<MatchSpan>) {
    // A season and episode guessed from digits (`2049` as S20E49) say nothing
    // about the other numbers in the name.
    let is_marked = |property| {
        matches
            .iter()
            .any(|m| m.property == property && m.source != Source::Heuristic)
    };
    if !is_marked(Property::Season) || !is_marked(Property::Episode) {
        return;
    }

    let max_episode: u32 = matches
        .iter()
        .filter(|m| m.property == Property::Episode)
        .filter_map(|m| m.value.parse::<u32>().ok())
        .max()
        .unwrap_or(0);

    let se_spans: Vec<(usize, usize)> = matches
        .iter()
        .filter(|m| m.property == Property::Season || m.property == Property::Episode)
        .map(|m| (m.start, m.end))
        .collect();
    let in_se_span = |pos: usize| -> bool { se_spans.iter().any(|(s, e)| pos >= *s && pos < *e) };

    let first_se_start = se_spans.iter().map(|(s, _)| *s).min().unwrap_or(usize::MAX);
    let fn_start = crate::filename_start(input);
    let bytes = input.as_bytes();

    static NUM_RANGE: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"(?P<start>\d{2,4})(?:-(?P<end>\d{2,4}))?").unwrap());

    // The 205 in `Room 205/Season 2/Room 205 201.mkv` is the show's.
    let show = number_after_show(input).map_or(0..0, |number| fn_start..number.start);

    for cap in NUM_RANGE.captures_iter(input) {
        let start_m = cap.name("start").unwrap();
        if show.contains(&start_m.start()) {
            continue;
        }
        let num_start: u32 = match start_m.as_str().parse() {
            Ok(n) if n > 0 => n,
            _ => continue,
        };

        if start_m.start() > 0
            && !matches!(
                bytes[start_m.start() - 1],
                b'.' | b'-' | b'_' | b' ' | b'(' | b'['
            )
        {
            continue;
        }

        let range_end_pos = cap.name("end").map(|m| m.end()).unwrap_or(start_m.end());
        if range_end_pos < bytes.len()
            && !matches!(
                bytes[range_end_pos],
                b'.' | b'-' | b'_' | b' ' | b')' | b']'
            )
        {
            continue;
        }

        if in_se_span(start_m.start()) {
            continue;
        }
        if start_m.start() < fn_start + 3 {
            continue;
        }
        if start_m.start() < first_se_start {
            continue;
        }
        if (1920..=2039).contains(&num_start) || num_start == 264 || num_start == 265 {
            continue;
        }
        if num_start <= max_episode || num_start < 100 {
            continue;
        }

        let full_start = start_m.start();
        matches.push(MatchSpan::new(
            full_start,
            range_end_pos,
            Property::AbsoluteEpisode,
            num_start.to_string(),
        ));

        if let Some(end_m) = cap.name("end")
            && let Ok(num_end) = end_m.as_str().parse::<u32>()
            && num_end > num_start
            && num_end - num_start < 50
        {
            for n in (num_start + 1)..=num_end {
                matches.push(MatchSpan::new(
                    full_start,
                    range_end_pos,
                    Property::AbsoluteEpisode,
                    n.to_string(),
                ));
            }
        }
    }
}

/// A filename whose stem is just a 1-3 digit number (`01.mp4`).
fn try_bare_number_filename(input: &str, matches: &mut Vec<MatchSpan>) {
    let fn_start = crate::filename_start(input);
    if fn_start == 0 {
        return; // No folder, so nothing says this number is an episode.
    }
    // `24.Redemption` has no extension.
    let (stem, _) = crate::tokenizer::split_extension(&input[fn_start..]);
    let stem_len = stem.len();
    if stem.is_empty() || stem.len() > 3 || !stem.bytes().all(|b| b.is_ascii_digit()) {
        return;
    }
    if let Ok(n) = stem.parse::<u32>()
        && n > 0
    {
        matches.push(
            MatchSpan::new(
                fn_start,
                fn_start + stem_len,
                Property::Episode,
                n.to_string(),
            )
            .with_priority(crate::priority::HEURISTIC),
        );
    }
}

/// Where the title starts in a numbered film of a collection,
/// `Harbor Collection/01 - Night Ferry (2017).mkv`.
///
/// Only with the year in brackets, which episodes rarely have, and not in a
/// show's folders (`tv/`, `Season 1/`).
pub(crate) fn numbered_film(input: &str) -> Option<usize> {
    let fn_start = crate::filename_start(input);
    let title = NUMBERED_FILM.captures(&input[fn_start..])?.name("title")?;
    (!crate::properties::title::path_hints_episode(input)).then_some(fn_start + title.start())
}

/// The folder the file is in, as a byte range without its slashes.
fn parent_folder(input: &str) -> Option<(usize, usize)> {
    let end = crate::filename_start(input).checked_sub(1)?;
    Some((crate::filename_start(&input[..end]), end))
}

/// Whether a number measures something: `90 min`, `25 fps`, `23.976`.
pub(crate) fn is_measure(number: &str, behind: &str) -> bool {
    let rest = behind.trim_start_matches([' ', '.', '_', '-']);
    let word = rest.split(|c: char| !c.is_alphanumeric()).next();
    let is_unit = word.is_some_and(|word| SEASONS.units.has(&word.to_lowercase()));
    is_unit || (matches!(number, "23" | "29" | "59") && rest.starts_with('9'))
}

/// `Part 3 of 7`: a film comes in two parts, a series in more. Only if no other number
/// counts.
pub(crate) fn part_of_series(input: &str) -> Option<MatchSpan> {
    let number = |m: regex::Match| m.as_str().parse::<u32>().unwrap_or(0);
    let cap = EPISODE_OF.captures(input)?;
    let (word, part, count) = (cap.name("word")?, cap.name("episode")?, cap.name("count")?);
    let is_part = ["part", "pt"]
        .iter()
        .any(|p| word.as_str().eq_ignore_ascii_case(p));
    let counts = number(count) > 2 && (1..=number(count)).contains(&number(part));
    (is_part && counts).then(|| {
        let part_of = number(part).to_string();
        MatchSpan::new(part.start(), count.end(), Property::Episode, part_of)
            .with_priority(crate::priority::KEYWORD)
    })
}

/// The words of a name in lowercase.
pub(crate) fn words(name: &str) -> Vec<String> {
    name.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// The words of the title of the file's folder, if the folder has a year in
/// brackets behind it: `Room 237 (2012)/`.
fn title_of_folder(input: &str) -> Option<Vec<String>> {
    let (start, end) = parent_folder(input)?;
    let title = TITLE_AND_YEAR.captures(&input[start..end])?.name("title")?;
    Some(words(title.as_str()))
}

/// Whether a file's title is the one of its folder, which has a year, too.
pub(crate) fn is_title_of_folder(input: &str, title: &str) -> bool {
    title_of_folder(input).is_some_and(|folder| folder == words(title))
}

/// Whether the number that ends at `end` is in the title of the file's folder:
/// the 237 in `Room 237 (2012)/Room 237.mkv`. In `Dark Harbor 101-113 (2012)/`
/// the numbers are the episodes.
fn is_in_folder_title(input: &str, end: usize) -> bool {
    let is_number = |word: &String| word.bytes().all(|b| b.is_ascii_digit());
    title_of_folder(input).is_some_and(|folder| {
        let name = words(&input[crate::filename_start(input)..end]);
        folder.starts_with(&name) && !folder.get(name.len()).is_some_and(is_number)
    })
}

/// The file's folder, if it is called `Specials` or `Special`.
pub(crate) fn specials_folder(input: &str) -> Option<(usize, usize)> {
    parent_folder(input).filter(|&(start, end)| {
        let name = &input[start..end];
        name.eq_ignore_ascii_case("specials") || name.eq_ignore_ascii_case("special")
    })
}

/// An explicit filename season or a single season named by a folder.
fn has_own_season(input: &str, folder_start: usize, matches: &[MatchSpan]) -> bool {
    let Some(closest) = closest_season_start(input, matches) else {
        return false;
    };
    let mut seasons = matches
        .iter()
        .filter(|m| m.property == Property::Season && m.start >= closest);
    closest >= folder_start
        || seasons
            .next()
            .is_some_and(|first| seasons.all(|m| m.value == first.value))
}

/// Whether one of the folders starts with this number, like the show "24".
fn names_the_show(folders: &str, number: &str) -> bool {
    folders.split(['/', '\\']).any(|folder| {
        let digits = folder.len()
            - folder
                .trim_start_matches(|c: char| c.is_ascii_digit())
                .len();
        &folder[..digits] == number
    })
}

/// The number that a file name consists of or starts with, as a byte range:
/// `205.mkv`, `205 - Low Tide.mkv`.
pub(crate) fn leading_number(input: &str) -> Option<std::ops::Range<usize>> {
    let fn_start = crate::filename_start(input);
    let number = LEADING_NUMBER
        .captures(&input[fn_start..])?
        .name("number")?;
    Some(fn_start..fn_start + number.end())
}

/// The number behind the show's name, as in `Dark Harbor/Season 2/Dark Harbor
/// 205.mkv`. The name has to be a folder's, so that `Room 205.mkv` can be an
/// episode's title.
fn number_after_show(input: &str) -> Option<std::ops::Range<usize>> {
    digits_after_show(input).filter(|number| {
        let is_codec = |n: u32| crate::CODEC_NUMBERS.contains(&n);
        !input[number.clone()].parse().is_ok_and(is_codec)
            && !NO_EPISODE_NUMBER.is_match(&input[number.end..])
    })
}

fn digits_after_show(input: &str) -> Option<std::ops::Range<usize>> {
    let fn_start = crate::filename_start(input);
    let name = &input[fn_start..];
    // `Dark Harbor (2015)` is the same show as `Dark Harbor`.
    let show_name = |name: &str| letters(&FOLDER_DETAILS.replace(name, ""));
    let shows: Vec<String> = input[..fn_start]
        .split(['/', '\\'])
        .map(show_name)
        .filter(|show| !show.is_empty())
        .collect();
    // One after the other, because two numbers can share the space between them.
    let next = |from: usize| NUMBER_AFTER_NAME.captures_at(name, from)?.name("number");
    std::iter::successors(next(0), |number| next(number.end()))
        .find(|number| shows.contains(&show_name(&name[..number.start()])))
        .map(|number| fn_start + number.start()..fn_start + number.end())
}

/// The number that counts the episodes in a season folder: `205.mkv`,
/// `205 - Low Tide.mkv`, `Dark Harbor 205.mkv`.
pub(crate) fn episode_number(input: &str) -> Option<std::ops::Range<usize>> {
    leading_number(input).or_else(|| number_after_show(input))
}

/// A name without its separators and case, to compare two spellings of it.
pub(crate) fn letters(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// A number with three or four digits, or one behind the show's name, directly
/// in a season folder.
///
/// If it starts with the season, two digits for the episode follow:
/// `Season 2/205.mkv`, `Season 10/1005 - Low Tide.mkv`. If not, the show counts
/// its episodes through: `Season 2/112.mkv`, `Season 1/1005.mkv`.
///
/// `Season 1/101.mkv` stays 101 here: many shows, anime above all, count on in
/// one season for years. The other files in the folder can tell, for season 1
/// and the others (see `classify_season_number`).
fn read_number_in_season_folder(input: &str, matches: &mut Vec<MatchSpan>) {
    let Some((folder_start, folder_end)) = parent_folder(input) else {
        return;
    };
    // `05.mkv` and `05 - Low Tide.mkv` are read by now.
    let is_new =
        |number: &std::ops::Range<usize>| number.len() >= 3 || number.start > folder_end + 1;
    let Some(number) = episode_number(input).filter(is_new) else {
        return;
    };
    let Ok(value) = input[number.clone()].parse::<u32>() else {
        return;
    };
    let (season, episode) = (value / 100, value % 100);
    let folder_seasons: Vec<u32> = matches
        .iter()
        .filter(|m| {
            m.property == Property::Season && m.start >= folder_start && m.start < folder_end
        })
        .filter_map(|m| m.value.parse().ok())
        .collect();
    let starts_with_season = episode != 0 && folder_seasons.iter().all(|&s| s == season);
    let is_marked_elsewhere = matches.iter().any(|m| {
        m.property == Property::Episode && (m.end <= number.start || number.end <= m.start)
    });
    if folder_seasons.is_empty()
        || value == 0
        || is_marked_elsewhere
        || names_the_show(&input[..folder_end], &input[number.clone()])
    {
        return;
    }
    let episode = if starts_with_season && season != 1 {
        episode
    } else if (1920..=2039).contains(&value) {
        return; // A year.
    } else {
        value
    };
    // `205v2` ends after the version.
    let end = matches
        .iter()
        .filter(|m| m.property == Property::Episode)
        .map(|m| m.end)
        .fold(number.end, usize::max);
    matches.retain(|m| m.property != Property::Episode);
    // Above the year that `Season 20/2005.mkv` would be otherwise.
    matches.push(
        MatchSpan::new(number.start, end, Property::Episode, episode.to_string())
            .with_priority(crate::priority::DEFAULT),
    );
}

/// The first and last episode of a file with a few of them, and where they are:
/// `205-206.mkv`, `Dark Harbor 05-06.mkv`. Not `12-25.mkv`.
pub(crate) fn episode_pair(input: &str) -> Option<(u32, u32, std::ops::Range<usize>)> {
    let fn_start = crate::filename_start(input);
    let read_at = |start: usize| {
        let cap = EPISODE_PAIR.captures(&input[start..])?;
        let (first, last) = (cap.name("first")?, cap.name("last")?);
        let (a, b) = (first.as_str().parse().ok()?, last.as_str().parse().ok()?);
        let is_run = first.len() == last.len() && a > 0 && a < b && b - a <= 3;
        is_run.then_some((a, b, start..start + last.end()))
    };
    read_at(fn_start).or_else(|| read_at(digits_after_show(input)?.start))
}

/// Two episodes in one file, directly in a season folder. They follow the rules
/// of a single number: `Season 2/205-206.mkv` has episodes 5 and 6.
fn read_pair_in_season_folder(input: &str, matches: &mut Vec<MatchSpan>) {
    let Some((folder_start, folder_end)) = parent_folder(input) else {
        return;
    };
    let Some((first, last, span)) = episode_pair(input) else {
        return;
    };
    let folder_seasons: Vec<u32> = matches
        .iter()
        .filter(|m| {
            m.property == Property::Season && m.start >= folder_start && m.start < folder_end
        })
        .filter_map(|m| m.value.parse().ok())
        .collect();
    let is_marked_elsewhere = matches
        .iter()
        .any(|m| m.property == Property::Episode && (m.end <= span.start || span.end <= m.start));
    let is_years = (1920..=2039).contains(&first);
    if folder_seasons.is_empty() || is_marked_elsewhere || is_years {
        return;
    }
    let season = first / 100;
    let is_split = season > 1
        && first % 100 != 0
        && last / 100 == season
        && folder_seasons.iter().all(|&s| s == season);
    let offset = if is_split { season * 100 } else { 0 };
    matches.retain(|m| m.property != Property::Episode);
    matches.extend((first..=last).map(|n| {
        MatchSpan::new(
            span.start,
            span.end,
            Property::Episode,
            (n - offset).to_string(),
        )
        .with_priority(crate::priority::DEFAULT)
    }));
}

/// `Season 2/03.Low.Tide.mkv`: a number and a title, directly in the folder
/// that names the season (or in `Specials`).
///
/// Not when a folder's name starts with the same number: `24.Redemption.mkv`
/// in `24/Season 2/` belongs to a show called "24".
fn try_number_and_title(input: &str, matches: &mut Vec<MatchSpan>) {
    let Some((folder_start, folder_end)) = parent_folder(input) else {
        return;
    };
    let in_season_folder = specials_folder(input).is_some()
        || matches.iter().any(|m| {
            m.property == Property::Season && m.start >= folder_start && m.start < folder_end
        });
    let fn_start = folder_end + 1;
    let Some(number) = NUMBER_AND_TITLE
        .captures(&input[fn_start..])
        .and_then(|cap| cap.name("episode"))
        .filter(|_| in_season_folder)
    else {
        return;
    };
    if let Ok(n) = number.as_str().parse::<u32>()
        && n > 0
        && !names_the_show(&input[..folder_end], number.as_str())
    {
        matches.push(
            MatchSpan::new(
                fn_start,
                fn_start + number.end(),
                Property::Episode,
                n.to_string(),
            )
            .with_priority(crate::priority::HEURISTIC),
        );
    }
}
