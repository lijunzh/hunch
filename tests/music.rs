//! Songs: what the library and the command line say about them.

use std::fs;
use std::process::Command;

use hunch::{Confidence, MediaType, Pipeline, hunch, hunch_with_context};
use serde_json::Value;
use tempfile::TempDir;

#[test]
fn a_song_has_its_own_type_and_fields() {
    let song = hunch("Various Artists/Harbor Hits (2012)/CD2/06 - Mara Quill - Low Tide.flac");
    assert_eq!(song.media_type(), Some(MediaType::Music));
    assert!(song.is_music() && !song.is_movie() && !song.is_episode() && !song.is_extra());
    assert_eq!(song.title(), Some("Low Tide"));
    assert_eq!(song.artist(), Some("Mara Quill"));
    assert_eq!(song.album_artist(), Some("Various Artists"));
    assert_eq!(song.album(), Some("Harbor Hits"));
    assert_eq!((song.disc(), song.track()), (Some(2), Some(6)));
    assert_eq!(song.year(), Some(2012));
    assert_eq!(song.container(), Some("flac"));
    assert_eq!(song.mimetype(), Some("audio/flac"));
    assert_eq!(song.episode(), None);
}

#[test]
fn a_name_that_says_how_music_is_stored_is_music() {
    for name in [
        "Harbor Lights - Night Ferry (2017) [FLAC]",
        "Harbor Lights - Night Ferry (2017) FLAC",
        "Harbor Lights - Night Ferry (2017) [MP3@320]",
        "Harbor Lights - Night Ferry (2017) Mp3 320kbps",
        "Harbor Lights - Night Ferry (2017) [Mp3 320 Kbps]",
        // no episode 20 of season 3
        "Harbor Lights - Night Ferry (2017) 320 KBPS",
        "Harbor Lights - Night Ferry (2017) [24Bit-96kHz]",
        "Harbor Lights - Night Ferry (2017) [WEB FLAC]",
        "Downloads/Harbor Lights - Night Ferry (2017) [FLAC]",
        "Harbor Lights/Night Ferry (2017) [FLAC]",
    ] {
        let album = hunch(name);
        assert_eq!(album.media_type(), Some(MediaType::Music), "{name}");
        assert_eq!(album.artist(), Some("Harbor Lights"), "{name}");
        assert_eq!(album.album(), Some("Night Ferry"), "{name}");
        assert_eq!((album.title(), album.year()), (None, Some(2017)), "{name}");
        assert_eq!(album.confidence(), Confidence::Medium, "{name}");
        let told = hunch::hunch_as(name, MediaType::Music);
        assert_eq!(album.to_flat_map(), told.to_flat_map(), "{name}");
    }
}

#[test]
fn an_album_is_called_the_same_alone_and_as_a_folder() {
    for name in [
        "Harbor Lights - Night Ferry (2017) Mp3 320kbps [Mara]",
        "Harbor Lights - Night Ferry (2017) [FLAC] [Mara]",
        "Harbor Lights - Night Ferry (2017) FLAC [Mara]",
    ] {
        let alone = hunch::hunch_as(name, MediaType::Music);
        let song = hunch(&format!("{name}/03 - Low Tide.mp3"));
        assert_eq!(song.title(), Some("Low Tide"), "{name}");
        assert_eq!(song.artist(), Some("Harbor Lights"), "{name}");
        assert_eq!(song.album(), Some("Night Ferry"), "{name}");
        assert_eq!(song.year(), Some(2017), "{name}");
        let of_album = |found: &hunch::HunchResult| {
            [found.artist(), found.album()].map(|text| text.map(str::to_string))
        };
        assert_eq!(of_album(&song), of_album(&alone), "{name}");
    }
    let edition = "Harbor Lights - Night Ferry (Deluxe Edition) (2017) FLAC [Mara]/CD1/03.flac";
    let edition = hunch(edition);
    assert_eq!(edition.album(), Some("Night Ferry"));
    assert_eq!(edition.edition(), Some("Deluxe Edition"));
}

#[test]
fn an_albums_title_can_be_just_a_symbol() {
    for sign in ["÷", "+", "×", "="] {
        let name = format!("Harbor Lights - {sign} (2017)");
        for path in [
            format!("{name}/03 - Low Tide.flac"),
            format!("{name} [FLAC]"),
        ] {
            let found = hunch(&path);
            assert_eq!(found.artist(), Some("Harbor Lights"), "{path}");
            assert_eq!(found.album(), Some(sign), "{path}");
            assert_eq!(found.year(), Some(2017), "{path}");
        }
    }

    let alone = hunch("Harbor Lights - + [FLAC]");
    assert_eq!(alone.artist(), Some("Harbor Lights"));
    assert_eq!(alone.album(), Some("+"));
    assert_eq!(alone.year(), None);
    let song = hunch("Harbor Lights/÷ (2017)/03 - Low Tide.flac");
    assert_eq!(song.artist(), Some("Harbor Lights"));
    assert_eq!(song.album(), Some("÷"));
    let empty = hunch("Harbor Lights - (2017)/03 - Low Tide.flac");
    assert_eq!(empty.artist(), None);
    assert_eq!(empty.album(), Some("Harbor Lights"));
}

#[test]
fn a_range_of_years_belongs_to_the_album_title() {
    for (name, album) in [
        (
            "Harbor Lights/Best 1991 - 2004/03 - Low Tide.flac",
            "Best 1991 - 2004",
        ),
        (
            "Harbor Lights/Best 1991 – 2004/03 - Low Tide.flac",
            "Best 1991 – 2004",
        ),
        (
            "Harbor Lights - Best 1991 - 2004 [FLAC]/03 - Low Tide.flac",
            "Best 1991 - 2004",
        ),
    ] {
        let music = hunch(name);
        assert_eq!(music.media_type(), Some(MediaType::Music), "{name}");
        assert_eq!(music.artist(), Some("Harbor Lights"), "{name}");
        assert_eq!(music.album(), Some(album), "{name}");
        assert_eq!(music.year(), None, "{name}");
        assert_eq!(music.title(), Some("Low Tide"), "{name}");
        assert_eq!(music.track(), Some(3), "{name}");
    }
}

#[test]
fn a_standalone_album_keeps_a_range_of_years() {
    for (album, title, year) in [
        ("Best 1991 - 2004", "Best 1991 - 2004", None),
        ("Best 1991 – 2004", "Best 1991 – 2004", None),
        ("Best 1991 - 2004 (2017)", "Best 1991 - 2004", Some(2017)),
        ("Live 2013 - 2013", "Live 2013", Some(2013)),
        ("Tokyo 2020 - 1998", "Tokyo 2020", Some(1998)),
    ] {
        let name = format!("Harbor Lights - {album} [FLAC]");
        let music = hunch(&name);
        assert_eq!(music.artist(), Some("Harbor Lights"), "{name}");
        assert_eq!(music.album(), Some(title), "{name}");
        assert_eq!(music.year(), year, "{name}");
    }
}

#[test]
fn a_year_of_its_own_still_counts() {
    for (album, title, year) in [
        ("Best 1991-2004", "Best 1991-2004", None),
        ("Best (1991 - 2004)", "Best (1991 - 2004)", None),
        ("Best 1991 - 2004 (2017)", "Best 1991 - 2004", Some(2017)),
        ("Best 1991 - 2004 - 2017", "Best 1991 - 2004", Some(2017)),
        ("Best 1991 — 2004", "Best 1991 — 2004", None),
        ("Live 2013 - 2013", "Live 2013", Some(2013)),
        ("Tokyo 2020 - 1998", "Tokyo 2020", Some(1998)),
        ("Night Ferry - 2004", "Night Ferry", Some(2004)),
        ("1991 - Night Ferry", "Night Ferry", Some(1991)),
    ] {
        let name = format!("Harbor Lights/{album}/03 - Low Tide.flac");
        let music = hunch(&name);
        assert_eq!(music.artist(), Some("Harbor Lights"), "{name}");
        assert_eq!(music.album(), Some(title), "{name}");
        assert_eq!(music.year(), year, "{name}");
        assert_eq!(music.title(), Some("Low Tide"), "{name}");
        assert_eq!(music.track(), Some(3), "{name}");
    }
}

#[test]
fn a_range_also_marks_an_album_in_a_parent_folder() {
    for name in [
        "Harbor Lights/Best 1991 - 2004/2017/03 - Low Tide.flac",
        "Harbor Lights/Best 1991 - 2004/Live/03 - Low Tide.flac",
        "Harbor Lights/Best 1991 - 2004/Deluxe Edition/03 - Low Tide.flac",
        "Harbor Lights/Best 1991 - 2004/2017-12-01/03 - Low Tide.flac",
        "Harbor Lights - Best 1991 - 2004 [FLAC]/2017/03 - Low Tide.flac",
    ] {
        let music = hunch(name);
        assert_eq!(music.artist(), Some("Harbor Lights"), "{name}");
        assert_eq!(music.album(), Some("Best 1991 - 2004"), "{name}");
        assert_eq!(music.year(), None, "{name}");
        assert_eq!(music.title(), Some("Low Tide"), "{name}");
        assert_eq!(music.track(), Some(3), "{name}");
    }
}

#[test]
fn a_range_does_not_name_an_artist() {
    for name in [
        "Best 1991 - 2004/03 - Low Tide.flac",
        "Music/Best 1991 - 2004/Low Tide.flac",
    ] {
        let music = hunch(name);
        assert_eq!(music.artist(), None, "{name}");
        assert_eq!(music.album(), Some("Best 1991 - 2004"), "{name}");
        assert_eq!(music.year(), None, "{name}");
        assert_eq!(music.title(), Some("Low Tide"), "{name}");
    }
}

#[test]
fn an_album_keeps_a_title_that_looks_like_a_tag() {
    let album_of = |name: &str| {
        let song = hunch(&format!("{name}/03 - Low Tide.flac"));
        assert_eq!(song.artist(), Some("Harbor Lights"), "{name}");
        assert_eq!(song.year(), Some(2017), "{name}");
        song.album().unwrap_or_default().to_string()
    };
    for album in ["FLAC Harbor", "The MP3 Album", "Night Ferry 2K", "R.E.M."] {
        assert_eq!(album_of(&format!("Harbor Lights - {album} (2017)")), album);
        assert_eq!(album_of(&format!("Harbor Lights/{album} (2017)")), album);
    }
    // What stands behind the format counts, too.
    for name in [
        "Harbor Lights - Night Ferry [FLAC] (2017)",
        "Harbor Lights - Night Ferry (2017, FLAC)",
        "Harbor Lights [FLAC] - Night Ferry (2017)",
    ] {
        assert_eq!(album_of(name), "Night Ferry", "{name}");
    }
    for (behind, edition) in [
        ("FLAC (2019 Remaster) [Mara]", "2019 Remaster"),
        ("[FLAC] (Live)", "Live"),
    ] {
        let song = hunch(&format!(
            "Harbor Lights - Night Ferry (2017) {behind}/03.flac"
        ));
        assert_eq!(song.edition(), Some(edition), "{behind}");
    }
}

#[test]
fn a_number_like_an_audio_format_can_be_an_album_name() {
    for (folder, album) in [("24K", "24K"), ("100k", "100k"), ("12_22", "12 22")] {
        let path = format!("Harbor Lights/{folder}/03 - Low Tide.flac");
        let song = hunch(&path);
        assert_eq!(song.artist(), Some("Harbor Lights"), "{path}");
        assert_eq!(song.album(), Some(album), "{path}");
        assert_eq!(song.title(), Some("Low Tide"), "{path}");
    }

    let song = hunch("Harbor Lights - 24K (2017)/03 - Low Tide.flac");
    assert_eq!(song.album(), Some("24K"));
    assert_eq!(song.year(), Some(2017));
    let song = hunch("Harbor Lights - Low Tide (MP3_160K).mp3");
    assert_eq!(song.title(), Some("Low Tide"));
}

#[test]
fn audio_format_folders_are_not_album_names() {
    for folder in [
        "128k", "160K", "192k", "256K", "320k", "320", "FLAC", "16-44.1", "24_96", "24_192",
    ] {
        let path = format!("Harbor Lights/Night Ferry/{folder}/03 - Low Tide.flac");
        let song = hunch(&path);
        assert_eq!(song.artist(), Some("Harbor Lights"), "{path}");
        assert_eq!(song.album(), Some("Night Ferry"), "{path}");
    }
    for folder in ["320k", "FLAC"] {
        let path = format!("Harbor Lights/{folder}/03 - Low Tide.flac");
        let song = hunch(&path);
        assert_eq!(song.album(), Some("Harbor Lights"), "{path}");
    }
    let song = hunch("FLAC/Harbor Lights/Night Ferry/03 - Low Tide.flac");
    assert_eq!(song.artist(), Some("Harbor Lights"));
    assert_eq!(song.album(), Some("Night Ferry"));
}

#[test]
fn what_stands_behind_an_albums_format_is_not_in_its_name() {
    for (path, year) in [
        (
            "Harbor Lights - Night Ferry [FLAC] [Marlow]/03 - Low Tide.flac",
            None,
        ),
        (
            "Harbor Lights - Night Ferry (FLAC) [Marlow]/03 - Low Tide.flac",
            None,
        ),
        (
            "Harbor Lights - Night Ferry [mp3@320] (Marlow)/03 - Low Tide.mp3",
            None,
        ),
        (
            "Harbor Lights - Night Ferry [MP3 320 kbps] Marlow/03 - Low Tide.mp3",
            None,
        ),
        (
            "(2017) Harbor Lights - Night Ferry [FLAC] [Marlow]/03 - Low Tide.flac",
            Some(2017),
        ),
    ] {
        let song = hunch(path);
        assert_eq!(song.artist(), Some("Harbor Lights"), "{path}");
        assert_eq!(song.album(), Some("Night Ferry"), "{path}");
        assert_eq!(song.year(), year, "{path}");
    }
}

#[test]
fn an_album_keeps_what_is_not_behind_its_format() {
    let song = |name: &str| hunch(&format!("{name}/03 - Low Tide.flac"));
    let plain = song("Harbor Lights - Night Ferry [FLAC]");
    assert_eq!(plain.album(), Some("Night Ferry"));

    let year = song("Harbor Lights - Night Ferry (2017) [FLAC] [Marlow]");
    assert_eq!(
        (year.album(), year.year()),
        (Some("Night Ferry"), Some(2017))
    );

    let alone = hunch("Harbor Lights - Night Ferry [FLAC] [Marlow]");
    assert_eq!(
        (alone.artist(), alone.album()),
        (Some("Harbor Lights"), Some("Night Ferry"))
    );

    let edition = song("Harbor Lights - Night Ferry [FLAC] (Deluxe Edition)");
    assert_eq!(
        (edition.album(), edition.edition()),
        (Some("Night Ferry"), Some("Deluxe Edition"))
    );

    let live = song("Harbor Lights - Night Ferry (Live) [FLAC]");
    assert_eq!(live.album(), Some("Night Ferry (Live)"));

    let no_format = song("Harbor Lights - Night Ferry [Marlow]");
    assert_eq!(no_format.album(), Some("Night Ferry [Marlow]"));
}

#[test]
fn a_film_or_show_can_name_its_sound() {
    for name in [
        "Night Ferry 2017 1080p BluRay FLAC x264",
        "Night Ferry (2017) DVDRip MP3",
        "Night.Ferry.(2017).432p.MPEG-4.Visual.MP3.English",
        "Night Ferry 2017~xvid~mp3~esubs~GRP",
        "[DvdRipXviDIta Mp3] Night Ferry",
        "Night Ferry (2017) 950MB HEVCRip MP3 ESubs",
        "Night Ferry (2017) (DD+ 5.1 - 512Kbps & AAC 2.0) - 2.6GB",
        "Night Ferry (2,300Kbps 30.000fps)",
        "Night Ferry (2017) {tmdb-12345} [FLAC]",
        "Night.Ferry.2017.FLAC",
        "Night Ferry (2017) [FLAC].mkv",
        "Night Ferry (2017) [FLAC]/Night Ferry.mkv",
        "Dark Harbor S01 [FLAC]",
        "Dark Harbor S01E05 MP3",
        "[GRP] Dark Harbor - 05 [FLAC]",
        "[GRP] Dark Harbor - NCOP1 [FLAC]",
        "[GRP] Dark Harbor - OVA [FLAC]",
        "Dark Harbor 05 FLAC",
        "Dark Harbor/Season 1/Low Tide [FLAC]",
        "MP3: The Night Ferry (2017)",
        "[GRP] Night Ferry (Hi10P FLAC)",
        "Night.Ferry.2017.WEB-DL.FLAC.2.0-GRP",
        "Night Ferry 2017 REMUX FLAC 2.0",
        "Night Ferry (2017) AC3 192kbps",
        "Night Ferry (2017) [FLAC].mkv.part",
        "Night Ferry (2017) Trailer MP3",
        "The Naked Ape",
    ] {
        assert!(!hunch(name).is_music(), "{name}");
    }
    // What the caller says counts more.
    let film = hunch::hunch_as("Night Ferry (2017) [FLAC]", MediaType::Movie);
    assert_eq!(film.title(), Some("Night Ferry"));
    assert!(film.is_movie());
}

#[test]
fn a_collection_without_a_songs_own_artist_is_by_various_artists() {
    let song = hunch("Various Artists/Harbor Hits/03 - Low Tide.mp3");
    assert_eq!(song.artist(), Some("Various Artists"));
    assert_eq!(song.album_artist(), None);
}

#[test]
fn a_film_has_none_of_a_songs_fields() {
    let film = hunch("Night.Ferry.2017.1080p.x264-GRP.mkv");
    assert!(!film.is_music());
    assert_eq!(
        (film.artist(), film.album(), film.track()),
        (None, None, None)
    );
}

#[test]
fn confidence_follows_from_what_the_folders_say() {
    let confidence = |path| hunch(path).confidence();
    let whole = "Harbor Lights/Night Ferry/03 - Low Tide.flac";
    assert_eq!(confidence(whole), Confidence::High);
    assert_eq!(confidence("03 - Low Tide.flac"), Confidence::Medium);
    assert_eq!(confidence("Low Tide.flac"), Confidence::Low);
    assert_eq!(confidence("Mara Quill - Low Tide.flac"), Confidence::Low);
    // The folder above can be the artist's or only store the album.
    let guess = "Backup/Harbor Lights - Night Ferry/03 - Low Tide.flac";
    assert_eq!(confidence(guess), Confidence::Medium);
}

#[test]
fn a_songs_name_can_say_what_the_sound_is() {
    let song = hunch("Harbor Lights/Night Ferry [FLAC 5.1]/03 - Low Tide [5.1].flac");
    assert_eq!(song.album(), Some("Night Ferry"));
    assert_eq!(song.title(), Some("Low Tide"));
    assert_eq!(song.audio_channels(), Some("5.1"));
    assert_eq!(song.audio_codec(), Some("FLAC"));

    let song = hunch("Harbor Lights/Night Ferry/16-44.1/03 - Low Tide.flac");
    assert_eq!(song.album(), Some("Night Ferry"));
    let song = hunch("Harbor Lights/7.1/03 - Low Tide.flac");
    assert_eq!(song.album(), Some("7.1"));
}

/// A soundtrack beside a show's episodes changes nothing for them, and they
/// change nothing for the songs.
#[test]
fn songs_and_videos_of_a_folder_are_read_apart() {
    let videos = [
        "Dark Harbor/Dark Harbor 05.mkv",
        "Dark Harbor/Dark Harbor 06.mkv",
    ];
    let songs = [
        "Dark Harbor/Theme from Dark Harbor.mp3",
        "Dark Harbor/02 - Low Tide.mp3",
    ];
    let mixed = [videos[0], songs[0], videos[1], songs[1]];
    let pipeline = Pipeline::new();

    let alone = pipeline.run_batch(&videos, None);
    let together = pipeline.run_batch(&mixed, None);
    assert_eq!(together.len(), mixed.len());
    for (video, at) in [(0, 0), (1, 2)] {
        assert_eq!(together[at].to_flat_map(), alone[video].to_flat_map());
        assert_eq!(together[at].confidence(), alone[video].confidence());
    }
    assert_eq!(alone[0].episode(), Some(5));
    for (song, at) in [(0, 1), (1, 3)] {
        let wanted = pipeline.run(songs[song]).to_flat_map();
        assert_eq!(together[at].to_flat_map(), wanted);
        assert!(together[at].is_music());
    }

    let with_songs = hunch_with_context(videos[0], &[videos[1], songs[0], songs[1]]);
    let without = hunch_with_context(videos[0], &videos[1..]);
    assert_eq!(with_songs.to_flat_map(), without.to_flat_map());
    assert!(hunch_with_context(songs[1], &videos).is_music());
}

#[test]
fn batch_reads_songs_but_no_theme() {
    let files = [
        "library/Harbor Lights/Night Ferry (2017)/03 - Low Tide.flac",
        "library/Harbor Lights/Night Ferry (2017)/CD2/01 - Fog.FLAC",
        "library/Harbor Lights/Night Ferry (2017)/cover.jpg",
        "library/Dark Harbor/theme.mp3",
        "library/Dark Harbor/Season 1/Dark Harbor S01E05.mkv",
    ];
    let results = batch(&files, &["--batch", "library", "-r", "-j"]);
    let read: Vec<_> = results
        .iter()
        .map(|r| (r["type"].as_str().unwrap(), r["title"].as_str().unwrap()))
        .collect();
    assert_eq!(
        read,
        [
            ("episode", "Dark Harbor"),
            ("music", "Low Tide"),
            ("music", "Fog")
        ]
    );
    // Numbers are numbers in JSON.
    assert_eq!(
        (&results[2]["track"], &results[2]["disc"]),
        (&1.into(), &2.into())
    );
    assert_eq!(results[2]["album"], "Night Ferry");
}

fn batch(files: &[&str], args: &[&str]) -> Vec<Value> {
    let root = TempDir::new().unwrap();
    for file in files {
        let path = root.path().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"").unwrap();
    }
    let out = Command::new(env!("CARGO_BIN_EXE_hunch"))
        .args(args)
        .current_dir(root.path())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let results = serde_json::Deserializer::from_slice(&out.stdout).into_iter();
    results.map(Result::unwrap).collect()
}

/// A sound file on disk is never a video's sibling, whatever its name says.
#[test]
fn sound_files_say_nothing_about_the_videos_around_them() {
    let videos = [
        "lib/Dark Harbor/Dark Harbor 05.mkv",
        "lib/Dark Harbor/Dark Harbor 06.mkv",
        "lib/Dark Harbor/SP/05.mkv",
    ];
    let sounds = [
        "lib/Dark Harbor/Dark Harbor Season 1 Main Theme.mp3",
        "lib/Dark Harbor/Dark Harbor S01E05.mp3",
        "lib/Dark Harbor/Opening (DVD).mp3",
    ];
    let all: Vec<&str> = videos.iter().chain(&sounds).copied().collect();
    let args = ["--batch", "lib", "-r", "-j"];
    let is_video = |r: &Value| r["_filename"].as_str().unwrap().ends_with(".mkv");

    let alone = batch(&videos, &args);
    let mixed = batch(&all, &args);
    assert_eq!(mixed.len(), all.len());
    let among_sounds: Vec<Value> = mixed.into_iter().filter(is_video).collect();
    assert_eq!(among_sounds, alone);
    assert_eq!(alone[0]["episode"], 5);

    let args = ["-j", "Dark Harbor 05.mkv", "--context", "lib/Dark Harbor"];
    assert_eq!(batch(&all, &args), batch(&videos, &args));
}

/// In a library's call the title from above still reaches the videos beside songs.
#[test]
fn a_title_from_above_reaches_videos_beside_songs() {
    let files = ["SP/05.mkv", "SP/02 - Low Tide.mp3"];
    let results = Pipeline::new().run_batch(&files, Some("Dark Harbor"));
    assert_eq!(results[0].title(), Some("Dark Harbor"));
    assert_eq!(results[1].title(), Some("Low Tide"));
}

/// The hint for a low confidence is for films and shows.
#[test]
fn an_uncertain_song_has_no_hint() {
    let stderr = |name: &str| {
        let output = Command::new(env!("CARGO_BIN_EXE_hunch"))
            .arg(name)
            .output()
            .unwrap();
        String::from_utf8(output.stderr).unwrap()
    };
    assert!(stderr("Night Ferry.mkv").contains("Low confidence"));
    assert_eq!(stderr("Low Tide.mp3"), "");
}

/// A site's address in brackets at the end is no part of a song's title, but what the brackets
/// hold otherwise is.
#[test]
fn a_site_address_behind_a_song_is_not_in_its_title() {
    for (name, wanted) in [
        ("Low Tide [www.example.com]", "Low Tide"),
        ("Low Tide {example.org}", "Low Tide"),
        ("Low Tide_[example.com]", "Low Tide"),
        ("Low Tide (Live) [www.example.com]", "Low Tide (Live)"),
        ("Low Tide [www.example.club]", "Low Tide"),
        ("Low Tide (www.example.pk)", "Low Tide"),
        ("Low Tide [Example.Com]", "Low Tide"),
        ("Low Tide (Feat.Quill)", "Low Tide (Feat.Quill)"),
        ("Low Tide (Pt.II)", "Low Tide (Pt.II)"),
        ("Low Tide (radio.mix)", "Low Tide (radio.mix)"),
        ("Low Tide (Mr.Quill)", "Low Tide (Mr.Quill)"),
        ("Low Tide (Mr. Quill)", "Low Tide (Mr. Quill)"),
        ("Low Tide [Remix]", "Low Tide [Remix]"),
        ("Low Tide [Marlow]", "Low Tide [Marlow]"),
    ] {
        let path = format!("Paper Lanterns/Harbor Lights/03 - {name}.mp3");
        let song = hunch(&path);
        assert_eq!(song.title(), Some(wanted), "{path}");
    }
    // A number that is only followed by an address is the title's, as with `(Official Video)`.
    let song = hunch("Paper Lanterns/Harbor Lights/22 [www.example.com].mp3");
    assert_eq!(song.title(), Some("22"));
    assert_eq!(song.track(), None);
}

#[test]
fn slowed_sped_up_and_tiktok_version_stay_in_the_title() {
    for (path, want_title) in [
        ("Low Tide - Slowed.flac", "Low Tide - Slowed"),
        ("Low Tide - Sped Up.flac", "Low Tide - Sped Up"),
        ("Low Tide - Sped_Up.flac", "Low Tide - Sped_Up"),
        (
            "Low Tide - slowed + reverb.flac",
            "Low Tide - slowed + reverb",
        ),
        (
            "Low Tide - TikTok Version.flac",
            "Low Tide - TikTok Version",
        ),
        ("Low Tide - Acoustic.flac", "Low Tide - Acoustic"),
    ] {
        let song = hunch(path);
        assert_eq!(song.title(), Some(want_title), "title for {path}");
        assert_eq!(song.artist(), None, "artist for {path}");
    }

    let in_album = hunch("Harbor Lights/Low Tide - Slowed/01 - Low Tide - Slowed.flac");
    assert_eq!(in_album.artist(), Some("Harbor Lights"));
    assert_eq!(in_album.album(), Some("Low Tide - Slowed"));
    assert_eq!(in_album.title(), Some("Low Tide - Slowed"));

    let live_album = hunch("Harbor Lights/Low Tide - Live/01 - Low Tide - Live.flac");
    assert_eq!(live_album.artist(), Some("Harbor Lights"));
    assert_eq!(live_album.album(), Some("Low Tide - Live"));
    assert_eq!(live_album.title(), Some("Low Tide - Live"));

    for (path, want_artist, want_title) in [
        ("Slowed - Low Tide.mp3", "Slowed", "Low Tide"),
        (
            "Harbor Lights - Slowed Down.mp3",
            "Harbor Lights",
            "Slowed Down",
        ),
        ("Harbor Lights - Reverb.mp3", "Harbor Lights", "Reverb"),
    ] {
        let song = hunch(path);
        assert_eq!(song.artist(), Some(want_artist), "artist for {path}");
        assert_eq!(song.title(), Some(want_title), "title for {path}");
    }
}

#[test]
fn a_title_that_is_a_row_of_numbers_is_not_a_track() {
    for (path, title) in [
        ("Paper Lanterns/Harbor Lights/1, 2, 3.flac", "1, 2, 3"),
        ("Paper Lanterns/Harbor Lights/3, 2, 1.flac", "3, 2, 1"),
        (
            "Paper Lanterns/Harbor Lights/1, 2, 3 (Live).flac",
            "1, 2, 3 (Live)",
        ),
        ("Paper Lanterns - 1, 2, 3.flac", "1, 2, 3"),
        ("Paper Lanterns/Harbor Lights/1, 2, 3, 4.flac", "1, 2, 3, 4"),
    ] {
        let song = hunch(path);
        assert_eq!(song.track(), None, "track for {path}");
        assert_eq!(song.title(), Some(title), "title for {path}");
    }

    for (path, track, title) in [
        (
            "Paper Lanterns/Harbor Lights/04 - 1, 2, 3.flac",
            4,
            "1, 2, 3",
        ),
        (
            "Paper Lanterns/Harbor Lights/01, Low Tide.flac",
            1,
            "Low Tide",
        ),
        ("Paper Lanterns/Harbor Lights/1. 2 Step.flac", 1, "2 Step"),
    ] {
        let song = hunch(path);
        assert_eq!(song.track(), Some(track), "track for {path}");
        assert_eq!(song.title(), Some(title), "title for {path}");
    }
}

#[test]
fn album_keeps_year_when_genre_follows_in_brackets() {
    for path in [
        "Harbor Lights - Night Ferry (2017 Rock) [FLAC]/03 - Low Tide.flac",
        "Harbor Lights - Night Ferry (2017 - Pop Rock) [FLAC]/03 - Low Tide.flac",
        "Harbor Lights - Night Ferry (2017 Rock) [FLAC]",
        "Harbor Lights - Night Ferry (2017 - Pop Rock) [FLAC]",
    ] {
        let got = hunch(path);
        assert_eq!(got.artist(), Some("Harbor Lights"), "artist for {path}");
        assert_eq!(got.album(), Some("Night Ferry"), "album for {path}");
        assert_eq!(got.year(), Some(2017), "year for {path}");
    }

    for path in [
        "Harbor Lights - Night Ferry (2017) [FLAC]/03 - Low Tide.flac",
        "Harbor Lights - Night Ferry (2017) [FLAC]",
    ] {
        assert_eq!(hunch(path).year(), Some(2017), "year for {path}");
    }

    let no_artist = hunch("Night Ferry (2017 Rock) [FLAC]");
    assert_eq!(no_artist.artist(), None);
    assert_eq!(no_artist.album(), Some("Night Ferry"));
    assert_eq!(no_artist.year(), Some(2017));

    let remaster = hunch("Harbor Lights - Night Ferry (2017 Remaster) [FLAC]/03 - Low Tide.flac");
    assert_eq!(remaster.edition(), Some("2017 Remaster"));
    assert_eq!(remaster.year(), None);

    let remaster_alone = hunch("Harbor Lights - Night Ferry (2017 Remaster) [FLAC]");
    assert_eq!(remaster_alone.year(), None);

    for path in [
        "Harbor Lights - Night Ferry (1999) (2017 Remaster) [FLAC]/03 - Low Tide.flac",
        "Harbor Lights - Night Ferry (1999) (2017 Remaster) [FLAC]",
    ] {
        assert_eq!(hunch(path).year(), Some(1999), "year for {path}");
    }

    for (path, want_year) in [
        (
            "Harbor Lights - Night Ferry (1990 Mara Remix) (1972 - Rock) [FLAC]/03 - Low Tide.flac",
            1972,
        ),
        (
            "Harbor Lights - Night Ferry (2011 Bonus) (1998 Rock) [FLAC]/03 - Low Tide.flac",
            1998,
        ),
    ] {
        let got = hunch(path);
        assert_eq!(got.year(), Some(want_year), "year for {path}");
    }
}

/// One word right behind a closing bracket and a dash is an uploader or a code,
/// unless it says which recording the song is.
#[test]
fn a_word_behind_a_bracket_and_a_dash_is_not_in_a_songs_title() {
    for (path, wanted) in [
        (
            "Mara Quill/Harbor Lights/03 - Low Tide (Live)-MARLOW.mp3",
            "Low Tide (Live)",
        ),
        (
            "Mara Quill/Harbor Lights/03-low_tide_(live)-marlow.mp3",
            "low tide (live)",
        ),
        (
            "Mara Quill/Harbor Lights/03 - Low Tide [Remix]-MARLOW.mp3",
            "Low Tide [Remix]",
        ),
        (
            "Mara Quill/Harbor Lights/03 - Low Tide (Original Mix)-7c06a1.mp3",
            "Low Tide (Original Mix)",
        ),
    ] {
        assert_eq!(hunch(path).title(), Some(wanted), "{path}");
    }

    for (path, wanted) in [
        ("Mara Quill/Harbor Lights/03 - Low-Tide.mp3", "Low-Tide"),
        (
            "Mara Quill/Harbor Lights/03 - Night Ferry-Marlow.mp3",
            "Night Ferry-Marlow",
        ),
        (
            "Mara Quill/Harbor Lights/03 - Night Ferry (Live) - Marlow.mp3",
            "Night Ferry (Live) - Marlow",
        ),
        (
            "Mara Quill/Harbor Lights/03-mara_quill_(ft._marlow)-low_tide.mp3",
            "mara quill (ft. marlow)-low tide",
        ),
        (
            "Mara Quill/Harbor Lights/03 - Low Tide (Live)-Remix.mp3",
            "Low Tide (Live)-Remix",
        ),
        (
            "Mara Quill/Harbor Lights/03 - Low Tide [Deluxe]-Acoustic.mp3",
            "Low Tide [Deluxe]-Acoustic",
        ),
    ] {
        assert_eq!(hunch(path).title(), Some(wanted), "{path}");
    }

    let song = hunch("Mara Quill/Harbor Lights/03 - Low Tide (2017)-MARLOW.mp3");
    assert_eq!((song.title(), song.year()), (Some("Low Tide"), Some(2017)));
}
