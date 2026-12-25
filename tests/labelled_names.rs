//! 4,404 generated file names with labels, from Kinolune (MPL-2.0, see
//! tests/fixtures/ATTRIBUTION.md).
//!
//! This is an alarm, not a goal: it says which names a change breaks. The
//! names come from templates, so the score says little about real libraries.
//! Some labels also follow other rules than hunch does, for example a title
//! that keeps `Season 2`. Those stay in the list of wrong names.
//!
//! Print the scores:
//!     cargo test --release --test labelled_names -- --ignored --nocapture

#[path = "helpers/known_wrong.rs"]
mod known_wrong;

use hunch::{HunchResult, Pipeline, Property};
use known_wrong::parallel;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

/// A group of files that belong together.
struct Group {
    id: String,
    files: Vec<File>,
}

struct File {
    path: String,
    /// `None` for files that are only there as neighbors.
    label: Option<Value>,
}

static PIPELINE: LazyLock<Pipeline> = LazyLock::new(Pipeline::new);

static GROUPS: LazyLock<Vec<Group>> = LazyLock::new(|| {
    let lines = include_str!("fixtures/kinolune.jsonl").lines();
    let groups = lines.map(|line| {
        let group: Value = serde_json::from_str(line).expect("valid JSON");
        let files = group["files"].as_array().expect("a list of files").iter();
        Group {
            id: group["id"].as_str().expect("an id").to_string(),
            files: files
                .map(|file| match file.as_str() {
                    Some(path) => File {
                        path: path.to_string(),
                        label: None,
                    },
                    None => File {
                        path: file["path"].as_str().expect("a path").to_string(),
                        label: Some(file.clone()),
                    },
                })
                .collect(),
        }
    });
    groups.collect()
});

/// How the names are read.
#[derive(Clone, Copy)]
enum Mode {
    /// Each name by itself.
    Alone,
    /// The files of a folder together, as `hunch --batch` does.
    Folder,
}

/// Every labelled file with what hunch reads from its name.
fn read(mode: Mode, pipeline: &Pipeline) -> Vec<(&'static Group, &'static File, HunchResult)> {
    let groups = parallel(&GROUPS, |group| {
        let mut folders: BTreeMap<&str, Vec<&File>> = BTreeMap::new();
        for file in &group.files {
            let folder = file.path.rsplit_once('/').map_or("", |(folder, _)| folder);
            folders.entry(folder).or_default().push(file);
        }
        let mut results = Vec::new();
        for files in folders.into_values() {
            let paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
            let read = match mode {
                Mode::Alone => paths.iter().map(|path| pipeline.run(path)).collect(),
                Mode::Folder => pipeline.run_batch(&paths, None),
            };
            results.extend(files.into_iter().zip(read));
        }
        results
    });
    let files = GROUPS.iter().zip(groups);
    files
        .flat_map(|(group, files)| files.into_iter().map(move |(file, r)| (group, file, r)))
        .filter(|(_, file, _)| file.label.is_some())
        .collect()
}

/// A title without case and punctuation.
fn plain(title: &str) -> String {
    let lower = title.to_lowercase();
    let words = lower.split(|c: char| !c.is_alphanumeric());
    words
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The labelled fields hunch gets wrong, and `+season` or `+episode` for one
/// it reports although the label has none. An extra year is fine: it often
/// comes from the folder.
fn wrong_fields(file: &File, r: &HunchResult) -> Vec<&'static str> {
    let label = file.label.as_ref().expect("a labelled file");
    let numbers = |property| -> BTreeSet<u64> {
        r.all(property)
            .iter()
            .filter_map(|n| n.parse().ok())
            .collect()
    };
    let mut episodes = numbers(Property::Episode);
    if episodes.is_empty() {
        episodes = numbers(Property::AbsoluteEpisode);
    }
    let mut wrong = Vec::new();
    if let Some(title) = label["title"].as_str()
        && plain(title) != plain(r.title().unwrap_or_default())
    {
        wrong.push("title");
    }
    for (field, extra, got) in [
        ("year", None, numbers(Property::Year)),
        ("season", Some("+season"), numbers(Property::Season)),
        ("episode", Some("+episode"), episodes),
    ] {
        match label[field].as_array() {
            Some(want)
                if want
                    .iter()
                    .filter_map(Value::as_u64)
                    .collect::<BTreeSet<_>>()
                    != got =>
            {
                wrong.push(field);
            }
            None if !got.is_empty() => wrong.extend(extra),
            _ => {}
        }
    }
    wrong
}

fn check(mode: Mode, list: &str) {
    let wrong_on = |pipeline: &Pipeline| -> Vec<String> {
        let files = read(mode, pipeline);
        let wrong = files.iter().filter_map(|(group, file, r)| {
            let fields = wrong_fields(file, r).join(",");
            (!fields.is_empty()).then(|| format!("{fields}\t{}\t{}", group.id, file.path))
        });
        wrong.collect()
    };
    let wrong = wrong_on(&PIPELINE);
    known_wrong::check(list, &wrong);
    let on_new_core = wrong_on(&Pipeline::new().with_new_core());
    known_wrong::check_new_core(list, &wrong, &on_new_core);
}

#[test]
fn names_alone() {
    check(Mode::Alone, "tests/fixtures/kinolune-wrong-alone.tsv");
}

#[test]
fn names_in_folders() {
    check(Mode::Folder, "tests/fixtures/kinolune-wrong-in-folders.tsv");
}

#[test]
#[ignore = "prints the scores"]
fn score() {
    for (name, mode) in [("alone", Mode::Alone), ("in folders", Mode::Folder)] {
        let files = read(mode, &PIPELINE);
        let wrong = files.iter().map(|(_, file, r)| wrong_fields(file, r));
        let labelled_wrong = wrong.filter(|w| w.iter().any(|field| !field.starts_with('+')));
        let right = files.len() - labelled_wrong.count();
        let rate = 100.0 * right as f64 / files.len() as f64;
        eprintln!("{name}: {right} of {} right ({rate:.1}%)", files.len());
    }
}
