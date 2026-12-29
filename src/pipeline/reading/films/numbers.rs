//! What a number is that has no marker such as `S01E05`.
//!
//! Counted in real names, as shows for each film if there were as many of both:
//!
//! | Where | no year | in front of a year |
//! |---|---|---|
//! | `Night Ferry 05` | 44 | 4 |
//! | `Night Ferry 13` | 10 | 0 |
//! | `Night Ferry 5` | 1 | 0.03 |
//! | `Night Ferry 113` | 7 | 0.06 |
//! | `Night Ferry 140` | 0.2 | 0 |
//! | `Night.Ferry.05.Low.Tide` | 41 | 2 |
//! | `Night.Ferry.13.Low.Tide.1080p` | 0.1 | 0.02 |
//! | `Night Ferry 13 - Low Tide` | 18 | 0 |
//! | `Night Ferry (2017) 05` | 6 | |
//! | `Night Ferry 2 05` | 7 | |
//!
//! So a year behind it makes it a film's number, `Night Ferry 10 (2017)`, and a
//! single digit counts films. Three digits are a season and an episode, if a season can
//! have that many, except in the names of fansub groups.

use std::cmp::Reverse;
use std::ops::{Range, RangeInclusive};
use std::sync::LazyLock;

use regex::Regex;

use super::{Division, Given, log};
use crate::matcher::span::{MatchSpan, Property, Source as Origin};
use crate::properties::episodes::{is_measure, letters, part_of_series, specials_folder};
use crate::properties::title::{is_dvd_file, path_hints_movie, says_film};

/// A number that stands alone, or the first and last of a run: `05-06`.
static NUMBER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"[\s._\-](?P<number>\d{1,4})(?:-(?P<last>\d{2}))?(?:v\d)?;?(?:[\s._\-\[(]|$)")
        .expect("NUMBER regex is valid")
});

/// What can stand between a number and the season, the year or the part before it:
/// `Season 2 05`, `(2017) 05`, and in sports `2017 Week 05`.
static GAP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^[)\]]?[\s._-]*(?:(?:week|round|stage|day)[\s._-]*)?$")
        .expect("GAP regex is valid")
});

/// `Chapter 19`. A film's chapters have one digit: `Night Ferry Chapter 2`.
static CHAPTER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:^|[\s._-])(?P<word>chapter[\s._-]+)$").expect("CHAPTER regex is valid")
});

/// What shows that a number counts: `13 - Low Tide`, `13 END`, and `13 seriya`, the Russian
/// episode in Latin letters.
static SET_OFF: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(?:(?: - |_-_|\.-\.)\p{Alphabetic}|[\s._\-\[(]*(?:end|fin|seriya)(?:[^\p{Alphabetic}]|$))",
    )
    .expect("SET_OFF regex is valid")
});

/// Where a number stands.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    BehindSeason,
    /// Behind the year that ends the title, or a part: `Night Ferry Part 2 05`.
    BehindYear,
    /// The last thing in the title.
    AtTheEnd,
    /// With more of the title behind it.
    BeforeWords,
    BehindTags,
}

struct Number {
    text: Range<usize>,
    digits: usize,
    /// The last one of a run.
    last: Option<u32>,
    value: u32,
    place: Place,
    is_padded: bool,
    /// Three or four digits: a season and an episode, or an episode that counts on.
    is_long: bool,
    /// A dash and a title behind it, or `END`.
    is_set_off: bool,
    /// Where `Chapter` starts in front of it.
    chapter: Option<usize>,
}

/// The file's name, and what is known about it.
struct Numbers<'a> {
    input: &'a str,
    /// The file's name.
    name: &'a str,
    division: &'a Division,
    matches: &'a [MatchSpan],
    in_season_folder: bool,
}

fn episode_numbers<'a>(
    input: &'a str,
    division: &'a Division,
    matches: &'a [MatchSpan],
) -> Option<Numbers<'a>> {
    let fn_start = crate::filename_start(input);
    let is_marker = |m: &MatchSpan| match m.property {
        Property::Date => m.start >= fn_start,
        p => matches!(
            p,
            Property::Episode | Property::AbsoluteEpisode | Property::Film | Property::Bonus
        ),
    };
    if matches.iter().any(is_marker)
        || is_dvd_file(&input[fn_start..])
        || division.given == Some(Given::Film)
    {
        return None;
    }
    Some(Numbers {
        input,
        name: &input[fn_start..],
        division,
        matches,
        in_season_folder: matches
            .iter()
            .any(|m| m.property == Property::Season && m.start < fn_start),
    })
}

/// The episode-number slot that could count on, given corroborating siblings.
/// Use the same boundaries and placement as the ordinary reader: padding
/// must not turn a date, measurement or a film's language suffix into an episode.
pub(crate) fn padded_episode_candidate(
    input: &str,
    division: &Division,
    matches: &[MatchSpan],
) -> Option<Range<usize>> {
    let numbers = episode_numbers(input, division, matches)?;
    let fn_start = input.len() - numbers.name.len();
    if matches
        .iter()
        .any(|m| m.property == Property::Season && m.start >= fn_start)
    {
        return None;
    }
    let number = numbers
        .in_order()
        .into_iter()
        .find(|n| numbers.judge(n, true).0)?;
    (number.digits == 3 && number.text.len() == 3 && number.value > 0).then_some(number.text)
}

/// Find the number that counts the episode of a file, if one does.
pub(crate) fn count_episodes(input: &str, division: &Division, matches: &mut Vec<MatchSpan>) {
    let Some(numbers) = episode_numbers(input, division, matches) else {
        return;
    };
    let fn_start = input.len() - numbers.name.len();
    let is_given = division.given == Some(Given::Episode);
    let is_season = |m: &MatchSpan| m.property == Property::Season;
    let mut found = Vec::new();
    let in_order = numbers.in_order();
    for number in &in_order {
        let (is_episode, why) = numbers.judge(number, false);
        let read_as = match is_episode {
            true => "an episode",
            false if matches!(number.place, Place::BehindYear | Place::BehindTags) => "no episode",
            false => "part of the title",
        };
        log(input, number.text.clone(), read_as, why);
        if is_episode {
            found = numbers.count(number);
            break;
        }
    }
    if found.is_empty() {
        found.extend(part_of_series(input).filter(|part| part.start >= fn_start));
    }
    if found.is_empty() && is_given && !matches.iter().any(|m| m.value == "Complete") {
        found = numbers.surest(&in_order);
    }
    // `Dark Harbor/Specials/Dark.Harbor.05.mkv`
    if !found.iter().chain(matches.iter()).any(is_season)
        && !found.is_empty()
        && let Some((start, end)) = specials_folder(input)
    {
        found.push(MatchSpan::new(start, end, Property::Season, "0").with_path_based());
    }
    matches.extend(found);
}

impl Numbers<'_> {
    /// The numbers that can count an episode, the surest first.
    fn in_order(&self) -> Vec<Number> {
        let mut numbers = Vec::new();
        let mut from = 0;
        while let Some(found) = NUMBER.captures_at(self.name, from) {
            let Some(text) = found.name("number") else {
                break;
            };
            from = found.name("last").map_or(text.end(), |last| last.end());
            numbers.extend(self.number(text.range(), found.name("last").map(|m| m.range())));
        }
        numbers.sort_by_key(|n| {
            Reverse(match n.place {
                Place::BehindSeason => 4,
                _ if n.is_padded => 3,
                _ if n.is_long => 2,
                Place::BehindYear => 1,
                _ => 0,
            })
        });
        numbers
    }

    /// The episode of a name that must have one: the last number that could count, or the 2 in
    /// `Night Ferry Part 2`.
    fn surest(&self, numbers: &[Number]) -> Vec<MatchSpan> {
        let behind = |number: &Number| &self.input[number.text.end..];
        let can_count = |number: &&Number| {
            !number.is_long && !is_measure(&self.input[number.text.clone()], behind(number))
        };
        let numbers = numbers.iter().filter(can_count);
        if let Some(number) = numbers.max_by_key(|n| (n.digits > 1, n.text.start)) {
            return self.count(number);
        }
        let fn_start = self.input.len() - self.name.len();
        let is_part = |m: &&MatchSpan| m.property == Property::Part && m.start >= fn_start;
        let has_season = self.matches.iter().any(|m| m.property == Property::Season);
        let part = self.matches.iter().find(is_part).filter(|_| !has_season);
        let property = Property::Episode;
        let episode = part.map(|part| MatchSpan {
            property,
            ..part.clone()
        });
        episode.into_iter().collect()
    }

    /// A number of the name, unless something else explains it.
    fn number(&self, text: Range<usize>, last: Option<Range<usize>>) -> Option<Number> {
        let fn_start = self.input.len() - self.name.len();
        let digits = &self.name[text.clone()];
        let value: u32 = digits.parse().ok()?;
        let is_padded = digits.starts_with('0') && (2..=3).contains(&digits.len());
        let is_long = !is_padded && digits.len() > 2;
        let digits = digits.len();
        // `05-06`, but not `2017-18` or `14-02`
        let last_value = last
            .as_ref()
            .and_then(|last| self.name[last.clone()].parse().ok());
        let last_value = last_value.filter(|&last| digits == 2 && value < last);
        let end = last
            .filter(|_| last_value.is_some())
            .map_or(text.end, |last| last.end);
        let text = fn_start + text.start..fn_start + end;
        let before = &self.input[fn_start..text.start];
        let behind = &self.input[text.end..];
        let is_claimed = |m: &MatchSpan| {
            !m.is_extension
                && m.property != Property::Week
                && m.start < text.end
                && text.start < m.end
        };
        if value == 0
            || text.start < self.division.known.unwrap_or(0)
            || self.matches.iter().any(is_claimed)
        {
            return None;
        }
        // `Night Ferry-05`, `the-harbor-33`, but not `VA-33` or `06-05`
        let is_attached = before.strip_suffix('-').is_some_and(|word| {
            let is_dashed = word.contains('-') && !word.contains([' ', '.', '_']);
            let can_count = is_dashed || (is_padded && digits == 2);
            word.ends_with(char::is_numeric) || (word.ends_with(char::is_alphabetic) && !can_count)
        });
        // `[01.24.57]`
        let in_brackets = before.rfind(['[', '(']) > before.rfind([']', ')'])
            && self.division.title.end < text.end;
        if is_attached
            || in_brackets
            || (is_long && !self.can_be_long(digits, value, before, behind))
        {
            return None;
        }
        let place = self.place(&text, is_padded, is_long)?;
        let chapter = CHAPTER.captures(before).and_then(|c| c.name("word"));
        Some(Number {
            place,
            digits,
            value,
            last: last_value,
            is_padded,
            is_long,
            is_set_off: SET_OFF.is_match(behind),
            chapter: chapter
                .filter(|_| digits == 2)
                .map(|word| fn_start + word.start()),
            text,
        })
    }

    fn place(&self, text: &Range<usize>, is_padded: bool, is_long: bool) -> Option<Place> {
        let fn_start = self.input.len() - self.name.len();
        let is_behind = |end: usize, gap: &Regex| {
            let between = self.input.get(end..text.start);
            between.is_some_and(|between| gap.is_match(between))
        };
        let mut seasons = self
            .matches
            .iter()
            .filter(|m| m.property == Property::Season && m.start >= fn_start)
            .peekable();
        if seasons.peek().is_some() {
            return seasons
                .any(|m| is_behind(m.end, &GAP) && text.len() > 1)
                .then_some(Place::BehindSeason);
        }
        let title = &self.division.title;
        let year = self
            .division
            .year
            .iter()
            .filter(|_| self.division.year_ends_title);
        let parts = self.matches.iter().filter(|m| m.property == Property::Part);
        let mut ends = year.map(|year| year.end).chain(parts.map(|part| part.end));
        let has_words = |text: &str| text.contains(char::is_alphanumeric);
        // The 01 in `Dark Harbor Menu 01`, but not in `Dark Harbor OVA 01`
        let mut extras = self.matches.iter().filter(|m| {
            m.property == Property::EpisodeDetails
                && !["OVA", "OAD", "ONA"].contains(&m.value.as_str())
        });
        // `Dark Harbor US 05`, `Dark Harbor PROPER 105`
        let mut tags = self.matches.iter().filter(|m| {
            let between = self.input.get(title.end..m.start);
            let is_next = between.is_some_and(|between| !has_words(between));
            is_next && (is_long || m.property == Property::Country)
        });
        // The 02 in `DivX.5.02`
        let is_decimal = self.input[..text.start]
            .strip_suffix('.')
            .is_some_and(|before| before.ends_with(|c: char| c.is_ascii_digit()));
        match () {
            _ if extras.any(|m| is_behind(m.end, &GAP)) => None,
            _ if text.len() > 1 && ends.any(|end| is_behind(end, &GAP)) => Some(Place::BehindYear),
            _ if tags.any(|m| is_behind(m.end, &GAP)) => Some(Place::AtTheEnd),
            _ if title.start <= text.start && text.end <= title.end => {
                // The show in `24.Redemption` is called that.
                let is_first = !has_words(&self.input[title.start..text.start]);
                let is_last = !has_words(&self.input[text.end..title.end]);
                let place = if is_last {
                    Place::AtTheEnd
                } else {
                    Place::BeforeWords
                };
                (!is_first).then_some(place)
            }
            _ if text.start < title.end || is_decimal => None,
            _ if is_padded => Some(Place::BehindTags),
            _ => None,
        }
    }

    /// `Dark.Harbor.2009.716`, but not `Harbor 237 2012`.
    fn can_be_long(&self, digits: usize, value: u32, before: &str, behind: &str) -> bool {
        let is_season = |m: &MatchSpan| m.property == Property::Season;
        let last_year = match before.trim_end().ends_with('-') && self.counts_through() {
            true => 2039,
            false => 2099,
        };
        // `1914-1918`
        let is_span = (1900..1920).contains(&value) && behind.starts_with('-');
        let is_year = digits == 4 && ((1920..=last_year).contains(&value) || is_span);
        let has_year = self.division.year.is_some();
        let counts_through = self.counts_through();
        let is_size = matches!(value, 1080 | 2160)
            || (value == 720 && !counts_through)
            || (has_year && matches!(value, 480 | 576 | 720));
        // `Harbor 101[DVDRip]`
        let has_bracket = behind.starts_with(['[', '(']);
        before.len() > 4
            && !(is_year || is_size || has_bracket)
            && !self.matches.iter().any(is_season)
    }

    /// `[Group] Night Ferry 113`: shows of fansub groups, anime above all, count on for
    /// years.
    fn counts_through(&self) -> bool {
        self.name.starts_with('[')
    }

    /// Whether a number counts an episode, and why. The first question that applies
    /// decides.
    fn judge(&self, number: &Number, counts_through: bool) -> (bool, &'static str) {
        let text = &self.input[number.text.clone()];
        let behind = &self.input[number.text.end..];
        let has_two = number.digits > 1;
        let is_word = |text: &str| text.starts_with(char::is_alphabetic);
        let year = self.division.year.as_ref();
        let has_year = match number.is_long {
            true => year.is_some_and(|year| number.text.end <= year.start),
            false => year.is_some(),
        };
        let is_film = match number.is_long {
            true => path_hints_movie(self.input),
            false => says_film(self.input),
        };
        match number.place {
            _ if is_measure(text, behind) => (false, "it measures something"),
            Place::BehindSeason => (true, "a season is right in front of it"),
            _ if self.in_season_folder && has_two => (true, "its folder is a season's"),
            _ if is_film => (false, "its name or a folder says that it is a film"),
            Place::BehindYear if is_date(behind) => (false, "another number is right behind it"),
            // `Night Ferry (2017)_05_Spain`, as some subtitles are named
            Place::BehindYear if behind.strip_prefix('_').is_some_and(is_word) => {
                (false, "it counts the languages of a film")
            }
            Place::BehindYear => (true, "a year or a part is right in front of it"),
            _ if has_year => (false, "the year says that it is a film"),
            _ if number.is_long && self.counts_through() => {
                (true, "a fansub name counts its episodes through")
            }
            _ if number.is_long && counts_through => {
                (true, "context can count its episodes through")
            }
            _ if number.is_long => match (number.value / 100, number.value % 100) {
                (1..=30, 1..40) => (true, "it can be a season and an episode"),
                _ => (false, "no season has that many episodes"),
            },
            _ if has_two && number.is_set_off => (true, "a title or its end is set off behind it"),
            _ if number.chapter.is_some() => (true, "films rarely have so many chapters"),
            _ if number.is_padded => (true, "it starts with a zero"),
            _ if self.has_cut() => (false, "it is a cut of a film"),
            // `Harbor 13/Harbor 13.mkv`
            _ if self.is_folder(number.text.end) => (false, "its folder is called that, too"),
            Place::BeforeWords if !self.counts_through() => (false, "more of the title follows"),
            _ if !has_two => (false, "a single digit counts films more often"),
            _ => (
                true,
                "films rarely count that far, and no year says that it is one",
            ),
        }
    }

    /// `Harbor 30 Extended.mkv`, but not `Harbor 30 Uncensored.mkv`
    fn has_cut(&self) -> bool {
        self.matches.iter().any(|m| match m.property {
            Property::Edition => !["Uncensored", "Uncut", "Unrated"].contains(&m.value.as_str()),
            _ => m.value == "3D",
        })
    }

    /// Whether a folder is called like the title up to `end`: `Harbor 13/Harbor 13.mkv`.
    fn is_folder(&self, end: usize) -> bool {
        let title = self.input.get(self.division.title.start..end);
        let title = letters(title.unwrap_or_default());
        let folders = &self.input[..self.input.len() - self.name.len()];
        folders
            .split(['/', '\\'])
            .any(|folder| letters(folder) == title)
    }

    /// The matches of a number that counts.
    fn count(&self, number: &Number) -> Vec<MatchSpan> {
        let mut text = number.text.clone();
        let (mut season, mut first) = (None, number.value);
        if number.is_long && !self.counts_through() {
            (season, first) = (Some(first / 100), first % 100);
        }
        let mut last = number.last.unwrap_or(first);
        // `Night.Ferry.02.05`: a season and an episode
        let next = self.input[text.end..].get(..3);
        if number.is_padded
            && number.digits == 2
            && let Some(next) = next.filter(|next| next.starts_with([' ', '.', '_']))
            && let Some(episode) = next[1..].strip_prefix('0').and_then(|n| n.parse().ok())
            && !self.input[text.end + 3..].starts_with(char::is_alphanumeric)
        {
            season = (!self.in_season_folder).then_some(first);
            (first, last) = (episode, episode);
            text.end += 3;
        }
        // `Night Ferry Chapter 19`, but not `Chapter 19`
        let chapter = number.chapter.filter(|&at| at > self.division.title.start);
        text.start = chapter.unwrap_or(text.start);
        let season = season.map(|season| (Property::Season, season));
        let episodes: RangeInclusive<u32> = first..=last;
        let episodes = episodes.map(|episode| (Property::Episode, episode));
        let found = season.into_iter().chain(episodes).map(|(property, value)| {
            MatchSpan::new(text.start, text.end, property, value.to_string())
                .with_priority(crate::priority::HEURISTIC)
                .with_source(Origin::Heuristic)
        });
        found.collect()
    }
}

/// `2017.12.10`, but not `2017.12.1080p`
fn is_date(behind: &str) -> bool {
    let rest = behind.trim_start_matches([' ', '.', '_', '-']);
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    (1..=2).contains(&digits)
}
