//! Year detection (4-digit years in a reasonable range).
//!
//! ## Why this lives in Rust (not `src/rules/`)
//!
//! Year-range validation (only `(?:19|20)\d{2}` are accepted, plus
//! contextual disambiguation against episode numbers) wraps the regex
//! match. The regex itself is one line; the validation logic is the
//! rest.

use regex::Regex;

use crate::matcher::span::{MatchSpan, Property};
use std::sync::LazyLock;

const MIN_YEAR: i32 = 1920;
/// 1900 to 1919 can also be something else, so it needs the evidence of
/// [`is_early_film_year`].
const MIN_EARLY_YEAR: i32 = 1900;
const MAX_YEAR: i32 = 2029;

static YEAR_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:19|20)\d{2}").expect("YEAR_RE regex is valid"));

static EPISODE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)s\d+[ ._-]?e\d|\d+x\d").expect("EPISODE_RE regex is valid"));

/// `1914-1918`, `1912-04-15`, and the marker of an episode or a season.
static BEHIND_NO_YEAR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)^(?:-\d|[ ._]\d{1,2}[ ._]\d{1,2}\b",
        r"|.*(?:s\d+[ ._-]?e\d|\b\d{1,2}x\d|(?:\b|_)(?:s|season[ ._]?)\d{1,2}(?:\b|_)))",
    ))
    .expect("BEHIND_NO_YEAR regex is valid")
});

/// The folder of season 19: `Season 19/`, `S19/`.
static SEASON_FOLDER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:^|[/\\ ._])(?:s|season[ ._]?|staffel[ ._]?)19[/\\]")
        .expect("SEASON_FOLDER regex is valid")
});

/// Whether a number from 1900 to 1919 is a film's year: behind a title, as in
/// `Night Ferry (1917)` or `Night.Ferry.1917.1080p`.
///
/// Behind an episode it isn't, because no show is that old; there it can be the
/// absolute episode, as in `Show S21E15 (1905)`. Without round brackets it can also be
/// part of a span, a date, an episode of season 19 or of a fansub group, and 1900 ends
/// titles more often: `The Legend of 1900`.
fn is_early_film_year(before: &str, year: &str, after: &str) -> bool {
    let fn_start = crate::filename_start(before);
    let title = &before[fn_start..];
    if !title.contains(char::is_alphabetic) || EPISODE_RE.is_match(title) {
        return false;
    }
    if before.ends_with('(') && after.starts_with(')') {
        return true;
    }
    let is_free = |c: char| matches!(c, ' ' | '.' | '_');
    year != "1900"
        && title.ends_with(is_free)
        && !title.starts_with('[')
        && (after.is_empty() || after.starts_with(|c| is_free(c) || matches!(c, '-' | '[' | ']')))
        && !BEHIND_NO_YEAR.is_match(after)
        && !SEASON_FOLDER.is_match(&before[..fn_start])
}

/// Scan for 4-digit year candidates (1920–2029, and from 1900 for early films)
/// with boundary validation and return matches.
pub fn find_matches(input: &str) -> Vec<MatchSpan> {
    let bytes = input.as_bytes();
    let mut matches = Vec::new();
    let mut pos = 0;
    while pos < input.len() {
        let Some(m) = YEAR_RE.find_at(input, pos) else {
            break;
        };
        pos = m.start() + 1;

        // Boundary: no digit before or after.
        if m.start() > 0 && bytes[m.start() - 1].is_ascii_digit() {
            continue;
        }
        if m.end() < bytes.len() && bytes[m.end()].is_ascii_digit() {
            continue;
        }

        let raw = m.as_str();
        let Ok(year) = raw.parse::<i32>() else {
            continue;
        };
        let min_year = if is_early_film_year(&input[..m.start()], m.as_str(), &input[m.end()..]) {
            MIN_EARLY_YEAR
        } else {
            MIN_YEAR
        };
        if !(min_year..=MAX_YEAR).contains(&year) {
            continue;
        }

        // Skip years attached to tech terms: BT2020, x1920.
        if m.start() > 0 && bytes[m.start() - 1].is_ascii_alphabetic() {
            continue;
        }
        // Skip decades: `1980s`.
        let rest = &input[m.end()..];
        if rest.starts_with(['s', 'S']) && !rest[1..].starts_with(char::is_alphanumeric) {
            continue;
        }
        // Skip "1920x1080" resolution patterns.
        if crate::properties::screen_size::is_width(bytes, m.end()) {
            continue;
        }

        matches.push(
            MatchSpan::new(m.start(), m.end(), Property::Year, raw)
                .with_priority(crate::priority::HEURISTIC),
        );
        pos = m.end();
    }
    matches
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_year_found() {
        let m = find_matches("The Matrix 1999 1080p");
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].value, "1999");
    }

    #[test]
    fn test_year_2024() {
        let m = find_matches("Movie.2024.mkv");
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].value, "2024");
    }

    #[test]
    fn test_no_year_in_codec() {
        let m = find_matches("Movie.x264.mkv");
        assert!(m.is_empty());
    }

    #[test]
    fn test_year_too_old() {
        let m = find_matches("Movie.1800.mkv");
        assert!(m.is_empty());
    }

    #[test]
    fn years_before_1920_need_a_title_in_front() {
        for name in [
            "Night Ferry (1917).mkv",
            "Night.Ferry.1917.mkv",
            "Night Ferry 1917",
            "Night.Ferry.1917.1080p.BluRay.x264-GRP.mkv",
            "Night.Ferry.1917.1920x1080.BluRay.mkv",
        ] {
            let m = find_matches(name);
            assert_eq!(m.len(), 1, "{name}");
            assert_eq!(m[0].value, "1917");
        }

        for name in [
            "The Legend of 1900.mkv",
            "The Harbor War 1914-1918.mkv",
            "Night Ferry 1912.04.15.mkv",
            "Night Ferry 1917 S01E05.mkv",
            "Night.Ferry.1917.S01.1080p.WEB.x264-GRP",
            "Night_Ferry_1917_S01_1080p",
            "Night Ferry 1917 Season 1/05.mkv",
            "Night Ferry 1x05 1917.mkv",
            "Night Ferry 1917 1x05.mkv",
            "Night Ferry/season_19/Night Ferry 1910.mkv",
            "Night Ferry/Staffel 19/Night Ferry 1910.mkv",
            "[Group] Night Ferry 1910 [1080p].mkv",
            "[Group] Show [1917].mkv",
            "Night Ferry (1899).mkv",
            "Night Ferry (1917 cut).mkv",
            "(1917) Night Ferry.mkv",
            "Night Ferry/(1917) Low Tide.mkv",
            "Night Ferry S21E15 (1917).mkv",
            "Night Ferry 21x15 (1917).mkv",
        ] {
            assert!(find_matches(name).is_empty(), "{name}");
        }
    }
}
