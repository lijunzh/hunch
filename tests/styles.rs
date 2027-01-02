//! The styles in `src/styles.toml`, by the examples in the file, and the option `--style`.

use assert_cmd::Command;
use hunch::{MediaType, Pipeline};
use serde_json::Value;

/// Every style, with its rewrites and patterns.
fn styles() -> Vec<(String, Vec<toml::Value>)> {
    let text = std::fs::read_to_string("src/styles.toml").unwrap();
    let styles: toml::Table = toml::from_str(&text).unwrap();
    let rules = |style: &toml::Value| {
        let lists = ["rewrites", "patterns"].into_iter();
        let lists = lists.filter_map(|list| style.get(list)?.as_array().cloned());
        lists.flatten().collect()
    };
    let styles = styles.iter();
    styles
        .map(|(name, style)| (name.clone(), rules(style)))
        .collect()
}

#[test]
fn every_rule_reads_its_example_and_is_needed_for_it() {
    for (style, patterns) in styles() {
        let told = Pipeline::new().with_style(&style).unwrap();
        for pattern in patterns {
            let example = pattern["example"].as_str().unwrap();
            let read = told.run(example).to_flat_map();
            for (property, value) in pattern["reads"].as_table().unwrap() {
                let value = serde_json::to_value(value).unwrap();
                assert_eq!(read.get(property), Some(&value), "{property} of {example}");
            }
            let untold = Pipeline::new().run(example).to_flat_map();
            assert_ne!(read, untold, "{example} reads the same without `{style}`");
        }
    }
}

#[test]
fn a_clear_mark_counts_more_than_a_style() {
    let anime = Pipeline::new().with_style("anime").unwrap();
    let read = anime.run("[Group] Night Ferry S02E05 #17 [1080p].mkv");
    assert_eq!((read.season(), read.episode()), (Some(2), Some(5)));
    for name in [
        "[Group] Harbor - 05 #17.mkv",
        "[Group] The #1 Ferry [05][1080p].mkv",
    ] {
        assert_eq!(anime.run(name).episode(), Some(5), "{name}");
    }
}

#[test]
fn a_bracket_that_says_something_else_is_no_group() {
    let anime = Pipeline::new().with_style("anime").unwrap();
    for name in [
        "[BD 1080p] Night Ferry - 05.mkv",
        "[EP05] Night Ferry.mkv",
        "【EP05】 Night Ferry.mkv",
    ] {
        let read = anime.run(name);
        assert_eq!(
            (read.release_group(), read.episode()),
            (None, Some(5)),
            "{name}"
        );
    }
    assert_eq!(anime.run("[05] Low Tide.mkv").release_group(), None);
    let read = anime.run("[Japanese] Night Ferry - 05.mkv");
    assert_eq!(read.release_group(), None);
    let read = anime.run("[9Tide-FR] Night Ferry - 05.mkv");
    assert_eq!(read.release_group(), Some("9Tide-FR"));
}

#[test]
fn a_style_goes_with_a_type_and_with_the_files_beside() {
    let anime = Pipeline::new().with_style("anime").unwrap();
    let read = anime.run_as("[Group] Harbor 13 [1080p].mkv", MediaType::Movie);
    assert_eq!(read.title(), Some("Harbor 13"));
    let names = [
        "[Group] Harbor #01 [1080p].mkv",
        "[Group] Harbor #02 [1080p].mkv",
    ];
    let read = anime.run_batch(&names, None);
    assert_eq!(
        (read[1].title(), read[1].episode()),
        (Some("Harbor"), Some(2))
    );
}

#[test]
fn only_known_styles_are_taken() {
    assert!(Pipeline::new().with_style("animee").is_none());
    let hunch = |style: &str| {
        let mut command = Command::cargo_bin("hunch").unwrap();
        let name = "[Group] Night Ferry #05 [1080p].mkv";
        command
            .args(["--json", "--style", style, name])
            .output()
            .unwrap()
    };
    let read: Value = serde_json::from_slice(&hunch("anime").stdout).unwrap();
    assert_eq!(read["episode"], 5);
    let refused = hunch("animee");
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("anime"));
}
