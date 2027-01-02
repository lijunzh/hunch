//! TOML rule loader: generic engine for data-driven property matching.
//!
//! Loads property definitions from embedded TOML files and provides
//! both exact and regex-based matching against isolated tokens.
//!
//! All regex patterns use the `regex` crate only (linear-time, ReDoS-immune).
//! Word boundary assertions are unnecessary because matching happens
//! against tokens isolated by the tokenizer.
//!
//! ## Capture-group value templates
//!
//! Pattern values can contain `{N}` placeholders that are replaced with
//! regex capture group contents at match time:
//!
//! ```toml
//! [[patterns]]
//! match = '(?i)^(\d{3,4})x(\d{3,4})$'
//! value = "{2}p"  # Uses group 2 (height) → "1080p"
//! ```
//!
//! A value without `{N}` is returned as-is (static value).

use regex::{Regex, RegexSet};
use serde::Deserialize;
use std::borrow::Cow;
use std::collections::HashMap;

/// Result of a successful token match from the TOML rule engine.
#[derive(Debug, Clone)]
pub struct TokenMatch<'a> {
    /// The canonical value for the primary property.
    pub value: Cow<'a, str>,
    /// Additional property:value pairs to emit alongside the primary match.
    pub side_effects: Vec<SideEffect>,
    /// If set, the match should be rejected if the NEXT token (lowercased) is in this list.
    pub not_before: Option<Vec<String>>,
    /// If set, the match should be rejected if the PREVIOUS token (lowercased) is in this list.
    pub not_after: Option<Vec<String>>,
    /// If set, the match should be rejected UNLESS the NEXT token (lowercased) is in this list.
    pub requires_after: Option<Vec<String>>,
    /// If set, the match should be rejected UNLESS the PREVIOUS token (lowercased) is in this list.
    pub requires_before: Option<Vec<String>>,
    /// If true, the match is only valid inside brackets: `[IV01]`.
    pub requires_brackets: bool,
}

/// An additional property:value pair emitted as a side effect of a pattern match.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct SideEffect {
    /// The target property name (e.g., `"other"`, `"source"`).
    pub property: String,
    /// The value to emit for the target property (e.g., `"Rip"`, `"Reencoded"`).
    pub value: String,
}

/// A compiled pattern rule with optional capture-group templates.
#[derive(Debug)]
struct PatternRule {
    regex: Regex,
    /// The raw value template (may contain `{1}`, `{2}`, etc.).
    template: String,
    /// True if template contains at least one `{N}` placeholder.
    is_dynamic: bool,
    /// Additional property:value pairs emitted on match.
    side_effects: Vec<SideEffect>,
    /// Reject if next token (lowercased) is in this list.
    not_before: Option<Vec<String>>,
    /// Reject if previous token (lowercased) is in this list.
    not_after: Option<Vec<String>>,
    /// Reject unless next token (lowercased) is in this list.
    requires_after: Option<Vec<String>>,
    /// Reject unless previous token (lowercased) is in this list.
    requires_before: Option<Vec<String>>,
    /// Reject unless the token is inside brackets.
    requires_brackets: bool,
}

/// A parsed rule file loaded from TOML.
#[derive(Debug)]
pub struct RuleSet {
    /// The property this rule set matches (e.g., "video_codec").
    /// Only read by debug-print paths and the rule-loader itself; flagged
    /// dead under `pub(crate)` after the v2.0.0 module demotion (#144).
    /// Kept because every loaded RuleSet stores it for diagnostics.
    #[allow(dead_code)]
    pub property: String,
    /// Case-insensitive exact token lookups: lowercase keys with their
    /// canonical values, sorted by key for binary search.
    exact: Vec<(String, String)>,
    /// Case-sensitive exact token lookups (for short ambiguous tokens like country codes).
    exact_sensitive: HashMap<String, String>,
    /// Compiled regex patterns with their output values.
    patterns: Vec<PatternRule>,
    /// Finds out with one search whether any of `patterns` matches.
    any_pattern: RegexSet,
}

/// Raw TOML structure for deserialization.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRuleFile {
    property: String,
    #[serde(default)]
    exact: HashMap<String, String>,
    #[serde(default)]
    exact_sensitive: HashMap<String, String>,
    #[serde(default)]
    patterns: Vec<RawPattern>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPattern {
    #[serde(rename = "match")]
    pattern: String,
    value: String,
    #[serde(default)]
    side_effects: Vec<RawSideEffect>,
    #[serde(default)]
    not_before: Option<Vec<String>>,
    #[serde(default)]
    not_after: Option<Vec<String>>,
    #[serde(default)]
    requires_after: Option<Vec<String>>,
    #[serde(default)]
    requires_before: Option<Vec<String>>,
    #[serde(default)]
    requires_brackets: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSideEffect {
    property: String,
    value: String,
}

impl RuleSet {
    /// Parse a TOML string into a RuleSet.
    ///
    /// # Panics
    /// Panics if the TOML is malformed or any regex pattern is invalid.
    /// Infallible at runtime: TOML is embedded at compile time via `include_str!`.
    pub fn from_toml(toml_str: &str) -> Self {
        let raw: RawRuleFile =
            toml::from_str(toml_str).unwrap_or_else(|e| panic!("Bad TOML rule file: {e}"));

        // Build case-insensitive exact lookup. Keys are lowercased and sorted
        // once at startup, so a lookup during parsing never allocates.
        let mut exact: Vec<(String, String)> = raw
            .exact
            .into_iter()
            .map(|(k, v)| (k.to_lowercase(), v))
            .collect();
        exact.sort();

        // Compile regex patterns.
        let patterns: Vec<PatternRule> = raw
            .patterns
            .into_iter()
            .map(|p| {
                let regex = Regex::new(&p.pattern).unwrap_or_else(|e| {
                    panic!("Bad regex in {} rules: `{}`: {e}", raw.property, p.pattern)
                });
                let is_dynamic = p.value.contains('{');
                let side_effects = p
                    .side_effects
                    .into_iter()
                    .map(|s| SideEffect {
                        property: s.property,
                        value: s.value,
                    })
                    .collect();
                PatternRule {
                    regex,
                    template: p.value,
                    is_dynamic,
                    side_effects,
                    not_before: p.not_before,
                    not_after: p.not_after,
                    requires_after: p.requires_after,
                    requires_before: p.requires_before,
                    requires_brackets: p.requires_brackets,
                }
            })
            .collect();

        let any_pattern = RegexSet::new(patterns.iter().map(|p| p.regex.as_str()))
            .expect("each pattern compiled on its own");

        Self {
            property: raw.property,
            exact,
            exact_sensitive: raw.exact_sensitive,
            patterns,
            any_pattern,
        }
    }

    /// Try to match a single token against this rule set.
    ///
    /// Returns the canonical value if the token matches, or `None`.
    /// Case-sensitive exact is checked first, then case-insensitive, then regex.
    ///
    /// For regex patterns with `{N}` templates, capture groups are substituted
    /// into the template to produce the final value.
    pub fn match_token(&self, token: &str) -> Option<TokenMatch<'_>> {
        // Case-sensitive exact lookup (for ambiguous short tokens).
        if let Some(value) = self.exact_sensitive.get(token) {
            return Some(TokenMatch::exact(Cow::Borrowed(value.as_str())));
        }

        // Case-insensitive exact lookup, without a lowercase copy of the token.
        let lowercase = || token.bytes().map(|b| b.to_ascii_lowercase());
        if let Ok(i) = self
            .exact
            .binary_search_by(|(key, _)| key.bytes().cmp(lowercase()))
        {
            return Some(TokenMatch::exact(Cow::Borrowed(self.exact[i].1.as_str())));
        }

        // Most tokens match no pattern, and one search is enough to know that.
        if !self.any_pattern.is_match(token) {
            return None;
        }

        // Regex patterns.
        for rule in &self.patterns {
            if !rule.is_dynamic {
                // Static value — no capture groups needed.
                if rule.regex.is_match(token) {
                    return Some(TokenMatch::from_pattern(
                        Cow::Borrowed(rule.template.as_str()),
                        rule,
                    ));
                }
            } else {
                // Dynamic value — substitute capture groups into template.
                if let Some(caps) = rule.regex.captures(token) {
                    let value = substitute_captures(&rule.template, &caps);
                    return Some(TokenMatch::from_pattern(Cow::Owned(value), rule));
                }
            }
        }

        None
    }

    /// The value of a word in `[exact]`. The word has to be in small letters.
    pub fn exact_value(&self, word: &str) -> Option<&str> {
        let found = self
            .exact
            .binary_search_by(|(key, _)| key.as_str().cmp(word));
        found.ok().map(|at| self.exact[at].1.as_str())
    }

    /// Number of exact entries.
    #[cfg(test)]
    pub fn exact_count(&self) -> usize {
        self.exact.len()
    }

    /// Number of regex patterns.
    #[cfg(test)]
    pub fn pattern_count(&self) -> usize {
        self.patterns.len()
    }
}

impl<'a> TokenMatch<'a> {
    /// Create a TokenMatch from an exact (non-pattern) hit — no side effects or constraints.
    fn exact(value: Cow<'a, str>) -> Self {
        Self {
            value,
            side_effects: Vec::new(),
            not_before: None,
            not_after: None,
            requires_after: None,
            requires_before: None,
            requires_brackets: false,
        }
    }

    /// Create a TokenMatch from a pattern rule, carrying over side effects and constraints.
    fn from_pattern(value: Cow<'a, str>, rule: &PatternRule) -> Self {
        Self {
            value,
            side_effects: rule.side_effects.clone(),
            not_before: rule.not_before.clone(),
            not_after: rule.not_after.clone(),
            requires_after: rule.requires_after.clone(),
            requires_before: rule.requires_before.clone(),
            requires_brackets: rule.requires_brackets,
        }
    }
}

/// Substitute `{N}` placeholders in a template with capture group values.
///
/// `{0}` = entire match, `{1}` = first group, `{2}` = second, etc.
/// Missing groups are replaced with empty string.
fn substitute_captures(template: &str, caps: &regex::Captures<'_>) -> String {
    let mut result = String::with_capacity(template.len());
    let mut chars = template.chars().peekable();

    while let Some(ch) = chars.next() {
        if ch == '{' {
            // Parse the group index.
            let mut digits = String::new();
            while let Some(&d) = chars.peek() {
                if d.is_ascii_digit() {
                    digits.push(d);
                    chars.next();
                } else {
                    break;
                }
            }
            // Consume the closing '}'.
            if chars.peek() == Some(&'}') {
                chars.next();
            }
            if let Ok(idx) = digits.parse::<usize>()
                && let Some(m) = caps.get(idx)
            {
                result.push_str(m.as_str());
            }
        } else {
            result.push(ch);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matcher::span::Property;

    const TEST_TOML: &str = r#"
property = "video_codec"

[exact]
x264 = "H.264"
h264 = "H.264"
hevc = "H.265"
xvid = "Xvid"

[[patterns]]
match = '(?i)^[xh][.-]?265$'
value = "H.265"

[[patterns]]
match = '(?i)^rv\d{2}$'
value = "RealVideo"
"#;

    /// Helper: extract just the value string from a match result.
    fn val(m: Option<TokenMatch<'_>>) -> Option<String> {
        m.map(|t| t.value.into_owned())
    }

    #[test]
    fn test_parse_rule_file() {
        let rules = RuleSet::from_toml(TEST_TOML);
        assert_eq!(rules.property, "video_codec");
        assert_eq!(rules.exact_count(), 4);
        assert_eq!(rules.pattern_count(), 2);
    }

    #[test]
    fn test_exact_match() {
        let rules = RuleSet::from_toml(TEST_TOML);
        assert_eq!(val(rules.match_token("x264")), Some("H.264".into()));
        assert_eq!(val(rules.match_token("X264")), Some("H.264".into()));
        assert_eq!(val(rules.match_token("HEVC")), Some("H.265".into()));
        assert_eq!(val(rules.match_token("XviD")), Some("Xvid".into()));
    }

    #[test]
    fn test_regex_match() {
        let rules = RuleSet::from_toml(TEST_TOML);
        assert_eq!(val(rules.match_token("x.265")), Some("H.265".into()));
        assert_eq!(val(rules.match_token("H-265")), Some("H.265".into()));
        assert_eq!(val(rules.match_token("Rv20")), Some("RealVideo".into()));
    }

    #[test]
    fn test_no_match() {
        let rules = RuleSet::from_toml(TEST_TOML);
        assert!(rules.match_token("Movie").is_none());
        assert!(rules.match_token("720p").is_none());
    }

    #[test]
    fn test_exact_matches_whole_token_only() {
        let rules = RuleSet::from_toml(TEST_TOML);
        for token in ["", "hev", "hevcs", "xhevc", "hevc x264"] {
            assert!(rules.match_token(token).is_none(), "{token:?}");
        }
    }

    #[test]
    fn test_exact_preferred_over_regex() {
        let rules = RuleSet::from_toml(TEST_TOML);
        assert_eq!(val(rules.match_token("hevc")), Some("H.265".into()));
    }

    #[test]
    fn test_load_video_codec_toml() {
        let toml_str = include_str!("../rules/video_codec.toml");
        let rules = RuleSet::from_toml(toml_str);
        assert_eq!(rules.property, "video_codec");
        assert!(rules.exact_count() >= 10);
        assert!(rules.pattern_count() >= 5);

        assert_eq!(val(rules.match_token("x264")), Some("H.264".into()));
        assert_eq!(val(rules.match_token("HEVC")), Some("H.265".into()));
        assert_eq!(val(rules.match_token("h.265")), Some("H.265".into()));
        assert_eq!(val(rules.match_token("XviD")), Some("Xvid".into()));
        assert_eq!(val(rules.match_token("AV1")), Some("AV1".into()));
        assert_eq!(val(rules.match_token("Rv10")), Some("RealVideo".into()));
    }

    #[test]
    fn test_capture_group_template() {
        let toml = r#"
property = "screen_size"

[exact]

[[patterns]]
match = '(?i)^(\d{3,4})x(\d{3,4})$'
value = "{2}p"

[[patterns]]
match = '(?i)^(\d{3,4})p(\d{2,3})$'
value = "{1}p"
"#;
        let rules = RuleSet::from_toml(toml);
        assert_eq!(val(rules.match_token("1920x1080")), Some("1080p".into()));
        assert_eq!(val(rules.match_token("1280x720")), Some("720p".into()));
        assert_eq!(val(rules.match_token("720p60")), Some("720p".into()));
        assert_eq!(val(rules.match_token("1080p25")), Some("1080p".into()));
    }

    #[test]
    fn test_exact_match_has_no_side_effects_or_constraints() {
        let rules = RuleSet::from_toml(TEST_TOML);
        let m = rules.match_token("x264").expect("should match");
        assert!(m.side_effects.is_empty());
        assert!(m.not_before.is_none());
        assert!(m.not_after.is_none());
        assert!(m.requires_after.is_none());
    }

    #[test]
    fn test_side_effects_from_toml() {
        let toml = r#"
property = "source"

[exact]

[[patterns]]
match = '(?i)^dvd[-. ]?rip$'
value = "DVD"
side_effects = [
    { property = "other", value = "Rip" }
]
"#;
        let rules = RuleSet::from_toml(toml);
        let m = rules.match_token("DVDRip").expect("should match");
        assert_eq!(m.value, "DVD");
        assert_eq!(m.side_effects.len(), 1);
        assert_eq!(m.side_effects[0].property, "other");
        assert_eq!(m.side_effects[0].value, "Rip");
    }

    #[test]
    fn test_neighbor_constraints_from_toml() {
        let toml = r#"
property = "streaming_service"

[exact]

[[patterns]]
match = '(?i)^hd$'
value = "HD"
not_before = ["tv", "dvd"]

[[patterns]]
match = '(?i)^ae$'
value = "A&E"
requires_after = ["web"]

[[patterns]]
match = '(?i)^cam$'
value = "Camera"
not_after = ["web"]
"#;
        let rules = RuleSet::from_toml(toml);

        let hd = rules.match_token("HD").expect("should match");
        assert_eq!(hd.value, "HD");
        assert_eq!(
            hd.not_before.as_deref(),
            Some(&["tv".to_string(), "dvd".to_string()][..])
        );
        assert!(hd.not_after.is_none());
        assert!(hd.requires_after.is_none());

        let ae = rules.match_token("AE").expect("should match");
        assert_eq!(ae.value, "A&E");
        assert_eq!(ae.requires_after.as_deref(), Some(&["web".to_string()][..]));
        assert!(ae.not_before.is_none());

        let cam = rules.match_token("cam").expect("should match");
        assert_eq!(cam.value, "Camera");
        assert_eq!(cam.not_after.as_deref(), Some(&["web".to_string()][..]));
    }

    #[test]
    fn test_pattern_without_side_effects_has_empty_vec() {
        let rules = RuleSet::from_toml(TEST_TOML);
        let m = rules.match_token("x.265").expect("should match regex");
        assert_eq!(m.value, "H.265");
        assert!(m.side_effects.is_empty());
        assert!(m.not_before.is_none());
    }

    /// What can be wrong in a rule file without anything else noticing: a rule that
    /// silently never counts.
    fn mistakes(file: &str, text: &str) -> Vec<String> {
        let mut found = Vec::new();
        let rules = RuleSet::from_toml(text);
        let of_side_effects = rules.patterns.iter().flat_map(|p| &p.side_effects);
        let properties = of_side_effects.map(|effect| &effect.property);
        for property in properties.chain([&rules.property]) {
            if Property::from_name(property).is_none() {
                found.push(format!("{file}: no property is called `{property}`"));
            }
        }
        // `EN` and `en` are the same word.
        for pair in rules.exact.windows(2).filter(|pair| pair[0].0 == pair[1].0) {
            found.push(format!("{file}: `{}` is there twice", pair[0].0));
        }
        for rule in &rules.patterns {
            let pattern = rule.regex.as_str();
            let neighbors = [
                &rule.not_before,
                &rule.not_after,
                &rule.requires_before,
                &rule.requires_after,
            ];
            // Neighbors are compared with one word of the name.
            let is_split = |word: &&String| word.contains(['.', '-', '_', ' ', ',']);
            for word in neighbors.into_iter().flatten().flatten().filter(is_split) {
                found.push(format!("{file}: `{word}` beside `{pattern}` is two words"));
            }
            let groups = rule.regex.captures_len();
            let used = |n: &usize| rule.template.contains(&format!("{{{n}}}"));
            for n in (groups..10).filter(used) {
                found.push(format!("{file}: `{pattern}` has no group {n}"));
            }
        }
        found
    }

    #[test]
    fn no_rule_file_has_a_rule_that_never_counts() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/src/rules");
        let mut found = Vec::new();
        for file in std::fs::read_dir(folder).unwrap() {
            let path = file.unwrap().path();
            if path.extension().is_none_or(|ending| ending != "toml") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            found.extend(mistakes(&path.display().to_string(), &text));
        }
        assert!(found.is_empty(), "{found:#?}");
    }

    #[test]
    fn mistakes_in_a_rule_are_found() {
        let rule = |line: &str| {
            format!("property = \"other\"\n[[patterns]]\nmatch = '^hd$'\nvalue = \"HD\"\n{line}")
        };
        assert!(mistakes("", &rule("not_before = [\"tv\"]")).is_empty());
        for line in [
            "not_before = [\"h.264\"]",
            "side_effects = [{ property = \"othr\", value = \"Rip\" }]",
        ] {
            assert_eq!(mistakes("", &rule(line)).len(), 1, "{line}");
        }
        let no_group = rule("").replace("\"HD\"", "\"{1}\"");
        assert_eq!(mistakes("", &no_group).len(), 1);
        let twice = "property = \"other\"\n[exact]\nhd = \"HD\"\nHD = \"High\"";
        assert_eq!(mistakes("", twice).len(), 1);
    }

    #[test]
    fn a_misspelled_key_is_an_error() {
        let pattern = "[[patterns]]\nmatch = '^hd$'\nvalue = \"HD\"\n";
        for (wrong, rules) in [
            ("exacts", "[exacts]\nhd = \"HD\"".to_string()),
            ("not_befor", format!("{pattern}not_befor = [\"tv\"]")),
            (
                "values",
                format!(
                    "{pattern}side_effects = [{{ property = \"other\", value = \"Rip\", values = \"\" }}]"
                ),
            ),
        ] {
            let text = format!("property = \"other\"\n{rules}");
            let error = toml::from_str::<RawRuleFile>(&text)
                .err()
                .unwrap()
                .to_string();
            assert!(
                error.contains(&format!("unknown field `{wrong}`")),
                "{error}"
            );
        }
    }
}
