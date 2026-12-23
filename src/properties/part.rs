//! Part, disc, CD, film detection.
//!
//! Detects part/disc/cd/film numbers commonly used in media filenames.
//!
//! ## Why this lives in Rust (not `src/rules/`)
//!
//! Roman numeral conversion (`IV` → 4), French number-words (`trois` →
//! 3), and multi-disc range expansion (`Disc.1-3` → [1, 2, 3]) are
//! type conversions and arithmetic that TOML's `value = "{1}"`
//! template can't express.

use regex::Regex;

use crate::matcher::regex_utils::{BoundarySpec, CharClass, check_boundary};
use crate::matcher::span::{MatchSpan, Property};
use std::sync::LazyLock;

/// Boundary: not preceded by alpha, not followed by alphanumeric.
static ALPHA_ALPHADIGIT: BoundarySpec = BoundarySpec {
    left: Some(CharClass::Alpha),
    right: Some(CharClass::AlphaDigit),
};

/// Boundary: not preceded/followed by alphanumeric.
static ALPHADIGIT_BOTH: BoundarySpec = BoundarySpec {
    left: Some(CharClass::AlphaDigit),
    right: Some(CharClass::AlphaDigit),
};

/// Part number: Part 1, Part.2, pt1, pt.2, Part Three, Part Trois
static PART_PATTERN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:Part|Pt)[-. ]?(?P<num>[0-9]+|I{1,4}|IV|VI{0,3}|(?:one|two|three|four|five|six|seven|eight|nine|ten|un|deux|trois|quatre|cinq|six|sept|huit|neuf|dix))")
        .unwrap()
});

/// The part of a film's file, right after the year: `Film Part II (1974) - part1`.
/// [`PART_PATTERN`] stops at the "Part II" of the title.
static PART_AFTER_YEAR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:19|20)\d{2}[)\]]?(?:[\s._]*[\[({][^\[\](){}/\\]*[\])}])*[\s._-]+(?P<part>(?:Part|Pt)[-. ]?(?P<num>[0-9]{1,2}))(?:[^a-zA-Z0-9]|$)")
        .unwrap()
});

/// Apt (apartado) pattern: Apt.1, Apt 2
static APT_PATTERN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)Apt[-. ]?(?P<num>[0-9]+)").unwrap());

/// Disc number: Disc 1, Disk.2, D1, S01D01
static DISC_PATTERN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:Disc?k?|S\d+D)[-. ]?(?P<nums>[0-9]+(?:[.&-][0-9]+)*)").unwrap()
});

/// CD count: 2 CD, 2CD
static CD_COUNT_PATTERN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?P<num>[0-9]+)\s*CD(?:s)?").unwrap());

/// CD number: CD1, CD 2
static CD_PATTERN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)CD[-. ]?(?P<num>[0-9]+)").unwrap());

/// Film number: f01, f21
static FILM_PATTERN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)f(?P<num>[0-9]{1,2})").unwrap());

fn roman_to_int(s: &str) -> Option<u32> {
    match s.to_uppercase().as_str() {
        "I" => Some(1),
        "II" => Some(2),
        "III" => Some(3),
        "IV" => Some(4),
        "V" => Some(5),
        "VI" => Some(6),
        "VII" => Some(7),
        "VIII" => Some(8),
        "IX" => Some(9),
        "X" => Some(10),
        _ => None,
    }
}

fn word_to_int(s: &str) -> Option<u32> {
    match s.to_lowercase().as_str() {
        "one" | "un" => Some(1),
        "two" | "deux" => Some(2),
        "three" | "trois" => Some(3),
        "four" | "quatre" => Some(4),
        "five" | "cinq" => Some(5),
        "six" => Some(6),
        "seven" | "sept" => Some(7),
        "eight" | "huit" => Some(8),
        "nine" | "neuf" => Some(9),
        "ten" | "dix" => Some(10),
        _ => None,
    }
}

/// Scan for part/CD/disc markers (e.g., `Part 2`, `CD1`, `Disc 3`) and return matches.
pub fn find_matches(input: &str) -> Vec<MatchSpan> {
    let bytes = input.as_bytes();
    let mut matches = Vec::new();

    if let Some(cap) = PART_PATTERN.captures(input)
        && let Some(num) = cap.name("num")
    {
        let full = cap.get(0).unwrap();
        if check_boundary(bytes, full.start(), full.end(), &ALPHA_ALPHADIGIT) {
            let value = if let Ok(n) = num.as_str().parse::<u32>() {
                n.to_string()
            } else if let Some(n) = roman_to_int(num.as_str()) {
                n.to_string()
            } else if let Some(n) = word_to_int(num.as_str()) {
                n.to_string()
            } else {
                String::new()
            };
            if !value.is_empty() {
                matches.push(
                    MatchSpan::new(full.start(), full.end(), Property::Part, &value)
                        .with_priority(crate::priority::VOCABULARY),
                );
            }
        }
    }

    if let Some(cap) = PART_AFTER_YEAR.captures(input)
        && let (Some(part), Some(num)) = (cap.name("part"), cap.name("num"))
        && !matches.iter().any(|m| m.start == part.start())
        && let Ok(n) = num.as_str().parse::<u32>()
    {
        matches.push(
            MatchSpan::new(part.start(), part.end(), Property::Part, n.to_string())
                .with_priority(crate::priority::VOCABULARY),
        );
    }

    if let Some(cap) = DISC_PATTERN.captures(input)
        && let Some(nums) = cap.name("nums")
    {
        let full = cap.get(0).unwrap();
        if check_boundary(bytes, full.start(), full.end(), &ALPHA_ALPHADIGIT) {
            let disc_nums = parse_disc_nums(nums.as_str());
            for n in disc_nums {
                matches.push(
                    MatchSpan::new(full.start(), full.end(), Property::Disc, n.to_string())
                        .with_priority(crate::priority::VOCABULARY),
                );
            }
        }
    }

    if let Some(cap) = CD_COUNT_PATTERN.captures(input)
        && let Some(num) = cap.name("num")
    {
        let full = cap.get(0).unwrap();
        if check_boundary(bytes, full.start(), full.end(), &ALPHADIGIT_BOTH) {
            matches.push(
                MatchSpan::new(full.start(), full.end(), Property::CdCount, num.as_str())
                    .with_priority(crate::priority::VOCABULARY),
            );
        }
    }

    if let Some(cap) = CD_PATTERN.captures(input)
        && let Some(num) = cap.name("num")
    {
        let full = cap.get(0).unwrap();
        if check_boundary(bytes, full.start(), full.end(), &ALPHA_ALPHADIGIT) {
            matches.push(
                MatchSpan::new(full.start(), full.end(), Property::Cd, num.as_str())
                    .with_priority(crate::priority::VOCABULARY),
            );
        }
    }

    // Behind a title: `James_Bond-f17-Goldeneye`. A folder or a show can be
    // called `F1`.
    if let Some(cap) = FILM_PATTERN.captures_iter(input).find(|cap| {
        let start = cap.get(0).map_or(0, |full| full.start());
        start > 0 && !input[..start].ends_with(['/', '\\'])
    }) && let Some(num) = cap.name("num")
    {
        let full = cap.get(0).unwrap();
        if check_boundary(bytes, full.start(), full.end(), &ALPHADIGIT_BOTH) {
            let n: u32 = num.as_str().parse().unwrap_or(0);
            if n > 0 {
                matches.push(
                    MatchSpan::new(full.start(), full.end(), Property::Film, n.to_string())
                        .with_priority(crate::priority::VOCABULARY),
                );
            }
        }
    }

    // Apt (apartado) pattern.
    if let Some(cap) = APT_PATTERN.captures(input)
        && let Some(num) = cap.name("num")
    {
        let full = cap.get(0).unwrap();
        if check_boundary(bytes, full.start(), full.end(), &ALPHA_ALPHADIGIT) {
            matches.push(
                MatchSpan::new(full.start(), full.end(), Property::Part, num.as_str())
                    .with_priority(crate::priority::VOCABULARY),
            );
        }
    }

    matches
}

/// Mark every `Part` match as reclaimable when an `Episode` match is also
/// present in the same set.
///
/// In anime bracket releases like
/// `[Group] Show - San no Shou Part 2 - 13 [tags].mkv`, the `Part 2` is
/// title content rather than a standalone part property. The Episode is
/// the real structural boundary. Marking Part as reclaimable lets the
/// existing `title::absorb_reclaimable` step handle absorption uniformly
/// — no custom post-hoc corrector needed (see #128).
///
/// For movie-style files (`Movie.Part.3.mkv`) there is no Episode match,
/// so Part stays confident and remains the title boundary.
pub(crate) fn mark_reclaimable_when_episode_present(matches: &mut [MatchSpan]) {
    let has_episode = matches.iter().any(|m| m.property == Property::Episode);
    if !has_episode {
        return;
    }
    for m in matches.iter_mut() {
        if m.property == Property::Part {
            m.reclaimable = true;
        }
    }
}

/// Most discs one range may name. Without a limit, a date after the disc
/// number (`Disc 1-20241222`) expands into millions of entries.
const MAX_DISC_RANGE: u32 = 100;

/// Parse disc number string with ranges and separators.
/// "2" → [2], "2.3-5" → [2, 3, 4, 5], "2&4-6&8" → [2, 4, 5, 6, 8]
///
/// A range of more than [`MAX_DISC_RANGE`] discs is not a disc range and is
/// skipped.
fn parse_disc_nums(s: &str) -> Vec<u32> {
    let mut result = Vec::new();
    // Split by & or . to get segments, each segment can be a range "3-5" or single "2".
    for segment in s.split(['&', '.']) {
        if let Some((start, end)) = segment.split_once('-') {
            let s: u32 = start.parse().unwrap_or(0);
            let e: u32 = end.parse().unwrap_or(0);
            if s > 0 && e >= s && e - s < MAX_DISC_RANGE {
                result.extend(s..=e);
            }
        } else if let Ok(n) = segment.parse::<u32>()
            && n > 0
        {
            result.push(n);
        }
    }
    result.sort();
    result.dedup();
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disc_ranges_expand_up_to_the_limit() {
        assert_eq!(parse_disc_nums("2&4-6&8"), vec![2, 4, 5, 6, 8]);
        assert_eq!(parse_disc_nums("1-100").len(), 100);
        // A date after the disc number is not a range. Expanding it used to
        // exhaust memory: `Movie Disc 1-20241222.mkv`.
        assert!(parse_disc_nums("1-101").is_empty());
        assert!(parse_disc_nums("1-20241222").is_empty());
        assert_eq!(parse_disc_nums("3&5-20241222"), vec![3]);
    }

    #[test]
    fn test_part() {
        let m = find_matches("Movie.Part.2.mkv");
        assert!(
            m.iter()
                .any(|x| x.property == Property::Part && x.value == "2")
        );
    }

    #[test]
    fn test_disc() {
        let m = find_matches("Movie.Disc1.mkv");
        assert!(
            m.iter()
                .any(|x| x.property == Property::Disc && x.value == "1")
        );
    }

    #[test]
    fn test_cd() {
        let m = find_matches("Movie.CD2.mkv");
        assert!(
            m.iter()
                .any(|x| x.property == Property::Cd && x.value == "2")
        );
    }

    #[test]
    fn test_film() {
        let m = find_matches("James_Bond-f21-Casino.mkv");
        assert!(
            m.iter()
                .any(|x| x.property == Property::Film && x.value == "21")
        );
    }

    // ── mark_reclaimable_when_episode_present ────────────────

    #[test]
    fn mark_reclaimable_no_episode_keeps_part_confident() {
        // `Movie.Part.3.mkv` style: no Episode → Part stays the title boundary.
        let mut matches = vec![MatchSpan::new(6, 12, Property::Part, "3")];
        mark_reclaimable_when_episode_present(&mut matches);
        assert!(
            !matches[0].reclaimable,
            "Part must NOT be reclaimable when no Episode is present"
        );
    }

    #[test]
    fn mark_reclaimable_with_episode_marks_all_parts() {
        // Anime-style: Episode + Part both present → Part becomes reclaimable
        // so the title absorber will pull "Part N" into the title span.
        let mut matches = vec![
            MatchSpan::new(20, 26, Property::Part, "2"),
            MatchSpan::new(30, 32, Property::Episode, "13"),
        ];
        mark_reclaimable_when_episode_present(&mut matches);
        assert!(matches[0].reclaimable, "Part should be reclaimable");
        assert!(
            !matches[1].reclaimable,
            "Episode itself must remain confident"
        );
    }

    #[test]
    fn mark_reclaimable_leaves_other_properties_alone() {
        // Only Part is touched; other properties (Disc, Cd, Film, ...) keep
        // whatever reclaimable bit they had.
        let mut matches = vec![
            MatchSpan::new(0, 5, Property::Disc, "1"),
            MatchSpan::new(10, 15, Property::Part, "2"),
            MatchSpan::new(20, 25, Property::Episode, "3"),
        ];
        mark_reclaimable_when_episode_present(&mut matches);
        assert!(!matches[0].reclaimable, "Disc should not be touched");
        assert!(matches[1].reclaimable, "Part should be reclaimable");
        assert!(!matches[2].reclaimable, "Episode should not be touched");
    }
}
