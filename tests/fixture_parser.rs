mod helpers;

use helpers::load_test_cases;
use std::collections::HashMap;
use std::fs;
use tempfile::TempDir;

fn write_fixture(contents: &str) -> (TempDir, String) {
    let dir = TempDir::new().expect("temp dir");
    let path = dir.path().join("fixture.yml");
    fs::write(&path, contents).expect("write fixture");
    (dir, path.to_string_lossy().into_owned())
}

fn expected_map(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
        .collect()
}

#[test]
fn applies_defaults_and_negated_overrides() {
    let (_dir, path) = write_fixture(
        r#"
? __default__
: source: Blu-ray
  language: English
  other: HDR

? Movie.2024.mkv
: title: Movie
  -language:
  source: Web
"#,
    );

    let cases = load_test_cases(&path);
    assert_eq!(cases.len(), 1);
    assert_eq!(cases[0].filename, "Movie.2024.mkv");
    assert_eq!(
        cases[0].expected,
        expected_map(&[("title", "Movie"), ("source", "Web"), ("other", "HDR")])
    );
}

#[test]
fn expands_multi_key_groups_into_multiple_cases() {
    let (_dir, path) = write_fixture(
        r#"
? Show.S01E01.mkv
? Show.S01E02.mkv
: type: episode
  title: Show
"#,
    );

    let cases = load_test_cases(&path);
    assert_eq!(cases.len(), 2);
    assert_eq!(cases[0].filename, "Show.S01E01.mkv");
    assert_eq!(cases[1].filename, "Show.S01E02.mkv");
    assert_eq!(
        cases[0].expected,
        expected_map(&[("type", "episode"), ("title", "Show")])
    );
    assert_eq!(
        cases[1].expected,
        expected_map(&[("type", "episode"), ("title", "Show")])
    );
}

#[test]
fn preserves_duplicate_filenames_as_separate_cases() {
    let (_dir, path) = write_fixture(
        r#"
? Duplicate.mkv
: type: movie

? Duplicate.mkv
: title: Duplicate
"#,
    );

    let cases = load_test_cases(&path);
    assert_eq!(cases.len(), 2);
    assert_eq!(cases[0].filename, "Duplicate.mkv");
    assert_eq!(cases[1].filename, "Duplicate.mkv");
    assert_eq!(cases[0].expected, expected_map(&[("type", "movie")]));
    assert_eq!(cases[1].expected, expected_map(&[("title", "Duplicate")]));
}

#[test]
fn skips_options_and_prefixed_keys() {
    let (_dir, path) = write_fixture(
        r#"
? +name_only_case.mkv
: type: movie

? -negated_case.mkv
: type: movie

? Options.case.mkv
: options: ignore
  type: movie

? Real.case.mkv
: type: episode
"#,
    );

    let cases = load_test_cases(&path);
    assert_eq!(cases.len(), 1);
    assert_eq!(cases[0].filename, "Real.case.mkv");
    assert_eq!(cases[0].expected, expected_map(&[("type", "episode")]));
}

#[test]
fn parses_lists_and_preserves_commas_inside_quoted_values() {
    let (_dir, path) = write_fixture(
        r#"
? Episode.mkv
: language:
  - English
  - Japanese
  subtitle_language:
  episode_title: "Right Place, Wrong Time"
"#,
    );

    let cases = load_test_cases(&path);
    assert_eq!(cases.len(), 1);
    assert_eq!(
        cases[0].expected.get("language"),
        Some(&"[English, Japanese]".to_string())
    );
    assert_eq!(
        cases[0].expected.get("subtitle_language"),
        Some(&"".to_string())
    );
    assert_eq!(
        cases[0].expected.get("episode_title"),
        Some(&"Right Place, Wrong Time".to_string())
    );
}

#[test]
fn strips_inline_comments_but_not_inside_quotes() {
    let (_dir, path) = write_fixture(
        r#"
? Commented.mkv
: title: Movie # real comment
  note: "Keep # inside quotes"
"#,
    );

    let cases = load_test_cases(&path);
    assert_eq!(cases.len(), 1);
    assert_eq!(cases[0].expected.get("title"), Some(&"Movie".to_string()));
    assert_eq!(
        cases[0].expected.get("note"),
        Some(&"Keep # inside quotes".to_string())
    );
}

#[test]
fn negated_value_is_an_assertion_not_a_removal() {
    // `-episode: 1` next to `episode: 5` must keep the 5 whatever order the
    // keys are read in, and must record that the result may not contain 1.
    let (_dir, path) = write_fixture(
        r#"
? __default__
: type: episode

? Show.S01E01.Pack/Show.S01E05.mkv
: title: Show
  episode: 5
  -episode: 1
  -type: movie
"#,
    );

    for _ in 0..20 {
        let cases = load_test_cases(&path);
        assert_eq!(cases.len(), 1);
        assert_eq!(cases[0].expected.get("episode"), Some(&"5".to_string()));
        assert_eq!(cases[0].expected.get("type"), None);
        assert_eq!(
            cases[0].negated,
            vec![
                ("episode".to_string(), "1".to_string()),
                ("type".to_string(), "movie".to_string())
            ]
        );
    }
}

#[test]
fn values_are_taken_as_written() {
    let (_dir, path) = write_fixture(
        r#"
# A comment, then a name

? Values.mkv
: episode_title: "Part 1: The Beginning"
  bonus_title: Part 2: The End
  audio_channels: '5.1'
  edition: "unmatched'
  language:
    - English
  no colon in this line
"#,
    );

    let cases = load_test_cases(&path);
    assert_eq!(cases.len(), 1);
    assert_eq!(
        cases[0].expected,
        expected_map(&[
            ("episode_title", "Part 1: The Beginning"),
            ("bonus_title", "Part 2: The End"),
            ("audio_channels", "5.1"),
            ("edition", "\"unmatched'"),
            ("language", "English"),
        ])
    );
}

#[test]
fn a_file_without_names_has_no_cases() {
    let (_dir, path) = write_fixture("# nothing yet\n");
    assert!(load_test_cases(&path).is_empty());
}
