//! `Pipeline::run_batch` must give exactly what parsing each file with the
//! others as siblings gives; it only avoids the repeated work.

use hunch::{MediaType, Pipeline};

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
    &["Show/Season 1/101.mkv", "Show/Season 1/102v2.mkv"],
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
fn season_1_is_split_if_its_numbers_begin_at_101() {
    assert_eq!(
        episodes("Season 1", &["101", "102v2", "113 - Low Tide"]),
        [Some(1), Some(2), Some(13)]
    );
    // A pilot numbered 100.
    assert_eq!(
        episodes("Season 1", &["100", "101", "102"]),
        [Some(100), Some(1), Some(2)]
    );
}

#[test]
fn a_season_with_more_than_a_hundred_episodes_is_not_split() {
    // 101 is the episode after 99 and 100, not the first.
    assert_eq!(
        episodes("Season 1", &["1", "99", "100", "101", "102 - Low Tide"]),
        [Some(1), Some(99), Some(100), Some(101), Some(102)]
    );
    assert_eq!(
        episodes("Season 1", &["998", "999", "1000", "1001 - Low Tide"]),
        [Some(998), Some(999), Some(1000), Some(1001)]
    );
    // Only the latest episodes are there.
    assert_eq!(
        episodes("Season 1", &["150", "151", "152"]),
        [Some(150), Some(151), Some(152)]
    );
    assert_eq!(
        episodes("Season 1", &["198", "199", "200", "201"]),
        [Some(198), Some(199), Some(200), Some(201)]
    );
    // Alone, nothing tells.
    assert_eq!(episodes("Season 1", &["101"]), [Some(101)]);
    assert_eq!(episodes("Season 1", &["1005"]), [Some(1005)]);
    // Counted through, over the seasons.
    assert_eq!(
        episodes("Season 2", &["199", "200", "201", "202"]),
        [Some(199), Some(200), Some(201), Some(202)]
    );
}

#[test]
fn numbers_behind_the_shows_name_follow_the_same_rules() {
    assert_eq!(
        episodes("Season 2", &["Dark Harbor 201", "Dark Harbor 202"]),
        [Some(1), Some(2)]
    );
    assert_eq!(
        episodes("Season 2", &["Dark Harbor 199", "Dark Harbor 201"]),
        [Some(199), Some(201)]
    );
    assert_eq!(
        episodes(
            "Season 1",
            &["Dark.Harbor.101.720p", "Dark.Harbor.102.720p"]
        ),
        [Some(1), Some(2)]
    );
    assert_eq!(
        episodes("Season 1", &["Dark Harbor 99", "Dark Harbor 101"]),
        [Some(99), Some(101)]
    );
    assert_eq!(
        episodes("Season 1", &["Dark Harbor - 1", "Dark Harbor - 101"]),
        [Some(1), Some(101)]
    );
}

#[test]
fn two_episodes_in_one_file_follow_the_same_rules() {
    let all = |folder: &str, names: &[&str]| -> Vec<String> {
        let files: Vec<String> = names
            .iter()
            .map(|name| format!("Dark Harbor/{folder}/{name}.mkv"))
            .collect();
        let results = Pipeline::new().run_batch(&files, None);
        let episodes = |r: &hunch::HunchResult| r.all(hunch::Property::Episode).join(" ");
        results.iter().map(episodes).collect()
    };
    assert_eq!(all("Season 2", &["201-202", "203"]), ["1 2", "3"]);
    assert_eq!(all("Season 2", &["199", "201-202"]), ["199", "201 202"]);
    assert_eq!(
        all("Season 1", &["101", "102", "103-104"]),
        ["1", "2", "3 4"]
    );
    assert_eq!(all("Season 1", &["101-102", "103-104"]), ["1 2", "3 4"]);
    assert_eq!(all("Season 1", &["99", "101-102"]), ["99", "101 102"]);
    assert_eq!(
        all("Season 1", &["Dark Harbor 101", "Dark Harbor 102-103"]),
        ["1", "2 3"]
    );
    assert_eq!(all("Season 1", &["01-02", "03", "04"]), ["1 2", "3", "4"]);
}

#[test]
fn siblings_without_their_folder_settle_it_too() {
    // `hunch --context <dir> <path>` passes the names in the folder only.
    let episode =
        |file: &str, siblings: &[&str]| Pipeline::new().run_with_context(file, siblings).episode();
    let first = "Dark Harbor/Season 1/101.mkv";
    assert_eq!(episode(first, &["99.mkv", "100.mkv"]), Some(101));
    assert_eq!(episode(first, &["102.mkv", "103.mkv"]), Some(1));
    let second = "Dark Harbor/Season 2/201.mkv";
    assert_eq!(episode(second, &["199.mkv", "200.mkv"]), Some(201));
    assert_eq!(episode(second, &["202.mkv", "203.mkv"]), Some(1));
}

#[test]
fn numbered_films_of_a_collection_are_no_episodes() {
    let titles = |files: &[&str]| -> Vec<(String, Option<i32>, Option<i32>)> {
        Pipeline::new()
            .run_batch(files, None)
            .iter()
            .map(|r| (r.title().unwrap_or_default().into(), r.year(), r.episode()))
            .collect()
    };
    assert_eq!(
        titles(&[
            "Harbor Collection/01 - Night Ferry (2017).mkv",
            "Harbor Collection/02 - Low Tide (2019).mkv",
            "Harbor Collection/03 - Copper Garden (2021).mkv",
        ]),
        [
            ("Night Ferry".into(), Some(2017), None),
            ("Low Tide".into(), Some(2019), None),
            ("Copper Garden".into(), Some(2021), None),
        ]
    );
    assert_eq!(
        titles(&[
            "Dark Harbor/01 - Low Tide.mkv",
            "Dark Harbor/02 - Copper Garden.mkv",
        ]),
        [
            ("Dark Harbor".into(), None, Some(1)),
            ("Dark Harbor".into(), None, Some(2)),
        ]
    );
}

/// The show's other files know its title better than a folder called `dh`. A
/// folder with a whole name, and a film with its year in front, have their own.
#[test]
fn an_inherited_title_beats_only_an_abbreviated_folder() {
    let title = |name: &str| {
        Pipeline::new().run_batch(&[name], Some("Dark Harbor"))[0]
            .title()
            .map(str::to_string)
    };
    let abbreviated = title("dh/Season 1/(2019) Low Tide.mkv");
    assert_eq!(abbreviated.as_deref(), Some("Dark Harbor"));
    let show = title("Night Ferry/Season 1/(2019) Low Tide.mkv");
    assert_eq!(show.as_deref(), Some("Night Ferry"));
    let number = title("24/Season 1/(2019) Low Tide.mkv");
    assert_eq!(number.as_deref(), Some("24"));
    let film = title("films/(2019) Night Ferry.mkv");
    assert_eq!(film.as_deref(), Some("Night Ferry"));
}

/// The title is what the names share, which no name tells alone.
#[test]
fn a_given_type_keeps_what_the_files_beside_it_add() {
    let pipeline = Pipeline::new();
    let names = [
        "[Group] 十二国記 第01話 「月の影」.mkv",
        "[Group] 十二国記 第02話 「影の海」.mkv",
        "[Group] 十二国記 第03話.mkv",
    ];
    let results = pipeline.run_batch_as(&names, MediaType::Episode, None);
    for (at, result) in results.iter().enumerate() {
        assert_eq!(result.title(), Some("十二国記"), "{}", names[at]);
        assert_eq!(result.episode(), Some(at as i32 + 1), "{}", names[at]);
    }

    // And what the caller knows of the folder above.
    let results = pipeline.run_batch_as(&["SP/01.mkv"], MediaType::Episode, Some("Dark Harbor"));
    assert_eq!(results[0].title(), Some("Dark Harbor"));
}

/// An extra's type says nothing, and films are read one by one for now.
#[test]
fn a_type_that_adds_nothing_reads_a_folder_as_before() {
    let pipeline = Pipeline::new();
    for &directory in DIRECTORIES {
        let flat = |results: Vec<hunch::HunchResult>| -> Vec<_> {
            results.iter().map(|result| result.to_flat_map()).collect()
        };
        assert_eq!(
            flat(pipeline.run_batch_as(directory, MediaType::Extra, None)),
            flat(pipeline.run_batch(directory, None)),
            "{directory:?}"
        );
        let alone = directory.iter();
        let alone = alone.map(|name| pipeline.run_as(name, MediaType::Movie));
        assert_eq!(
            flat(pipeline.run_batch_as(directory, MediaType::Movie, None)),
            flat(alone.collect()),
            "{directory:?}"
        );
    }
}
