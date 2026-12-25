//! Names read as the type that the caller gives, by the library and the command line.

use assert_cmd::Command;
use hunch::{Confidence, MediaType, Pipeline, hunch, hunch_as};

/// The types that the command line takes. Films, episodes and extras are found without one.
const TYPES: [(&str, MediaType); 5] = [
    ("music", MediaType::Music),
    ("music_video", MediaType::MusicVideo),
    ("audiobook", MediaType::Audiobook),
    ("podcast", MediaType::Podcast),
    ("sport", MediaType::Sport),
];

#[test]
fn films_episodes_and_extras_are_read_as_without_a_type() {
    for media_type in [MediaType::Movie, MediaType::Episode, MediaType::Extra] {
        for name in [
            "Night Ferry (2017).mkv",
            "Dark.Harbor.S01E05.1080p.mkv",
            "Night Ferry (2017)/Night Ferry Official Trailer.mp4",
        ] {
            let named = hunch_as(name, media_type);
            assert_eq!(named.to_flat_map(), hunch(name).to_flat_map());
        }
    }
}

#[test]
fn music_needs_no_ending() {
    let song = hunch_as(
        "Harbor Lights - Low Tide (Official Audio)",
        MediaType::Music,
    );
    assert_eq!(song.artist(), Some("Harbor Lights"));
    assert_eq!(song.title(), Some("Low Tide"));
    let album = hunch_as(
        "Harbor Lights - Night Ferry (2017) [FLAC]",
        MediaType::Music,
    );
    assert_eq!(album.artist(), Some("Harbor Lights"));
    assert_eq!((album.album(), album.title()), (Some("Night Ferry"), None));
    assert_eq!(album.year(), Some(2017));
    let album = hunch_as(
        "Harbor Lights - 2017 - Night Ferry (Deluxe Edition) [FLAC]",
        MediaType::Music,
    );
    assert_eq!(album.artist(), Some("Harbor Lights"));
    assert_eq!(
        (album.album(), album.year()),
        (Some("Night Ferry"), Some(2017))
    );
    // With an ending a song is read as without a type.
    let name = "Harbor Lights/Night Ferry (2017)/03 - Low Tide.flac";
    let named = hunch_as(name, MediaType::Music);
    assert_eq!(named.to_flat_map(), hunch(name).to_flat_map());
}

#[test]
fn a_type_that_has_to_be_named_keeps_the_tags() {
    let name = "Harbor.League.2017.05.12.Gulls.vs.Terns.720p.HDTV.x264-GRP.mkv";
    let game = hunch_as(name, MediaType::Sport);
    assert_eq!(game.media_type(), Some(MediaType::Sport));
    assert_eq!(game.title(), Some("Harbor League"));
    assert_eq!(game.date(), Some("2017-05-12"));
    assert_eq!(game.episode_title(), Some("Gulls vs Terns"));
    assert_eq!(game.screen_size(), Some("720p"));
    assert_eq!(game.source(), Some("HDTV"));
    assert_eq!(game.release_group(), Some("GRP"));
    assert_eq!(game.container(), Some("mkv"));
    assert_eq!(game.confidence(), Confidence::Medium);
    let song = hunch_as("Low Tide.mkv", MediaType::MusicVideo);
    assert_eq!(song.confidence(), Confidence::Low);
}

#[test]
fn an_audiobook_has_an_author() {
    let pipeline = Pipeline::new();
    let name = "Mara Quill/The Night Ferry (2017)/03 - Low Tide.mp3";
    let part = pipeline.run_as(name, MediaType::Audiobook);
    assert_eq!(part.author(), Some("Mara Quill"));
    assert_eq!(part.title(), Some("The Night Ferry"));
    assert_eq!((part.track(), part.artist()), (Some(3), None));
}

#[test]
fn a_video_with_an_id_has_no_release_group() {
    let name = "Harbor Lights - Low Tide (Official Video) [dQw4w9WgXcQ].mkv";
    let video = hunch_as(name, MediaType::MusicVideo);
    assert_eq!(video.artist(), Some("Harbor Lights"));
    assert_eq!(video.title(), Some("Low Tide"));
    assert_eq!(video.release_group(), None);
    // Nor are the words for what the file is, and its ending.
    let name = "Harbor Lights - Low Tide [Official Music Video].mp4";
    assert_eq!(hunch_as(name, MediaType::MusicVideo).release_group(), None);
    let book = hunch_as(
        "Mara Quill - The Night Ferry (2017).m4b",
        MediaType::Audiobook,
    );
    assert_eq!(
        (book.release_group(), book.container()),
        (None, Some("m4b"))
    );
    // Nor is the id that Audible gives a book.
    let name = "Mara Quill/The Night Ferry [B0ABCDEFGH]/The Night Ferry [B0ABCDEFGH].m4b";
    assert_eq!(hunch_as(name, MediaType::Audiobook).release_group(), None);
}

/// A fix for one form must not break another: see `fixtures/types.tsv`.
#[test]
fn every_form_is_read_as_before() {
    let fields = [
        "artist",
        "author",
        "album",
        "title",
        "episode_title",
        "season",
        "episode",
        "date",
        "year",
        "track",
        "disc",
        "edition",
        "album_artist",
        "alternative_title",
        "part",
        "language",
        "release_group",
    ];
    let pipeline = Pipeline::new();
    let rows = include_str!("fixtures/types.tsv").lines();
    let mut changed = Vec::new();
    for row in rows.filter(|row| !row.starts_with('#')) {
        let known = row.strip_prefix('!');
        let columns: Vec<_> = known.unwrap_or(row).split('\t').collect();
        let [media_type, name, answer] = columns[..] else {
            panic!("three columns: {row}");
        };
        let given = TYPES.iter().find(|(own, _)| *own == media_type).unwrap().1;
        let result = pipeline.run_as(name, given);
        let result = result.to_flat_map();
        let found = fields.iter().filter_map(|field| {
            let value = result.get(*field)?;
            let text = value.as_str().map(str::to_string);
            Some(format!("{field}={}", text.unwrap_or(value.to_string())))
        });
        let found = found.collect::<Vec<_>>().join(" | ");
        match (found == answer, known) {
            (false, None) => changed.push(format!("{row}\n    is now {found}")),
            (true, Some(_)) => changed.push(format!("{row}\n    is right now: take its ! away")),
            _ => {}
        }
    }
    assert!(changed.is_empty(), "{}", changed.join("\n"));
}

#[test]
fn film_numbers_before_non_ascii_titles_work_with_every_type() {
    for (_, media_type) in TYPES {
        for name in [
            "Harbor Talk-f12-Été.mp4",
            "Harbor Talk -f01-é.mkv",
            "Harbor Talk -f01-🎬.mkv",
        ] {
            assert_eq!(hunch_as(name, media_type).media_type(), Some(media_type));
        }
    }
}

#[test]
fn every_type_answers_odd_names() {
    for (_, media_type) in TYPES {
        for name in [
            "", "/", ".", " - ", "2017", "12", "夜航", "[", "a/", "12-", "by", ".mp3",
        ] {
            let _ = hunch_as(name, media_type);
        }
    }
}

#[test]
fn the_command_line_takes_a_type() {
    let hunch = |args: &[&str]| {
        let mut command = Command::cargo_bin("hunch").unwrap();
        command
            .args(args)
            .write_stdin("Harbor Talk 12 - Low Tide.mp3\n");
        let output = command.output().unwrap();
        (
            output.status.success(),
            String::from_utf8(output.stdout).unwrap(),
        )
    };
    for args in [
        &["--type", "podcast", "-j", "Harbor Talk 12 - Low Tide.mp3"][..],
        &["--type", "podcast", "-j", "-"],
    ] {
        let (is_fine, answer) = hunch(args);
        assert!(is_fine);
        let answer: serde_json::Value = serde_json::from_str(answer.trim()).unwrap();
        assert_eq!(answer["type"], "podcast");
        assert_eq!(answer["title"], "Harbor Talk");
        assert_eq!(answer["episode"], 12);
        assert_eq!(answer["episode_title"], "Low Tide");
    }
    assert!(!hunch(&["--type", "extra", "x"]).0);
    assert!(!hunch(&["--type", "podcast", "--batch", "."]).0);
}
