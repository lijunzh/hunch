//! `hunch -j -`: names on standard input, one answer per line.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Output, Stdio};
use std::sync::mpsc;
use std::time::Duration;

fn hunch(args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_hunch"));
    command
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    command
}

fn run(args: &[&str], input: impl AsRef<[u8]>) -> Output {
    let mut child = hunch(args).spawn().unwrap();
    // This fails when hunch ends without reading, which some calls here expect.
    let _ = child.stdin.take().unwrap().write_all(input.as_ref());
    child.wait_with_output().unwrap()
}

/// The answers to `input`, one for each line of the output.
fn answers(input: impl AsRef<[u8]>) -> Vec<Value> {
    let out = run(&["-j", "-"], input);
    assert!(out.status.success());
    assert_eq!(String::from_utf8(out.stderr).unwrap(), "");
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[test]
fn names_are_answered_in_order_as_on_the_command_line() {
    let names = [
        "Night.Ferry.2017.1080p.BluRay.x264-GRP.mkv",
        "Dark Harbor/Season 2/205.mkv",
        "",
        r#" Night "Ferry" \ 2017 "#,
        "Nachtfähre.S01E05.mkv",
        "./-",
    ];
    let expected = run(&[&["-j"][..], &names].concat(), "");
    let lines = expected.stdout.iter().filter(|&&b| b == b'\n').count();
    assert_eq!(lines, names.len());

    for line_end in ["\n", "\r\n"] {
        let input: String = names.iter().flat_map(|name| [name, line_end]).collect();
        assert_eq!(run(&["-j", "-"], input), expected, "{line_end:?}");
    }
}

#[test]
fn the_other_lines_are_no_context() {
    let names = [
        "2001.A.Harbor.Story.1080p.mkv",
        "2001.A.Harbor.Story.720p.mkv",
    ];
    // Together they show that the number is part of the title. Alone they don't.
    let together = hunch::Pipeline::new().run_batch(&names, None);
    assert_eq!(together[1].title(), Some("2001 A Harbor Story"));

    for answer in answers(names.join("\n")) {
        assert_eq!(answer["title"], "A Harbor Story", "{answer}");
        assert_eq!(answer["year"], 2001, "{answer}");
    }
}

#[test]
fn every_line_gets_one_answer() {
    // The last line counts, too, although nothing ends it.
    let found = answers(b"Night.Ferry.2017.mkv\n\nNachtf\xe4hre.2017.mkv\nDark.Harbor.S01E05.mkv");
    assert_eq!(found.len(), 4);
    assert_eq!(found[0]["title"], "Night Ferry");
    assert_eq!(
        found[1],
        json!({"_confidence": "low", "_filename": "", "type": "movie"})
    );
    assert_eq!(found[2], json!({"_error": "not valid UTF-8"}));
    assert_eq!(found[3]["title"], "Dark Harbor");

    assert_eq!(answers("").len(), 0);
}

#[test]
fn a_name_is_answered_before_the_next_one_is_written() {
    let mut child = hunch(&["-j", "-"]).spawn().unwrap();
    let mut names = child.stdin.take().unwrap();
    let output = BufReader::new(child.stdout.take().unwrap());
    // In a thread, so that a missing answer fails the test instead of
    // stopping it forever.
    let (sender, answers) = mpsc::channel();
    std::thread::spawn(move || {
        output
            .lines()
            .try_for_each(|line| sender.send(line.unwrap()))
    });

    for name in ["Night.Ferry.2017.mkv", "", "Dark.Harbor.S01E05.mkv"] {
        writeln!(names, "{name}").unwrap();
        let answer = answers
            .recv_timeout(Duration::from_secs(60))
            .expect("an answer while the input is still open");
        let answer: Value = serde_json::from_str(&answer).unwrap();
        assert_eq!(answer["_filename"], name);
    }

    drop(names);
    assert!(child.wait().unwrap().success());
}

#[test]
fn a_closed_pipe_ends_quietly() {
    let mut child = hunch(&["-j", "-"]).spawn().unwrap();
    let mut names = child.stdin.take().unwrap();
    drop(child.stdout.take());

    // The input stays open, so hunch has to end by itself.
    let ended = (0..100_000).any(|_| names.write_all(b"Night.Ferry.2017.mkv\n").is_err());
    assert!(
        ended,
        "hunch still reads names, but nobody reads its answers"
    );
    let out = child.wait_with_output().unwrap();
    assert_eq!(String::from_utf8(out.stderr).unwrap(), "");
    assert!(out.status.success());
}

#[test]
fn a_dash_only_works_alone_and_with_json() {
    for args in [
        &["-"][..],
        &["-j", "-", "Night.Ferry.2017.mkv"],
        &["-j", "Night.Ferry.2017.mkv", "-"],
        &["-j", "-", "-"],
        &["-j", "--context", ".", "-"],
    ] {
        let out = run(args, "Night.Ferry.2017.mkv\n");
        let stderr = String::from_utf8(out.stderr).unwrap();
        assert!(
            stderr.contains("only works as 'hunch --json -'"),
            "{stderr}"
        );
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(out.stdout.is_empty(), "{args:?}");
    }

    // The same as for any other name.
    let out = run(&["-j", "--batch", ".", "-"], "Night.Ferry.2017.mkv\n");
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
}

#[test]
fn a_file_called_dash_can_still_be_named() {
    let out = run(&["-j", "./-"], "Night.Ferry.2017.mkv\n");
    let answer: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(answer["_filename"], "./-");
}

#[cfg(unix)]
#[test]
fn an_input_that_cannot_be_read_is_an_error() {
    let folder = std::fs::File::open(".").unwrap();
    let out = hunch(&["-j", "-"]).stdin(folder).output().unwrap();
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(stderr.contains("cannot read standard input"), "{stderr}");
    assert_eq!(out.status.code(), Some(1));
}
