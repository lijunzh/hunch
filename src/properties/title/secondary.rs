//! Secondary title extractors — episode title, film title, alternative title.

use super::clean::{clean_episode_title, clean_title, pick_better_casing};
use super::find_first_structural_separator;
use super::parent_dir::title_of_parent;
use crate::matcher::span::{MatchSpan, Property};
use crate::pipeline::clues::zone_rules::{before_article, words_after_year};
use crate::properties::extras::is_extra_of_disc;
use crate::tokenizer::TokenStream;
use crate::zone_map::ZoneMap;

use std::sync::LazyLock;

/// Regex to strip trailing "Part N" or "Pt N" from episode titles. The number
/// has to be there: "The Lost Part" is a whole title.
static RE_TRAILING_PART: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"(?i)\s+(?:Part|Pt)[\s.]*\b(?:I{1,4}|IV|VI{0,3}|IX|X{1,3}|[0-9]+|one|two|three|four|five|six|seven|eight|nine|ten)\s*$")
        .expect("RE_TRAILING_PART regex is valid")
});

/// Extract episode title: structure-aware extraction from whichever path
/// segment contains the episode/season anchor.
///
/// Instead of assuming the leaf filename always has the episode title,
/// we find the segment where the episode anchor lives and extract from
/// there. This handles organized libraries where episode metadata lives
/// in a parent directory:
///
/// ```text
/// Bones.S12E02.The.Brain.In.The.Bot.1080p-R2D2/161219_06.mkv
///   anchor segment: parent dir ──────────────┘
///   episode_title: "The Brain In The Bot" (from parent dir)
/// ```
pub fn extract_episode_title(
    input: &str,
    matches: &[MatchSpan],
    token_stream: &TokenStream,
) -> Option<MatchSpan> {
    // Build segment boundaries from the token stream.
    let segments: Vec<(usize, usize)> = token_stream
        .segments
        .iter()
        .map(|s| (s.start, s.end))
        .collect();

    // Find which segment(s) contain episode/season/date anchors.
    // Try each anchor segment, deepest first (prefer filename over parent dir).
    let mut anchor_segments: Vec<(usize, usize)> = segments
        .iter()
        .filter(|(seg_start, seg_end)| {
            matches.iter().any(|m| {
                m.start >= *seg_start
                    && m.end <= *seg_end
                    && matches!(
                        m.property,
                        Property::Episode | Property::Season | Property::Date
                    )
            })
        })
        .copied()
        .collect();

    // Deepest first: prefer closer-to-leaf segments.
    anchor_segments.sort_by_key(|s| std::cmp::Reverse(s.0));

    let fn_start = crate::filename_start(input);
    for (i, (seg_start, seg_end)) in anchor_segments.iter().enumerate() {
        if let Some(mut result) =
            extract_episode_title_in_segment(input, matches, *seg_start, *seg_end, true)
        {
            // Not words of the folder that are tags in the file's name.
            let is_tag = |word: &str| {
                matches.iter().any(|m| {
                    m.start >= fn_start
                        && input
                            .get(m.start..m.end)
                            .is_some_and(|text| text.eq_ignore_ascii_case(word))
                })
            };
            let is_tag = result.value.split(' ').all(is_tag);
            if *seg_start < fn_start && is_tag {
                continue;
            }
            // A release folder can preserve the episode title's casing.
            let same_title = anchor_segments[i + 1..]
                .iter()
                .filter_map(|&(start, end)| {
                    extract_episode_title_in_segment(input, matches, start, end, false)
                })
                .find(|folder| folder.value.to_lowercase() == result.value.to_lowercase());
            if let Some(folder) = same_title {
                result.value = pick_better_casing(&result.value, &folder.value).to_string();
            }
            return Some(result);
        }
    }

    None
}

/// Core episode title extraction within a specific segment boundary.
///
/// Finds the last episode/season anchor in `[seg_start, seg_end)`, then
/// extracts the text between that anchor and the next technical property.
fn extract_episode_title_in_segment(
    input: &str,
    matches: &[MatchSpan],
    seg_start: usize,
    seg_end: usize,
    allow_child_container: bool,
) -> Option<MatchSpan> {
    // Find the last episode/season marker (preferred) or date marker
    // within this segment.
    let last_ep_season = matches
        .iter()
        .filter(|m| {
            m.start >= seg_start
                && m.end <= seg_end
                && matches!(
                    m.property,
                    Property::Episode
                        | Property::Season
                        | Property::EpisodeCount
                        | Property::SeasonCount
                )
        })
        .max_by_key(|m| m.end);

    let last_date = matches
        .iter()
        .filter(|m| m.start >= seg_start && m.end <= seg_end && m.property == Property::Date)
        .max_by_key(|m| m.end);

    // Prefer Episode/Season markers over Date when both exist.
    let last_ep_match = last_ep_season.or(last_date)?;
    let ep_title_start = last_ep_match.end;

    // Properties that stop episode title extraction.
    let technical_props = [
        Property::VideoCodec,
        Property::AudioCodec,
        Property::Source,
        Property::ScreenSize,
        Property::Edition,
        Property::Language,
        Property::SubtitleLanguage,
        Property::AudioChannels,
        Property::Container,
        Property::StreamingService,
        Property::Year,
        Property::Date,
        Property::FrameRate,
        Property::ColorDepth,
        Property::VideoProfile,
        Property::Size,
    ];

    // Find first stopping tech property (including non-suspicious Other).
    let next_tech = matches
        .iter()
        .filter(|m| {
            m.start >= ep_title_start
                && m.start < seg_end
                && (technical_props.contains(&m.property)
                    || (m.property == Property::Other && !is_suspicious_other(m, input, matches)))
        })
        .min_by_key(|m| m.start);

    let segment_text = &input[seg_start..seg_end];
    let ep_title_end = match next_tech {
        Some(m) => m.start,
        None => {
            // For segments with a trailing path separator or extension,
            // trim at the last dot (extension) or use the segment end.
            // Keep suffix trimming for primary extraction, but compare the
            // full folder title for casing, not one cut at its last dot.
            let has_container = matches.iter().any(|m| {
                m.property == Property::Container
                    && m.start >= seg_start
                    && (allow_child_container || m.end <= seg_end)
            });
            if has_container {
                segment_text
                    .rfind('.')
                    .map(|pos| seg_start + pos)
                    .unwrap_or(seg_end)
            } else {
                seg_end
            }
        }
    };

    // Trim at opening brackets/parens (metadata, not title content).
    // If the region starts with a bracket, there is no episode title —
    // the bracket content is metadata (e.g., `[Bilibili WEB-DL ...]`).
    let ep_title_end = {
        if ep_title_end <= ep_title_start {
            return None;
        }
        let region = &input[ep_title_start..ep_title_end];
        let bracket_pos = region.find('[').or_else(|| {
            region.find('(').filter(|&pos| {
                let after = &region[pos + 1..];
                !after.starts_with(|c: char| c.is_ascii_digit())
            })
        });
        match bracket_pos {
            Some(0) => return None, // bracket immediately — no episode title
            Some(pos) => ep_title_start + pos,
            None => ep_title_end,
        }
    };

    if ep_title_end <= ep_title_start {
        return None;
    }

    let raw = &input[ep_title_start..ep_title_end];

    // Split at " - " separator when the text before it matches the show title.
    let raw = split_ep_title_at_show_repeat(raw, matches);

    let cleaned = clean_episode_title(raw);
    if cleaned.is_empty() {
        return None;
    }

    let cleaned = RE_TRAILING_PART.replace(&cleaned, "").trim().to_string();
    if cleaned.is_empty() {
        return None;
    }

    let trimmed = cleaned.trim();
    if trimmed.len() <= 1 {
        return None;
    }
    let lower = trimmed.to_lowercase();
    if lower.starts_with("season")
        || lower.starts_with("saison")
        || lower.starts_with("tem")
        || lower.starts_with("stagione")
    {
        return None;
    }
    // Check for episode/season markers inside the gap (would mean this
    // is not actually episode title content).
    let has_ep_in_gap = matches.iter().any(|m| {
        m.start >= ep_title_start
            && m.end <= ep_title_end
            && (m.property == Property::Episode || m.property == Property::Season)
    });
    if has_ep_in_gap {
        return None;
    }

    Some(MatchSpan::new(
        ep_title_start,
        ep_title_end,
        Property::EpisodeTitle,
        cleaned,
    ))
}

/// Extract film_title when a `film` marker (-fNN-) splits franchise from movie title.
pub fn extract_film_title(
    input: &str,
    matches: &[MatchSpan],
    _token_stream: &TokenStream,
) -> Option<(MatchSpan, MatchSpan)> {
    let film_match = matches.iter().find(|m| m.property == Property::Film)?;
    let _title_match = matches.iter().find(|m| m.property == Property::Title)?;

    let fn_start = crate::filename_start(input);

    if film_match.start <= fn_start {
        return None;
    }

    let film_title_raw = &input[fn_start..film_match.start];
    let film_title = clean_title(film_title_raw);
    if film_title.is_empty() {
        return None;
    }

    let after_film = film_match.end;
    let next_match_after_film = matches
        .iter()
        .filter(|m| {
            m.start > after_film
                && m.start >= fn_start
                && !m.is_extension
                && !matches!(
                    m.property,
                    Property::Title | Property::ReleaseGroup | Property::Bonus
                )
        })
        .min_by_key(|m| m.start);

    let title_end = next_match_after_film.map(|m| m.start).unwrap_or_else(|| {
        input[fn_start..]
            .rfind('.')
            .map(|p| fn_start + p)
            .unwrap_or(input.len())
    });

    if title_end <= after_film {
        return None;
    }

    let title_raw = &input[after_film..title_end];
    let title_cleaned = clean_title(title_raw);
    if title_cleaned.is_empty() {
        return None;
    }

    let title = find_first_structural_separator(&title_cleaned)
        .map(|offset| title_cleaned[..offset].trim().to_string())
        .unwrap_or(title_cleaned);

    Some((
        MatchSpan::new(fn_start, film_match.start, Property::FilmTitle, film_title),
        MatchSpan::new(after_film, title_end, Property::Title, title),
    ))
}

/// Extract alternative titles from content after the title boundary.
///
/// When a title zone contains multiple `" - "` separated segments,
/// each segment after the first becomes a separate `AlternativeTitle` value.
/// E.g., `"Echec et Mort - Hard to Kill - Steven Seagal"` →
///   title: "Echec et Mort", alt_titles: ["Hard to Kill", "Steven Seagal"]
pub fn extract_alternative_titles(
    input: &str,
    matches: &[MatchSpan],
    _token_stream: &TokenStream,
) -> Vec<MatchSpan> {
    let filename_start = crate::filename_start(input);

    let first_match = matches
        .iter()
        .filter(|m| {
            m.start >= filename_start
                && !m.is_extension
                && !matches!(
                    m.property,
                    Property::Title
                        | Property::FilmTitle
                        | Property::AlternativeTitle
                        | Property::EpisodeTitle
                )
        })
        .min_by_key(|m| m.start);

    let filename = &input[filename_start..];
    let title_end_abs = match first_match {
        Some(m) => m.start,
        None => filename
            .rfind('.')
            .map(|p| filename_start + p)
            .unwrap_or(input.len()),
    };

    if title_end_abs <= filename_start {
        return Vec::new();
    }

    let raw_title = &input[filename_start..title_end_abs];
    let boundary_offset = match find_first_structural_separator(raw_title) {
        Some(offset) => offset,
        None => return Vec::new(),
    };

    let after = &raw_title[boundary_offset..];
    let sep_len =
        if after.starts_with(" - ") || after.starts_with("_-_") || after.starts_with(".-.") {
            3
        } else if after.starts_with("--")
            || after.starts_with(" (")
            || after.starts_with("_(")
            || after.starts_with(".(")
        {
            2
        } else {
            1
        };
    let sep_end = boundary_offset + sep_len;

    if sep_end >= raw_title.len() {
        return Vec::new();
    }

    let alt_raw = &raw_title[sep_end..];

    // Split on " - ", "_-_", ".-." to produce multiple alternative titles.
    let separators = [" - ", "_-_", ".-."];
    let segments = split_on_separators(alt_raw, &separators);

    // Text the title already covers is not another title.
    let title_end = matches
        .iter()
        .filter(|m| m.property == Property::Title)
        .map(|m| m.end)
        .max()
        .unwrap_or(0);

    let mut results = Vec::new();
    for (offset, segment) in segments {
        let cleaned = clean_title(segment);
        let start = filename_start + sep_end + offset;
        if !cleaned.is_empty() && start >= title_end {
            results.push(MatchSpan::new(
                start,
                start + segment.len(),
                Property::AlternativeTitle,
                cleaned,
            ));
        }
    }

    results
}

/// Take an absolute number off the end of a title that a season and episode
/// follow: `Show - 17 (S02E05)`, `Show - 17 - S02E05`. Without a bracket or
/// dash between them, the number is part of the title: `Route - 66 S02E05`.
pub fn split_absolute_number(input: &str, matches: &mut Vec<MatchSpan>) {
    let marker = matches.iter().find(|m| m.property == Property::Season);
    let is_set_off = marker
        .and_then(|m| input.get(..m.start))
        .is_some_and(|before| {
            before
                .trim_end_matches([' ', '_', '.'])
                .ends_with(['(', '[', '-'])
        });
    if !is_set_off {
        return;
    }
    let numbered = |property| {
        matches
            .iter()
            .find(|m| m.property == property)
            .map(|m| m.value.clone())
    };
    let (Some(_), Some(episode)) = (numbered(Property::Season), numbered(Property::Episode)) else {
        return;
    };
    let has_absolute = numbered(Property::AbsoluteEpisode).is_some();
    let Some(title) = matches.iter_mut().find(|m| m.property == Property::Title) else {
        return;
    };
    let Some((name, number)) = title.value.rsplit_once(" - ") else {
        return;
    };
    let is_number = (2..=4).contains(&number.len()) && number.bytes().all(|b| b.is_ascii_digit());
    let Some(absolute) = number.parse::<u32>().ok().filter(|_| is_number) else {
        return;
    };
    let (start, end) = (title.start, title.end);
    title.value = name.to_string();
    if !has_absolute && absolute.to_string() != episode {
        matches.push(MatchSpan::new(
            start,
            end,
            Property::AbsoluteEpisode,
            absolute.to_string(),
        ));
    }
}

/// The words after a film's year and a dash, up to the first tag or bracket:
/// `Film (2017) - The Long Night [1080p].mkv`.
pub fn titles_after_year(input: &str, matches: &[MatchSpan], zone_map: &ZoneMap) -> Vec<MatchSpan> {
    let Some(start) = words_after_year(input, zone_map, matches) else {
        return Vec::new();
    };
    let next = matches
        .iter()
        .filter(|m| m.start >= start)
        .filter(|m| m.property != Property::Other || !is_suspicious_other(m, input, matches))
        .min_by_key(|m| m.start);
    let words = &input[start..next.map_or(input.len(), |m| m.start)];
    let words = words.split(['(', '[', '{']).next().unwrap_or_default();
    // "The" belongs to the cut in `Film (2017) - The Extended Cut`.
    let words = match next {
        Some(m) if m.property == Property::Edition => before_article(words.trim_end()),
        _ => words,
    };
    split_on_separators(words, &[" - ", "_-_", ".-."])
        .into_iter()
        .map(|(offset, title)| (start + offset, title))
        .map(|(at, title)| {
            let value = clean_title(title);
            MatchSpan::new(at, at + title.len(), Property::AlternativeTitle, value)
        })
        .filter(|m| {
            let value = m.value.to_lowercase();
            let is_title =
                |t: &MatchSpan| t.property == Property::Title && t.value.to_lowercase() == value;
            !matches!(value.as_str(), "" | "a" | "an" | "the") && !matches.iter().any(is_title)
        })
        .collect()
}

/// In a season's folder, take the show's name from its folder and read the rest
/// of the file's name as the episode's: `Show/Season 1/Show - Low Tide.mkv`.
///
/// Only for names without an episode, which start with the whole name of the
/// show. `Show/Season 1/Show Nights S01E05.mkv` names its own show.
pub fn split_at_show_folder(input: &str, matches: &mut Vec<MatchSpan>) {
    let fn_start = crate::filename_start(input);
    let in_season_folder = matches
        .iter()
        .any(|m| m.property == Property::Season && m.end <= fn_start);
    let has_own_name = matches.iter().any(|m| {
        matches!(
            m.property,
            Property::Episode | Property::Date | Property::EpisodeTitle | Property::FilmTitle
        ) || (m.property == Property::Season && m.start >= fn_start)
    });
    if !in_season_folder || has_own_name {
        return;
    }
    let show = title_of_parent(input, matches);
    let Some(show) = show.map(|show| show.value.to_lowercase()) else {
        return;
    };
    let is_title = |m: &MatchSpan| {
        m.start >= fn_start && matches!(m.property, Property::Title | Property::AlternativeTitle)
    };
    let Some(title) = matches
        .iter()
        .position(|m| m.property == Property::Title && is_title(m))
    else {
        return;
    };
    let start = matches[title].start;
    let end = matches
        .iter()
        .filter(|m| is_title(m))
        .map(|m| m.end)
        .max()
        .unwrap_or(start);

    // The shortest beginning, up to a separator, that is the show's name.
    // Without the season that may follow it, the name can be all there is.
    let Some(name) = input.get(start..end) else {
        return;
    };
    if clean_title(name).to_lowercase() == show {
        return;
    }
    // A year can stand between them: `Show (2015) - Low Tide`.
    let next_title = matches
        .iter()
        .filter(|m| m.property == Property::AlternativeTitle && is_title(m))
        .filter_map(|m| m.start.checked_sub(start))
        .min()
        .filter(|_| matches[title].value.to_lowercase() == show)
        .map(|at| (at, matches[title].value.clone()));
    let Some((split, value)) = next_title.or_else(|| {
        name.match_indices([' ', '.', '_', '-'])
            .map(|(at, _)| at)
            .take_while(|&at| at <= show.len() + 8)
            .map(|at| (at, clean_title(&name[..at])))
            .find(|(_, value)| value.to_lowercase() == show)
    }) else {
        return;
    };
    let rest = name[split..].trim_start_matches([' ', '.', '_', '-', '–', '—']);
    let episode_title = clean_episode_title(rest);
    // `Dark Harbor 2` and `Dark Harbor II` are not names of episodes.
    let is_number = |c: char| c.is_numeric() || matches!(c, 'I' | 'V' | 'X' | ' ');
    if episode_title.chars().all(is_number) {
        return;
    }
    matches[title].value = value;
    matches[title].end = matches[title].end.min(start + split);
    matches.retain(|m| m.property != Property::AlternativeTitle || m.start < fn_start);
    matches.push(MatchSpan::new(
        start + split,
        end,
        Property::EpisodeTitle,
        episode_title,
    ));
}

/// Characters that set titles apart when they stand alone between spaces:
/// `Гавань | Harbor`. `/` can't be in a file name, so look-alikes replace it.
const TITLE_BARS: &[&str] = &["|", "｜", "∕", "⁄", "／", "⧸"];

/// The titles in `Гавань | Harbor`, or `None` if `value` has no bar.
fn split_at_bars(value: &str) -> Option<Vec<String>> {
    let words: Vec<&str> = value.split_whitespace().collect();
    if !words.iter().any(|w| TITLE_BARS.contains(w)) {
        return None;
    }
    let titles = words
        .split(|w| TITLE_BARS.contains(w))
        .filter(|title| !title.is_empty())
        .map(|title| title.join(" "))
        .collect();
    Some(titles)
}

/// The titles in `Night Ferry aka Low Tide`, or `None` if `value` has no "aka".
/// One title is left of `aka Low Tide` and of `Night Ferry AKA`.
///
/// "Aka" is not taken for it: that is Japanese for red, a people and a name, as in
/// `Songs of the Aka`.
fn split_at_aka(value: &str) -> Option<Vec<String>> {
    let is_aka = |word: &&str| {
        let word = word.trim_matches(['(', ')']).replace('.', "");
        word != "Aka" && word.eq_ignore_ascii_case("aka")
    };
    let words: Vec<&str> = value.split_whitespace().collect();
    if !words.iter().any(is_aka) {
        return None;
    }
    let titles = words
        .split(is_aka)
        .map(|title| title.join(" ").trim_matches([' ', '-', ',']).to_string())
        .filter(|title| !title.is_empty())
        .collect();
    Some(titles)
}

/// Split a title that gives two names, usually a translation and the original.
/// The first is the title and the others are alternative titles.
///
/// This runs on the final title, wherever it came from: the file name, a
/// folder, or the other files in a batch.
pub fn split_double_titles(matches: &mut Vec<MatchSpan>) {
    let mut others: Vec<MatchSpan> = Vec::new();
    matches.retain_mut(|m| {
        if m.property == Property::EpisodeTitle {
            // Two stories in one episode stay together. Only the bar that sets
            // off the title goes: `S01E05 | Low Tide`.
            let bar = |c: char| c == ' ' || TITLE_BARS.contains(&c.to_string().as_str());
            if split_at_bars(&m.value).is_some() {
                m.value = m.value.trim_matches(bar).to_string();
            }
            return !m.value.is_empty();
        }
        if !matches!(m.property, Property::Title | Property::AlternativeTitle) {
            return true;
        }
        // At either end of a title it is a word: `AKA`, `Night Ferry AKA`.
        let is_split =
            |titles: &Vec<String>| titles.len() > 1 || m.property == Property::AlternativeTitle;
        let Some(mut titles) =
            split_at_bars(&m.value).or_else(|| split_at_aka(&m.value).filter(is_split))
        else {
            return true;
        };
        if titles.is_empty() {
            return false;
        }
        m.value = titles.remove(0);
        for title in titles {
            let is_new = title.to_lowercase() != m.value.to_lowercase();
            if is_new && !others.iter().any(|other| other.value == title) {
                others.push(MatchSpan::new(
                    m.start,
                    m.end,
                    Property::AlternativeTitle,
                    title,
                ));
            }
        }
        true
    });
    matches.extend(others);
}

/// Split a string on any of the given separators, preserving order.
///
/// Returns each non-empty segment with its byte offset in `s`.
fn split_on_separators<'a>(s: &'a str, separators: &[&str]) -> Vec<(usize, &'a str)> {
    let mut result = Vec::new();
    let mut remaining = s;
    let mut offset = 0;

    loop {
        // Find the earliest separator.
        let earliest = separators
            .iter()
            .filter_map(|sep| remaining.find(sep).map(|pos| (pos, *sep)))
            .min_by_key(|(pos, _)| *pos);

        match earliest {
            Some((pos, sep)) => {
                if pos > 0 {
                    result.push((offset, &remaining[..pos]));
                }
                offset += pos + sep.len();
                remaining = &remaining[pos + sep.len()..];
            }
            None => {
                if !remaining.is_empty() {
                    result.push((offset, remaining));
                }
                break;
            }
        }
    }

    result
}

/// Whether a folder or a word of the name says that it is a film.
pub(crate) fn says_film(input: &str) -> bool {
    path_hints_movie(input) || has_movie_signal(input)
}

/// Infer media type from the set of matched properties.
pub fn infer_media_type(input: &str, matches: &[MatchSpan]) -> &'static str {
    // 1. Structural signals from matched properties.
    let has_season = matches.iter().any(|m| m.property == Property::Season);
    let has_date = matches.iter().any(|m| m.property == Property::Date);
    let has_episode_details = matches
        .iter()
        .any(|m| m.property == Property::EpisodeDetails);
    let has_edition = matches.iter().any(|m| m.property == Property::Edition);
    let has_strong_movie_signal = says_film(input);
    // Bonus without Film or Year = TV series bonus (episode), not movie extra.
    // Movie extras typically have years: Moon_(2009)-x02-Making_Of
    let has_bonus_no_film = matches.iter().any(|m| m.property == Property::Bonus)
        && !matches.iter().any(|m| m.property == Property::Film)
        && !matches.iter().any(|m| m.property == Property::Year);

    // Episode signal strength: only consider episodes above HEURISTIC priority
    // as strong evidence. Bare numbers (pri ≤ HEURISTIC) are guesses that
    // path context can override.
    let strong_episode = matches
        .iter()
        .any(|m| m.property == Property::Episode && m.priority > crate::priority::HEURISTIC);
    let weak_episode = !strong_episode && matches.iter().any(|m| m.property == Property::Episode);

    let episode_details_signal = has_episode_details && !has_edition;

    // Episode details (NCED, OP, SP, PV, CM, etc.) WITHOUT episode/season
    // markers are supplementary content — "extra", not "episode".
    // With episode/season (e.g., S01E00 Special), it's still an episode.
    // But when "Special" is part of an edition marker ("Special Edition"),
    // that's movie metadata, not episodic evidence.
    // The opening or the menu of a season is still an extra.
    let is_of_season = has_season && !matches.iter().any(is_extra_of_disc);
    if episode_details_signal && !strong_episode && !weak_episode && !is_of_season && !has_date {
        return "extra";
    }

    // 2. Strong structural signals always win — SxxExx, "Episode 1", etc.
    if strong_episode || has_season || has_date || episode_details_signal || has_bonus_no_film {
        return "episode";
    }

    // 2b. A complete run (`COMPLETE`, `INTEGRALE`) is a series unless a
    //     year marks it as one film's release; `COMPLETE.SERIES` and
    //     `MINISERIES` outweigh the year (guessit 4.5 does the same).
    let is_complete = matches
        .iter()
        .any(|m| m.property == Property::Other && m.value == "Complete");
    if is_complete {
        let has_year = matches.iter().any(|m| m.property == Property::Year);
        let names_series = input
            .split(|c: char| !c.is_alphanumeric())
            .any(|w| w.eq_ignore_ascii_case("series") || w.eq_ignore_ascii_case("miniseries"));
        if !has_year || names_series {
            return "episode";
        }
    }

    // 3. Strong movie signals override weak path-based episode context.
    //    File/parent names like "The Movie" or "劇場版" are explicit content
    //    labels, stronger than organizational directories like `tv/`.
    if has_strong_movie_signal {
        return "movie";
    }

    // 4. Path-based context.
    //    Episode directory context promotes to episode even without structural markers.
    if path_hints_episode(input) {
        return "episode";
    }

    // 5. Weak episode signal with no stronger movie evidence → still episode.
    if weak_episode {
        return "episode";
    }

    "movie"
}

/// Check if the input path's directory components hint at movie content.
///
/// Recognises common media library directory conventions:
/// - `movie/`, `movies/`, `film/`, `films/`
///
/// Conservative: only unambiguous movie indicators.
pub(crate) fn path_hints_movie(input: &str) -> bool {
    let dir_part = match input.rfind(['/', '\\']) {
        Some(i) => &input[..i],
        None => return false,
    };
    let lower = dir_part.to_lowercase();
    lower
        .split(['/', '\\'])
        .any(|c| matches!(c, "movie" | "movies" | "film" | "films"))
}

/// Detect explicit movie signals in the filename or immediate parent directory.
///
/// These are stronger than organizational path hints like `tv/` because they
/// describe the actual content, not where the user happened to file it.
fn has_movie_signal(input: &str) -> bool {
    let mut parts = input.rsplitn(2, ['/', '\\']);
    let filename = parts.next().unwrap_or(input);
    let dir_part = parts.next().unwrap_or("");
    let parent = dir_part.rsplit(['/', '\\']).next().unwrap_or("");

    is_movie_signal_component(filename) || is_movie_signal_component(parent)
}

/// Whether a bracket holds only the word for "theatrical film". It says what
/// kind of video it is, so it is neither the title nor part of the group.
pub(crate) fn is_theatrical_film_tag(content: &str) -> bool {
    matches!(content.trim(), "剧场版" | "劇場版")
}

fn is_movie_signal_component(component: &str) -> bool {
    let normalized = component
        .replace(['.', '_', '-'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();

    if normalized.is_empty() {
        return false;
    }

    normalized.contains("劇場版")
        || normalized.contains("剧场版")
        || normalized.contains("劇場版")
        || normalized.contains("映画")
        || normalized.contains(" movie")
        || normalized.starts_with("movie ")
        || normalized.ends_with(" movie")
        || normalized.contains(" the movie")
        || normalized.contains(" a power rangers movie")
        || normalized.contains(" film")
}

/// Check if the input path's directory components hint at TV/episode content.
///
/// Recognises common media library directory conventions:
/// - `tv/`, `TV/`, `TV Shows/`, `Television/`
/// - `Series/`, `Anime/`
/// - Season directories: `Season 1/`, `S01/`
///
/// This is deliberately conservative — we only match well-known patterns
/// that are unambiguous evidence of episodic content.
pub(crate) fn path_hints_episode(input: &str) -> bool {
    // Only look at directory components (before the last separator).
    let dir_part = match input.rfind(['/', '\\']) {
        Some(i) => &input[..i],
        None => return false, // No path → no hints.
    };

    // Normalize to lowercase for case-insensitive matching.
    let lower = dir_part.to_lowercase();

    // Split into path components and check each.
    lower.split(['/', '\\']).any(is_episode_directory)
}

/// Returns true if a single directory component indicates episodic content.
fn is_episode_directory(component: &str) -> bool {
    matches!(
        component,
        "tv" | "tv shows" | "television" | "series" | "anime" | "donghua"
    ) || component.starts_with("season ")
        || component.starts_with("saison ")
        || component.starts_with("temporada ")
        || component.starts_with("stagione ")
        // S01, S02, etc. as directory names.
        // Uses strip_prefix for safe UTF-8 handling instead of byte indexing.
        || component
            .strip_prefix('s')
            .is_some_and(|rest| !rest.is_empty() && rest.len() <= 3 && rest.chars().all(|c| c.is_ascii_digit()))
}

// ── Episode title helpers ────────────────────────────────────────────────

/// Check if an `Other` match is "suspicious" — likely title content,
/// not actual metadata.
///
/// Only a curated set of Other values can be title content. Words like
/// "Proper", "Proof", "Line" are common English words that appear in titles.
/// Words like "REPACK", "Remux", "XXX" are never title content.
fn is_suspicious_other(other_match: &MatchSpan, input: &str, matches: &[MatchSpan]) -> bool {
    // Only these Other values could plausibly be title words.
    const TITLE_AMBIGUOUS_OTHER: &[&str] = &[
        "Proper", // "Proper Pigs", "A Proper Lady"
        "Fix",    // "The Fix"
        "3D",     // "Step Up 3D"
        "HD",     // rare but possible
    ];

    if !TITLE_AMBIGUOUS_OTHER
        .iter()
        .any(|v| v.eq_ignore_ascii_case(&other_match.value))
    {
        return false;
    }

    // Check the original token text in the input. Release tags like REPACK,
    // READNFO, REAL produce Other:Proper via side effects but the
    // original text is obviously metadata, not a title word.
    // Note: "proper" is intentionally NOT in this list — we want the
    // next-word heuristic below to decide if standalone "Proper" is title
    // content (e.g., "Proper.Pigs") or metadata (e.g., "Proper.720p").
    if other_match.end > other_match.start && other_match.end <= input.len() {
        let original_text = input[other_match.start..other_match.end].to_lowercase();
        if matches!(
            original_text.as_str(),
            "repack" | "readnfo" | "real" | "rerip" | "internal"
        ) {
            return false;
        }
    }

    // Check that the next word after the match is NOT a tech token.
    let after_pos = other_match.end;
    if after_pos >= input.len() {
        return false;
    }

    // Nor a tag of another kind: `PROPER.FRENCH`, `PROPER.4K`.
    if matches.iter().any(|m| m.start == after_pos + 1) {
        return false;
    }

    let rest = &input[after_pos..];
    let next_word: String = rest
        .trim_start_matches(['.', '-', '_', ' '])
        .chars()
        .take_while(|c| c.is_alphanumeric())
        .collect();

    if next_word.is_empty() {
        return false;
    }

    // If the next word is NOT a tech token, this Other match is suspicious.
    !crate::zone_map::is_tier2_token(&next_word) && !is_tech_word(&next_word)
}

/// Quick check for common tech words that aren't in Tier 2.
fn is_tech_word(word: &str) -> bool {
    let lower = word.to_lowercase();
    matches!(
        lower.as_str(),
        "720p" | "1080p" | "2160p" | "480p" | "hdr" | "hdr10" | "sdr"
    )
}

/// Split episode title at " - " when the text before it repeats the show title.
///
/// Pattern: `" - Show Title - Actual Episode Title"`
/// The show title appears in the parent dir or the Title match.
fn split_ep_title_at_show_repeat<'a>(raw: &'a str, matches: &[MatchSpan]) -> &'a str {
    // Get the show title for comparison.
    let show_title = matches
        .iter()
        .find(|m| m.property == Property::Title)
        .map(|m| m.value.to_lowercase());

    let show_title = match show_title {
        Some(t) => t,
        None => return raw,
    };

    // Look for " - " separators.
    let separators = [" - ", "_-_", ".-."];
    for sep in &separators {
        // Find all occurrences.
        let mut search_start = 0;
        while let Some(pos) = raw[search_start..].find(sep) {
            let abs_pos = search_start + pos;
            let before = raw[..abs_pos].trim();
            let before_clean = before
                .replace(['.', '_'], " ")
                .trim()
                .trim_start_matches(['-', ' '])
                .trim()
                .to_lowercase();

            // If the text before this separator matches the show title,
            // the episode title starts after it.
            // Guard: skip empty before_clean — an empty string is trivially
            // "contained" in every string, producing false positives.
            if !before_clean.is_empty()
                && (before_clean == show_title || show_title.contains(&before_clean))
            {
                let after = &raw[abs_pos + sep.len()..];
                // Look for another " - " after this one (nested separators).
                if let Some(next_pos) = after.find(sep) {
                    // Return the part after the LAST separator that follows the title.
                    return &raw[abs_pos + sep.len() + next_pos + sep.len()..];
                }
                return &raw[abs_pos + sep.len()..];
            }
            search_start = abs_pos + sep.len();
        }
    }

    raw
}
