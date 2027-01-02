//! Regression tests: validate hunch against guessit's YAML test vectors.
//!
//! Test vectors are copied from guessit (LGPL-3.0) — see tests/fixtures/ATTRIBUTION.md.
//! Each YAML file is parsed and every test case is run through `hunch()`.
//!
//! The names hunch gets wrong are listed in tests/fixtures/guessit-wrong.tsv,
//! and the test fails when that list changes, for better or worse.
//!
//! Run the full compatibility report:
//!     cargo test compatibility_report -- --ignored --nocapture

mod helpers;

use helpers::{TestCase, known_wrong, load_test_cases};
use hunch::{Pipeline, hunch};
use std::collections::HashMap;

// ── Language normalization ──────────────────────────────────────────

/// Normalize language strings so that "English", "en", "eng" all compare equal.
fn normalize_language(s: &str) -> String {
    match s.to_lowercase().as_str() {
        "en" | "eng" | "english" => "en".into(),
        "fr" | "fre" | "fra" | "french" => "fr".into(),
        "es" | "spa" | "spanish" => "es".into(),
        "de" | "ger" | "deu" | "german" => "de".into(),
        "it" | "ita" | "italian" => "it".into(),
        "pt" | "por" | "portuguese" => "pt".into(),
        "pt-br" | "portuguese (brazil)" => "pt-br".into(),
        "ja" | "jpn" | "japanese" => "ja".into(),
        "ko" | "kor" | "korean" => "ko".into(),
        "zh" | "chi" | "zho" | "chinese" => "zh".into(),
        "ru" | "rus" | "russian" => "ru".into(),
        "ar" | "ara" | "arabic" => "ar".into(),
        "hi" | "hin" | "hindi" => "hi".into(),
        "nl" | "dut" | "nld" | "dutch" => "nl".into(),
        "nl-be" | "flemish" => "nl-be".into(),
        "pl" | "pol" | "polish" => "pl".into(),
        "sv" | "swe" | "swedish" => "sv".into(),
        "no" | "nor" | "norwegian" => "no".into(),
        "da" | "dan" | "danish" => "da".into(),
        "fi" | "fin" | "finnish" => "fi".into(),
        "hu" | "hun" | "hungarian" => "hu".into(),
        "cs" | "cze" | "ces" | "czech" => "cs".into(),
        "ro" | "rum" | "ron" | "romanian" => "ro".into(),
        "el" | "gre" | "ell" | "greek" => "el".into(),
        "tr" | "tur" | "turkish" => "tr".into(),
        "he" | "heb" | "hebrew" => "he".into(),
        "id" | "ind" | "indonesian" => "id".into(),
        "uk" | "ukr" | "ukrainian" => "uk".into(),
        "bg" | "bul" | "bulgarian" => "bg".into(),
        "hr" | "hrv" | "croatian" => "hr".into(),
        "sr" | "srp" | "serbian" => "sr".into(),
        "sk" | "slo" | "slk" | "slovak" => "sk".into(),
        "sl" | "slv" | "slovenian" => "sl".into(),
        "et" | "est" | "estonian" => "et".into(),
        "lv" | "lav" | "latvian" => "lv".into(),
        "lt" | "lit" | "lithuanian" => "lt".into(),
        "ca" | "cat" | "catalan" => "ca".into(),
        "mul" | "multi" | "multiple languages" => "mul".into(),
        "und" | "undetermined" => "und".into(),
        other => other.to_string(),
    }
}

const LANG_PROPS: &[&str] = &["language", "subtitle_language"];

/// Intentional divergences from guessit: (filename, property) pairs where
/// hunch deliberately answers differently, each with its reason. Keep this short.
const DIVERGENCES: &[(&str, &str)] = &[
    // #237: AVC is the codec (H.264), not the AVCHD camcorder format.
    ("mpeg4-AVC", "video_profile"),
    // A dash before an episode or year is part of the title.
    (STAR_WARS, "title"),
    (STAR_WARS, "alternative_title"),
    (OTHER_NAME, "title"),
    (OTHER_NAME, "alternative_title"),
    (TIMBERLAKE, "title"),
    (TIMBERLAKE, "alternative_title"),
];

const STAR_WARS: &str = "Star Wars: Episode IV - A New Hope (2004) Special Edition.MKV";
const OTHER_NAME: &str = "Show.Name.-.Other Name.-.02.(1280x720.HEVC.AAC)";
const TIMBERLAKE: &str =
    "Justin Timberlake - MTV Video Music Awards 2013 1080i 32 Mbps DTS-HD 5.1.ts";

// ── Core comparison logic ───────────────────────────────────────────

/// Per-property result from checking a single test case.
struct PropResult {
    property: String,
    passed: bool,
}

/// How a value has to match the expected one.
#[derive(Clone, Copy)]
enum Compare {
    /// guessit writes some values in another case and languages as codes.
    Loosely,
    /// hunch's own names: a title in the wrong case is a wrong title.
    Exactly,
}

/// A single value in the form in which it is compared.
fn comparable(value: &str, is_lang: bool, compare: Compare) -> String {
    match compare {
        Compare::Exactly => value.trim().to_string(),
        Compare::Loosely if is_lang => normalize_language(value.trim()),
        Compare::Loosely => value.trim().to_lowercase(),
    }
}

/// Check a test case, returning per-property pass/fail and overall failures.
fn check(tc: &TestCase, pipeline: &Pipeline, compare: Compare) -> (Vec<PropResult>, Vec<String>) {
    let result = pipeline.run(&tc.filename);
    let got = result.to_flat_map();
    let mut prop_results = Vec::new();
    let mut failures = Vec::new();

    for (key, expected) in &tc.expected {
        if DIVERGENCES.contains(&(tc.filename.as_str(), key.as_str())) {
            continue;
        }
        let actual = got.get(key);
        let expected_str = expected.trim();

        // !!null means the property should be absent.
        if ["!!null", "null"].contains(&expected_str) {
            let ok = actual.is_none();
            prop_results.push(PropResult {
                property: key.clone(),
                passed: ok,
            });
            if !ok {
                failures.push(format!("{key}: expected absent, got {:?}", actual.unwrap()));
            }
            continue;
        }

        let is_lang = LANG_PROPS.contains(&key.as_str());

        // Normalize a single value (language-aware).
        let norm = |s: &str| comparable(s, is_lang, compare);

        // Parse expected: could be a single value or `[ a, b, c ]` list.
        let expected_values = parse_value_list(expected_str);
        let mut expected_set: Vec<String> = expected_values.iter().map(|s| norm(s)).collect();
        expected_set.sort();

        // Parse actual from JSON.
        let actual_values: Vec<String> = match actual {
            Some(serde_json::Value::String(s)) => vec![norm(s)],
            Some(serde_json::Value::Number(n)) => vec![n.to_string()],
            Some(serde_json::Value::Array(arr)) => arr
                .iter()
                .map(|v| match v {
                    serde_json::Value::String(s) => norm(s),
                    serde_json::Value::Number(n) => n.to_string(),
                    other => other.to_string().to_lowercase(),
                })
                .collect(),
            Some(other) => vec![other.to_string().to_lowercase()],
            None => vec![],
        };
        let mut actual_set: Vec<String> = actual_values.clone();
        actual_set.sort();

        let ok = expected_set == actual_set;
        prop_results.push(PropResult {
            property: key.clone(),
            passed: ok,
        });
        if !ok {
            let exp_display = if expected_set.len() == 1 {
                expected_set[0].clone()
            } else {
                format!("[ {} ]", expected_set.join(", "))
            };
            let act_display = if actual_values.is_empty() {
                String::new()
            } else if actual_values.len() == 1 {
                actual_values[0].clone()
            } else {
                format!("[ {} ]", actual_values.join(", "))
            };
            failures.push(format!(
                "{key}: expected {exp_display:?}, got {act_display:?}"
            ));
        }
    }
    // What must not be there must not be there in another case, either.
    for (key, value) in &tc.negated {
        let is_lang = LANG_PROPS.contains(&key.as_str());
        let norm = |s: &str| comparable(s, is_lang, Compare::Loosely);
        let forbidden: Vec<String> = parse_value_list(value).iter().map(|v| norm(v)).collect();
        let actual: Vec<String> = match got.get(key) {
            Some(serde_json::Value::Array(arr)) => arr
                .iter()
                .map(|v| match v {
                    serde_json::Value::String(s) => norm(s),
                    other => other.to_string().to_lowercase(),
                })
                .collect(),
            Some(serde_json::Value::String(s)) => vec![norm(s)],
            Some(other) => vec![other.to_string().to_lowercase()],
            None => vec![],
        };
        let ok = !forbidden.iter().any(|f| actual.contains(f));
        prop_results.push(PropResult {
            property: key.clone(),
            passed: ok,
        });
        if !ok {
            failures.push(format!("{key}: must not be {}", forbidden.join(", ")));
        }
    }

    (prop_results, failures)
}

/// Parse a YAML-style value that may be a list: `[ a, b, c ]` or `[a, b]`.
/// Returns a vec of individual values. Single values return a 1-element vec.
fn parse_value_list(s: &str) -> Vec<String> {
    let trimmed = s.trim();
    let strip_quotes = |v: &str| -> String {
        let v = v.trim();
        if (v.starts_with('"') && v.ends_with('"')) || (v.starts_with('\'') && v.ends_with('\'')) {
            v[1..v.len() - 1].to_string()
        } else {
            v.to_string()
        }
    };
    if trimmed.starts_with('[') && trimmed.ends_with(']') {
        let inner = &trimmed[1..trimmed.len() - 1];
        inner
            .split(',')
            .map(strip_quotes)
            .filter(|v| !v.is_empty())
            .collect()
    } else {
        vec![strip_quotes(trimmed)]
    }
}

// ── The names hunch gets wrong ──────────────────────────────────────

/// guessit's suites are an alarm, not a goal: hunch doesn't try to match every
/// answer, but a change should never break a name unnoticed.
#[test]
fn names_wrong_are_the_known_ones() {
    let mut cases: Vec<(&str, TestCase)> = Vec::new();
    for (label, path) in ALL_FIXTURES {
        let suite = load_test_cases(path);
        assert!(!suite.is_empty(), "No test cases loaded from {path}");
        cases.extend(suite.into_iter().map(|case| (*label, case)));
    }
    let wrong_on = |pipeline: &Pipeline| -> Vec<String> {
        let wrong = known_wrong::parallel(&cases, |(label, case)| {
            let (properties, _) = check(case, pipeline, Compare::Loosely);
            let failed = properties.into_iter().filter(|p| !p.passed);
            let mut names: Vec<String> = failed.map(|p| p.property).collect();
            names.sort();
            names.dedup();
            let name = case.filename.replace(['\t', '\n'], " ");
            (!names.is_empty()).then(|| format!("{}\t{label}\t{name}", names.join(",")))
        });
        wrong.into_iter().flatten().collect()
    };
    let list = "tests/fixtures/guessit-wrong.tsv";
    let wrong = wrong_on(&Pipeline::new());
    known_wrong::check(list, &wrong);
}

// ── hunch's own names ───────────────────────────────────────────────

/// The files with hunch's own names.
const OWN: [&str; 2] = ["hunch", "anime"];

/// Properties for which an answer in these files is complete: reporting one that
/// the answer doesn't list is wrong too.
const COMPLETE: &[&str] = &[
    "title",
    "alternative_title",
    "year",
    "date",
    "season",
    "episode",
    "absolute_episode",
    "episode_title",
    "part",
    "release_group",
    "bonus",
    "bonus_title",
    "film",
    "film_title",
    "size",
    "artist",
    "album_artist",
    "album",
    "track",
];

/// hunch's own names decide what is right. The list of wrong ones is work to
/// do, not a difference of opinion.
#[test]
fn own_names_wrong_are_the_known_ones() {
    for own in OWN {
        let wrong = own_names_wrong_on(&Pipeline::new(), &format!("tests/fixtures/{own}.yml"));
        known_wrong::check(&format!("tests/fixtures/{own}-wrong.tsv"), &wrong);
    }
    let told = Pipeline::new().with_style("anime").unwrap();
    let wrong = own_names_wrong_on(&told, "tests/fixtures/anime.yml");
    known_wrong::check("tests/fixtures/anime-wrong-with-style.tsv", &wrong);
}

fn own_names_wrong_on(pipeline: &Pipeline, names: &str) -> Vec<String> {
    let mut wrong = Vec::new();
    for case in load_test_cases(names) {
        let (properties, _) = check(&case, pipeline, Compare::Exactly);
        let failed = properties.into_iter().filter(|p| !p.passed);
        let mut names: Vec<String> = failed.map(|p| p.property).collect();
        let got = pipeline.run(&case.filename).to_flat_map();
        for property in COMPLETE {
            let is_extra = got.contains_key(*property) && !case.expected.contains_key(*property);
            let year_of_date = *property == "year" && case.expected.contains_key("date");
            if is_extra && !year_of_date {
                names.push(format!("+{property}"));
            }
        }
        if !names.is_empty() {
            names.sort();
            wrong.push(format!("{}\t{}", names.join(","), case.filename));
        }
    }
    wrong
}

/// Apps cut the extension off, and folders have none. It says nothing about the
/// other properties, so they stay the same.
#[test]
fn own_names_read_the_same_without_their_extension() {
    let names = OWN.map(|own| load_test_cases(&format!("tests/fixtures/{own}.yml")));
    for case in names.into_iter().flatten() {
        let name = case.filename.as_str();
        let Some(stem) = name.strip_suffix(".mkv") else {
            continue;
        };
        let (with, without) = (hunch(name).to_flat_map(), hunch(stem).to_flat_map());
        for property in COMPLETE {
            assert_eq!(
                without.get(*property),
                with.get(*property),
                "{property} of {stem}"
            );
        }
    }
}

// ── Full compatibility report ───────────────────────────────────────

const ALL_FIXTURES: &[(&str, &str)] = &[
    ("movies.yml", "tests/fixtures/movies.yml"),
    ("episodes.yml", "tests/fixtures/episodes.yml"),
    ("various.yml", "tests/fixtures/various.yml"),
    (
        "rules/audio_codec.yml",
        "tests/fixtures/rules/audio_codec.yml",
    ),
    ("rules/bonus.yml", "tests/fixtures/rules/bonus.yml"),
    ("rules/cd.yml", "tests/fixtures/rules/cd.yml"),
    (
        "rules/common_words.yml",
        "tests/fixtures/rules/common_words.yml",
    ),
    ("rules/country.yml", "tests/fixtures/rules/country.yml"),
    ("rules/date.yml", "tests/fixtures/rules/date.yml"),
    ("rules/edition.yml", "tests/fixtures/rules/edition.yml"),
    ("rules/episodes.yml", "tests/fixtures/rules/episodes.yml"),
    ("rules/film.yml", "tests/fixtures/rules/film.yml"),
    ("rules/language.yml", "tests/fixtures/rules/language.yml"),
    ("rules/other.yml", "tests/fixtures/rules/other.yml"),
    ("rules/part.yml", "tests/fixtures/rules/part.yml"),
    (
        "rules/release_group.yml",
        "tests/fixtures/rules/release_group.yml",
    ),
    (
        "rules/screen_size.yml",
        "tests/fixtures/rules/screen_size.yml",
    ),
    ("rules/size.yml", "tests/fixtures/rules/size.yml"),
    ("rules/source.yml", "tests/fixtures/rules/source.yml"),
    ("rules/title.yml", "tests/fixtures/rules/title.yml"),
    (
        "rules/video_codec.yml",
        "tests/fixtures/rules/video_codec.yml",
    ),
    ("rules/website.yml", "tests/fixtures/rules/website.yml"),
];

/// Full compatibility report — run with:
///     cargo test compatibility_report -- --ignored --nocapture
#[test]
#[ignore]
fn compatibility_report() {
    let mut total_passed = 0usize;
    let mut total_failed = 0usize;
    let mut total_cases = 0usize;
    // property -> (passed, failed)
    let mut prop_stats: HashMap<String, (usize, usize)> = HashMap::new();
    let mut sample_failures: Vec<(String, String, Vec<String>)> = Vec::new();
    let mut single_prop_failures: HashMap<String, usize> = HashMap::new();
    let mut single_prop_details: Vec<(String, String)> = Vec::new();

    eprintln!("\n{}", "=".repeat(70));
    eprintln!("HUNCH COMPATIBILITY REPORT");
    eprintln!("{}", "=".repeat(70));
    eprintln!("\nPASS RATE BY TEST FILE:");
    eprintln!(
        "  {:<35} {:>7} {:>7} {:>7}",
        "File", "Passed", "Total", "Rate"
    );
    eprintln!(
        "  {:<35} {:>7} {:>7} {:>7}",
        "-".repeat(35),
        "-".repeat(7),
        "-".repeat(7),
        "-".repeat(7)
    );

    // HUNCH_RESULTS=<path> writes one line per case ("PASS|FAIL<TAB>file<TAB>
    // filename<TAB>failures"), for diffing two runs or two fixture sets.
    let mut results_log: Vec<String> = Vec::new();
    let pipeline = Pipeline::new();

    for (label, path) in ALL_FIXTURES {
        let cases = load_test_cases(path);
        let mut file_passed = 0usize;

        for tc in &cases {
            total_cases += 1;
            let (prop_results, failures) = check(tc, &pipeline, Compare::Loosely);

            for pr in &prop_results {
                let entry = prop_stats.entry(pr.property.clone()).or_insert((0, 0));
                if pr.passed {
                    entry.0 += 1;
                } else {
                    entry.1 += 1;
                }
            }

            results_log.push(format!(
                "{}\t{label}\t{}\t{}",
                if failures.is_empty() { "PASS" } else { "FAIL" },
                tc.filename.replace(['\t', '\n'], " "),
                failures.join("; ")
            ));

            if failures.is_empty() {
                file_passed += 1;
                total_passed += 1;
            } else {
                total_failed += 1;
                // Track single-property failures for prioritization.
                if failures.len() == 1 {
                    let prop_name = failures[0].split(':').next().unwrap_or("").trim();
                    *single_prop_failures
                        .entry(prop_name.to_string())
                        .or_insert(0) += 1;
                    // Collect single-prop failure details for targeted debugging.
                    single_prop_details.push((tc.filename.clone(), failures[0].clone()));
                }
                if sample_failures.len() < 30 {
                    sample_failures.push((label.to_string(), tc.filename.clone(), failures));
                }
            }
        }

        let total = cases.len();
        let rate = if total > 0 {
            (file_passed as f64 / total as f64) * 100.0
        } else {
            0.0
        };
        eprintln!(
            "  {:<35} {:>7} {:>7} {:>6.1}%",
            label, file_passed, total, rate
        );
    }

    // Overall summary.
    let overall_rate = if total_cases > 0 {
        (total_passed as f64 / total_cases as f64) * 100.0
    } else {
        0.0
    };
    eprintln!(
        "\nOVERALL: {total_passed}/{total_cases} passed ({overall_rate:.1}%), {total_failed} failed"
    );
    if let Ok(path) = std::env::var("HUNCH_RESULTS") {
        std::fs::write(&path, results_log.join("\n") + "\n").expect("write HUNCH_RESULTS file");
    }

    // Per-property breakdown.
    let mut props: Vec<_> = prop_stats.iter().collect();
    props.sort_by(|a, b| {
        let rate_a = a.1.0 as f64 / (a.1.0 + a.1.1) as f64;
        let rate_b = b.1.0 as f64 / (b.1.0 + b.1.1) as f64;
        rate_b.partial_cmp(&rate_a).unwrap()
    });

    eprintln!("\nPER-PROPERTY ACCURACY:");
    eprintln!(
        "  {:<25} {:>7} {:>7} {:>7}",
        "Property", "Passed", "Failed", "Rate"
    );
    eprintln!(
        "  {:<25} {:>7} {:>7} {:>7}",
        "-".repeat(25),
        "-".repeat(7),
        "-".repeat(7),
        "-".repeat(7)
    );
    for (prop, (p, f)) in &props {
        let total = p + f;
        let rate = if total > 0 {
            (*p as f64 / total as f64) * 100.0
        } else {
            0.0
        };
        let emoji = if rate >= 95.0 {
            "✅"
        } else if rate >= 80.0 {
            "🟡"
        } else if rate >= 50.0 {
            "⚠️ "
        } else {
            "❌"
        };
        eprintln!("  {emoji} {:<23} {:>7} {:>7} {:>6.1}%", prop, p, f, rate);
    }

    // Sample failures.
    if !sample_failures.is_empty() {
        // Single-property failure analysis (highest-ROI fixes).
        let mut spf: Vec<_> = single_prop_failures.iter().collect();
        spf.sort_by(|a, b| b.1.cmp(a.1));
        let total_single: usize = spf.iter().map(|(_, c)| **c).sum();
        eprintln!("\nSINGLE-PROPERTY FAILURES ({total_single} test cases fail on exactly 1 prop):");
        eprintln!("  Fixing any of these would directly increase the overall pass rate.");
        eprintln!("  {:<25} {:>7}", "Property", "Cases");
        eprintln!("  {:<25} {:>7}", "-".repeat(25), "-".repeat(7));
        for (prop, count) in &spf {
            eprintln!("  {:<25} {:>7}", prop, count);
        }

        // Show single-property failure details for targeted debugging.
        let target_props = [
            "type",
            "screen_size",
            "proper_count",
            "container",
            "video_profile",
            "disc",
            "audio_channels",
            "edition",
            "video_codec",
            "audio_codec",
            "year",
            "title",
            "episode",
            "season",
            "source",
            "release_group",
            "episode_title",
            "other",
            "language",
        ];
        eprintln!("\nSINGLE-PROPERTY FAILURE DETAILS (targeted):");
        for (filename, failure) in &single_prop_details {
            let prop = failure.split(':').next().unwrap_or("").trim();
            if target_props.contains(&prop) {
                let short_fn = if filename.len() > 70 {
                    format!("{}...", &filename[..67])
                } else {
                    filename.clone()
                };
                eprintln!("  [{prop}] {short_fn}");
                eprintln!("    {failure}");
            }
        }

        eprintln!("\nSAMPLE FAILURES (first 30):");
        for (file, filename, fails) in &sample_failures {
            let short = if filename.len() > 70 {
                format!("{}...", &filename[..70])
            } else {
                filename.clone()
            };
            eprintln!("\n  [{file}] {short}");
            for f in fails {
                eprintln!("    {f}");
            }
        }
    }

    eprintln!("\n{}", "=".repeat(70));
}
