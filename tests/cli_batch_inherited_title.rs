//! `--batch -r` passes a folder's title down to its subfolders only when most
//! of the folder's files share it.

use assert_cmd::Command;
use std::fs;
use tempfile::TempDir;

/// Parse `files` with `--batch -r -j` and return the result for `wanted`.
fn batch_result(files: &[&str], wanted: &str) -> serde_json::Value {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path().join("Movies");
    for file in files {
        let path = root.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"").unwrap();
    }
    let out = Command::cargo_bin("hunch")
        .expect("binary not found")
        .args(["--batch", root.to_str().unwrap(), "-r", "-j"])
        .output()
        .unwrap();
    assert!(out.status.success());
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap())
        .find(|v| {
            v["_filename"]
                .as_str()
                .unwrap()
                .replace('\\', "/")
                .ends_with(wanted)
        })
        .expect("wanted file is in the output")
}

#[test]
fn unrelated_films_do_not_name_a_stray_clip() {
    let clip = batch_result(
        &["Alien.1979.mkv", "Zulu.1964.mkv", "Misc/clip.mkv"],
        "clip.mkv",
    );
    // The clip's own folder is a fair guess; a neighbouring film is not.
    assert_eq!(clip["title"], "Misc");
    assert_eq!(clip["_confidence"], "low");
}

#[test]
fn a_shared_title_still_reaches_the_subfolder() {
    let special = batch_result(
        &[
            "Paw.Patrol.S01E01.mkv",
            "Paw.Patrol.S01E02.mkv",
            "Zulu.1964.mkv",
            "SP/Special.720p.mkv",
        ],
        "Special.720p.mkv",
    );
    assert_eq!(special["title"], "Paw Patrol");
}

#[test]
fn loose_episodes_do_not_rename_another_show() {
    let episode = batch_result(
        &[
            "Dark.Harbor.S01E01.mkv",
            "Dark.Harbor.S01E02.mkv",
            "Other Show/Season 1/05.mkv",
        ],
        "05.mkv",
    );
    assert_eq!(episode["title"], "Other Show");
}

#[test]
fn loose_episodes_do_not_rename_a_direct_child_show() {
    let episode = batch_result(
        &[
            "Dark.Harbor.S01E01.mkv",
            "Dark.Harbor.S01E02.mkv",
            "Other Show/05.mkv",
        ],
        "05.mkv",
    );
    assert_eq!(episode["title"], "Other Show");
}

#[test]
fn a_shared_title_crosses_structural_subfolders() {
    let episode = batch_result(
        &[
            "Paw.Patrol.S01E01.mkv",
            "Paw.Patrol.S01E02.mkv",
            "Season 2/SP/Special.720p.mkv",
        ],
        "Special.720p.mkv",
    );
    assert_eq!(episode["title"], "Paw Patrol");
}

/// Folders inside a season, which can carry the show's name, too.
fn folders_in_seasons() -> Vec<String> {
    let seasons = [
        "Season 2",
        "Dark Harbor Season 2",
        "Dark.Harbor.S02.1080p.BluRay-GRP",
    ];
    let files = [
        "Bonus Disc/05.mkv",
        "Low Tide/05.mkv",
        "05 - Low Tide/video.mkv",
    ];
    let in_season = |season| files.iter().map(move |file| format!("{season}/{file}"));
    seasons.into_iter().flat_map(in_season).collect()
}

#[test]
fn season_subfolders_inherit_from_episodes_in_the_season() {
    for wanted in folders_in_seasons() {
        let season = wanted.split('/').next().unwrap();
        let episodes =
            ["S02E01", "S02E02"].map(|number| format!("{season}/Dark.Harbor.{number}.mkv"));
        let files = [&episodes[0], &episodes[1], &wanted].map(String::as_str);
        assert_eq!(
            batch_result(&files, &wanted)["title"],
            "Dark Harbor",
            "{wanted}"
        );
    }
}

#[test]
fn season_subfolders_inherit_from_episodes_above_the_season() {
    let other = "Other Show/Season 1/05.mkv";
    for wanted in folders_in_seasons() {
        let files = [
            "Dark.Harbor.S02E01.mkv",
            "Dark.Harbor.S02E02.mkv",
            other,
            &wanted,
        ];
        assert_eq!(
            batch_result(&files, &wanted)["title"],
            "Dark Harbor",
            "{wanted}"
        );
        assert_eq!(
            batch_result(&files, other)["title"],
            "Other Show",
            "{wanted}"
        );
    }
}

#[test]
fn another_shows_season_keeps_its_name() {
    for wanted in [
        "Other Show Season 1/05.mkv",
        "Other.Show.S01.720p-GRP/Low Tide/05.mkv",
    ] {
        let files = ["Dark.Harbor.S02E01.mkv", "Dark.Harbor.S02E02.mkv", wanted];
        assert_ne!(
            batch_result(&files, wanted)["title"],
            "Dark Harbor",
            "{wanted}"
        );
    }
}

/// Check the title of the last file of each list.
fn assert_titles(cases: &[(&[&str], &str)]) {
    for (files, title) in cases {
        let last = files.last().unwrap();
        assert_eq!(batch_result(files, last)["title"], *title, "{last}");
    }
}

#[test]
fn extras_keep_the_title_of_their_film_or_show() {
    assert_titles(&[
        (
            &[
                "Night Ferry (2017)/Night Ferry (2017).mkv",
                "Night Ferry (2017)/Special Features/Deleted Scenes.mkv",
            ],
            "Night Ferry",
        ),
        (
            &[
                "Dark Harbor/Dark.Harbor.S01E01.mkv",
                "Dark Harbor/Webisodes/05.mkv",
            ],
            "Dark Harbor",
        ),
        // The folder's name and the file's differ in signs and case.
        (
            &[
                "Harbor - Glass (2015)/Harbor - Glass (2015).mkv",
                "Harbor - Glass (2015)/Bonus Disc/title00.mkv",
            ],
            "Harbor - Glass",
        ),
        (
            &[
                "Dark & Stormy (2015)/Dark.and.Stormy.2015.1080p.BluRay.x264-GRP.mkv",
                "Dark & Stormy (2015)/Bonus Disc/title00.mkv",
            ],
            "Dark and Stormy",
        ),
        (
            &[
                "NIGHT FERRY (2017)/Night Ferry (2017).mkv",
                "NIGHT FERRY (2017)/Bonus Disc/title00.mkv",
            ],
            "Night Ferry",
        ),
    ]);
}

#[test]
fn episodes_in_folders_of_their_own_keep_the_shows_title() {
    assert_titles(&[
        (
            &[
                "Dark Harbor/Season 2/Dark.Harbor.S02E01.mkv",
                "Dark Harbor/Season 2/S02E05 - Low Tide/S02E05 - Low Tide.mkv",
            ],
            "Dark Harbor",
        ),
        (
            &[
                "Dark Harbor/Season 2/Dark.Harbor.S02E01.mkv",
                "Dark Harbor/Season 2/Bonus Disc S02/05.mkv",
            ],
            "Dark Harbor",
        ),
        (
            &[
                "Dark Harbor S02/Dark.Harbor.S02E01.mkv",
                "Dark Harbor S02/S02E05 - Low Tide/05.mkv",
            ],
            "Dark Harbor",
        ),
        (
            &[
                "Dark Harbor S02/Dark.Harbor.S02E01.mkv",
                "Dark Harbor S02/05 - Summer of 1999/05.mkv",
            ],
            "Dark Harbor",
        ),
        (
            &[
                "Dark Harbor/Dark.Harbor.S01E01.mkv",
                "Dark Harbor/S02 - Low Tide/05.mkv",
            ],
            "Dark Harbor",
        ),
    ]);
}

#[test]
fn what_has_a_season_or_year_of_its_own_keeps_its_title() {
    assert_titles(&[
        // One loose film in a pack of seasons
        (
            &[
                "Dark Harbor S01-S03/The Lost Ship (2019).mkv",
                "Dark Harbor S01-S03/Dark Harbor S02/01 - Fog.mkv",
            ],
            "Dark Harbor",
        ),
        // A show or a film that is called after the first film
        (
            &[
                "Dark Harbor/Dark Harbor (2011).mkv",
                "Dark Harbor/Dark Harbor Rebels/Season 1/01.mkv",
            ],
            "Dark Harbor Rebels",
        ),
        (
            &[
                "Night Ferry/Night Ferry (2017).mkv",
                "Night Ferry/Night Ferry Returns 2019/movie.mkv",
            ],
            "Night Ferry Returns",
        ),
        // Another show whose folder starts with its season
        (
            &["Night.Ferry.S01E01.mkv", "S01 Dark Harbor/05.mkv"],
            "Dark Harbor",
        ),
    ]);
}

/// A loose file without a title has its folder's name, which says nothing about the rest.
#[test]
fn a_library_folder_is_no_title() {
    assert_titles(&[
        (
            &["Filme/trailer.mkv", "Filme/Night Ferry/Night Ferry.mkv"],
            "Night Ferry",
        ),
        (
            &["Horror/clip.mkv", "Horror/Dark Harbor/Season 1/05.mkv"],
            "Dark Harbor",
        ),
        // But a year or a season says what the folder is.
        (
            &[
                "Night Ferry (2017)/movie.mkv",
                "Night Ferry (2017)/Special Features/Deleted Scenes.mkv",
            ],
            "Night Ferry",
        ),
    ]);
}

/// Read alone, `Station.19.S04.1080p-GRP/` is "Station" and `Night Ferry Part II (1995)/` is
/// "Night Ferry".
#[test]
fn a_folder_with_a_season_or_year_can_read_differently_from_its_files() {
    assert_titles(&[
        (
            &[
                "Station.19.S04.1080p-GRP/Station.19.S04E01.mkv",
                "Station.19.S04.1080p-GRP/Station.19.S04E02.mkv",
                "Station.19.S04.1080p-GRP/Low Tide/05.mkv",
            ],
            "Station 19",
        ),
        (
            &[
                "Night Ferry Part II (1995)/Night Ferry Part II (1995).mkv",
                "Night Ferry Part II (1995)/Bonus Disc/Interview.mkv",
            ],
            "Night Ferry Part II",
        ),
        // But a short name or another film isn't what the folder is about.
        (
            &[
                "Fog.S02.1080p-GRP/grp-f.s02e01.1080p.mkv",
                "Fog.S02.1080p-GRP/grp-f.s02e02.1080p.mkv",
                "Fog.S02.1080p-GRP/Shorts/02.mkv",
            ],
            "Fog",
        ),
        (
            &[
                "Dark Harbor S01-S03/The Lost Ship (2019).mkv",
                "Dark Harbor S01-S03/Shorts/02.mkv",
            ],
            "Dark Harbor",
        ),
    ]);
}

#[test]
fn a_shows_folder_says_how_its_title_is_spelled() {
    assert_titles(&[(
        &[
            "maras.harbor.s02e05.1080p.web.h264-grp.mkv",
            "Mara's Harbor/Season 1/S01E01 - Low Tide.mkv",
        ],
        "Mara's Harbor",
    )]);
}

/// Each folder is one thing: storage, a film or show, or a part of one.
#[test]
fn a_part_of_a_film_or_show_has_its_title() {
    assert_titles(&[
        (
            &[
                "Night Ferry (2017) + Extras (1080p BluRay x265)/Night Ferry (2017).mkv",
                "Night Ferry (2017) + Extras (1080p BluRay x265)/Promos/Promotional Film.mkv",
            ],
            "Night Ferry",
        ),
        // No loose file names the show here.
        (
            &[
                "Dark Harbor (1999) Season 2/Season 2/S02E01.mkv",
                "Dark Harbor (1999) Season 2/Boat Walkthrough/S02E01 - Fog.mkv",
            ],
            "Dark Harbor",
        ),
        (
            &["Night.Ferry.2017.DVDRip.x264-GRP/grp-ferry/grp-ferry.avi"],
            "Night Ferry",
        ),
        // Only the episodes know the show.
        (
            &[
                "Season 2/Dark.Harbor.S02E01.mkv",
                "Season 2/Dark.Harbor.S02E02.mkv",
                "Season 2/Making Of/05.mkv",
            ],
            "Dark Harbor",
        ),
    ]);
}

#[test]
fn a_film_beside_the_seasons_does_not_name_the_show() {
    assert_titles(&[(
        &[
            "Dark Harbor (2019) (Season 1+2) + Prelude/Dark.Harbor.Prelude.1080p.mkv",
            "Dark Harbor (2019) (Season 1+2) + Prelude/Dark Harbor S01 1080p/S01E05 - Fog.mkv",
        ],
        "Dark Harbor",
    )]);
}

#[test]
fn a_year_makes_no_film_of_a_place() {
    assert_titles(&[
        (&["Movies 2019/Night Ferry/Night Ferry.mkv"], "Night Ferry"),
        (&["Downloads 2024/Low Tide/movie.mkv"], "Low Tide"),
        (
            &["Harbor Collection (1999-2011)/Low Tide/movie.mkv"],
            "Low Tide",
        ),
        (
            &[
                "Night Ferry (1979-1997)/Night Ferry (1979).mkv",
                "Night Ferry (1979-1997)/Low Tide/Low Tide.mkv",
            ],
            "Low Tide",
        ),
    ]);
}

#[test]
fn films_and_shows_in_a_shows_folder_keep_their_titles() {
    let season = "Dark Harbor/Season 1/S01E01.mkv";
    assert_titles(&[
        (
            &[season, "Dark Harbor/The Lost Ship/The Lost Ship.mkv"],
            "The Lost Ship",
        ),
        (
            &[season, "Dark Harbor/Movies/The Lost Ship.mkv"],
            "The Lost Ship",
        ),
        (
            &[season, "Dark Harbor/Dark Harbor Rebels/01.mkv"],
            "Dark Harbor Rebels",
        ),
        (
            &["Dark.Harbor.S01-S03.1080p-GRP/Movies/The Lost Ship.mkv"],
            "The Lost Ship",
        ),
    ]);
}

#[test]
fn a_bare_season_has_the_title_of_the_episodes_beside_it() {
    assert_titles(&[(
        &[
            "Dark.Harbor.S01E01.mkv",
            "Dark.Harbor.S01E02.mkv",
            "Season 2/01.mkv",
        ],
        "Dark Harbor",
    )]);
}
