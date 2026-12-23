//! Which of a path's years is the film's or show's.
//!
//! Folders carry years of all kinds: `Harbor Collection (2001)/`, `1980s/`,
//! `Added 2024/`. Only the folder that is named after the film or show has its
//! year, or the file, if that is where the title is. And some shows are named
//! after a year: `1936/Season 2/`.

use std::sync::LazyLock;

use super::zone_rules::after_groups;
use crate::matcher::span::{MatchSpan, Property};
use crate::properties::episodes::letters;
use crate::properties::title::{
    is_generic_dir, is_numbered, is_season_name, path_hints_episode, path_hints_movie,
};

/// Folders that hold several films. Their year is the first film's at best.
const COLLECTIONS: &[&str] = &[
    "anthology",
    "collection",
    "duology",
    "quadrilogy",
    "saga",
    "tetralogy",
    "trilogy",
];

/// The folders of a path as byte ranges, outermost first.
fn folders(input: &str) -> Vec<(usize, usize)> {
    let fn_start = crate::filename_start(input);
    let mut start = 0;
    input[..fn_start]
        .split_inclusive(['/', '\\'])
        .map(|part| {
            let folder = (start, start + part.len() - 1);
            start += part.len();
            folder
        })
        .collect()
}

fn is_year_in(m: &MatchSpan, (start, end): (usize, usize)) -> bool {
    m.property == Property::Year && start <= m.start && m.end <= end
}

/// The first of two years is the title in `1923 (2022)/` and part of it in
/// `2001 Night Ferry (1968)/`. In `2011-2017` both are years. A file name that
/// repeats the title starts with it, too: `1923 (2022)/1923.S01E01.mkv`.
pub(super) fn drop_years_in_folder_titles(input: &str, matches: &mut Vec<MatchSpan>) {
    let fn_start = crate::filename_start(input);
    for folder in folders(input) {
        let mut years: Vec<_> = matches
            .iter()
            .filter(|m| is_year_in(m, folder))
            .map(|m| (m.start, m.end))
            .collect();
        years.sort_unstable();
        if let [first, second, ..] = years[..]
            && first.0 == folder.0
            && input[first.1..second.0].trim() != "-"
        {
            let title_year = &input[first.0..first.1];
            matches.retain(|m| {
                let repeats_it =
                    m.property == Property::Year && m.start == fn_start && m.value == title_year;
                !is_year_in(m, first) && !repeats_it
            });
        }
    }
}

/// Drop the number that a show is named after from the years, wherever a folder
/// or the file starts with it.
///
/// Something behind the number has to say that it's a show: an episode or season
/// (`1936.S02E05`), a season's folder (`1936/Season 2/`) or "Complete Series". Or
/// the file starts like its folder, among shows: `TV Shows/1936/1936 - Low Tide.mkv`.
/// Everything else has a year: `1936.1080p`, `Films/2017/2017 - Night Ferry.mkv`.
pub(super) fn drop_years_that_name_a_show(input: &str, matches: &mut Vec<MatchSpan>) {
    static COMPLETE_SERIES: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"(?i)^[\s._-]+(?:the[\s._]+)?complete[\s._]+(?:series|seasons?)\b")
            .expect("COMPLETE_SERIES regex is valid")
    });
    let folders = folders(input);
    let file = (crate::filename_start(input), input.len());
    let text = |(start, end): (usize, usize)| &input[start..end];
    // The number that a folder or the file starts with, behind a `[Group]`.
    let number_of = |part: (usize, usize)| {
        let start = after_groups(input, part.0);
        let mut years = matches.iter().filter(|m| is_year_in(m, part));
        years.find(|m| m.start == start)
    };
    // A season or an episode, right behind the number or anywhere behind it. A
    // bare number only counts in names that start with a group.
    let has_episode = |part: (usize, usize), number: &MatchSpan, is_next: bool| {
        matches.iter().any(|m| {
            matches!(m.property, Property::Season | Property::Episode)
                && number.end <= m.start
                && m.end <= part.1
                && (number.start > part.0 || text((m.start, m.end)).contains(char::is_alphabetic))
                && !(is_next && text((number.end, m.start)).contains(char::is_alphanumeric))
        })
    };
    let names_show = |part: (usize, usize), number: &MatchSpan| {
        let folder = folders.iter().position(|folder| *folder == part);
        // Not `Dark Harbor/2019/Season 1/`, where another folder has the title.
        let above = folder
            .and_then(|i| i.checked_sub(1))
            .map(|i| text(folders[i]));
        let is_first = above.is_none_or(|name| is_generic_dir(name) || name.ends_with(':'));
        let below = folder
            .and_then(|i| folders.get(i + 1))
            .map(|below| text(*below));
        let is_season = below.is_some_and(|name| {
            (is_numbered(name) && !name.to_lowercase().starts_with("dis")) || is_season_name(name)
        });
        let is_named_like_folder = folder.is_none()
            && folders.iter().any(|folder| text(*folder) == number.value)
            && path_hints_episode(input)
            && !path_hints_movie(input)
            && !has_episode(part, number, false);
        has_episode(part, number, true)
            || (is_first && is_season)
            || is_named_like_folder
            || COMPLETE_SERIES.is_match(text((number.end, part.1)))
    };
    let numbers: Vec<((usize, usize), &MatchSpan)> = folders
        .iter()
        .chain([&file])
        .filter_map(|&part| Some((part, number_of(part)?)))
        .collect();
    let Some((_, name)) = numbers
        .iter()
        .find(|(part, number)| names_show(*part, number))
    else {
        return;
    };
    let spans: Vec<(usize, usize)> = numbers
        .iter()
        .filter(|(_, number)| number.value == name.value)
        .map(|(_, number)| (number.start, number.end))
        .collect();
    matches.retain(|m| m.property != Property::Year || !spans.contains(&(m.start, m.end)));
}

/// Drop the years of all folders but the one that is named after the film or
/// show, and of that one, too, if the file has the title and the year.
pub(super) fn keep_own_year(input: &str, is_extra: bool, matches: &mut Vec<MatchSpan>) {
    let fn_start = crate::filename_start(input);
    let in_file = |m: &&MatchSpan| m.start >= fn_start;
    // Behind the episode it belongs to that, as in `S01E05 - Winter 1944`.
    let episode = matches
        .iter()
        .filter(in_file)
        .filter(|m| matches!(m.property, Property::Season | Property::Episode))
        .map(|m| m.start)
        .min()
        .unwrap_or(input.len());
    let title_in_file = matches
        .iter()
        .find(|m| m.property == Property::Title)
        .is_none_or(|title| title.start >= fn_start && title.end > title.start);
    // The film of an extra is in a folder, whatever year the extra has.
    let has_own = !is_extra
        && title_in_file
        && matches
            .iter()
            .filter(in_file)
            .any(|m| m.property == Property::Year && m.start < episode);

    let folders = folders(input);
    let nearest = |is_own: &dyn Fn((usize, usize)) -> bool| {
        folders.iter().rev().copied().find(|&folder| is_own(folder))
    };
    let own_folder = if has_own {
        None
    } else {
        nearest(&|folder| is_named_after_title(input, folder, matches))
            // Films sorted by year: `2017/Night Ferry.mkv`.
            .or_else(|| {
                nearest(&|folder| {
                    matches
                        .iter()
                        .any(|m| is_year_in(m, folder) && (m.start, m.end) == folder)
                })
            })
    };
    matches.retain(|m| {
        m.property != Property::Year
            || m.start >= fn_start
            || own_folder.is_some_and(|folder| is_year_in(m, folder))
    });
}

/// Whether a folder has a year and is named after the film or show.
fn is_named_after_title(input: &str, folder: (usize, usize), matches: &[MatchSpan]) -> bool {
    let in_folder = |m: &&MatchSpan| folder.0 <= m.start && m.end <= folder.1;
    let Some(year) = matches
        .iter()
        .filter(|m| is_year_in(m, folder))
        .map(|m| m.start)
        .min()
    else {
        return false;
    };
    let has_title = matches
        .iter()
        .filter(in_folder)
        .any(|m| m.property == Property::Title && m.end > m.start);
    if has_title {
        return true;
    }

    let before = input[folder.0..year].trim_end_matches(|c: char| !c.is_alphanumeric());
    let words = letters(before);
    if words.is_empty() {
        return false;
    }
    if letters(&input[crate::filename_start(input)..]).starts_with(&words) {
        return true;
    }
    let last_word = before
        .rsplit(|c: char| !c.is_alphanumeric())
        .next()
        .unwrap_or_default()
        .to_lowercase();
    if is_generic_dir(before) || COLLECTIONS.contains(&last_word.as_str()) {
        return false;
    }
    // `Night Ferry (2017)` or a release, `Night.Ferry.2017.1080p`. Not `Added 2024`.
    input[..year].ends_with(['(', '['])
        || matches
            .iter()
            .filter(in_folder)
            .any(|m| m.property != Property::Year)
}
