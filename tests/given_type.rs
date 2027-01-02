//! Names read as the type that the caller gives, by the library and the command line.

use assert_cmd::Command;
use hunch::{Confidence, MediaType, Pipeline, hunch, hunch_as};

/// The types that the command line takes.
const TYPES: [(&str, MediaType); 7] = [
    ("movie", MediaType::Movie),
    ("episode", MediaType::Episode),
    ("music", MediaType::Music),
    ("music_video", MediaType::MusicVideo),
    ("audiobook", MediaType::Audiobook),
    ("podcast", MediaType::Podcast),
    ("sport", MediaType::Sport),
];

#[test]
fn a_type_changes_nothing_that_the_name_says_clearly() {
    let extra = "Night Ferry (2017)/Night Ferry Official Trailer.mp4";
    let episode = "Dark.Harbor.S01E05.1080p.mkv";
    for (media_type, name) in [
        (MediaType::Movie, "Night Ferry (2017).mkv"),
        (MediaType::Movie, episode),
        (MediaType::Movie, "Dark Harbor - 05.mkv"),
        (MediaType::Movie, "Dark Harbor/Season 1/05 - Low Tide.mkv"),
        (MediaType::Movie, "Dark Harbor (2017) - 05.mkv"),
        (MediaType::Movie, "Dark.Harbor.S02.1080p.WEB.x264-GRP"),
        (MediaType::Movie, "Dark Harbor S01-S03 1080p"),
        (MediaType::Movie, "Dark Harbor Seasons 1-3 1080p"),
        (MediaType::Movie, "Dark Harbor Season 2 05.mkv"),
        (MediaType::Movie, "Dark Harbor/Specials/05 - Low Tide.mkv"),
        // The mark can be in a folder with the show's name.
        (
            MediaType::Movie,
            "Dark.Harbor.S01E05.720p.HDTV.x264-GRP/grp-dh105.mkv",
        ),
        (
            MediaType::Movie,
            "Dark.Harbor.S01.720p.WEB-DL.x264-GRP/05.mkv",
        ),
        (MediaType::Movie, "Dark Harbor Season 1/05 - Low Tide.mkv"),
        (MediaType::Movie, extra),
        (MediaType::Episode, episode),
        (MediaType::Episode, extra),
        (
            MediaType::Episode,
            "Dark.Harbor.S04.Part.2.1080p.WEB.x264-GRP",
        ),
        (MediaType::Episode, "Dark Harbor 7 Complete 1080p"),
        (MediaType::Extra, "Night Ferry (2017).mkv"),
        (MediaType::Extra, episode),
        (MediaType::Extra, extra),
    ] {
        let given = hunch_as(name, media_type).to_flat_map();
        let without = hunch(name).to_flat_map();
        assert_eq!(given, without, "{name}");
    }
}

/// What a name leaves open is what the caller says: the title, and the season and episode.
#[test]
fn a_film_or_an_episode_settles_what_a_number_is() {
    type Answer = (&'static str, Option<i32>, Option<i32>);
    let film = |title| (title, None, None);
    let names: &[(&str, Answer, Answer)] = &[
        (
            "Night Ferry 13.mkv",
            film("Night Ferry 13"),
            ("Night Ferry", None, Some(13)),
        ),
        (
            "Night Ferry 5.mkv",
            film("Night Ferry 5"),
            ("Night Ferry", None, Some(5)),
        ),
        (
            "Night.Ferry.205.1080p.WEB.mkv",
            film("Night Ferry 205"),
            ("Night Ferry", Some(2), Some(5)),
        ),
        (
            "Night Ferry 2 13.mkv",
            film("Night Ferry 2 13"),
            ("Night Ferry 2", None, Some(13)),
        ),
        (
            "Night Ferry Season 2 (2017).mkv",
            film("Night Ferry Season 2"),
            ("Night Ferry", Some(2), None),
        ),
        (
            "Night Ferry (2017) Part 2.mkv",
            film("Night Ferry"),
            ("Night Ferry", None, Some(2)),
        ),
        // The show's own number stands in front.
        (
            "Station 24 13.mkv",
            film("Station 24 13"),
            ("Station 24", None, Some(13)),
        ),
        (
            "Station 7 16 [1080p].mkv",
            film("Station 7 16"),
            ("Station 7", None, Some(16)),
        ),
        // The number of a collection, and a sound's channels
        (
            "Harbor Collection/01 - Night Ferry.mkv",
            film("Night Ferry"),
            ("Harbor Collection", None, Some(1)),
        ),
        (
            "Night Ferry (2017) - x264 - 5.1.mkv",
            film("Night Ferry"),
            ("Night Ferry", None, None),
        ),
    ];
    for (name, film, episode) in names {
        for (media_type, answer) in [(MediaType::Movie, film), (MediaType::Episode, episode)] {
            let r = hunch_as(name, media_type);
            let found = (r.title().unwrap_or_default(), r.season(), r.episode());
            assert_eq!(
                (found, r.media_type()),
                (*answer, Some(media_type)),
                "{name}"
            );
        }
    }
    // A film can be called like a special.
    let film = hunch_as("Harbor Final 2 (2013).mkv", MediaType::Movie);
    assert_eq!(film.title(), Some("Harbor Final 2"));
    assert!(film.is_movie());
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
    assert!(!hunch(&["--type", "podcast", "--context", ".", "x"]).0);
}

/// With `--batch`, a file is what it is alone: sound files, videos and both in one folder.
#[test]
fn the_command_line_takes_a_type_for_a_whole_folder() {
    let library = tempfile::tempdir().unwrap();
    let files = [
        ("audiobook", "Books/The Night Ferry by Mara Quill.m4b"),
        ("audiobook", "Books/Low Tide by Mara Quill.mp4"),
        ("audiobook", "Books/Mara Quill/Harbor Lights/01.mp3"),
        ("podcast", "Talks/Harbor Talk/12 - Low Tide.mp3"),
        ("podcast", "Talks/Harbor Talk/13 - High Tide.mp3"),
        ("music_video", "Clips/Harbor Lights - Night Ferry.mkv"),
        ("music_video", "Clips/Harbor Lights - Low Tide.mkv"),
        ("sport", "Games/Harbor League 2017-03-12 Foxes vs Owls.mkv"),
        ("sport", "Games/Harbor League 2017-03-13 Owls vs Hares.mkv"),
        ("episode", "Shows/Night Ferry/Night Ferry 5.mkv"),
        ("episode", "Shows/Night Ferry/Night Ferry 6.mkv"),
        ("episode", "Shows/Night Ferry/S01E07.mkv"),
        ("episode", "Shows/Night Ferry/Night Ferry Trailer.mkv"),
    ];
    for (_, file) in files {
        let file = library.path().join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, "").unwrap();
    }
    let hunch = |args: &[&str]| {
        let mut command = Command::cargo_bin("hunch").unwrap();
        command.current_dir(library.path()).args(args);
        command.output().unwrap()
    };
    let lines = |args: &[&str]| -> Vec<serde_json::Value> {
        let output = String::from_utf8(hunch(args).stdout).unwrap();
        let lines = output.lines();
        lines.map(|l| serde_json::from_str(l).unwrap()).collect()
    };
    for (media_type, folder, count) in [
        ("audiobook", "Books", 3),
        ("podcast", "Talks", 2),
        ("music_video", "Clips", 2),
        ("sport", "Games", 2),
        ("episode", "Shows", 4),
    ] {
        let together = lines(&["--type", media_type, "--batch", folder, "-r", "-j"]);
        assert_eq!(together.len(), count, "{folder}");
        for result in together {
            let name = result["_filename"].as_str().unwrap();
            let mut alone = lines(&["--type", media_type, "-j", name]).remove(0);
            // The files beside it can make it surer.
            alone["_confidence"] = result["_confidence"].clone();
            assert_eq!(result, alone, "{name}");
        }
    }

    // Numbered films beside each other are still taken for episodes.
    let refused = hunch(&["--type", "movie", "--batch", "Shows", "-r"]);
    assert!(!refused.status.success());
    let message = String::from_utf8(refused.stderr).unwrap();
    assert!(message.contains("doesn't work with '--batch' yet"));
}
