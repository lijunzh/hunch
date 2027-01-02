//! Language detection — bracket/brace multi-language codes only.
//!
//! Simple language tokens are handled by `src/rules/language.toml`.
//! This module handles ONLY the custom parsing cases that TOML cannot express:
//! - Bracketed multi-language: `[ENG+RU+PT]`, `[ENG+DE+IT]`
//! - Brace-delimited codes: `{Fr-Eng}`, `{Fr-Eng}`
//! - A count of audio tracks: `2xUkr`

use crate::matcher::regex_utils::{BoundarySpec, CharClass, check_boundary};
use crate::matcher::span::{MatchSpan, Property};
use crate::properties::subtitle_language::{language_in_brackets, language_name};
use regex::Regex;
use std::sync::LazyLock;

/// Matches bracketed multi-language codes: [ENG+RU+PT], [ENG+DE+IT].
static BRACKET_LANGS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[\[{]([A-Za-z]{2,4}(?:[+-][A-Za-z]{2,4})+)[\]}]").unwrap());

/// Matches a language with the number of its audio tracks: 2xUkr, 6xRus.
static COUNTED_LANG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)[0-9]{1,2}x(?P<lang>[a-z]{3,})").unwrap());

static COUNTED_BOUNDARY: BoundarySpec = BoundarySpec {
    left: Some(CharClass::AlphaDigit),
    right: Some(CharClass::AlphaDigit),
};

/// Scan for audio language markers (e.g., `English`, `FRENCH`, `MULTi`) and return matches.
pub fn find_matches(input: &str) -> Vec<MatchSpan> {
    let mut matches = Vec::new();

    for cap in BRACKET_LANGS.find_iter(input) {
        let inner = &input[cap.start() + 1..cap.end() - 1];
        for code in inner.split(['+', '-']) {
            if let Some(lang) = language_in_brackets(code) {
                matches.push(
                    MatchSpan::new(cap.start(), cap.end(), Property::Language, lang)
                        .with_priority(crate::priority::DEFAULT),
                );
            }
        }
    }

    for cap in COUNTED_LANG.captures_iter(input) {
        let full = cap.get(0).unwrap();
        if check_boundary(
            input.as_bytes(),
            full.start(),
            full.end(),
            &COUNTED_BOUNDARY,
        ) && let Some(lang) = language_name(&cap["lang"])
        {
            matches.push(
                MatchSpan::new(full.start(), full.end(), Property::Language, lang)
                    .with_priority(crate::priority::DEFAULT),
            );
        }
    }

    matches
}

#[cfg(test)]
mod tests {
    use crate::hunch;

    fn lang(input: &str) -> Option<String> {
        let map = hunch(input).to_flat_map();
        map.get("language").map(|v| match v {
            serde_json::Value::String(s) => s.clone(),
            serde_json::Value::Array(arr) => {
                let strs: Vec<&str> = arr.iter().filter_map(|v| v.as_str()).collect();
                strs.join(", ")
            }
            _ => format!("{v}"),
        })
    }

    #[test]
    fn test_french() {
        assert_eq!(lang("Movie.FRENCH.DVDRip.mkv"), Some("French".into()));
    }

    #[test]
    fn test_english() {
        assert_eq!(lang("Movie.English.mkv"), Some("English".into()));
    }

    #[test]
    fn test_spanish() {
        assert_eq!(lang("Movie.Spanish.mkv"), Some("Spanish".into()));
    }

    #[test]
    fn test_multi() {
        assert_eq!(lang("Movie.MULTi.1080p.mkv"), Some("mul".into()));
    }
}
