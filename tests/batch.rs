//! `Pipeline::run_batch` must give exactly what parsing each file with the
//! others as siblings gives; it only avoids the repeated work.

use hunch::Pipeline;

/// Directories that exercise every cross-file signal: shared titles, years
/// in titles, sequential and decomposed episode numbers, CJK names,
/// duplicates, paths and unrelated files.
const DIRECTORIES: &[&[&str]] = &[
    &[],
    &["Movie.2024.1080p.mkv"],
    &["Show.S01E01.720p.mkv", "Show.S01E02.720p.mkv"],
    &["Show.S01E01.mkv", "Show.S01E01.mkv", "Show.S01E02.mkv"],
    &[
        "Show.501.720p.mkv",
        "Show.502.720p.mkv",
        "Show.503.720p.mkv",
    ],
    &[
        "2001.A.Space.Odyssey.1080p.mkv",
        "2001.A.Space.Odyssey.720p.mkv",
    ],
    &["Movie.2023.1080p.mkv", "Movie.2024.1080p.mkv"],
    &[
        "Alien.1979.mkv",
        "Zulu.1964.mkv",
        "Heat.1995.BluRay.x264-GRP.mkv",
    ],
    &[
        "[Group] 十二国記 第01話 「月の影」.mkv",
        "[Group] 十二国記 第02話 「影の海」.mkv",
        "[Group] 十二国記 第03話.mkv",
    ],
    &[
        "tv/Paw Patrol/Season 1/S01E10 - Pups Save Ryder's Robot.mkv",
        "tv/Paw Patrol/Season 1/S01E11 - Pups and the Ghost Pirate.mkv",
        "tv/Paw Patrol/Season 1/Special.720p.mkv",
    ],
    &[
        "Show/SP/01.mkv",
        "Show/SP/02.mkv",
        "Show/SP/NCOP.mkv",
        "Show/SP/.mkv",
    ],
    &[
        "Show/Season 1/99.mkv",
        "Show/Season 1/100.mkv",
        "Show/Season 1/101.mkv",
    ],
    &["Show/Season 2/201.mkv", "Show/Season 2/205 - Low Tide.mkv"],
];

#[test]
fn run_batch_matches_parsing_each_file_with_its_siblings() {
    let pipeline = Pipeline::new();
    for files in DIRECTORIES {
        for fallback in [None, Some("Paw Patrol")] {
            let batch = pipeline.run_batch(files, fallback);
            assert_eq!(batch.len(), files.len());
            for (i, (file, result)) in files.iter().zip(&batch).enumerate() {
                let siblings: Vec<&str> = files
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| *j != i)
                    .map(|(_, f)| *f)
                    .collect();
                let single = pipeline.run_with_context_and_fallback(file, &siblings, fallback);
                assert_eq!(result.to_flat_map(), single.to_flat_map(), "{file}");
                assert_eq!(result.confidence(), single.confidence(), "{file}");
            }
        }
    }
}

/// The episodes of files in `Dark Harbor/<folder>`.
fn episodes(folder: &str, names: &[&str]) -> Vec<Option<i32>> {
    let files: Vec<String> = names
        .iter()
        .map(|name| format!("Dark Harbor/{folder}/{name}.mkv"))
        .collect();
    let results = Pipeline::new().run_batch(&files, None);
    results.iter().map(|r| r.episode()).collect()
}

#[test]
fn a_number_with_the_folders_season_is_split() {
    assert_eq!(
        episodes("Season 2", &["201", "202", "205 - Low Tide"]),
        [Some(1), Some(2), Some(5)]
    );
    assert_eq!(
        episodes("Season 10", &["1001", "1002", "1003"]),
        [Some(1), Some(2), Some(3)]
    );
    assert_eq!(
        episodes("Season 20", &["2005", "2006", "2007"]),
        [Some(5), Some(6), Some(7)]
    );
}

#[test]
fn a_season_with_more_than_a_hundred_episodes_is_not_split() {
    // 101 is the episode after 99 and 100, not the first.
    assert_eq!(
        episodes("Season 1", &["1", "99", "100", "101", "102 - Low Tide"]),
        [Some(1), Some(99), Some(100), Some(101), Some(102)]
    );
    // Counted through, over the seasons.
    assert_eq!(
        episodes("Season 2", &["199", "200", "201", "202"]),
        [Some(199), Some(200), Some(201), Some(202)]
    );
}

#[test]
fn siblings_without_their_folder_settle_it_too() {
    // `hunch --context <dir> <path>` passes the names in the folder only.
    let episode = |siblings: &[&str]| {
        Pipeline::new()
            .run_with_context("Dark Harbor/Season 1/101.mkv", siblings)
            .episode()
    };
    assert_eq!(episode(&["99.mkv", "100.mkv"]), Some(101));
    assert_eq!(episode(&["100.mkv", "102.mkv"]), Some(1));
}
