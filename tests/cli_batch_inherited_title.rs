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

#[test]
fn extras_keep_the_title_of_their_film_or_show() {
    for (files, title) in [
        (
            [
                "Night Ferry (2017)/Night Ferry (2017).mkv",
                "Night Ferry (2017)/Special Features/Deleted Scenes.mkv",
            ],
            "Night Ferry",
        ),
        (
            [
                "Night Ferry (2017)/Night Ferry (2017).mkv",
                "Night Ferry (2017)/Bonus Disc/title00.mkv",
            ],
            "Night Ferry",
        ),
        (
            [
                "Dark Harbor/Dark.Harbor.S01E01.mkv",
                "Dark Harbor/Webisodes/05.mkv",
            ],
            "Dark Harbor",
        ),
    ] {
        assert_eq!(
            batch_result(&files, files[1])["title"],
            title,
            "{}",
            files[1]
        );
    }
}

#[test]
fn what_has_a_season_or_year_of_its_own_keeps_its_title() {
    for (files, title) in [
        // One loose film in a pack of seasons
        (
            [
                "Dark Harbor S01-S03/The Lost Ship (2019).mkv",
                "Dark Harbor S01-S03/Dark Harbor S02/01 - Fog.mkv",
            ],
            "Dark Harbor",
        ),
        // A show or a film that is called after the first film
        (
            [
                "Dark Harbor/Dark Harbor (2011).mkv",
                "Dark Harbor/Dark Harbor Rebels/Season 1/01.mkv",
            ],
            "Dark Harbor Rebels",
        ),
        (
            [
                "Night Ferry/Night Ferry (2017).mkv",
                "Night Ferry/Night Ferry Returns (2019)/movie.mkv",
            ],
            "Night Ferry Returns",
        ),
    ] {
        assert_eq!(
            batch_result(&files, files[1])["title"],
            title,
            "{}",
            files[1]
        );
    }
}
