//! What the command line prints, and how it names files.

use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Command, Output, Stdio};
use tempfile::TempDir;

fn hunch() -> Command {
    Command::new(env!("CARGO_BIN_EXE_hunch"))
}

fn run(args: &[&str], cwd: &Path) -> Output {
    hunch().args(args).current_dir(cwd).output().unwrap()
}

/// Every JSON object on stdout, compact or pretty-printed.
fn results(out: &Output) -> Vec<serde_json::Value> {
    serde_json::Deserializer::from_slice(&out.stdout)
        .into_iter()
        .map(|v| v.unwrap())
        .collect()
}

fn touch(root: &Path, files: &[&str]) {
    for file in files {
        let path = root.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"").unwrap();
    }
}

#[test]
fn a_closed_pipe_ends_quietly() {
    // As in `hunch -j … | head -1`. The output is larger than a pipe buffer,
    // so hunch is still writing when the reader goes away.
    let mut child = hunch()
        .arg("-j")
        .args(vec!["Movie.2024.mkv"; 1500])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut reader = BufReader::new(child.stdout.take().unwrap());
    reader.read_line(&mut String::new()).unwrap();
    drop(reader);

    let mut stderr = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut stderr)
        .unwrap();
    assert!(child.wait().unwrap().success(), "{stderr}");
    assert_eq!(stderr, "");
}

#[test]
fn batch_dot_uses_the_folder_name() {
    let tmp = TempDir::new().unwrap();
    touch(tmp.path(), &["Paw Patrol/S01E10.mkv"]);

    for args in [
        &["--batch", ".", "-j"][..],
        &["--batch", ".", "-r", "-j"][..],
    ] {
        let found = results(&run(args, &tmp.path().join("Paw Patrol")));
        assert_eq!(found[0]["title"], "Paw Patrol", "{args:?}");
        // Still relative to the folder that was given.
        assert_eq!(found[0]["_filename"], "S01E10.mkv", "{args:?}");
    }
}

#[test]
fn context_does_not_count_a_file_given_by_path_as_its_own_sibling() {
    let tmp = TempDir::new().unwrap();
    touch(tmp.path(), &["clips/random_clip_final.mkv"]);

    for file in ["random_clip_final.mkv", "clips/random_clip_final.mkv"] {
        let found = results(&run(&["-j", "--context", "clips", file], tmp.path()));
        assert_eq!(found[0]["_confidence"], "low", "{file}");
    }
}

#[test]
fn pretty_batch_output_names_each_file() {
    let tmp = TempDir::new().unwrap();
    touch(tmp.path(), &["films/Alien.1979.mkv", "films/Zulu.1964.mkv"]);

    let names = |args: &[&str]| -> Vec<String> {
        results(&run(args, tmp.path()))
            .iter()
            .map(|v| v["_filename"].as_str().unwrap_or("missing").to_string())
            .collect()
    };
    assert_eq!(
        names(&["--batch", "films"]),
        ["Alien.1979.mkv", "Zulu.1964.mkv"]
    );
    assert_eq!(
        names(&["--batch", "films", "-r"]).len(),
        2,
        "recursive output has one result per file"
    );
    assert!(!names(&["--batch", "films", "-r"]).contains(&"missing".to_string()));
}

#[test]
fn batch_includes_all_recognized_video_containers() {
    let tmp = TempDir::new().unwrap();
    let media = [
        "Example.2024.mkv",
        "Example.2024.ogm",
        "Example.2024.mts",
        "Example.2024.vob",
        "Example.2024.divx",
        "Example.2024.3gp",
        "Example.2024.3g2",
        "Example.2024.asf",
        "Example.2024.MK3D",
    ];
    touch(tmp.path(), &media);
    touch(tmp.path(), &["Example.2024.txt"]);

    for args in [
        &["--batch", ".", "-j"][..],
        &["--batch", ".", "-r", "-j"][..],
    ] {
        let out = run(args, tmp.path());
        assert!(out.status.success());
        let batch = results(&out);
        assert_eq!(batch.len(), media.len(), "{args:?}");
        for filename in media {
            let single = results(&run(&["-j", filename], tmp.path()));
            let entry = batch.iter().find(|v| v["_filename"] == filename).unwrap();
            assert_eq!(entry["container"], single[0]["container"], "{filename}");
        }
    }
}

/// Subtitles lie beside the video, often with a language in front of the ending.
#[test]
fn batch_includes_subtitles_and_the_other_video_containers() {
    let tmp = TempDir::new().unwrap();
    let endings = [
        "ass", "avi", "flv", "idx", "img", "iso", "m2ts", "m4v", "mkv", "mov", "mp4", "mpeg",
        "mpg", "ogv", "rm", "rmvb", "sc.ass", "smi", "srt", "ssa", "sub", "sup", "ts", "vtt",
        "webm", "wmv",
    ];
    let name = |ending: &str| format!("Dark.Harbor.S01E02.{ending}");
    for ending in endings {
        touch(tmp.path(), &[&name(ending)]);
    }
    let expected = endings.map(|ending| (name(ending), ending.replace("sc.", "")));

    for args in [
        &["--batch", ".", "-j"][..],
        &["--batch", ".", "-r", "-j"][..],
    ] {
        let found: Vec<(String, String)> = results(&run(args, tmp.path()))
            .iter()
            .map(|v| ["_filename", "container"].map(|key| v[key].as_str().unwrap_or("missing")))
            .map(|[file, container]| (file.to_string(), container.to_string()))
            .collect();
        assert_eq!(found, expected, "{args:?}");
    }
}

#[test]
fn json_output_has_the_file_name_and_the_confidence() {
    let file = "The.Matrix.1999.1080p.BluRay.x264-GROUP.mkv";
    let expected = serde_json::json!({
        "_confidence": "high",
        "_filename": file,
        "container": "mkv",
        "mimetype": "video/x-matroska",
        "release_group": "GROUP",
        "screen_size": "1080p",
        "source": "Blu-ray",
        "title": "The Matrix",
        "type": "movie",
        "video_codec": "H.264",
        "year": 1999,
    });
    assert_eq!(results(&run(&["-j", file], Path::new("."))), [expected]);
}

#[test]
fn a_single_file_keeps_its_plain_pretty_output() {
    let out = run(&["Alien.1979.mkv"], Path::new("."));
    assert!(results(&out)[0].get("_filename").is_none());
}

#[cfg(unix)]
#[test]
fn suggested_commands_are_safe_to_paste() {
    let tmp = TempDir::new().unwrap();
    // What a shell makes of the last argument of the suggested command.
    let pasted = |stderr: &[u8], before: &str, after: &str| -> String {
        let text = String::from_utf8(stderr.to_vec()).unwrap();
        let (_, rest) = text.split_once(before).unwrap();
        let (arg, _) = rest.split_once(after).unwrap();
        let out = Command::new("sh")
            .args(["-c", &format!("printf %s {arg}")])
            .current_dir(tmp.path())
            .output()
            .unwrap();
        String::from_utf8(out.stdout).unwrap()
    };

    for dir in [
        "clip",
        "it's a clip",
        "x$(touch PWNED)\"; echo no; \"",
        "`id`",
    ] {
        touch(tmp.path(), &[&format!("{dir}/sub/a.mkv")]);
        let out = run(&["--batch", dir], tmp.path());
        let found = pasted(&out.stderr, "hunch --batch ", " --recursive --json");
        assert_eq!(found, dir);
    }
    assert!(!tmp.path().join("PWNED").exists());
}

#[test]
fn low_confidence_is_said_once_whatever_the_options() {
    let tmp = TempDir::new().unwrap();
    touch(tmp.path(), &["Season 2/205.mkv", "Season 2/206.mkv"]);
    let warned = |args: &[&str]| {
        let stderr = String::from_utf8(run(args, tmp.path()).stderr).unwrap();
        assert!(stderr.matches("Low confidence").count() <= 1, "{stderr}");
        stderr.lines().next().unwrap_or_default().to_string()
    };
    let one = "\u{26a0} Low confidence result.";
    let two = "\u{26a0} Low confidence in 2 of 2 results (--json shows which).";
    assert_eq!(warned(&["205.mkv"]), one);
    assert_eq!(warned(&["--context", "Season 2", "205.mkv"]), one);
    assert_eq!(warned(&["205.mkv", "206.mkv"]), two);
    assert_eq!(warned(&["--batch", "Season 2"]), two);
    assert_eq!(warned(&["--batch", "Season 2", "--json"]), "");
    assert_eq!(warned(&["Dark Harbor/Season 2/205.mkv"]), "");
}

#[cfg(unix)]
#[test]
fn suggested_commands_do_not_repeat_control_characters() {
    let tmp = TempDir::new().unwrap();
    let files = ["clip\u{1b}[31m/a.mkv", "clip\u{1b}[31m/sub/a.mkv"];
    touch(tmp.path(), &files);
    let out = run(&["--batch", "clip\u{1b}[31m"], tmp.path());
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(
        stderr.contains("hunch --batch <dir> --recursive"),
        "{stderr}"
    );
    assert!(!stderr.contains('\u{1b}'));
}

/// Only Linux file systems accept such names.
#[cfg(target_os = "linux")]
#[test]
fn names_that_are_not_utf8_are_reported_and_shift_nothing() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let tmp = TempDir::new().unwrap();
    fs::write(
        tmp.path().join(OsStr::from_bytes(b"Show.S01E01.\xff.mkv")),
        b"",
    )
    .unwrap();
    touch(tmp.path(), &["Show.S01E02.mkv"]);

    let out = run(&["--batch", tmp.path().to_str().unwrap(), "-j"], tmp.path());
    let found = results(&out);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["_filename"], "Show.S01E02.mkv");
    assert_eq!(found[0]["episode"], 2);
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(stderr.contains("skipped 1 file"), "{stderr}");
}
