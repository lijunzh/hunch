//! What divides a name: its dashes and pipes, and the day, the number and the year in it.

use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use super::{
    CLOSED, Kind, OPEN, Sides, end_of_title, is_name, open_bracket, regex, trim, without_brackets,
};
use crate::hunch_result::MediaType;
use crate::pipeline::reading::music;
use crate::properties::episodes::letters;
use crate::properties::{date, year};

/// What stands between a part and the one before.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Joint {
    /// ` - `
    Dash,
    /// The dash of a release's name: `Harbor_Lights-Low_Tide`
    Hyphen,
    /// ` | `
    Pipe,
    /// A day, a number or a year, or nothing at the start of a name
    Mark,
}

/// What stands between two dashes or pipes.
pub(super) struct Segment {
    pub(super) text: Range<usize>,
    pub(super) joint: Joint,
}

/// The segments of a name.
pub(super) fn segments(path: &str, name: &Range<usize>, sides: Sides) -> Vec<Segment> {
    // `Harbor - Tide`, `Harbor.-.Tide`, `Harbor | Tide`, `Harbor _ Tide`, `港灯-夜航`
    static BETWEEN: LazyLock<Regex> = LazyLock::new(|| {
        regex(
            r"[\s_.]+[-–—]+[\s_.]+|[\s_]*(?P<pipe>[|｜])[\s_]*|\s_\s|(?P<before>[\p{Han}\p{Hiragana}\p{Katakana}])[-–—]",
        )
    });
    let text = &path[name.clone()];
    let is_outside = |at: usize| open_bracket(&text[..at]).is_none();
    let cuts = BETWEEN.captures_iter(text).filter_map(|found| {
        let whole = found.get(0)?;
        // The dot of `Quill, M. J. - Low Tide` isn't between them.
        let has_dot = whole.as_str().starts_with(". ");
        let start = found
            .name("before")
            .map_or(whole.start() + usize::from(has_dot), |before| before.end());
        let joint = found.name("pipe").map_or(Joint::Dash, |_| Joint::Pipe);
        is_outside(whole.start()).then_some((start..whole.end(), joint))
    });
    let mut cuts: Vec<_> = cuts.collect();
    // `Harbor_Lights-Low_Tide-2017`, `Quill-Tide-1080p`, as releases are written. For sport and
    // podcasts, the hyphen of `All-Star.Game` is more likely.
    let is_release =
        is_glued(text) && (text.contains(['_', '.']) || path[name.end..].starts_with('-'));
    if cuts.is_empty() && is_release && sides != Sides::AroundNumber {
        let is_digit = |c: char| c.is_ascii_digit();
        // `2017-05-12-Harbor_Lights`
        let is_in_day =
            |at: usize| text[..at].ends_with(is_digit) && text[at + 1..].starts_with(is_digit);
        let hyphens = text.match_indices('-').map(|(at, _)| at);
        let hyphens = hyphens.filter(|at| is_outside(*at) && !is_in_day(*at));
        cuts = hyphens.map(|at| (at..at + 1, Joint::Hyphen)).collect();
    }
    let mut segments = Vec::new();
    let (mut start, mut joint) = (0, Joint::Mark);
    for (cut, next) in cuts
        .into_iter()
        .chain([(text.len()..text.len(), Joint::Mark)])
    {
        segments.push(Segment {
            text: name.start + start..name.start + cut.start,
            joint,
        });
        (start, joint) = (cut.end, next);
    }
    segments
}

/// Whether a name has no spaces, as releases are written.
pub(super) fn is_glued(name: &str) -> bool {
    !name.contains(char::is_whitespace)
}

/// What divides a name besides its dashes: where, and its value.
#[derive(Default, Debug)]
pub(super) struct Marks {
    pub(super) day: Option<(Range<usize>, String)>,
    pub(super) season: Option<(Range<usize>, String)>,
    pub(super) episode: Option<(Range<usize>, String)>,
    /// The first year, with the second one of `2017-18`
    pub(super) year: Option<Range<usize>>,
    /// Everything that they take in the name, with the words beside them
    pub(super) texts: Vec<Range<usize>>,
}

impl Marks {
    pub(super) fn new(
        path: &str,
        name: &Range<usize>,
        segments: &[Segment],
        kind: Kind,
        has_folder: bool,
    ) -> Self {
        let mut marks = Self::default();
        let is_title = |mark: &Range<usize>| is_title(path, mark, segments, kind, has_folder);
        let day = date::find_matches(&path[name.clone()]).into_iter().next();
        let day = day.map(|day| (name.start + day.start..name.start + day.end, day.value));
        if let Some((text, day)) = day.filter(|(text, _)| !is_title(text)) {
            marks.texts.push(text.clone());
            marks.day = Some((text, day));
        }
        let mut years = years_of(path, name, segments, kind);
        years.retain(|(year, _)| !marks.take(year));
        if kind.sides == Sides::AroundNumber {
            marks.find_number(path, segments);
            years.retain(|(year, _)| !marks.take(year));
        }
        // The first one that is sure, or else the last one
        let (sure, others): (Vec<_>, Vec<_>) = years.iter().partition(|(_, is_sure)| *is_sure);
        let mut years = sure.into_iter().chain(others.into_iter().rev());
        if let Some((year, _)) = years.find(|(year, _)| !is_title(year)) {
            // The genre in `(2017 Rock)` goes with the year, or it would be a name of its own.
            let behind = &path[year.end..name.end];
            let close = year.end + behind.find(CLOSED).unwrap_or(0);
            let has_genre = kind.media_type == MediaType::Music
                && path[..year.start].ends_with(OPEN)
                && music::year_with_genre(&path[year.start..close]).is_some();
            marks
                .texts
                .push(year.start..if has_genre { close } else { year.end });
            marks.year = Some(year.clone());
        }
        marks.texts.sort_by_key(|mark| mark.start);
        marks
    }

    /// Whether a mark has this text already.
    fn take(&self, text: &Range<usize>) -> bool {
        let mut marks = self.texts.iter();
        marks.any(|mark| mark.start < text.end && text.start < mark.end)
    }

    /// The number of an episode or a round. Without a word in front of it, it can also be the day's.
    fn find_number(&mut self, path: &str, segments: &[Segment]) {
        // `S01E05`, `S2017E05`, `Episode 12`, `#12`, `Round 8`, `HarborTalkEp12`
        static MARKED: LazyLock<Regex> = LazyLock::new(|| {
            regex(concat!(
                r"(?:^|[\s._-])(?i:s(?P<season>\d{1,4})[\s._-]*e(?P<of_season>\d{1,4})",
                r"|(?:episode|eps?|round|r|week)[\s._#]*(?P<marked>\d{1,4}))\b",
                r"|(?:Episode|Ep|EP|#)[\s._]*(?P<glued>\d{1,4})",
            ))
        });
        // `Harbor Talk 12`, `HarborTalk12`
        static BARE: LazyLock<Regex> =
            LazyLock::new(|| regex(r"(?:^|[\s._-]|[A-Za-z])(?P<bare>\d{1,3})(?:[\s._-]|$)"));
        let patterns: &[&Regex] = match self.day {
            Some(_) => &[&MARKED],
            None => &[&MARKED, &BARE],
        };
        for (pattern, segment) in patterns
            .iter()
            .flat_map(|pattern| segments.iter().map(move |segment| (pattern, segment)))
        {
            let Some(found) = pattern.captures(&path[segment.text.clone()]) else {
                continue;
            };
            let start = segment.text.start;
            let shift = |part: regex::Match| start + part.start()..start + part.end();
            let mark = |number: regex::Match| (shift(number), value(number.as_str()));
            self.season = found.name("season").map(mark);
            self.episode = found.iter().flatten().last().map(mark);
            self.texts
                .extend(found.name("bare").or(found.get(0)).map(shift));
            return;
        }
    }
}

fn is_sport(kind: Kind) -> bool {
    kind.media_type == MediaType::Sport
}

/// The years that can be the name's own, with the second one of `2017-18`, and whether that is
/// sure. A year in the middle of a title isn't there: `The 2017 Night Ferry`.
fn years_of(
    path: &str,
    name: &Range<usize>,
    segments: &[Segment],
    kind: Kind,
) -> Vec<(Range<usize>, bool)> {
    static OF: LazyLock<Regex> = LazyLock::new(|| regex(r"(?i)[\s._]of[\s._]$"));
    // `2017-18`, `2017/18`, `2017.2018`, `1998–2004`
    static SECOND: LazyLock<Regex> = LazyLock::new(|| {
        regex(r"^(?:[-–—/](?P<short>\d{2})|[-–—/._](?P<long>(?:19|20)\d{2}))(?:\W|_|$)")
    });
    let mut years = Vec::new();
    let mut until = name.start;
    for year in year::find_matches(path).iter().map(|m| m.start..m.end) {
        let is_around =
            |segment: &Segment| segment.text.start <= year.start && year.end <= segment.text.end;
        let Some(at) = segments.iter().position(is_around) else {
            continue;
        };
        if year.start < until {
            continue;
        }
        let text = &segments[at].text;
        let mut own = year.clone();
        let mut is_span = false;
        let first: u32 = path[year.clone()].parse().unwrap_or(0);
        if let Some(second) = SECOND.captures(&path[year.end..text.end])
            && let Some(number) = second.name("short").or(second.name("long"))
        {
            let next: u32 = number.as_str().parse().unwrap_or(0);
            let is_season = next % 100 == (first + 1) % 100;
            // `Live.2003.2006.1080p` is from 2006.
            is_span = !second[0].starts_with(['.', '_']);
            if is_season || is_span {
                own.end = year.end + number.end();
            }
        }
        until = own.end;
        let (before, behind) = (&path[text.start..own.start], &path[own.end..text.end]);
        if let Some(open) = open_bracket(before) {
            // `(2017)`, `(Unabridged, 2017)`, `(2017 Rock)`, but not `(Remastered 2011)` or `(2017 Remaster)`
            let close = behind.find(CLOSED).unwrap_or(behind.len());
            let inner = format!("{}{}", &before[open..], &behind[..close]);
            let full_inner = path[text.start + open..own.end + close].trim_start_matches(OPEN);
            if letters(&inner).is_empty()
                || inner.to_lowercase().contains("abridged")
                || (kind.media_type == MediaType::Music
                    && letters(&behind[close..]).is_empty()
                    && music::year_with_genre(full_inner).is_some())
            {
                years.push((year, true));
            }
            continue;
        }
        let is_first = letters(before).is_empty();
        let is_at_end = !is_name(path, trim(path, own.end..text.end), kind.words);
        // `The 2017 Night Ferry`, `1998–2004`, `Best of 2017`, `Harbor 1979 - Low Tide`
        let is_of_title = is_span
            || OF.is_match(before)
            || !is_at_end
            || kind.media_type == MediaType::Podcast
            || kind.sides == Sides::ArtistFirst && at == 0 && segments.len() > 1;
        if is_first && is_at_end && at + 1 < segments.len() {
            years.push((own, true));
        } else if is_sport(kind) || !is_of_title {
            years.push((own, false));
        }
    }
    years
}

/// `Mara Quill - 1984`, `1984.m4b`: whether a year or a day is the title of a song or a book,
/// because nothing else can be.
fn is_title(
    path: &str,
    year: &Range<usize>,
    segments: &[Segment],
    kind: Kind,
    has_folder: bool,
) -> bool {
    if kind.sides == Sides::AroundNumber {
        return false;
    }
    let is_year = |segment: &Segment| {
        let text = without_brackets(path, trim(path, segment.text.clone()));
        let end = text.start + end_of_title(kind.words, &path[text.clone()]);
        trim(path, text.start..end) == *year
    };
    let is_other =
        |segment: &&Segment| !is_year(segment) && is_name(path, segment.text.clone(), kind.words);
    let others = segments.iter().filter(is_other).count() + usize::from(has_folder);
    let at = segments.iter().position(is_year);
    // `2017 - Night Ferry` has both.
    others < 2 && at.is_some_and(|at| at > 0 || segments.len() == 1)
}

/// The year behind the name of a folder: `Night Ferry (2017)/`, `Harbor League 2017-18/`, but not
/// `Harbor 1979/`.
pub(super) fn year_in(path: &str, folder: &Range<usize>, kind: Kind) -> Option<Range<usize>> {
    let segments = segments(path, folder, kind.sides);
    let mut years = years_of(path, folder, &segments, kind).into_iter();
    let year = years.rfind(|(_, is_sure)| *is_sure || is_sport(kind));
    year.map(|(year, _)| year)
}

/// A year among the tags behind a title: `Harbor_Lights-Low_Tide-1080p-2017-GRP`.
pub(super) fn year_behind(path: &str, rest: Range<usize>) -> Option<Range<usize>> {
    let years = year::find_matches(path);
    let mut years = years.iter().map(|m| m.start..m.end);
    years.find(|year| rest.start <= year.start && year.end <= rest.end)
}

/// A number without the zeros in front of it.
fn value(number: &str) -> String {
    number.parse::<u32>().unwrap_or(0).to_string()
}
