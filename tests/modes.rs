//! The modes in `src/modes.toml`, by the examples in the file, and the option `--mode`.

use assert_cmd::Command;
use hunch::{MediaType, Pipeline};
use serde_json::Value;

/// Every mode, with its rewrites and patterns.
fn modes() -> Vec<(String, Vec<toml::Value>)> {
    let text = std::fs::read_to_string("src/modes.toml").unwrap();
    let modes: toml::Table = toml::from_str(&text).unwrap();
    let rules = |mode: &toml::Value| {
        let lists = ["rewrites", "patterns"].into_iter();
        let lists = lists.filter_map(|list| mode.get(list)?.as_array().cloned());
        lists.flatten().collect()
    };
    let modes = modes.iter();
    modes
        .map(|(name, mode)| (name.clone(), rules(mode)))
        .collect()
}

#[test]
fn every_rule_reads_its_example_and_is_needed_for_it() {
    for (mode, patterns) in modes() {
        let told = Pipeline::new().with_mode(&mode).unwrap();
        for pattern in patterns {
            let example = pattern["example"].as_str().unwrap();
            let read = told.run(example).to_flat_map();
            for (property, value) in pattern["reads"].as_table().unwrap() {
                let value = serde_json::to_value(value).unwrap();
                assert_eq!(read.get(property), Some(&value), "{property} of {example}");
            }
            let untold = Pipeline::new().run(example).to_flat_map();
            assert_ne!(read, untold, "{example} reads the same without `{mode}`");
        }
    }
}

#[test]
fn a_clear_mark_counts_more_than_a_mode() {
    let anime = Pipeline::new().with_mode("anime").unwrap();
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
    let anime = Pipeline::new().with_mode("anime").unwrap();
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
fn a_mode_goes_with_a_type_and_with_the_files_beside() {
    let anime = Pipeline::new().with_mode("anime").unwrap();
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
fn only_known_modes_are_taken() {
    assert!(Pipeline::new().with_mode("animee").is_none());
    let hunch = |mode: &str| {
        let mut command = Command::cargo_bin("hunch").unwrap();
        let name = "[Group] Night Ferry #05 [1080p].mkv";
        command
            .args(["--json", "--mode", mode, name])
            .output()
            .unwrap()
    };
    let read: Value = serde_json::from_slice(&hunch("anime").stdout).unwrap();
    assert_eq!(read["episode"], 5);
    let refused = hunch("animee");
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("anime"));
}
