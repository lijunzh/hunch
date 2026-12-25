//! What the folders say about a file: whose it is, and which season, disc or year.

use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use super::super::music;
use super::marks::year_in;
use super::{Kind, Sides, regex, trim};

/// Folders of a whole library, besides those that music has
const STORES: &[&str] = &[
    "audio book",
    "audio books",
    "audiobook",
    "books",
    "music video",
    "music videos",
    "musicvideos",
    "podcast",
    "sport",
    "sports",
];

/// What the folders say: whose files are in them, and which season, disc or year.
#[derive(Default)]
pub(super) struct Folders {
    /// The folders that can name somebody or something, the outermost first
    pub(super) names: Vec<Range<usize>>,

    pub(super) season: Option<(Range<usize>, String)>,
    pub(super) disc: Option<(Range<usize>, String)>,
    /// `2017/`, `2017-2018/`
    pub(super) year: Option<Range<usize>>,
}

impl Folders {
    pub(super) fn new(path: &str, folders: Vec<Range<usize>>, kind: Kind) -> Self {
        static SEASON: LazyLock<Regex> = LazyLock::new(|| {
            regex(
                r"^(?i:season|series|staffel|saison|temporada|stagione|s)[\s._-]*0*(?P<season>\d{1,4})\b[^\p{L}]*$",
            )
        });
        // `12`, `2017`, `2017-18`, `1999-06`, `201706`
        static ONLY_NUMBERS: LazyLock<Regex> =
            LazyLock::new(|| regex(r"^(?:\d{1,4}|\d{6}|\d{8})(?:[\s._-]+\d{1,4})*$"));
        let folders = folders.into_iter().map(|folder| trimmed(path, folder));
        let folders: Vec<_> = folders.collect();
        let is_store = |folder: &Range<usize>| {
            let text = &path[folder.clone()];
            STORES.iter().any(|store| text.eq_ignore_ascii_case(store))
        };
        let mut names = music::named(path, folders.clone()).0;
        if let Some(store) = names.iter().rposition(is_store) {
            names.drain(..=store);
        }
        // The folders of the library, with the years between them
        let first = names.first();
        let below = folders
            .into_iter()
            .skip_while(|folder| Some(folder) != first);
        let mut below: Vec<_> = below.collect();
        let mut all = Self::default();
        // From the file upwards, until a folder is a name
        while let Some(last) = below.last().cloned() {
            let text = &path[last.clone()];
            if let Some(season) = SEASON.captures(text) {
                all.season = Some((last, season["season"].to_string()));
            } else if let Some(disc) = music::disc_in(text) {
                all.disc = Some((last, disc));
            } else if is_year(text.get(..4).unwrap_or_default()) && ONLY_NUMBERS.is_match(text) {
                all.year = Some(last);
            } else if !ONLY_NUMBERS.is_match(text) || kind.sides == Sides::Author && text.len() > 2
            {
                break;
            }
            below.pop();
        }
        names.retain(|name| below.contains(name));
        // The name of a book's folder is taken apart as a whole.
        if kind.sides != Sides::Author
            && let Some(last) = names.last_mut()
            && let Some(year) = year_in(path, last, kind)
        {
            // `Harbor League 2017/`, `2017 Harbor Open/`
            *last = if year.start == last.start {
                trim(path, year.end..last.end)
            } else {
                trim(path, last.start..year.start)
            };
            all.year = all.year.or(Some(year));
        }
        all.names = names;
        all
    }

    /// The folder of a book: the one above its parts, or the year in `Mara Quill/1984/01.mp3`.
    pub(super) fn take_book(&mut self) -> Option<Range<usize>> {
        match &*self.names {
            [] | [_] if self.year.is_some() => self.year.take(),
            _ => self.names.pop(),
        }
    }
}

/// A folder's name without the spaces around it.
fn trimmed(path: &str, folder: Range<usize>) -> Range<usize> {
    let text = &path[folder.clone()];
    let start = folder.end - text.trim_start().len();
    start..start + text.trim().len()
}

pub(super) fn is_year(text: &str) -> bool {
    matches!(text.parse(), Ok(1900..=2099))
}
