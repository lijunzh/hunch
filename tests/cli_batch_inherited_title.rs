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
        .find(|v| v["_filename"].as_str().unwrap().ends_with(wanted))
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
