//! Whole downloads of films and shows, read with `--batch --recursive`: main
//! videos, subtitles, samples and bonus videos. The folders and file names are laid
//! out as release groups do it; titles and groups are made up.
//!
//! Most of these names are also right alone: the tests notice when the files beside
//! them or a folder do harm.
//!
//! What hunch still gets wrong in such downloads becomes an issue and isn't here.

use assert_cmd::Command;
use serde_json::Value;
use std::fs;
use tempfile::TempDir;

/// Read a download at once and compare every file. `files` has a line for each:
/// type, year, season and episode (`-` for none), then the file. All have the
/// same `title`, unless the line ends in ` => ` and its own.
#[track_caller]
fn check(top: &str, title: &str, files: &str) {
    let files: Vec<([&str; 4], &str, &str)> = files
        .lines()
        .map(|line| {
            let mut parts = line.trim().splitn(5, ' ');
            let said = [(); 4].map(|()| parts.next().unwrap());
            let rest = parts.next().unwrap();
            let (file, title) = rest.split_once(" => ").unwrap_or((rest, title));
            (said, file, title)
        })
        .collect();
    let tmp = TempDir::new().unwrap();
    for (_, file, _) in &files {
        let path = tmp.path().join(top).join(file);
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
    for ([kind, year, season, episode], file, title) in &files {
        let name = format!("{top}/{file}");
        let found = read
            .iter()
            .find(|v| v["_filename"].as_str().unwrap().replace('\\', "/") == name)
            .unwrap_or_else(|| panic!("{name} is not listed"));
        let number = |key: &str| found.get(key).map_or("-".to_string(), Value::to_string);
        assert_eq!(found["type"], *kind, "type of {name}");
        assert_eq!(found["title"], *title, "title of {name}");
        assert_eq!(number("year"), *year, "year of {name}");
        assert_eq!(number("season"), *season, "season of {name}");
        assert_eq!(number("episode"), *episode, "episode of {name}");
    }
}

#[test]
fn a_film_with_its_subtitles_and_a_sample() {
    check(
        "Night Ferry (2017) [1080p] [WEBRip] [5.1] [ABC.XY]",
        "Night Ferry",
        "movie 2017 - - Night.Ferry.2017.1080p.WEBRip.x264.AAC5.1-[ABC.XY].mp4
         movie 2017 - - Night.Ferry.2017.1080p.WEBRip.x264.AAC5.1-[ABC.XY].srt
         extra 2017 - - Sample.mkv
         movie 2017 - - Subs/English [SDH].eng.srt
         movie 2017 - - Subs/English.eng.srt
         movie 2017 - - Subs/GRE.srt
         movie 2017 - - Subs/ITA.srt",
    );
}

#[test]
fn a_film_with_bonus_videos_a_trailer_and_a_menu() {
    check(
        "Night Ferry (2017) (SE) + Extras (1080p BluRay x265 HEVC 10bit AAC 5.1 Italian Quill)",
        "Night Ferry",
        "movie 2017 - - Night Ferry (2017) (SE) (1080p BluRay x265 Quill).mkv
         extra 2017 - - Featurettes/Deleted Scenes.mkv
         extra 2017 - - Featurettes/Harbor Crews - Mara Quill.mkv
         extra 2017 - - Featurettes/Interview - The Captain [it].mkv
         extra 2017 - - Featurettes/Building the Ferry [it].mkv
         extra 2017 - - Featurettes/Bonus Disc Menu.mkv
         extra 2017 - - Featurettes/The Long Crossing part 1.mkv
         extra 2017 - - Featurettes/The Long Crossing part 2.mkv
         extra 2017 - - Featurettes/Trailer.mkv",
    );
}

#[test]
fn a_season_with_subtitles_in_a_folder_for_each_episode() {
    check(
        "Dark.Harbor.S02.1080p.WEBRip.x265-ABC",
        "Dark Harbor",
        "episode - 2 1 Dark.Harbor.S02E01.1080p.WEBRip.x265-ABC.mp4
         episode - 2 2 Dark.Harbor.S02E02.1080p.WEBRip.x265-ABC.mp4
         episode - 2 1 Subs/Dark.Harbor.S02E01.1080p.WEBRip.x265-ABC/Dark.Harbor.S02E01.1080p.WEBRip.x265-ABC.eng.srt
         episode - 2 1 Subs/Dark.Harbor.S02E01.1080p.WEBRip.x265-ABC/Dark.Harbor.S02E01.1080p.WEBRip.x265-ABC.spa.srt
         episode - 2 2 Subs/Dark.Harbor.S02E02.1080p.WEBRip.x265-ABC/Dark.Harbor.S02E02.1080p.WEBRip.x265-ABC.eng.srt",
    );
}

#[test]
fn all_seasons_with_specials_and_bonus_videos() {
    check(
        "Dark Harbor (2011) Season 1-2 S01-S02 + Extras (1080p BluRay x265 HEVC 10bit AAC 5.1 Quill)",
        "Dark Harbor",
        "extra 2011 1 - Featurettes/Season 1 - Harbor Tour.mkv
         extra 2011 2 - Featurettes/Season 2 - Fog Machines.mkv
         episode 2011 1 1 Season 1/Dark Harbor (2011) - S01E01 - Low Tide (1080p BluRay x265 Quill).mkv
         episode 2011 1 2 Season 1/Dark Harbor (2011) - S01E02 - Fog! (1080p BluRay x265 Quill).mkv
         episode 2011 2 1 Season 2/Dark Harbor (2011) - S02E01 - High Water (1080p BluRay x265 Quill).mkv
         episode 2011 0 5 Specials/Dark Harbor (2011) - S00E05 - The Pilot's Boat (1080p BluRay x265 Quill).mkv",
    );
}

#[test]
fn files_with_a_short_name_take_the_title_from_the_folder() {
    check(
        "Night.Ferry.Low.Tide.2017.720p.BluRay.x264-QUiLL",
        "Night Ferry Low Tide",
        "extra 2017 - - Sample/nflt_720_qll.sample.mkv
         movie 2017 - - nflt_720_qll.mkv",
    );
    check(
        "Dark.Harbor.Tales.S01E06.Low.Tide.GERMAN.720p.WebHD.h264-QLL",
        "Dark Harbor Tales",
        "extra - 1 6 Sample/dht-s01e06-lt-720p-qll.sample.mkv
         episode - 1 6 dht-s01e06-lt-720p-qll.mkv",
    );
}

#[test]
fn a_collection_of_films_with_their_subtitles() {
    check(
        "Night Ferry Films Collection 1080p H.264 ENG-FRE-SPA (marabyquill)",
        "Night Ferry",
        "movie 1962 - - (1962) Night Ferry 1080p H.264 Multi (marabyquill)/(1962) Night Ferry 1080p H.264 Multi (marabyquill).mp4
         movie 1962 - - (1962) Night Ferry 1080p H.264 Multi (marabyquill)/Swedish subtitles/(1962) Night Ferry 1080p H.264 Multi (marabyquill).srt
         movie 1974 - - (1974) Return of the Night Ferry 1080p H.264 Multi (marabyquill)/(1974) Return of the Night Ferry 1080p H.264 Multi (marabyquill).mp4 => Return of the Night Ferry
         movie 1974 - - (1974) Return of the Night Ferry 1080p H.264 Multi (marabyquill)/English subtitles/(1974) Return of the Night Ferry 1080p H.264 Multi (marabyquill).srt => Return of the Night Ferry",
    );
}
