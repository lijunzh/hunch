//! Bonus content detection.
//!
//! Detects bonus/extras markers: x01, x02 (used for bonus features).
//!
//! ## Why this lives in Rust (not `src/rules/`)
//!
//! Capture-group title extraction (`x01-Title_Here` → bonus_number=1 +
//! bonus_title="Title Here") emits multiple properties from one match
//! and requires span deduplication against neighboring episode/season
//! patterns.

use regex::Regex;

use crate::matcher::regex_utils::{BoundarySpec, CharClass, check_boundary};
use crate::matcher::span::{MatchSpan, Property};
use std::sync::LazyLock;

/// Bonus number: x01, x02, x09.
static BONUS_PATTERN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)[xX](?P<num>0[0-9]|[1-9][0-9]?)").unwrap());

static BONUS_BOUNDARY: BoundarySpec = BoundarySpec {
    left: Some(CharClass::AlphaDigit),  // (?<![a-z0-9])
    right: Some(CharClass::AlphaDigit), // (?![a-z0-9])
};

/// Bonus title right behind the bonus number: x01-Title_Here.
static BONUS_TITLE_PATTERN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[-. ]+(?P<title>[A-Za-z0-9][A-Za-z0-9_ .',-]+?)(?:$|-[a-zA-Z0-9]+$)").unwrap()
});

/// Scan for bonus content markers (e.g., `-x02`) and return matches.
pub fn find_matches(input: &str) -> Vec<MatchSpan> {
    let fn_start = crate::filename_start(input);
    let (stem, _) = crate::tokenizer::split_extension(&input[fn_start..]);
    let input = &input[..fn_start + stem.len()];
    let bytes = input.as_bytes();
    let mut matches = Vec::new();

    // `X2 (2003)` is a title. `x01 - Low Tide` in a film's folder isn't.
    if let Some(cap) = BONUS_PATTERN.captures_iter(input).find(|cap| {
        let start = cap.get(0).map_or(0, |full| full.start());
        let is_first = start == 0 || input[..start].ends_with(['/', '\\']);
        !is_first || cap["num"].starts_with('0')
    }) && let Some(num) = cap.name("num")
    {
        let full = cap.get(0).unwrap();
        if check_boundary(bytes, full.start(), full.end(), &BONUS_BOUNDARY) {
            let n: u32 = num.as_str().parse().unwrap_or(0);
            if n > 0 {
                matches.push(
                    MatchSpan::new(full.start(), full.end(), Property::Bonus, n.to_string())
                        .with_priority(crate::priority::DEFAULT),
                );
            }
            // Only behind a bonus number: `1x05` is an episode.
            if n > 0
                && let Some(cap) = BONUS_TITLE_PATTERN.captures(&input[full.end()..])
                && let Some(title) = cap.name("title")
            {
                let (start, end) = (full.end() + title.start(), full.end() + title.end());
                matches.push(
                    MatchSpan::new(start, end, Property::BonusTitle, clean(title.as_str()))
                        .with_priority(crate::priority::DEFAULT),
                );
            }
        }
    }

    matches
}

/// End a bonus title at the first tag in it: `x01.Low.Tide.720p`.
pub fn end_title_at_tags(input: &str, matches: &mut Vec<MatchSpan>) {
    let Some(i) = matches
        .iter()
        .position(|m| m.property == Property::BonusTitle)
    else {
        return;
    };
    let (start, end) = (matches[i].start, matches[i].end);
    let tag = matches
        .iter()
        .filter(|m| {
            // Not the part in `Low Tide Pt 2 - Night Ferry`.
            matches!(
                m.property,
                Property::Year
                    | Property::ScreenSize
                    | Property::Source
                    | Property::StreamingService
                    | Property::VideoCodec
                    | Property::AudioCodec
            ) && start <= m.start
                && m.start < end
        })
        .map(|m| m.start)
        .min();
    let Some(tag) = tag else {
        return;
    };
    let title = clean(&input[start..tag]);
    if title.is_empty() {
        matches.remove(i);
    } else {
        matches[i].end = tag;
        matches[i].value = title;
    }
}

/// `Low_Tide` and `Low.Tide` with spaces. A dot beside a space stays.
fn clean(title: &str) -> String {
    let title = title.replace('_', " ");
    let title = if title.contains(' ') {
        title
    } else {
        title.replace('.', " ")
    };
    title
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bonus_number() {
        let m = find_matches("Movie-x01-Behind_the_Scenes.mkv");
        assert!(
            m.iter()
                .any(|x| x.property == Property::Bonus && x.value == "1")
        );
    }

    #[test]
    fn a_bonus_title_ends_at_tags_but_not_at_a_part() {
        let title = |name: &str| {
            let result = crate::hunch(name);
            result.first(Property::BonusTitle).map(str::to_string)
        };
        assert_eq!(
            title("Night Ferry - x01 - Low Tide Pt 2 - High Tide.mkv").as_deref(),
            Some("Low Tide Pt 2 - High Tide")
        );
        assert_eq!(
            title("Night.Ferry.x01.Low.Tide.720p.x264-GRP.mkv").as_deref(),
            Some("Low Tide")
        );
        assert_eq!(title("Dark Harbor 1x05.mkv"), None);
    }

    #[test]
    fn test_bonus_title() {
        let m = find_matches("Movie-x01-Behind_the_Scenes.mkv");
        assert!(m.iter().any(|x| x.property == Property::BonusTitle));
    }
}
