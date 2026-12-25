//! What the caller says a name is: a film or an episode.
//!
//! It settles what the name leaves open: the 13 in `Night Ferry 13`. What the name says clearly
//! counts more, because a wrong answer for a whole library would ruin its episodes: `S01E05`,
//! `Episode 5`, ` - 05`, and a season's folder.

use crate::hunch_result::MediaType;
use crate::matcher::span::{MatchSpan, Property};
use crate::priority;
use crate::properties::title::{is_numbered, is_season_name};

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
        let fn_start = crate::filename_start(input);
        let is_year = |m: &MatchSpan| m.property == Property::Year && m.start >= fn_start;
        let has_year = matches.iter().any(is_year);
        if matches
            .iter()
            .any(|m| is_clear(input, fn_start, has_year, m))
        {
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

/// Whether a match clearly says that the name is an episode's or a season's.
fn is_clear(input: &str, fn_start: usize, has_year: bool, m: &MatchSpan) -> bool {
    let text = input.get(m.start..m.end).unwrap_or_default();
    let is_in_file = m.start >= fn_start;
    match m.property {
        // Not the numbers in `01 - Night Ferry.mkv` and `Night Ferry (2017) - 5.1`
        Property::Episode | Property::AbsoluteEpisode => {
            let is_number = !text.contains(char::is_alphabetic);
            let is_loose = m.start == fn_start || has_year;
            is_in_file && m.priority > priority::HEURISTIC && !(is_number && is_loose)
        }
        Property::Season if is_in_file => {
            text.starts_with(['S', 's']) && !text[1..].contains(char::is_alphabetic)
        }
        Property::Season => {
            let start = crate::filename_start(&input[..m.start]);
            let folder = input[start..].split(['/', '\\']).next().unwrap_or_default();
            is_numbered(folder) || is_season_name(folder)
        }
        _ => false,
    }
}
