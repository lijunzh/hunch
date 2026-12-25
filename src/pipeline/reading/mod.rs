//! Reads a path the way a person does: the folders first, then the file. In each name, what
//! is clear comes first, then what is doubtful, and what is left is a title.
//!
//! This is meant to be the one way for every type of media. Songs use it first ([`music`]);
//! films and shows are still read by the rest of the pipeline and are to follow. What all of
//! them need is here:
//!
//! - the names of a path ([`names`]),
//! - the year of a name ([`year_of`]),
//! - the number in front of a name ([`numbers::in_front`]): a track, an episode, or a film's
//!   place in a collection,
//! - and what was found, each with its reason ([`Reading`]).
//!
//! What differs is whose titles a path has. Each type says that in a file of its own.

pub(crate) mod music;
pub(crate) mod named;
pub(crate) mod numbers;

use std::ops::Range;

use log::debug;

use crate::matcher::span::{MatchSpan, Property};

/// Something a path says, where, and why it was read that way.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Found {
    pub(crate) property: Property,
    pub(crate) text: Range<usize>,
    pub(crate) value: String,
    pub(crate) why: &'static str,
}

/// What a path says, in the order in which it was read.
#[derive(Debug, Default)]
pub(crate) struct Reading {
    found: Vec<Found>,
    /// Whether another reading would do as well.
    is_guess: bool,
}

impl Reading {
    /// Add what was found, unless nothing is left of it.
    fn add(
        &mut self,
        property: Property,
        text: Range<usize>,
        value: impl Into<String>,
        why: &'static str,
    ) {
        let value = value.into();
        if !value.is_empty() {
            self.found.push(Found {
                property,
                text,
                value,
                why,
            });
        }
    }

    pub(crate) fn get(&self, property: Property) -> Option<&Found> {
        self.found.iter().find(|found| found.property == property)
    }

    /// The matches for the result. The reasons go to the log (`hunch --verbose`).
    pub(crate) fn into_matches(self, path: &str) -> Vec<MatchSpan> {
        let into_match = |found: Found| {
            let text = &path[found.text.clone()];
            debug!(
                "'{text}' is the {} \"{}\": {}",
                found.property, found.value, found.why
            );
            MatchSpan::new(
                found.text.start,
                found.text.end,
                found.property,
                found.value,
            )
        };
        self.found.into_iter().map(into_match).collect()
    }
}

/// The names in a path: its folders, the outermost first, and the file with its ending.
/// `..`, `.` and `C:` are no names.
pub(crate) fn names(path: &str) -> (Vec<Range<usize>>, Range<usize>) {
    let file = crate::filename_start(path);
    let mut at = 0;
    let folders = path[..file].split_inclusive(['/', '\\']).map(|folder| {
        let start = at;
        at += folder.len();
        start..at - 1
    });
    let is_name = |folder: &Range<usize>| {
        let name = &path[folder.clone()];
        !name.is_empty() && !matches!(name, "." | "..") && !(name.len() == 2 && name.ends_with(':'))
    };
    (folders.filter(is_name).collect(), file..path.len())
}

/// Which of the years in a name is its own, and why.
///
/// `years` are where the name has one, `dates` where a day is given: the show in
/// `Late Desk 2015 - 2024-03-15` is from 2015.
pub(crate) fn year_of(
    path: &str,
    name: &Range<usize>,
    mut years: Vec<Range<usize>>,
    dates: &[Range<usize>],
) -> Option<(Range<usize>, &'static str)> {
    years.retain(|year| name.start <= year.start && year.end <= name.end);
    years.sort_by_key(|year| year.start);
    let is_in_date = |year: &Range<usize>| {
        let mut dates = dates.iter();
        dates.any(|date| date.start < year.end && year.start < date.end)
    };
    let is_in_brackets =
        |start: usize, end: usize| path[..start].ends_with('(') && path[end..].starts_with(')');
    // `Dark Harbor (2011-2017)/`, `(2011 – 2017)`, `(2011 to 2017)`
    years.dedup_by(|next, year| {
        let between = path.get(year.end..next.start).unwrap_or_default();
        let is_range =
            is_in_brackets(year.start, next.end) && ["-", "–", "—", "to"].contains(&between.trim());
        let is_joined = !is_in_date(next) && (is_range || between == "-");
        if is_joined {
            year.end = next.end;
        }
        is_joined || year.start == next.start
    });
    let in_brackets = years
        .iter()
        .find(|year| is_in_brackets(year.start, year.end));
    let last = || {
        let mut behind = years.iter().rev();
        behind.find(|year| year.start > name.start && !is_in_date(year))
    };
    match in_brackets {
        Some(year) => Some((year.clone(), "it is in brackets")),
        None => {
            let year = last().or(years.last())?;
            Some((year.clone(), "it is the last one in the name"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn years_in(path: &str) -> Vec<Range<usize>> {
        let years = crate::properties::year::find_matches(path);
        years.iter().map(|m| m.start..m.end).collect()
    }

    #[test]
    fn a_path_has_folders_and_a_file() {
        let path = "/Music/../Harbor Lights/03 - Low Tide.flac";
        let (folders, file) = names(path);
        let folders: Vec<_> = folders.into_iter().map(|folder| &path[folder]).collect();
        assert_eq!(folders, ["Music", "Harbor Lights"]);
        assert_eq!(&path[file], "03 - Low Tide.flac");
        assert_eq!(names(r"C:\Low Tide"), (vec![], 3..11));
        assert_eq!(names("Harbor Lights/").1, 14..14);
    }

    #[test]
    fn the_year_in_brackets_counts_before_others() {
        let own_year = |path: &str| {
            let (year, _) = year_of(path, &(0..path.len()), years_in(path), &[])?;
            Some(path[year].to_string())
        };
        assert_eq!(own_year("1999 (2017)").as_deref(), Some("2017"));
        assert_eq!(own_year("Night Ferry (2017) 2018").as_deref(), Some("2017"));
        assert_eq!(own_year("Night Ferry 2017 2018").as_deref(), Some("2018"));
        assert_eq!(own_year("1984").as_deref(), Some("1984"));
        assert_eq!(
            own_year("Dark Harbor (2011-2017)").as_deref(),
            Some("2011-2017")
        );
        assert_eq!(own_year("Night Ferry"), None);
    }

    #[test]
    fn a_day_is_no_year_if_there_is_another() {
        let path = "Late Desk 2015 - 2024-03-15";
        let day = 17..27;
        let dates = std::slice::from_ref(&day);
        let (year, _) = year_of(path, &(0..path.len()), years_in(path), dates).unwrap();
        assert_eq!(&path[year], "2015");
    }
}
