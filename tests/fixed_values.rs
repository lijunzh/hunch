//! The manual's list "Fixed values" against the rule files and the names of hunch's tests.
//! A value that only Rust code sets needs a name in the fixtures to be noticed.

#[allow(dead_code)] // Only the names are read.
mod helpers;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

type Values = BTreeMap<String, BTreeSet<String>>;

const MANUAL: &str = "docs/src/user-guide/user-manual.md";

/// The rows of the list, `| `source` | Blu-ray, DVD |`.
fn listed() -> Values {
    let manual = fs::read_to_string(MANUAL).unwrap();
    let (_, section) = manual.split_once("### Fixed values").unwrap();
    let rows = section.lines().take_while(|line| *line != "---");
    rows.filter_map(|line| {
        let (property, values) = line.strip_prefix("| `")?.split_once("` | ")?;
        let values = values.trim_end_matches(" |").split(", ");
        Some((property.to_string(), values.map(String::from).collect()))
    })
    .collect()
}

/// Every value in the rule files and the styles, and every language. Those with `{1}` take over a part of the name.
fn in_rules() -> Values {
    let mut found = Values::new();
    let mut add = |property: &toml::Value, value: &toml::Value| {
        let (property, value) = (property.as_str().unwrap(), value.as_str().unwrap());
        if !value.contains('{') {
            let values = found.entry(property.to_string()).or_default();
            values.insert(value.to_string());
        }
    };
    for file in fs::read_dir("src/rules").unwrap() {
        let text = fs::read_to_string(file.unwrap().path()).unwrap();
        let rules: toml::Table = toml::from_str(&text).unwrap();
        for table in ["exact", "exact_sensitive"] {
            for value in rules
                .get(table)
                .and_then(|t| t.as_table())
                .into_iter()
                .flatten()
            {
                add(&rules["property"], value.1);
            }
        }
        for pattern in rules
            .get("patterns")
            .and_then(|p| p.as_array())
            .into_iter()
            .flatten()
        {
            add(&rules["property"], &pattern["value"]);
            let side_effects = pattern.get("side_effects").and_then(|s| s.as_array());
            for effect in side_effects.into_iter().flatten() {
                add(&effect["property"], &effect["value"]);
            }
        }
    }
    let text = fs::read_to_string("src/styles.toml").unwrap();
    let styles: toml::Table = toml::from_str(&text).unwrap();
    for style in styles.values() {
        for pattern in style["patterns"].as_array().unwrap() {
            if let Some(value) = pattern.get("value") {
                add(&pattern["property"], value);
            }
        }
    }
    let text = fs::read_to_string("src/words/languages.toml").unwrap();
    let languages: toml::Table = toml::from_str(&text).unwrap();
    for (_, name) in languages["names"].as_table().unwrap() {
        add(&"subtitle_language".into(), name);
    }
    found
}

/// What hunch gives for the names of its own tests, for values that the code adds.
fn in_results() -> Values {
    let mut found = Values::new();
    for file in ["hunch", "anime", "movies", "episodes", "various"] {
        for case in helpers::load_test_cases(&format!("tests/fixtures/{file}.yml")) {
            let result = hunch::hunch(&case.filename);
            let is_music = result.media_type() == Some(hunch::MediaType::Music);
            for (property, value) in result.to_flat_map() {
                if is_music && property == "edition" {
                    continue; // What the album's folder says.
                }
                let values = match value {
                    serde_json::Value::Array(values) => values,
                    value => vec![value],
                };
                let values = values.iter().filter_map(|v| v.as_str()).map(String::from);
                found.entry(property).or_default().extend(values);
            }
        }
    }
    found
}

fn source_code(dir: &Path, text: &mut String) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            source_code(&path, text);
        } else if path.extension().is_some_and(|e| e == "rs" || e == "toml") {
            text.push_str(&fs::read_to_string(path).unwrap());
        }
    }
}

#[test]
fn the_manual_lists_every_fixed_value() {
    let listed = listed();
    assert_eq!(listed.len(), 18, "rows of the list in {MANUAL}");
    for found in [in_rules(), in_results()] {
        for (property, values) in &listed {
            let missing: Vec<_> = found
                .get(property)
                .into_iter()
                .flatten()
                .filter(|value| !values.contains(*value))
                .collect();
            assert!(
                missing.is_empty(),
                "add to {property} in {MANUAL}: {missing:?}"
            );
        }
    }
}

#[test]
fn the_manual_lists_no_value_that_is_gone() {
    let mut code = String::new();
    source_code(Path::new("src"), &mut code);
    for (property, values) in listed() {
        for value in values {
            assert!(
                code.contains(&format!("\"{value}\"")),
                "{property}: {value} is gone"
            );
        }
    }
}
