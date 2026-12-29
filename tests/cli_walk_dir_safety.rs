//! `--batch` only looks at what is really in the folder it is given. It follows no symlinks,
//! stops at a depth, and skips what it may not read. That goes for the flat scan, for the
//! recursive one, and for the hint that a flat scan leaves out files in subfolders.
//!
//! Symlinks take special rights on Windows, so their test only runs on Unix.

use assert_cmd::Command;
use std::fs;
use std::path::Path;
use std::time::Duration;
use tempfile::TempDir;

/// Scan the folder `scan` in `dir`. Returns the names of the files that were read, and stderr.
fn scan(dir: &Path, flags: &[&str]) -> (Vec<String>, String) {
    let out = Command::cargo_bin("hunch")
        .expect("binary not found")
        .args(["--batch", "scan", "-j"])
        .args(flags)
        .current_dir(dir)
        .timeout(Duration::from_secs(60))
        .output()
        .unwrap();
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(out.status.success(), "{stderr}");
    let names = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|line| {
            let result: serde_json::Value = serde_json::from_str(line).unwrap();
            result["_filename"].as_str().unwrap().replace('\\', "/")
        })
        .collect();
    (names, stderr)
}

/// A folder with `scan/Night Ferry.mkv` in it.
fn folder_with_a_film() -> TempDir {
    let tmp = TempDir::new().unwrap();
    fs::create_dir(tmp.path().join("scan")).unwrap();
    fs::write(tmp.path().join("scan/Night Ferry.mkv"), b"").unwrap();
    tmp
}

/// Check that both scans read the film and nothing else, and that there is no hint.
#[cfg(unix)]
fn assert_only_the_film_is_seen(dir: &Path, case: &str) {
    let (names, stderr) = scan(dir, &[]);
    assert_eq!(names, ["Night Ferry.mkv"], "{case}, flat");
    assert_eq!(stderr, "", "{case}, flat");
    let (names, stderr) = scan(dir, &["-r"]);
    assert_eq!(names, ["scan/Night Ferry.mkv"], "{case}, recursive");
    assert_eq!(stderr, "", "{case}, recursive");
}

#[cfg(unix)]
#[test]
fn symlinks_are_not_followed() {
    for (link, target) in [
        ("scan/Low Tide.mkv", "outside/Low Tide.mkv"),
        ("scan/Low Tide", "outside"),
        ("scan/Extras/Low Tide.mkv", "outside/Low Tide.mkv"),
        ("scan/Extras/Low Tide", "outside"),
        // A loop
        ("scan/Low Tide", "scan"),
    ] {
        let tmp = folder_with_a_film();
        fs::create_dir(tmp.path().join("outside")).unwrap();
        fs::write(tmp.path().join("outside/Low Tide.mkv"), b"").unwrap();
        fs::create_dir(tmp.path().join("scan/Extras")).unwrap();
        std::os::unix::fs::symlink(tmp.path().join(target), tmp.path().join(link)).unwrap();

        assert_only_the_film_is_seen(tmp.path(), &format!("{link} -> {target}"));
    }
}

/// A folder with `scan/Night Ferry.mkv`, and `Low Tide.mkv` this many folders below it.
fn folder_with_a_deep_file(depth: usize) -> (TempDir, String) {
    let tmp = folder_with_a_film();
    let folder = format!("scan{}", "/d".repeat(depth));
    fs::create_dir_all(tmp.path().join(&folder)).unwrap();
    let file = format!("{folder}/Low Tide.mkv");
    fs::write(tmp.path().join(&file), b"").unwrap();
    (tmp, file)
}

#[test]
fn a_recursive_scan_reads_31_levels_of_subfolders() {
    let (tmp, deep) = folder_with_a_deep_file(31);
    let (names, _) = scan(tmp.path(), &["-r"]);
    assert_eq!(names, ["scan/Night Ferry.mkv", &deep]);

    let (tmp, _) = folder_with_a_deep_file(32);
    let (names, _) = scan(tmp.path(), &["-r"]);
    assert_eq!(names, ["scan/Night Ferry.mkv"]);
}

#[test]
fn the_hint_stops_at_a_depth_too() {
    let (tmp, _) = folder_with_a_deep_file(31);
    let (_, stderr) = scan(tmp.path(), &[]);
    assert!(
        stderr.starts_with("hint: found media files in 1 subdirectory "),
        "{stderr}"
    );

    let (tmp, _) = folder_with_a_deep_file(33);
    let (_, stderr) = scan(tmp.path(), &[]);
    assert_eq!(stderr, "");
}

#[cfg(unix)]
#[test]
fn a_folder_that_may_not_be_read_is_skipped() {
    use std::os::unix::fs::PermissionsExt;

    let tmp = folder_with_a_film();
    let locked = tmp.path().join("scan/locked");
    fs::create_dir(&locked).unwrap();
    fs::write(locked.join("Low Tide.mkv"), b"").unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    // Some users, such as root, can read it all the same.
    if fs::read_dir(&locked).is_ok() {
        eprintln!("not tested: this user can read every folder");
        return;
    }
    assert_only_the_film_is_seen(tmp.path(), "locked");
    // So that the temporary folder can be deleted.
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
}
