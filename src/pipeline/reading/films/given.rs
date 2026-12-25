//! What the caller says a name is: a film or an episode.
//!
//! It settles what the name leaves open: the 13 in `Night Ferry 13`. What the name says clearly
//! counts more, because a wrong answer for a whole library would ruin its episodes: `S01E05`,
//! `Episode 5`, ` - 05`, and a season's folder.

use std::sync::LazyLock;

use regex::Regex;

use crate::hunch_result::MediaType;
use crate::matcher::span::{MatchSpan, Property};
use crate::priority;
use crate::properties::episodes::{letters, specials_folder};

/// The rest of `5.1` or `1.3GB` behind the 5 or the 1.
static DECIMAL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\.\d{1,2}(?:\D|$)").expect("DECIMAL regex is valid"));

/// A number behind a season: `Season 2 05`, but not `Season 2 1080p`.
static COUNTS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[\s._-]+\d{2,3}(?:\W|_|$)").expect("COUNTS regex is valid"));

/// The type that the caller knows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Given {
    Film,
    Episode,
}

impl Given {
    pub(crate) fn of(media_type: MediaType) -> Option<Self> {
        match media_type {
            MediaType::Movie => Some(Self::Film),
            MediaType::Episode => Some(Self::Episode),
            _ => None,
        }
    }

    /// The same, unless the name clearly says that it is no film. In a film's name, what only
    /// could count an episode is part of the title: `Open Harbor Season 2`, `Harbor Final 2`.
    pub(super) fn check(self, input: &str, matches: &mut Vec<MatchSpan>) -> Option<Self> {
        if self == Self::Episode {
            return Some(self);
        }
        if says_episode(input, matches) {
            return None;
        }
        // Not the tag `SP`
        let is_word = |m: &MatchSpan| {
            let text = input.get(m.start..m.end).unwrap_or_default();
            ["final", "pilot", "special"].contains(&text.to_lowercase().as_str())
        };
        matches.retain(|m| match m.property {
            Property::Episode | Property::AbsoluteEpisode | Property::Season => false,
            Property::EpisodeDetails => !is_word(m),
            _ => true,
        });
        Some(self)
    }

    /// The type of a name that looks like one: an extra stays one.
    pub(crate) fn settle(self, looks_like: &'static str) -> &'static str {
        match self {
            _ if looks_like == "extra" => looks_like,
            Self::Film => MediaType::Movie.as_str(),
            Self::Episode => MediaType::Episode.as_str(),
        }
    }
}

/// Whether a name clearly says that it is an episode's or a season's.
fn says_episode(input: &str, matches: &[MatchSpan]) -> bool {
    let fn_start = crate::filename_start(input);
    let file = letters(&input[fn_start..]);
    let is_pack = |m: &MatchSpan| m.property == Property::Other && m.value == "Complete";
    let seasons = matches.iter().filter(|m| m.property == Property::Season);
    let is_clear = |m: &MatchSpan| {
        let text = input.get(m.start..m.end).unwrap_or_default();
        // The match of ` - 05.` has the dot, too.
        let behind = &input[m.start + text.trim_end_matches('.').len()..];
        let has = |is: fn(char) -> bool| text.contains(is);
        match m.property {
            // Not the numbers in `01 - Night Ferry.mkv` and `Night Ferry - 5.1`
            Property::Episode | Property::AbsoluteEpisode if m.priority > priority::HEURISTIC => {
                let is_first = m.start <= fn_start;
                has(char::is_alphabetic) || !(is_first || DECIMAL.is_match(behind))
            }
            // `S02`, `第二季`, but not the film `Open Harbor Season 2 (2017)`, unless a number is
            // behind it, or its folder says it and not the file
            Property::Season => {
                let is_word =
                    text.is_ascii() && has(|c| c.is_alphabetic() && !c.eq_ignore_ascii_case(&'s'));
                let start = crate::filename_start(&input[..m.start]);
                !is_word
                    || COUNTS.is_match(&input[m.end..])
                    || (m.start < fn_start && !file.starts_with(&letters(&input[start..m.end])))
            }
            _ => false,
        }
    };
    matches.iter().any(is_clear)
        || (seasons.clone().count() > 0 && matches.iter().any(is_pack))
        || seasons.count() > 1
        || specials_folder(input).is_some()
}
