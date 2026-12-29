//! `--batch -r` hands a show's title down to its subfolders, but not to those for extras,
//! samples, subtitles or films: what is in there is no episode and has a name of its own.

use assert_cmd::Command;
use std::fs;
use tempfile::TempDir;

/// Parse `files`, which are all in the folder `tv/`, and return the title of the last one.
fn title_of_last(files: &[&str]) -> Option<String> {
    let tmp = TempDir::new().unwrap();
    for file in files {
        let path = tmp.path().join("tv").join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"").unwrap();
    }
    let out = Command::cargo_bin("hunch")
        .expect("binary not found")
        .args(["--batch", "tv", "-r", "-j"])
        .current_dir(tmp.path())
        .output()
        .unwrap();
    assert!(out.status.success());

    let wanted = format!("tv/{}", files.last().unwrap());
    let result = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
        .find(|result| result["_filename"].as_str().unwrap().replace('\\', "/") == wanted)
        .expect("the last file is in the output");
    result["title"].as_str().map(String::from)
}

/// The title of a file in this folder, which is beside a loose episode of Dark Harbor.
fn title_beside_an_episode(folder: &str) -> Option<String> {
    title_of_last(&[
        "Dark Harbor S01E01.mkv",
        &format!("{folder}/On the Set.mkv"),
    ])
}

#[test]
fn files_in_folders_for_other_things_do_not_get_the_shows_title() {
    // In a folder that isn't known for such things, the file does get it.
    assert_eq!(
        title_beside_an_episode("SP").as_deref(),
        Some("Dark Harbor")
    );

    for folder in [
        "Extras",
        "EXTRA",
        "featurettes",
        "Bonus",
        "Sample",
        "samples",
        "SUBS",
        "Subtitles",
        "Specials",
        "movie",
        "Movies",
        "Film",
        "films",
    ] {
        let title = title_beside_an_episode(folder);
        assert_eq!(title.as_deref(), Some("On the Set"), "{folder}");
    }
}

/// Packs put dots or brackets around the folder's name to have it listed first or last.
#[test]
fn a_folder_for_extras_is_known_by_a_decorated_name() {
    for folder in [
        "...Extras",
        "_Featurettes",
        "[Bonus]",
        "(Extra)",
        "{Extras}",
        "[ Bonus ]",
    ] {
        let title = title_beside_an_episode(folder);
        assert_eq!(title.as_deref(), Some("On the Set"), "{folder}");
    }
}

/// Only a folder for extras is known by a decorated name. The files in any other one, such as
/// `_Sample/`, still get the title of their film, and not the folder's name.
#[test]
fn files_in_other_decorated_folders_get_the_title() {
    for folder in ["_Sample", "...Specials", "!Extras", "_Subs"] {
        let title = title_of_last(&[
            "Night Ferry (2017) 1080p/Night.Ferry.2017.1080p.mkv",
            &format!("Night Ferry (2017) 1080p/{folder}/Sample.mkv"),
        ]);
        assert_eq!(title.as_deref(), Some("Night Ferry"), "{folder}");
    }
}
