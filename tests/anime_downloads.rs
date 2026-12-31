//! Whole anime downloads, read with `--batch --recursive`. The folders and the
//! file names are laid out as release groups do it; titles and groups are made up.
//!
//! What hunch still gets wrong in such downloads becomes an issue and isn't here.

use assert_cmd::Command;
use serde_json::Value;
use std::fs;
use tempfile::TempDir;

/// Read a download at once and compare every file. `files` has a line for each:
/// type, season and episode (`-` for none), then the file. All have the same `title`.
#[track_caller]
fn check(top: &str, title: &str, files: &str) {
    let files: Vec<Vec<&str>> = files
        .lines()
        .map(|line| line.trim().splitn(4, ' ').collect())
        .collect();
    let tmp = TempDir::new().unwrap();
    for file in &files {
        let path = tmp.path().join(top).join(file[3]);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"").unwrap();
    }
    let out = Command::cargo_bin("hunch")
        .expect("binary not found")
        .current_dir(tmp.path())
        .args(["--batch", top, "--recursive", "--json"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let read: Vec<Value> = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(read.len(), files.len(), "files listed in {top}");
    for file in &files {
        let name = format!("{top}/{}", file[3]);
        let found = read
            .iter()
            .find(|v| v["_filename"].as_str().unwrap().replace('\\', "/") == name)
            .unwrap_or_else(|| panic!("{name} is not listed"));
        let number = |key: &str| found.get(key).map_or("-".to_string(), Value::to_string);
        assert_eq!(found["type"], file[0], "type of {name}");
        assert_eq!(found["title"], title, "title of {name}");
        assert_eq!(number("season"), file[1], "season of {name}");
        assert_eq!(number("episode"), file[2], "episode of {name}");
    }
}

#[test]
fn episodes_with_extras_and_subtitles_in_brackets() {
    check(
        "[Group&Studio] Paper Lantern Club S2 [Ma10p_1080p]",
        "Paper Lantern Club",
        "episode 2 1 [Group&Studio] Paper Lantern Club S2 [01][Ma10p_1080p][x265_flac].mkv
         episode 2 1 [Group&Studio] Paper Lantern Club S2 [01][Ma10p_1080p][x265_flac].sc.ass
         episode 2 2 [Group&Studio] Paper Lantern Club S2 [02][Ma10p_1080p][x265_flac].mkv
         episode 2 2 [Group&Studio] Paper Lantern Club S2 [02][Ma10p_1080p][x265_flac].sc.ass
         extra 2 - SPs/[Group&Studio] Paper Lantern Club S2 [NCED01][Ma10p_1080p][x265_flac].mkv
         extra 2 - SPs/[Group&Studio] Paper Lantern Club S2 [NCOP][Ma10p_1080p][x265_flac].mkv",
    );
}

#[test]
fn a_show_with_its_ovas_and_picture_dramas() {
    check(
        "Paper Lantern Club",
        "Paper Lantern Club",
        "episode 0 10 OVA/[Group] Paper Lantern Club - S00E10 - Low Tide [BD][1080p][AV1][OPUS].mkv
         episode 0 11 OVA/[Group] Paper Lantern Club - S00E11 - High Water [BD][1080p][AV1][OPUS].mkv
         episode 0 2 Picture Drama/[Group] Paper Lantern Club - S00E02 - Fog [BD][1080p][AV1][OPUS].mkv
         episode 0 3 Picture Drama/[Group] Paper Lantern Club - S00E03 - Rain [BD][1080p][AV1][OPUS].mkv
         episode 1 1 Season 1/[Group] Paper Lantern Club - S01E01 - The Harbor [BD][1080p][AV1][OPUS].mkv
         episode 1 2 Season 1/[Group] Paper Lantern Club - S01E02 - The Ferry [BD][1080p][AV1][OPUS].mkv",
    );
}

#[test]
fn a_film_with_its_extras() {
    check(
        "[Group] Gekijouban Night Ferry (2021) [JPBD-Remux]",
        "Gekijouban Night Ferry",
        "extra - - EXTRA/[Group] Gekijouban Night Ferry (2021) - CM 1 [JPBD-Remux] [1A2B3C41].mkv
         extra - - EXTRA/[Group] Gekijouban Night Ferry (2021) - Stage Greeting [JPBD-Remux] [1A2B3C42].mkv
         movie - - [Group] Gekijouban Night Ferry (2021) [JPBD-Remux] [1A2B3C43].mkv",
    );
}

#[test]
fn episodes_without_the_show_in_their_names() {
    check(
        "Paper Lantern Club S01 1080p Dual Audio BDRip 10 bits DD+ x265-GRP",
        "Paper Lantern Club",
        "episode 1 1 S01E01-Low Tide [1A2B3C44].mkv
         episode 1 2 S01E02-High Water [1A2B3C45].mkv
         episode 1 8 S01E08-Rain! [1A2B3C46].mkv",
    );
}

#[test]
fn a_flat_batch_with_an_ending() {
    check(
        "[Group] Paper Lantern Club! (BD 720p) [COMPLETE]",
        "Paper Lantern Club!",
        "extra - - [Group] Paper Lantern Club! NCED01 - Fog [BD 720p AAC][1A2B3C47].mkv
         episode - 1 [Group] Paper Lantern Club! - 01 [BD 720p AAC][1A2B3C48].mkv
         episode - 2 [Group] Paper Lantern Club! - 02v2 [BD 720p AAC][1A2B3C49].mkv
         episode - 48 [Group] Paper Lantern Club! 48 (BD 720p) [1A2B3C4A].mkv",
    );
}
