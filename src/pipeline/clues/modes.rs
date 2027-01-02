//! Modes: rules that count only if the caller asks for them, from `src/modes.toml`.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use log::debug;
use regex::Regex;
use serde::{Deserialize, Deserializer, de::Error};

use crate::matcher::span::{MatchSpan, Property};
use crate::priority::{STRUCTURAL, VOCABULARY};

static MODES: LazyLock<BTreeMap<String, Mode>> = LazyLock::new(|| {
    toml::from_str(include_str!("../../modes.toml"))
        .unwrap_or_else(|e| panic!("Bad rule in src/modes.toml: {e}"))
});

/// The rules of one mode.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Mode {
    patterns: Vec<Pattern>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pattern {
    #[serde(rename = "match", deserialize_with = "alone")]
    regex: Regex,
    #[serde(deserialize_with = "property")]
    property: Property,
    value: Option<String>,
    /// For the tests, as `reads`.
    #[serde(rename = "example")]
    _example: String,
    #[serde(rename = "reads")]
    _reads: toml::Table,
}

/// A part of a name with no letter or digit right beside it.
fn alone<'de, D: Deserializer<'de>>(from: D) -> Result<Regex, D::Error> {
    let part = String::deserialize(from)?;
    let edge = r"[^\p{Alphabetic}\p{Nd}]";
    Regex::new(&format!("(?:^|{edge})(?P<part>{part})(?:{edge}|$)")).map_err(D::Error::custom)
}

fn property<'de, D: Deserializer<'de>>(from: D) -> Result<Property, D::Error> {
    let name = String::deserialize(from)?;
    Property::from_name(&name).ok_or_else(|| D::Error::custom(format!("no property `{name}`")))
}

/// The names of all modes.
pub(crate) fn names() -> impl Iterator<Item = &'static str> {
    MODES.keys().map(String::as_str)
}

pub(crate) fn named(name: &str) -> Option<&'static Mode> {
    MODES.get(name)
}

impl Mode {
    /// Add what the rules find in the file's name to `matches`, in place of what was there.
    pub(super) fn apply(&self, input: &str, matches: &mut Vec<MatchSpan>) {
        let start = crate::filename_start(input);
        for pattern in &self.patterns {
            for found in pattern.regex.captures_iter(&input[start..]) {
                if let Some(found) = pattern.read(&found, start) {
                    replace(found, matches);
                }
            }
        }
    }
}

impl Pattern {
    fn read(&self, found: &regex::Captures, start: usize) -> Option<MatchSpan> {
        let part = found.name("part")?;
        // The group "part" is the first.
        let value = match &self.value {
            Some(value) => value,
            None => found.get(2)?.as_str().trim(),
        };
        let value = match value.trim_start_matches('0') {
            _ if !self.property.is_numeric() => value,
            "" => "0",
            number => number,
        };
        let (from, to) = (start + part.start(), start + part.end());
        Some(MatchSpan::new(from, to, self.property, value).with_priority(STRUCTURAL))
    }
}

/// Put `new` in the place of what the other rules found there, and of other numbers of its kind.
fn replace(new: MatchSpan, matches: &mut Vec<MatchSpan>) {
    let touches = |m: &MatchSpan| m.start < new.end && new.start < m.end;
    let is_other_number = |m: &MatchSpan| m.property == new.property && new.property.is_numeric();
    let is_clear = |m: &MatchSpan| match new.property {
        // A bracket that says something else: `[BD 1080p]`, `[EP05]`. But `[9Tide-FR]` is a
        // group.
        Property::ReleaseGroup => {
            let is_part = m.end - m.start < new.value.len();
            let can_be_part = matches!(m.property, Property::Episode | Property::Language);
            touches(m) && !(is_part && can_be_part)
        }
        // `S01E05`, ` - 05` and `[05]`, and what a rule further up has found
        _ => {
            (is_other_number(m) && m.priority >= VOCABULARY)
                || (touches(m) && m.priority >= STRUCTURAL)
        }
    };
    if matches.iter().any(is_clear) {
        return;
    }
    debug!("by the mode: {} is {:?}", new.property, new.value);
    matches.retain(|m| !touches(m) && !is_other_number(m));
    matches.push(new);
}
