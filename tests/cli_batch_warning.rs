//! `--batch` without `-r` leaves out the files in subfolders, and says so.

use std::fs;
use std::process::{Command, Output};
use tempfile::TempDir;

/// Run `hunch --batch library/tv --json` with these files in `library/tv/`.
fn batch(files: &[&str], flags: &[&str]) -> Output {
    let tmp = TempDir::new().unwrap();
    for file in files {
        let path = tmp.path().join("library/tv").join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"").unwrap();
    }
    Command::new(env!("CARGO_BIN_EXE_hunch"))
        .args(["--batch", "library/tv", "--json"])
        .args(flags)
        .current_dir(tmp.path())
        .output()
        .unwrap()
}

fn hint(subfolders: &str) -> String {
    format!(
        "hint: found media files in {subfolders} being skipped. \
         Use --recursive to include them\n      \
         with full path context (improves type detection and title extraction).\n      \
         Example: hunch --batch library/tv --recursive --json\n"
    )
}

#[test]
fn a_flat_batch_says_how_many_subfolders_it_skips() {
    for (files, subfolders) in [
        (
            &["Night Ferry.mkv", "Dark Harbor/S01E01.mkv"][..],
            "1 subdirectory",
        ),
        // However deep the files are. A subfolder without any doesn't count.
        (
            &[
                "Night Ferry.mkv",
                "Dark Harbor/Season 1/S01E01.mkv",
                "Low Tide/Low Tide.mp4",
                "Notes/notes.txt",
            ],
            "2 subdirectories",
        ),
    ] {
        let out = batch(files, &[]);
        assert!(out.status.success(), "{files:?}");
        let stderr = String::from_utf8(out.stderr).unwrap();
        assert_eq!(stderr, hint(subfolders), "{files:?}");
    }
}

/// This is where the hint helps most.
#[test]
fn the_hint_is_there_when_all_files_are_in_subfolders() {
    let out = batch(&["Dark Harbor/S01E01.mkv"], &[]);
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(
        stderr,
        hint("1 subdirectory") + "No media files found in library/tv\n"
    );
}

#[test]
fn there_is_no_hint_when_nothing_is_skipped() {
    for (files, flags) in [
        (&["Night Ferry.mkv", "Low Tide.mkv"][..], &[][..]),
        (&["Night Ferry.mkv", "Notes/notes.txt"], &[]),
        (&["Night Ferry.mkv", "Dark Harbor/S01E01.mkv"], &["-r"]),
    ] {
        let out = batch(files, flags);
        assert!(out.status.success(), "{files:?} {flags:?}");
        let stderr = String::from_utf8(out.stderr).unwrap();
        assert_eq!(stderr, "", "{files:?} {flags:?}");
    }
}
