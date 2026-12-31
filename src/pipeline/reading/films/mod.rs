//! Films and shows. A name is read the way a person does it: find the first thing
//! that can't be part of the title, then judge the doubtful words in front of it, and last the
//! numbers.
//!
//! This is the one place that decides
//!
//! - which year-like number of a name is its year ([`choose_year`]),
//! - which words that could be tags are words of a title ([`words`]) and
//! - what a number without a marker is ([`numbers`]).
//!
//! It drops the matches that turn out to be title, and says where the title is
//! ([`Division::title`]). Each decision goes to the log with its reason (`hunch --verbose`).
//!
//! The rules are set by hand, by what such words most often are in the names of real files, and
//! not by single names.

mod given;
mod numbers;
mod tag_rules;
mod title;
mod words;

pub(crate) use given::Given;
pub(crate) use numbers::{count_episodes, padded_episode_candidate};
pub(crate) use title::{drop_year_of_title, title};

use std::ops::Range;
use std::sync::LazyLock;

use log::debug;
use regex::Regex;

use crate::matcher::engine;
use crate::matcher::span::{MatchSpan, Property, Source};
use crate::pipeline::clues::folder_years::drop_years_in_folder_titles;
use crate::pipeline::clues::zone_rules::{after_groups, before_article};
use crate::pipeline::clues::{Finder, drop_episode_years};
use crate::priority;
use crate::properties::episodes::{letters, numbered_film};
use crate::properties::screen_size;
use crate::properties::subtitle_language::language_ending;
use crate::properties::title::{
    DASHES, clean_title, is_abbreviated, is_numbered, is_season_name, is_theatrical_film_tag,
};
use crate::tokenizer::{self, TokenStream};
use crate::zone_map::{YearInfo, ZoneMap};
use tag_rules::dash_behind;
use words::{End, Place, Region, Strength, bracket_that_ends, has_words, is_article, strength};

/// What the file's name says, once its title is told from its tags.
#[derive(Debug, Clone, Default)]
pub(crate) struct Division {
    /// Where the title is. A number that turns out to be an episode ends it earlier.
    pub(crate) title: Range<usize>,
    /// Where a title ends that a folder has with its year.
    known: Option<usize>,
    /// The film's or show's year.
    pub(crate) year: Option<Range<usize>>,
    /// Whether the year is what ends the title.
    pub(crate) year_ends_title: bool,
    /// Whether something in the name can't be title: a clear tag, or a year behind
    /// a few letters, unlike the one in `3D.2019`.
    pub(crate) has_tags: bool,
    /// What the caller says it is, unless the name clearly says otherwise.
    pub(crate) given: Option<Given>,
}

impl Division {
    /// The same, if the number in front of the title belongs to it: every file beside
    /// `2001.A.Space.Odyssey.1080p.mkv` starts with it.
    pub(crate) fn with_number_in_front(&self, input: &str, number: Range<usize>) -> Self {
        let mut division = self.clone();
        // `None` if it is in the title: `夜船2000 The Harbor Master`
        let between = input.get(number.end..self.title.start);
        if between.is_some_and(|between| !between.contains(char::is_alphanumeric)) {
            division.title.start = number.start;
            division.year = division.year.filter(|year| *year != number);
        }
        division
    }

    /// The same for the steps behind this one. They ask where the year is, and whether the title
    /// ends there.
    pub(crate) fn zones(&self, input: &str) -> ZoneMap {
        let year = self.year.as_ref().map(|year| YearInfo {
            start: year.start,
            end: year.end,
        });
        // The brackets of `(2017)` belong to it.
        let in_brackets = |year: &YearInfo| {
            input[..year.start].ends_with('(') && input[year.end..].starts_with(')')
        };
        let year = year.map(|year| match in_brackets(&year) {
            true => YearInfo {
                start: year.start - 1,
                end: year.end + 1,
            },
            false => year,
        });
        let year_start = year.as_ref().map(|year| year.start);
        let ending_year = year_start.filter(|_| self.year_ends_title);
        let end = ending_year.unwrap_or(self.title.end);
        let is_other = !self.year_ends_title && year_start == Some(end);
        let end = end + usize::from(is_other);
        ZoneMap {
            title_zone: self.title.start..end,
            has_anchors: self.has_tags,
            year,
        }
    }
}

/// The next thing in a name that is no title.
#[derive(Clone, Copy)]
struct Clear {
    start: usize,
    end: usize,
    /// A year, a season, an episode or a date.
    is_marker: bool,
}

/// What a folder's name says about the file.
struct Folder {
    name: Range<usize>,
    title: Range<usize>,
    /// It names a film or show, with a year, a season or a season's folder.
    is_named: bool,
}

/// Say why a doubtful part of a name was read as it was.
fn log(input: &str, text: Range<usize>, read_as: &str, why: &str) {
    debug!("'{}' is {read_as}: {why}", &input[text]);
}

/// Pass 1: find everything that could be a clue, and drop what turns out to be
/// title.
pub(crate) fn pass1<'a>(
    finder: &Finder,
    input: &'a str,
    given: Option<Given>,
) -> (Vec<MatchSpan>, TokenStream<'a>, Division) {
    let tokens = tokenizer::tokenize(input);
    let (mut matches, of_folders) = finder.find_all(input, &tokens);
    // What a number without a marker is comes last ([`count_episodes`]), except for the one that
    // the file's name starts with: `Season 2/05 [1080p].mkv`.
    matches.retain(|m| {
        let is_guess = m.property == Property::Episode && m.priority <= priority::HEURISTIC;
        let is_first = m.start == tokens.filename_start;
        is_first || !(is_guess || m.source == Source::Heuristic)
    });
    // Name cropped pictures by their class, before the rules that look for 2160p.
    screen_size::classify_dimensions(input, &mut matches);
    drop_episode_years(&mut matches);
    drop_years_in_folder_titles(input, &mut matches);
    engine::resolve_conflicts(&mut matches);
    // A name can't run into the extension: `Away From Home.mkv`.
    let extension = matches.iter().find(|m| m.is_extension).map(|m| m.start);
    matches.retain(|m| {
        m.property != Property::Website || extension.is_none_or(|start| m.end <= start)
    });
    tag_rules::drop_places(input, &mut matches);
    let given = given.and_then(|given| given.check(input, &mut matches));
    let mut division = divide(input, &tokens, &mut matches, of_folders);
    division.given = given;
    take_article(input, &mut matches);
    tag_rules::apply(input, &tokens, &mut matches);
    (matches, tokens, division)
}

/// Read every name in the path, and drop the matches that are part of a title.
///
/// `hints` are tags in folders that say nothing about the file. They only tell where a
/// folder's title ends: `Dark Harbor US/`.
fn divide(
    input: &str,
    tokens: &TokenStream,
    matches: &mut Vec<MatchSpan>,
    mut hints: Vec<MatchSpan>,
) -> Division {
    let fn_start = tokens.filename_start;
    let mut division = Division::default();
    let overlap = |a: &MatchSpan, b: &MatchSpan| a.start < b.end && b.start < a.end;
    hints.retain(|hint| !matches.iter().any(|m| overlap(hint, m)));
    let is_hint = |text: Range<usize>| hints.iter().any(|h| (h.start..h.end) == text);
    matches.extend(hints.iter().cloned());
    drop_parts_of_others(matches);

    let extension = matches.iter().find(|m| m.is_extension).map(|m| m.start - 1);
    let is_episode = |m: &MatchSpan| matches!(m.property, Property::Season | Property::Episode);
    let mut titles: Vec<Range<usize>> = Vec::new();
    let mut folders: Vec<Folder> = Vec::new();
    // Behind an episode: a year in it is part of it, too.
    let mut episode_titles: Vec<Range<usize>> = Vec::new();
    let mut in_brackets: Vec<Range<usize>> = Vec::new();
    // The titles of the folders that name a film or show.
    let mut of_folders: Vec<String> = Vec::new();
    let mut first_clear = None;
    let mut file_start = fn_start;
    for segment in &tokens.segments {
        let is_file = segment.start >= fn_start;
        let end = extension.filter(|_| is_file).unwrap_or(segment.end);
        // In `Harbor Collection/13 - Night Ferry (2017).mkv` it is behind the number.
        let film = numbered_film(input).filter(|_| is_file && !matches.iter().any(is_episode));
        let start = film
            .unwrap_or_else(|| title_start(input, segment.start, matches))
            .min(end);
        let year = choose_year(input, start..end, matches);
        if is_file {
            division.year = year.clone();
        }
        let known = match is_file {
            true => known_in_file(input, start..end, &of_folders),
            false => None,
        };
        // What is in a known title is no match.
        let is_known = |at: usize| start <= at && known.is_some_and(|end| at < end);
        matches.retain(|m| m.is_extension || !is_known(m.start));
        let mut name = Name {
            input,
            matches,
            year,
            start,
            end,
            known,
            is_file,
        };
        if known.is_none() {
            name.start = name.behind_front();
        }
        let start = name.start;

        let first = name.next_clear(start, false);
        let title = name.region(start, first, Place::Front).title();
        let mut title = title.start..title.end.max(known.unwrap_or(0));
        // `Night Ferry (2017)/sample[ABC].mkv`: the folder has the title.
        let is_in_folder = name.is_only_sample(segment.start)
            && folders
                .iter()
                .any(|folder| !letters(&input[folder.title.clone()]).is_empty());
        for (region, is_only) in name.titles_in_brackets(segment.start, &title) {
            let other = region.title();
            match is_only && !is_in_folder {
                true => title = other,
                false => in_brackets.push(other),
            }
        }
        episode_titles.extend(name.episode_title(first));
        if is_file {
            division.title = title.clone();
            division.known = known;
            let year_start = division.year.as_ref().map(|year| year.start);
            division.year_ends_title = first.is_some_and(|c| year_start == Some(c.start));
            file_start = start;
            first_clear = first.filter(|c| c.start >= start + 6);
            titles.push(title);
            continue;
        }
        let is_named = first.is_some_and(|c| c.is_marker) || name.has_season_folder();
        // Without a year, `Dark Harbor German/Season 1/` can have a label or be the title.
        let is_whole = name.has_season_folder() && title.end == end;
        if is_whole || first.is_some_and(|c| name.is_year(c)) {
            of_folders.push(letters(&input[title.clone()]));
        }
        folders.push(Folder {
            name: start..end,
            title,
            is_named,
        });
    }

    matches.retain(|m| !is_hint(m.start..m.end));

    // Folders that only say where files are kept: `Filme und Serien/`.
    let mut storage: Vec<Range<usize>> = Vec::new();
    let own = letters(&input[division.title.clone()]);
    let mut needs_title = !has_own_title(input, &division, matches);
    for folder in folders.into_iter().rev() {
        let has_title = !letters(&input[folder.title.clone()]).is_empty();
        // `Polish/Polish S01E05.mkv`: the folder is called like the file.
        let shared = end_of_title(input, folder.name.clone(), &own);
        if folder.is_named {
            titles.push(folder.title);
        } else if let Some(end) = shared {
            // The file says why.
            titles.push(folder.name.start..end);
            continue;
        } else if needs_title && has_title {
            // `Night French Ferry/05.mkv`
            titles.push(folder.title);
        } else {
            storage.push(folder.title);
            continue;
        }
        needs_title &= !has_title;
    }

    // `[HLG] Night Ferry`: some tags are more likely a group in front of a title.
    let bracket = input[fn_start..].strip_prefix('[');
    let bracket_end = bracket.and_then(|rest| rest.find(']'));
    let group = fn_start..bracket_end.map_or(fn_start, |at| fn_start + at + 2);
    let behind_groups = &input[after_groups(input, fn_start)..];
    let has_group = behind_groups.starts_with(|c| !matches!(c, '(' | '['));
    let why_dropped = |m: &MatchSpan| {
        let within = |r: &Range<usize>| r.start <= m.start && m.end <= r.end;
        let is_word = strength(input, m) != Strength::None;
        let in_episode = episode_titles.iter().any(within);
        let is_part = m.property == Property::Part;
        match m.property {
            _ if m.is_extension => None,
            _ if has_group && m.priority <= crate::priority::POSITIONAL && within(&group) => {
                Some("the brackets in front of a title have a group")
            }
            Property::Year if in_episode => Some("it is in the episode's title"),
            _ if is_word && titles.iter().any(within) => Some("it is in the title"),
            _ if is_word && !is_part && in_episode => Some("it is in the episode's title"),
            _ if is_word && !is_part && in_brackets.iter().any(within) => {
                Some("it is in another title in brackets")
            }
            // `Filme und Serien/`, `Web Series/`, `Extra Movies/`, but not `3D Movies/`
            p if storage.iter().any(within)
                && (matches!(p, Property::Language | Property::Source)
                    || strength(input, m) == Strength::Word) =>
            {
                Some("the folder only says where files are kept")
            }
            _ => None,
        }
    };
    matches.retain(|m| {
        let Some(why) = why_dropped(m) else {
            return true;
        };
        log(input, m.start..m.end, "no tag", why);
        false
    });
    // Not the 05 in `05 - Low Tide`.
    let is_clear = |m: &MatchSpan| {
        m.start >= file_start
            && m.property != Property::SubtitleLanguage
            && strength(input, m) == Strength::Clear
            && input[m.start..m.end].contains(char::is_alphabetic)
    };
    division.has_tags = matches.iter().any(is_clear) || first_clear.is_some();
    division
}

/// `Dark Harbor The Complete Series/`, `Night Ferry The Final Cut (2017)/`: the article belongs to
/// the tag behind it.
fn take_article(input: &str, matches: &mut [MatchSpan]) {
    let takes_one = |m: &&mut MatchSpan| {
        m.property == Property::Edition || ["Complete", "Final"].contains(&&*m.value)
    };
    for m in matches.iter_mut().filter(takes_one) {
        let before = input[..m.start].trim_end_matches([' ', '.', '_']);
        let name = before_article(before);
        let has_name = name.trim_end_matches([' ', '.', '_', '-']);
        if name.len() < before.len() && has_name.ends_with(char::is_alphanumeric) {
            m.start = name.len();
        }
    }
}

/// Whether the file's name has the title, unlike `05.mkv`, `Part 1 - Low Tide.mkv` and
/// abbreviations such as `nf-grp.mkv`.
fn has_own_title(input: &str, division: &Division, matches: &[MatchSpan]) -> bool {
    let title = &input[division.title.clone()];
    let is_count = |m: &MatchSpan| {
        matches!(m.property, Property::Part | Property::EpisodeDetails)
            && m.end <= division.title.start
            && !input[m.end..division.title.start].contains(char::is_alphabetic)
    };
    title.contains(char::is_alphabetic)
        && !matches.iter().any(is_count)
        && !(is_abbreviated(&clean_title(title)) && input.contains(['/', '\\']))
}

/// Where a title can start: behind `[Group]`, `www.site.com - `, and a number such
/// as `01 - ` that counts no episode.
fn title_start(input: &str, start: usize, matches: &[MatchSpan]) -> usize {
    let start = after_groups(input, start);
    let mut sites = matches.iter().filter(|m| m.property == Property::Website);
    let start = sites.find(|m| m.start == start).map_or(start, |m| m.end);
    let rest = input[start..].trim_start_matches([' ', '-', '_']);
    let at = input.len() - rest.len();
    let is_free = !matches.iter().any(|m| m.start <= at && at < m.end);
    let behind = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    let is_counter = rest.starts_with('0') && [" - ", ". "].iter().any(|s| behind.starts_with(s));
    match is_free && is_counter {
        true => input.len() - behind.trim_start_matches([' ', '-', '.']).len(),
        false => at,
    }
}

/// Where a title ends that the file has at its start and a folder has with its year, as in
/// `Harbor 237 (2012)/Harbor 237.mkv`.
fn known_in_file(input: &str, name: Range<usize>, of_folders: &[String]) -> Option<usize> {
    // `18 (2011)/Season 1/18.mkv` is episode 18.
    let has_letters = |title: &&String| title.contains(char::is_alphabetic);
    let mut of_folders = of_folders.iter().rev().filter(has_letters);
    let end = of_folders.find_map(|title| end_of_title(input, name.clone(), title))?;
    log(input, name.start..end, "a title", "its folder has it, too");
    Some(end)
}

/// Where a title ends that the name begins with. `title` has its letters and numbers
/// only, so `Noras.German` is `Nora's German`.
fn end_of_title(input: &str, name: Range<usize>, title: &str) -> Option<usize> {
    let mut rest = title.chars();
    let mut end = name.start;
    for (at, c) in input[name.clone()].char_indices() {
        if matches!(c, '(' | '[') {
            break;
        }
        if c.is_alphanumeric() {
            if rest.as_str().is_empty() || !c.to_lowercase().all(|c| rest.next() == Some(c)) {
                return None;
            }
            end = name.start + at + c.len_utf8();
        } else if rest.as_str().is_empty() {
            break;
        }
    }
    (rest.as_str().is_empty() && end > name.start).then_some(end)
}

/// One name of the path: a folder's or the file's.
struct Name<'a> {
    input: &'a str,
    matches: &'a [MatchSpan],
    year: Option<Range<usize>>,
    start: usize,
    end: usize,
    /// Where a known title ends.
    known: Option<usize>,
    is_file: bool,
}

impl<'a> Name<'a> {
    fn is_year(&self, clear: Clear) -> bool {
        self.year.as_ref().is_some_and(|year| year.end == clear.end)
    }

    /// Where the title starts behind a year or tags: `1934 - Night Ferry`,
    /// `(2017) Night Ferry`, `DVDRip - Night Ferry`, but not `1934.S02E05`.
    fn behind_front(&self) -> usize {
        let words = |from: usize| {
            let rest = self.input.get(from..self.end).unwrap_or_default();
            self.end
                - rest
                    .trim_start_matches(|c: char| !c.is_alphanumeric())
                    .len()
        };
        let clear = |at: usize| self.next_clear(at, false).filter(|c| c.start == at);
        let first = words(self.start);
        let mut at = first;
        while let Some(tag) = clear(at).filter(|c| !c.is_marker) {
            at = words(tag.end);
        }
        let has_tags = at > first;
        if let Some(year) = self
            .year
            .as_ref()
            .filter(|y| y.start == at && clear(at).is_none())
        {
            at = words(year.end);
        }
        let front = self.input.get(self.start..at).unwrap_or_default();
        let rest = self.input.get(at..self.end).unwrap_or_default();
        // `[05].720p.WEB.x264-GRP`, but not `1934 - French Harbor`
        let mut own = self.matches.iter().filter(|m| m.start == at);
        let is_tag = has_tags && own.any(|m| strength(self.input, m) != Strength::None);
        // `(1080p BluRay x265 GRP)`, `1080p.x264-GRP`
        let is_group = front.rfind(['(', '[']) > front.rfind([')', ']'])
            || (has_tags
                && front.ends_with('-')
                && !front.ends_with("--")
                && rest.chars().all(char::is_alphanumeric));
        match at == first || rest.is_empty() || clear(at).is_some() || is_tag || is_group {
            true => self.start,
            false => at,
        }
    }

    /// The first thing at or behind `from` that is no title.
    fn next_clear(&self, from: usize, is_episode: bool) -> Option<Clear> {
        let from = from.max(self.known.unwrap_or(0));
        // `1917.mkv`, `(2017) Night Ferry.mkv`: a year in front ends no title.
        let has_title = |year: &&Range<usize>| {
            let before = self.input.get(self.start..year.start);
            before.is_some_and(|before| before.contains(char::is_alphanumeric))
        };
        let year = self.year.iter().filter(has_title);
        let year = year.filter(|year| year.start >= from);
        let year = year.filter(|year| !is_episode || !self.ends_episode_title(from, year));
        let clear = self
            .matches
            .iter()
            // The match of the 05 in `Night Ferry - 05.mkv` has the next dot, too.
            .filter(|m| from <= m.start && m.start < self.end);
        // An article alone is no title: `The DVD`.
        let is_in_title = |m: &MatchSpan| {
            let before = self.input[from..m.start].trim_matches([' ', '.', '_', '-']);
            m.property == Property::Source && is_article(before)
        };
        clear
            .filter(|m| strength(self.input, m) == Strength::Clear && !is_in_title(m))
            .map(|m| Clear {
                start: m.start,
                end: m.end.min(self.end),
                is_marker: is_marker(m.property),
            })
            .chain(year.map(|year| Clear {
                start: year.start,
                end: year.end,
                is_marker: true,
            }))
            .min_by_key(|c| (c.start, !c.is_marker, usize::MAX - c.end))
    }

    /// `sample[ABC].mkv`: a file with nothing but the word in front of its brackets.
    fn is_only_sample(&self, name_start: usize) -> bool {
        let name = &self.input[name_start..self.end];
        let front = name.find(['[', '(']).map_or("", |at| &name[..at]);
        let front = front.trim_end_matches([' ', '.', '_', '-']);
        self.is_file && front.eq_ignore_ascii_case("sample")
    }

    /// Where the brackets of a group in front end: `[Group]`, or with tags in brackets of
    /// their own, `[Group][1080p]` and `[1080p][ABC-Raws]`, if a title follows those.
    fn group_end(&self, name_start: usize) -> usize {
        let bracket = |from: usize| {
            let inside = self.input[from..self.end].strip_prefix('[')?.find(']')?;
            Some(from + 1..from + 1 + inside)
        };
        let is_tag = |r: &Range<usize>| {
            let own = |at: usize| {
                let mut own = self.matches.iter().filter(|m| m.start <= at && at < m.end);
                own.any(|m| !is_marker(m.property) && strength(self.input, m) == Strength::Clear)
            };
            let mut letters = self.input[r.clone()].char_indices();
            letters.all(|(at, c)| !c.is_alphanumeric() || own(r.start + at))
        };
        let is_title =
            |r: &Range<usize>| self.input[r.clone()].contains(char::is_alphabetic) && !is_tag(r);
        let Some(first) = bracket(name_start) else {
            return name_start;
        };
        let mut end = first.end + 1;
        while let Some(tag) = bracket(end).filter(is_tag) {
            end = tag.end + 1;
        }
        if is_tag(&first)
            && let Some(group) = bracket(end).filter(is_title)
        {
            let name = &self.input[group.clone()];
            if name.contains('-')
                && !name.contains([' ', '.', '_'])
                && bracket(group.end + 1).is_some_and(|next| is_title(&next))
            {
                return group.end + 1;
            }
        }
        match bracket(end).is_some_and(|next| is_title(&next)) {
            true => end,
            false => first.end + 1,
        }
    }

    /// The brackets in front of the first clear thing that can hold a title, and
    /// whether that is the only one: `Night Ferry (El Final del Mar) (2017)`,
    /// `[Group][Dark Harbor Special][05]`.
    fn titles_in_brackets(
        &self,
        name_start: usize,
        title: &Range<usize>,
    ) -> Vec<(Region<'a>, bool)> {
        static BRACKETS: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"\((?P<round>[^()]*)\)|\[(?P<square>[^\[\]]*)\]")
                .expect("BRACKETS regex is valid")
        });
        let has_letters = |r: &Range<usize>| self.input[r.clone()].contains(char::is_alphabetic);
        let mut first = self.next_clear(name_start, false);
        // What is in the brackets of a group ends no title: `[HEVC-Group][Dark Harbor]`.
        let group_end = self.group_end(name_start);
        if group_end > name_start
            && has_letters(&(group_end..self.end))
            && !first.is_some_and(|c| c.is_marker && c.start < group_end)
        {
            first = self.next_clear(group_end, false);
        }
        let until = first.map_or(self.end, |c| c.start).max(group_end);
        // Not the "track3" in `[Group][Dark Harbor][05][1080p]_track3`.
        let has_title = !letters(&self.input[title.clone()]).is_empty()
            && first.is_none_or(|c| title.start <= c.start)
            // Nor the number in `[Group][Dark Harbor] 05 [1080p]`.
            && (has_letters(title) || !self.input[group_end..].starts_with('['));
        let words = BRACKETS.captures_iter(&self.input[group_end..self.end]);
        let words = words.filter_map(|c| c.name("round").or(c.name("square")));
        let words = words.map(|m| group_end + m.start()..group_end + m.end());
        // The title in `[Dark Harbor S2][05]` ends in front of the season.
        let words = words.filter(|bracket| bracket.start < until);
        let words = words.filter(|bracket| !is_theatrical_film_tag(&self.input[bracket.clone()]));
        let words: Vec<_> = words
            .map(|b| b.start..b.end.min(until))
            .filter(has_letters)
            .collect();
        // `[Group][紙燈籠][Paper Lantern][05]` has it twice.
        let has_latin = |r: &Range<usize>| has_latin_word(&self.input[r.clone()]);
        let main = words.iter().take(2).position(has_latin).unwrap_or(0);
        let regions = words.into_iter().enumerate().map(|(at, bracket)| {
            let is_only = !has_title && at == main;
            let behind = &self.input[bracket.end..until];
            let is_marked =
                first.is_some_and(|c| c.is_marker) && !behind.contains(char::is_alphanumeric);
            let region = Region {
                input: self.input,
                matches: self.matches,
                name: self.start.min(bracket.start)..self.end,
                start: bracket.start,
                end: bracket.end,
                ended_by: if is_marked { End::Marker } else { End::Name },
                place: if is_only {
                    Place::Front
                } else {
                    Place::InBrackets
                },
                is_file: self.is_file,
                known: None,
            };
            (region, is_only)
        });
        regions.collect()
    }

    /// `Show - S01E05 - Night Boat to 1984`, but not `S01E05 (2016)`.
    fn ends_episode_title(&self, from: usize, year: &Range<usize>) -> bool {
        let before = &self.input[from..year.start];
        let after = &self.input[year.end..self.end];
        let after = language_ending(after).map_or(after, |end| &after[..end]);
        DASHES.iter().any(|dash| before.starts_with(dash))
            && !before.ends_with(['(', '['])
            && !has_words(after)
    }

    /// Whether there is a tag in a part of the name, unlike in `Low Tide (1)`.
    fn has_tag(&self, part: Range<usize>) -> bool {
        let mut own = self.matches.iter().filter(|m| part.contains(&m.start));
        own.any(|m| m.property != Property::Part && strength(self.input, m) != Strength::None)
    }

    /// Whether the folder below this one is a season's.
    fn has_season_folder(&self) -> bool {
        has_season_below(self.input, self.end)
    }

    /// The part from `start` to the next clear thing.
    fn region(&self, start: usize, next: Option<Clear>, place: Place) -> Region<'a> {
        let &Name {
            input,
            matches,
            is_file,
            ..
        } = self;
        // A release group behind a tag: `Night.Ferry.Web-GRP`.
        let group = input[start..self.end]
            .rfind('-')
            .map(|at| start + at)
            .filter(|&at| {
                is_file
                    && !input[at..self.end].contains([' ', '.', '_', ']', ')'])
                    && matches.iter().any(|m| m.end == at)
            });
        let (end, ended_by) = match (next, group) {
            (Some(next), _) if next.is_marker => (next.start.max(start), End::Marker),
            (Some(next), _) => (next.start.max(start), End::Tag),
            (None, Some(group)) => (group, End::Tag),
            // `Night Proper Harbor/Season 1/`
            (None, None) if !is_file && self.has_season_folder() => (self.end, End::Marker),
            (None, None) => (self.end, End::Name),
        };
        // `Low Tide.en.srt`: a subtitle file's language is behind the title.
        let language = language_ending(&input[start..end]).filter(|_| ended_by == End::Name);
        let end = language.map_or(end, |at| start + at);
        let (end, ended_by) = match bracket_that_ends(input, start, end) {
            Some(at) if ended_by == End::Marker || !self.has_tag(at..end) => (at, ended_by),
            Some(at) => (at, End::Tag),
            None => (end, ended_by),
        };
        Region {
            input,
            matches,
            start,
            end,
            ended_by,
            place,
            is_file,
            name: self.start..self.end,
            known: self.known.filter(|_| place == Place::Front),
        }
    }

    /// The title of the episode, directly behind its number or date, or another
    /// title of a film, which a dash sets off from the year.
    fn episode_title(&self, first: Option<Clear>) -> Option<Range<usize>> {
        let is_own = |m: &MatchSpan| self.start <= m.start && m.end <= self.end;
        let is_episode = |p| matches!(p, Property::Episode | Property::Date);
        let has_episode = self
            .matches
            .iter()
            .any(|m| is_episode(m.property) && is_own(m));
        let mut marker = first.filter(|c| c.is_marker)?;
        loop {
            let next = self.next_clear(marker.end, has_episode);
            let until = next.map_or(self.end, |n| n.start).max(marker.end);
            if let Some(next) = next.filter(|n| n.is_marker)
                && !has_words(&self.input[marker.end..until])
            {
                marker = next;
                continue;
            }
            let words = self.input[marker.end..].trim_start_matches([')', ']']);
            let is_film = self.is_year(marker) && first.is_some_and(|c| c.start == marker.start);
            // Not in `S01.Hindi.Tamil.1080p` or `S01E05 [English Dub]`.
            let in_brackets = words.trim_start_matches([' ', '.', '_', '-']);
            let is_free = has_episode && !in_brackets.starts_with(['[', '(']);
            let (start, place) = match is_film {
                true => (
                    dash_behind(self.input, marker.end)?.start,
                    Place::BehindYear,
                ),
                false => (is_free.then_some(marker.end)?, Place::BehindEpisode),
            };
            let next = self.next_clear(start, has_episode);
            return Some(self.region(start, next, place).title());
        }
    }
}

/// Whether the folder that ends at `end` has a season's folder in it, on the way to the file.
fn has_season_below(input: &str, end: usize) -> bool {
    let below = input[end..].trim_start_matches(['/', '\\']);
    let folder = below.split(['/', '\\']).next().unwrap_or_default();
    below.len() > folder.len() && (is_numbered(folder) || is_season_name(folder))
}

/// Whether `text` has a word in Latin letters. Tags such as `GB` or `BIG5` are all
/// capitals.
fn has_latin_word(text: &str) -> bool {
    let mut words = text.split(|c: char| !c.is_ascii_alphabetic());
    words.any(|word| word.len() >= 3 && word.contains(|c: char| c.is_ascii_lowercase()))
}

fn is_marker(property: Property) -> bool {
    use Property::*;
    matches!(property, Season | Episode | Date | EpisodeCount)
}

/// `Final Cut` is a cut and no final episode, `Pt 2` a part and not Portuguese.
fn drop_parts_of_others(matches: &mut Vec<MatchSpan>) {
    use Property::*;
    let is_other = |m: &&MatchSpan| matches!(m.property, Edition | Part);
    let others: Vec<_> = matches.iter().filter(is_other).cloned().collect();
    let is_in = |m: &MatchSpan, other: &MatchSpan| {
        let is_part = match other.property {
            Edition => m.property == EpisodeDetails,
            _ => matches!(m.property, Language | SubtitleLanguage),
        };
        is_part && other.start <= m.start && m.end <= other.end
    };
    matches.retain(|m| !others.iter().any(|other| is_in(m, other)));
}

/// The year in a name: the first one in brackets, or else the last. The others are
/// part of the title, as in `1984 A Night Ferry 2017`.
fn choose_year(
    input: &str,
    name: Range<usize>,
    matches: &mut Vec<MatchSpan>,
) -> Option<Range<usize>> {
    let is_own_year =
        |m: &MatchSpan| m.property == Property::Year && name.start <= m.start && m.end <= name.end;
    let mut years: Vec<_> = matches
        .iter()
        .filter(|m| is_own_year(m))
        .map(|m| m.start..m.end)
        .collect();
    years.sort_by_key(|year| year.start);
    // The year of an air date only counts when there is no other: the show in
    // `Late Desk 2015 - 2024-03-15` is from 2015.
    let dates: Vec<_> = matches
        .iter()
        .filter(|m| m.property == Property::Date)
        .map(|m| m.start..m.end)
        .collect();
    let in_date = |year: &Range<usize>| {
        dates
            .iter()
            .any(|d| d.start < year.end && year.start < d.end)
    };
    // `Dark Harbor (2011-2017)/`, `(2011 – 2017)`, `(2011 to 2017)`
    years.dedup_by(|next, year| {
        let between = input.get(year.end..next.start).unwrap_or_default();
        let in_brackets = input[..year.start].ends_with('(') && input[next.end..].starts_with(')');
        let is_range = in_brackets && ["-", "–", "—", "to"].contains(&between.trim());
        let is_joined = !in_date(next) && (is_range || between == "-");
        year.end = if is_joined { next.end } else { year.end };
        is_joined || year.start == next.start
    });
    let is_bracketed = |year: &&Range<usize>| {
        input[..year.start].ends_with('(') && input[year.end..].starts_with(')')
    };
    let is_behind = |year: &&Range<usize>| year.start > name.start && !in_date(year);
    let bracketed = years.iter().find(is_bracketed);
    let year = bracketed
        .or(years.iter().rfind(is_behind))
        .or(years.last())
        .cloned()?;
    matches.retain(|m| !is_own_year(m) || (year.start <= m.start && m.end <= year.end));
    if years.len() > 1 {
        let why = if bracketed.is_some() {
            "it is in brackets"
        } else {
            "it is the last one in the name"
        };
        log(input, year.clone(), "the year", why);
    }
    Some(year)
}
