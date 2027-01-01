//! Integration tests for cross-file context (run_with_context).
//!
//! Tests the invariance detection algorithm: the title is the text that
//! doesn't change across sibling files.

use hunch::{Confidence, Pipeline, hunch_with_context};

/// The files beside a name have the same title, whatever their numbers are.
#[test]
fn neighbors_agree_on_the_title_and_leave_the_numbers() {
    let pipeline = Pipeline::new();
    for (name, siblings, title, season, episode, year) in [
        (
            "Breaking.Bad.S05E16.720p.BluRay.x264-DEMAND.mkv",
            &[
                "Breaking.Bad.S05E14.720p.BluRay.x264-DEMAND.mkv",
                "Breaking.Bad.S05E15.720p.BluRay.x264-DEMAND.mkv",
            ][..],
            "Breaking Bad",
            Some(5),
            Some(16),
            None,
        ),
        // One file beside it is enough.
        (
            "Show.S01E03.720p.mkv",
            &["Show.S01E01.720p.mkv"],
            "Show",
            Some(1),
            Some(3),
            None,
        ),
        (
            "Other.Show.S02E05.1080p.mkv",
            &["Other.Show.S02E06.1080p.mkv"],
            "Other Show",
            Some(2),
            Some(5),
            None,
        ),
        (
            "(BD)十二国記 第13話「月の影 影の海　終章」(1440x1080 x264-10bpp flac).mkv",
            &[
                "(BD)十二国記 第01話「月の影 影の海　一章」(1440x1080 x264-10bpp flac).mkv",
                "(BD)十二国記 第02話「月の影 影の海　二章」(1440x1080 x264-10bpp flac).mkv",
            ],
            "十二国記",
            None,
            Some(13),
            None,
        ),
        // Alone it is `Dark Harbor Low Tide`.
        (
            "Dark.Harbor.Low.Tide.720p.mkv",
            &["Dark.Harbor.Reef.720p.mkv"],
            "Dark Harbor",
            None,
            None,
            None,
        ),
        // The same year in all files, but behind the title
        (
            "1917.2019.1080p.BluRay.mkv",
            &["1917.2019.720p.BluRay.mkv"],
            "1917",
            None,
            None,
            Some(2019),
        ),
        (
            "Show.2024.03.720p.mkv",
            &["Show.2024.04.720p.mkv", "Show.2024.05.720p.mkv"],
            "Show",
            None,
            Some(3),
            Some(2024),
        ),
        // Another year in each file
        (
            "Movie.Collection.2023.1080p.mkv",
            &["Movie.Collection.2024.1080p.mkv"],
            "Movie Collection",
            None,
            None,
            Some(2023),
        ),
        (
            "2023.Dark.Harbor.1080p.mkv",
            &["2024.Dark.Harbor.1080p.mkv"],
            "Dark Harbor",
            None,
            None,
            Some(2023),
        ),
    ] {
        let r = pipeline.run_with_context(name, siblings);
        assert_eq!(r.title(), Some(title), "{name}");
        let numbers = (r.season(), r.episode(), r.year());
        assert_eq!(numbers, (season, episode, year), "{name}");
    }
}

#[test]
fn western_movie_no_siblings_fallback() {
    // Zero siblings → falls back to standard run().
    let result = hunch_with_context(
        "The.Matrix.1999.1080p.BluRay.x264-GROUP.mkv",
        &[] as &[&str],
    );
    assert_eq!(result.title(), Some("The Matrix"));
    assert_eq!(result.year(), Some(1999));
}

// ── Confidence scoring ─────────────────────────────────────────────────────

#[test]
fn confidence_high_with_anchors() {
    let result = hunch::hunch("Movie.2024.1080p.BluRay.x264-GROUP.mkv");
    assert_eq!(result.confidence(), Confidence::High);
}

#[test]
fn confidence_is_about_the_title_and_the_type() {
    use Confidence::{High, Low, Medium};
    for (name, confidence) in [
        // What the name is stands in it.
        ("Night Ferry (2017).mkv", High),
        ("Dark Harbor - S01E05 - Low Tide.mkv", High),
        (
            "Night Ferry aka Nachtfähre (2017) {imdb-tt0133093}.mkv",
            High,
        ),
        ("Bến Phà Đêm (2017).mkv", High),
        // Tags only say where the title ends.
        ("Night.Ferry.1080p.BluRay.x264.mkv", Medium),
        ("Dark Harbor E05.mkv", Medium),
        ("Dark.Harbor.S01.1080p.BluRay.x264.mkv", Medium),
        ("Late Desk 2024-03-15 720p.mkv", Medium),
        ("Night Ferry 13 1080p BluRay x264.mkv", Medium),
        ("Night Ferry (Nachtfähre) (2017).mkv", Medium),
        (
            "Night.Ferry.AKA.Nachtfahre.2017.1080p.BluRay.x264.mkv",
            Medium,
        ),
        ("Night Ferry Ω (2017).mkv", High),
        ("Night Ferry.mkv", Low),
        ("X (2017).mkv", Low),
        ("x.mkv", Low),
        ("SomeShow.720p.mkv", Medium),
        // 501 can be season 5, episode 1, or a number of its own.
        ("Movie.Title.501.720p.BluRay.x264-GROUP.mkv", Medium),
        // Photos and recordings have a date, too.
        ("IMG_20240315_101112.mp4", Low),
        // `Film` is hardly the title, unless something says more.
        ("Film 1994-03-12 Low Tide 1080p.mkv", Low),
        ("OVA 1994-03-12 Low Tide 1080p.mkv", Low),
        ("Film (2017) 1080p.mkv", High),
        ("Film 2017-03-12 {tmdb-228161}.mkv", High),
        ("Film S01E05 2017-03-12 1080p.mkv", High),
        // Two titles in one, whatever else is known
        ("暗い港 Dark Harbor S01E05 1080p.mkv", Low),
        ("Night Ferry - The Return (2017).mkv", Low),
    ] {
        assert_eq!(hunch::hunch(name).confidence(), confidence, "{name}");
    }
}

#[test]
fn files_that_share_a_folder_word_do_not_agree_on_a_title() {
    let read = |files: [&str; 2]| {
        let batch = Pipeline::new().run_batch(&files, None);
        batch
            .iter()
            .map(|result| (result.title().unwrap().to_string(), result.confidence()))
            .collect::<Vec<_>>()
    };
    let films = read([
        "Film 1994-03-12 Low Tide 1080p.mkv",
        "Film 1995-07-15 High Water 1080p.mkv",
    ]);
    assert_eq!(films, vec![("Film".to_string(), Confidence::Low); 2]);
    let shows = read([
        "Late Desk 2017-03-12 Mara Quill 1080p.mkv",
        "Late Desk 2017-03-13 Ada Marlow 1080p.mkv",
    ]);
    assert_eq!(shows, vec![("Late Desk".to_string(), Confidence::High); 2]);
}

#[test]
fn confidence_high_with_cross_file() {
    let target = "Show.S01E03.720p.mkv";
    let siblings = &["Show.S01E01.720p.mkv", "Show.S01E02.720p.mkv"];
    let result = hunch_with_context(target, siblings);
    assert_eq!(result.confidence(), Confidence::High);
}

#[test]
fn tags_that_all_files_share_stay_tags() {
    let r = hunch_with_context(
        "Show.S01E03.720p.BluRay.x264-GROUP.mkv",
        &[
            "Show.S01E01.720p.BluRay.x264-GROUP.mkv",
            "Show.S01E02.720p.BluRay.x264-GROUP.mkv",
        ],
    );
    let expected = serde_json::json!({
        "title": "Show",
        "season": 1,
        "episode": 3,
        "screen_size": "720p",
        "source": "Blu-ray",
        "video_codec": "H.264",
        "release_group": "GROUP",
        "container": "mkv",
        "mimetype": "video/x-matroska",
        "type": "episode",
    });
    assert_eq!(serde_json::json!(r.to_flat_map()), expected);
}

#[test]
fn dvd_segments_keep_the_film_title_and_year_without_a_menu() {
    let files = [1, 2, 3].map(|n| format!("Night Ferry (2017) PAL DVD5/VIDEO_TS/VTS_01_{n}.VOB"));
    let batch = Pipeline::new().run_batch(&files, None);
    assert_eq!(batch.len(), files.len());
    for (file, result) in files.iter().zip(batch) {
        assert!(result.is_movie(), "{file}");
        assert_eq!(result.title(), Some("Night Ferry"), "{file}");
        assert_eq!(result.year(), Some(2017), "{file}");
        assert_eq!(result.episode(), None, "{file}");
    }
}

#[test]
fn dvd_segments_keep_only_the_episode_from_the_folder() {
    let files = [1, 2].map(|n| format!("Dark Harbor S01E07 NL Subs/VIDEO_TS/VTS_01_{n}.VOB"));
    let batch = Pipeline::new().run_batch(&files, None);
    assert_eq!(batch.len(), files.len());
    for (file, result) in files.iter().zip(batch) {
        assert!(result.is_episode(), "{file}");
        assert_eq!(result.season(), Some(1), "{file}");
        assert_eq!(result.all(hunch::Property::Episode), ["7"], "{file}");
    }
}

#[test]
fn numbered_mkv_and_vob_files_in_a_season_folder_keep_their_episodes() {
    for names in [
        ["01.mkv", "02.mkv"],
        ["Dark Harbor 01.VOB", "Dark Harbor 02.VOB"],
    ] {
        let files = names.map(|name| format!("Dark Harbor/Season 1/{name}"));
        let batch = Pipeline::new().run_batch(&files, None);
        assert_eq!(batch.len(), files.len());
        for ((file, result), episode) in files.iter().zip(batch).zip(["1", "2"]) {
            assert!(result.is_episode(), "{file}");
            assert_eq!(result.all(hunch::Property::Episode), [episode], "{file}");
        }
    }
}

// -- Bare episode injection --

#[test]
fn bare_episode_injected_sequential() {
    // "03", "04", "05" are unclaimed sequential numbers → inject Episode.
    let r = hunch_with_context(
        "Show.Name.03.720p.mkv",
        &["Show.Name.04.720p.mkv", "Show.Name.05.720p.mkv"],
    );
    assert_eq!(r.title(), Some("Show Name"));
    assert_eq!(
        r.episode(),
        Some(3),
        "sequential bare number should be injected as episode"
    );
}

#[test]
fn bare_episode_three_digit_absolute() {
    // 501, 502, 503 → sequential → inject Episode.
    let r = hunch_with_context(
        "Naruto.Shippuden.501.720p.mkv",
        &[
            "Naruto.Shippuden.502.720p.mkv",
            "Naruto.Shippuden.503.720p.mkv",
        ],
    );
    assert_eq!(
        r.episode(),
        Some(501),
        "3-digit sequential should be injected as episode"
    );
}

fn padded_episodes(numbers: &[i32]) {
    let files: Vec<_> = numbers
        .iter()
        .map(|n| format!("Dark Harbor/Dark Harbor (1989) {n:03} BD.mkv"))
        .collect();
    let results = Pipeline::new().run_batch(&files, None);
    assert_eq!(results.len(), numbers.len());
    for (number, result) in numbers.iter().zip(&results) {
        assert_eq!(result.season(), None, "{number}");
        assert_eq!(result.episode(), Some(*number), "{number}");
        assert_eq!(result.title(), Some("Dark Harbor"), "{number}");
        assert_eq!(result.year(), Some(1989), "{number}");
        assert_eq!(
            result.media_type(),
            Some(hunch::MediaType::Episode),
            "{number}"
        );
    }
}

#[test]
fn padded_episodes_with_gaps() {
    padded_episodes(&[98, 99, 101]);
    padded_episodes(&[101, 98, 99]);
    padded_episodes(&[99, 100, 101]);
    let result = hunch_with_context(
        "Dark Harbor/Dark Harbor (1989) 101 BD.mkv",
        &[
            "Dark Harbor (1989) 099 BD.mkv",
            "Dark Harbor (1989) 098 BD.mkv",
        ],
    );
    assert_eq!((result.season(), result.episode()), (None, Some(101)));
    // Underscores can separate release tags, too, without a film year.
    let files = [98, 101, 158].map(|n| format!("Dark_Harbor_{n:03}_BD.mkv"));
    let results = Pipeline::new().run_batch(&files, None);
    for (result, number) in results.iter().zip([98, 101, 158]) {
        assert_eq!((result.season(), result.episode()), (None, Some(number)));
    }
    // A trailer does not count towards the numbering evidence.
    let files = [
        "Dark Harbor/Dark Harbor (1989) 098 BD.mkv",
        "Dark Harbor/Dark Harbor (1989) 101 BD.mkv",
        "Dark Harbor/Dark Harbor-trailer.mkv",
    ];
    let pipeline = Pipeline::new();
    let batch = pipeline.run_batch(&files, None);
    assert_eq!((batch[1].season(), batch[1].episode()), (None, Some(101)));
    assert_eq!(batch[2].media_type(), Some(hunch::MediaType::Extra));
    assert_eq!(batch[2].episode(), None);
    for (i, result) in batch.iter().enumerate() {
        let siblings: Vec<_> = files
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .map(|(_, file)| *file)
            .collect();
        let single = pipeline.run_with_context(files[i], &siblings);
        assert_eq!(single.to_flat_map(), result.to_flat_map());
        assert_eq!(single.confidence(), result.confidence());
    }
}

#[test]
fn padded_episodes_include_codec_like_numbers() {
    padded_episodes(&(1..=127).collect::<Vec<_>>());
    padded_episodes(&(1..=128).collect::<Vec<_>>());
    let mut missing: Vec<_> = (1..=158).filter(|n| ![7, 55, 121].contains(n)).collect();
    padded_episodes(&missing);
    missing.reverse();
    padded_episodes(&missing);
    padded_episodes(&[98, 101, 128, 264, 265, 267]);
}

#[test]
fn padded_episodes_do_not_override_season_numbers() {
    let files = [101, 102, 201, 202].map(|n| format!("Dark Harbor/Dark Harbor (1989) {n} BD.mkv"));
    for (result, (season, episode)) in
        Pipeline::new()
            .run_batch(&files, None)
            .iter()
            .zip([(1, 1), (1, 2), (2, 1), (2, 2)])
    {
        assert_eq!(
            (result.season(), result.episode()),
            (Some(season), Some(episode))
        );
    }
}

#[test]
fn padded_episodes_require_the_same_numbering_slot() {
    let pipeline = Pipeline::new();
    let target = "Dark Harbor/Dark Harbor (1989) 101 BD.mkv";
    for sibling in [
        "Dark Harbor/Dark Harbor (1989) 98 BD.mkv",
        "Dark Harbor/Night Ferry (1989) 098 BD.mkv",
        "Dark Harbor/Dark Harbor (1990) 098 BD.mkv",
        "Dark Harbor/Dark Harbor S01E05 098 BD.mkv",
    ] {
        let result = pipeline.run_with_context(target, &[sibling]);
        assert_eq!(
            (result.season(), result.episode()),
            (Some(1), Some(1)),
            "{sibling}"
        );
    }
    let explicit = pipeline.run_batch(
        &[
            "Dark Harbor S01E05 098 BD.mkv",
            "Dark Harbor S02E03 101 BD.mkv",
        ],
        None,
    );
    assert_eq!(
        (explicit[0].season(), explicit[0].episode()),
        (Some(1), Some(5))
    );
    assert_eq!(
        (explicit[1].season(), explicit[1].episode()),
        (Some(2), Some(3))
    );
    for files in [
        [
            "Dark Harbor (1989) 098 min BD.mkv",
            "Dark Harbor (1989) 101 min BD.mkv",
        ],
        [
            "Dark Harbor 098 (1989) BD.mkv",
            "Dark Harbor 101 (1989) BD.mkv",
        ],
        [
            "Dark Harbor (1989) x098 BD.mkv",
            "Dark Harbor (1989) x101 BD.mkv",
        ],
        [
            "Dark Harbor (1989) AAC 098 kbps.mkv",
            "Dark Harbor (1989) AAC 101 kbps.mkv",
        ],
        [
            "Dark Harbor (1989) AES-098 BD.mkv",
            "Dark Harbor (1989) AES-101 BD.mkv",
        ],
        [
            "Dark_Harbor_(1989)_098_BD.mkv",
            "Dark_Harbor_(1989)_101_BD.mkv",
        ],
        [
            "Dark Harbor (1989) 098_Spain.mkv",
            "Dark Harbor (1989) 101_Spain.mkv",
        ],
    ] {
        for result in pipeline.run_batch(&files, None) {
            assert_eq!(result.episode(), None, "{files:?}");
            assert_eq!(
                result.media_type(),
                Some(hunch::MediaType::Movie),
                "{files:?}"
            );
        }
    }
    let mixed = pipeline.run_batch(
        &[
            "Dark Harbor (1989) 098 BD.mkv",
            "Dark Harbor (1989) 101_Spain.mkv",
        ],
        None,
    );
    assert_eq!(mixed[0].episode(), Some(98));
    assert_eq!(mixed[1].episode(), None);
    assert_eq!(mixed[1].media_type(), Some(hunch::MediaType::Movie));
}

#[test]
fn padded_episodes_do_not_read_date_suffixes_or_unattached_text() {
    let pipeline = Pipeline::new();
    for target in [
        "Dark Harbor (1989) 101-03 BD.mkv",
        "Dark Harbor (1989) 101_03 BD.mkv",
        "Dark Harbor (1989) 101's story BD.mkv",
    ] {
        let files = ["Dark Harbor (1989) 098 BD.mkv", target];
        let results = pipeline.run_batch(&files, None);
        assert_eq!(results[0].episode(), Some(98));
        assert_eq!(results[1].episode(), None, "{target}");
        assert_eq!(results[1].season(), None, "{target}");
        assert_eq!(results[1].episode_title(), None, "{target}");
        assert_eq!(
            results[1].media_type(),
            Some(hunch::MediaType::Movie),
            "{target}"
        );
    }
}

#[test]
fn padded_episodes_do_not_add_a_second_context_episode() {
    let results = Pipeline::new().run_batch(
        &[
            "Dark Harbor (1989) 098 600 BD.mkv",
            "Dark Harbor (1989) 101 601 BD.mkv",
        ],
        None,
    );
    assert_eq!(results[0].all(hunch::Property::Episode), ["600"]);
    assert_eq!(results[1].all(hunch::Property::Episode), ["601"]);
}

#[test]
fn a_shared_number_is_read_as_it_is_alone() {
    // The file beside it has the same number, which says nothing about it.
    for name in ["Show.42.720p.mkv", "Show.4.720p.mkv"] {
        let r = hunch_with_context(name, &[name.replace("720p", "1080p")]);
        assert_eq!(r.episode(), hunch::hunch(name).episode(), "{name}");
    }
}

#[test]
fn context_episode_gets_high_confidence() {
    // With siblings providing sequential evidence, confidence should be High.
    let r = hunch_with_context(
        "Show.03.720p.BluRay.mkv",
        &["Show.04.720p.BluRay.mkv", "Show.05.720p.BluRay.mkv"],
    );
    assert_eq!(r.confidence(), Confidence::High);
}

/// Only numbers that follow each other show that a number is an episode's.
#[test]
fn numbers_with_gaps_are_read_as_they_are_alone() {
    for (name, siblings, title, season, episode) in [
        ("Show.03.720p.mkv", &[][..], "Show", None, Some(3)),
        (
            "Show.03.720p.mkv",
            &["Show.17.720p.mkv"],
            "Show",
            None,
            Some(3),
        ),
        // Beside 206 it would be episode 205.
        (
            "Dark.Harbor.205.720p.mkv",
            &["Dark.Harbor.217.720p.mkv"],
            "Dark Harbor",
            Some(2),
            Some(5),
        ),
        (
            "films/Night Ferry 2 (2012).mkv",
            &["films/Night Ferry 5 (2017).mkv"],
            "Night Ferry 2",
            None,
            None,
        ),
    ] {
        let r = hunch_with_context(name, siblings);
        let read = (r.title(), r.season(), r.episode());
        assert_eq!(read, (Some(title), season, episode), "{name}, {siblings:?}");
    }
}

// ── P1: Cross-feature interaction tests ────────────────────────────────

#[test]
fn cjk_episode_with_path_context() {
    // CJK episode marker + tv/ path context → should detect both.
    let r = hunch::hunch("tv/Japanese/\u{5341}\u{4e8c}\u{56fd}\u{8a18}/\u{7b2c}13\u{8a71}.mkv");
    assert_eq!(r.episode(), Some(13));
    assert_eq!(r.media_type(), Some(hunch::MediaType::Episode));
}

#[test]
fn invariance_with_cjk_siblings() {
    // Cross-file invariance + CJK → should boost confidence.
    let r = hunch_with_context(
        "tv/\u{5341}\u{4e8c}\u{56fd}\u{8a18} \u{7b2c}03\u{8a71}.mkv",
        &[
            "tv/\u{5341}\u{4e8c}\u{56fd}\u{8a18} \u{7b2c}01\u{8a71}.mkv",
            "tv/\u{5341}\u{4e8c}\u{56fd}\u{8a18} \u{7b2c}02\u{8a71}.mkv",
        ],
    );
    assert_eq!(r.media_type(), Some(hunch::MediaType::Episode));
    assert_eq!(r.confidence(), Confidence::High);
}

#[test]
fn empty_input_with_context_no_panic() {
    // Edge case: empty target with siblings should not panic.
    let r = hunch_with_context("", &["sibling.mkv"]);
    let _ = r.title(); // Just verify no panic.
}

#[test]
fn extension_only_with_context_no_panic() {
    let r = hunch_with_context(".mkv", &["sibling.mkv"]);
    let _ = r.title();
}

#[test]
fn inherited_title_does_not_raise_confidence() {
    // A parent folder's title is a guess about this file, unlike a title that
    // the sibling files agree on.
    let siblings: [&str; 0] = [];
    let r = Pipeline::new().run_with_context_and_fallback(
        "Movies/Misc/clip.mkv",
        &siblings,
        Some("Zulu"),
    );
    assert_eq!(r.title(), Some("Zulu"));
    assert_eq!(r.confidence(), Confidence::Low);
}

/// The year of a show is the same in every file of its folder, so sharing it
/// says nothing about the title.
#[test]
fn a_year_shared_by_all_episodes_is_still_the_year() {
    let pipeline = Pipeline::new();
    for (pattern, title) in [
        ("Some Show (2008) - S01E0{}.mkv", "Some Show"),
        ("Some Show (2008) - S01E0{} - Pilot.mkv", "Some Show"),
        ("Some.Show.2008.S01E0{}.720p.mkv", "Some Show"),
        (
            "tv/Some Show (2008)/Season 01/Some Show (2008) - S01E0{}.mkv",
            "Some Show",
        ),
        ("[Group] Some Show (2008) - 0{} [1080p].mkv", "Some Show"),
    ] {
        let files: Vec<String> = (1..=3)
            .map(|n| pattern.replace("{}", &n.to_string()))
            .collect();
        for (file, r) in files.iter().zip(pipeline.run_batch(&files, None)) {
            assert_eq!(r.year(), Some(2008), "{file}");
            assert_eq!(r.title(), Some(title), "{file}");
            assert!(
                r.all(hunch::Property::AlternativeTitle).is_empty(),
                "{file}"
            );
        }
    }
}

#[test]
fn a_shared_year_that_opens_the_name_is_the_title() {
    let films = [
        "2001.A.Space.Odyssey.1080p.mkv",
        "2001.A.Space.Odyssey.720p.mkv",
    ];
    for r in Pipeline::new().run_batch(&films, None) {
        assert_eq!(r.title(), Some("2001 A Space Odyssey"));
        assert_eq!(r.year(), None);
    }
    // Nothing has to be between them.
    let versions = ["2001夜船の旅.1080p.mkv", "2001夜船の旅.720p.mkv"];
    for r in Pipeline::new().run_batch(&versions, None) {
        assert_eq!(r.title(), Some("2001夜船の旅"));
    }
    // Here it is in the middle of the title.
    let parts = [
        "夜船2000 The Harbor Master (1999)-cd1.avi",
        "夜船2000 The Harbor Master (1999)-cd2.avi",
    ];
    for r in Pipeline::new().run_batch(&parts, None) {
        assert_eq!(r.title(), Some("夜船2000 The Harbor Master"));
        assert_eq!(r.year(), Some(1999));
    }
}

/// `1936.S02E05` is a show named after a year, but these are films from a year.
#[test]
fn a_year_before_a_bare_number_is_the_year() {
    let films = [
        "Films/1957/1957 - 12 Angry Men.mkv",
        "Films/1957/1957 - Night Ferry.mkv",
    ];
    for r in Pipeline::new().run_batch(&films, None) {
        assert_eq!(r.year(), Some(1957));
    }
    for name in [
        "1957 - 12 Angry Men (1080p BluRay x264).mkv",
        "2006 - 300.mkv",
    ] {
        assert!(hunch::hunch(name).year().is_some(), "{name}");
    }
}

/// What a film shares with its trailer or subtitles isn't its title, if the
/// folder says what the title is.
#[test]
fn a_number_in_a_film_title_stays_beside_other_files() {
    let film = "Room 237 (2012)/Room 237.mkv";
    for sibling in [
        "Room 237 (2012)/Room 237-trailer.mkv",
        "Room 237 (2012)/Room 237.en.srt",
        "Room 237 (2012)/Room 237 Making Of.mkv",
    ] {
        let result = hunch::hunch_with_context(film, &[sibling]);
        assert_eq!(result.title(), Some("Room 237"), "beside {sibling}");
        assert!(result.is_movie(), "beside {sibling}");
        assert_eq!(result.episode(), None, "beside {sibling}");
    }
}

/// Two films whose names differ only in the number behind the title keep
/// that number, as each name read alone does. A zero-padded number is still
/// read as an episode number.
#[test]
fn a_number_behind_a_film_title_is_part_of_it_beside_its_sibling() {
    let pipeline = Pipeline::new();
    for (files, titles) in [
        (
            ["Movies/Room 18.mkv", "Movies/Room 45.mkv"],
            ["Room 18", "Room 45"],
        ),
        (
            ["Movies/Night Ferry.mkv", "Movies/Night Ferry 2.mkv"],
            ["Night Ferry", "Night Ferry 2"],
        ),
    ] {
        let results = pipeline.run_batch(&files, None);
        for (result, title) in results.iter().zip(titles) {
            assert_eq!(result.title(), Some(title), "{files:?}");
        }
    }
    let results = pipeline.run_batch(
        &[
            "Dark Harbor/Dark Harbor 05.mkv",
            "Dark Harbor/Dark Harbor 06.mkv",
        ],
        None,
    );
    assert_eq!(results[0].title(), Some("Dark Harbor"));
    assert_eq!(results[0].episode(), Some(5));
    assert_eq!(results[1].episode(), Some(6));
    let results = pipeline.run_batch(
        &[
            "Dark Harbor/Dark Harbor 03.mkv",
            "Dark Harbor/Dark Harbor 17.mkv",
        ],
        None,
    );
    assert_eq!(results[0].title(), Some("Dark Harbor"));
    assert_eq!(results[0].episode(), Some(3));
    assert_eq!(results[1].title(), Some("Dark Harbor"));
    assert_eq!(results[1].episode(), Some(17));
    let result = hunch::hunch_with_context("Movies/Room 18.mkv", &["Movies/Room 45.mkv"]);
    assert_eq!(result.title(), Some("Room 18"));
    let result = hunch::hunch_with_context("Movies/Room 45.mkv", &["Movies/Room 18.mkv"]);
    assert_eq!(result.title(), Some("Room 45"));
    // A year or a size behind the title is not a number to read as part of it.
    let results = pipeline.run_batch(
        &[
            "Proof/dark.harbor.2016.720p.mkv",
            "Proof/dark.harbor.2016.720p.idx",
        ],
        None,
    );
    assert_eq!(results[0].title(), Some("dark harbor"));
}

/// Title, type and episode of each file of a folder.
fn read_folder(files: &[&str]) -> Vec<(String, String, Option<i32>)> {
    let pipeline = hunch::Pipeline::new();
    let read = pipeline.run_batch(files, None);
    let text = |r: &hunch::HunchResult, key| {
        let value = r.to_flat_map().get(key).cloned().unwrap_or_default();
        value.as_str().unwrap_or_default().to_string()
    };
    read.iter()
        .map(|r| (text(r, "title"), text(r, "type"), r.episode()))
        .collect()
}

/// A trailer or a sample has no number. That doesn't make films of the episodes beside it.
#[test]
fn episodes_stay_episodes_beside_an_extra() {
    for extra in [
        "Dark Harbor-trailer.mkv",
        "Dark Harbor - Trailer.mkv",
        "trailer.mkv",
        "sample.mkv",
        "On the Set-featurette.mkv",
    ] {
        for names in [
            ["Dark Harbor 05", "Dark Harbor 06", "Dark Harbor 07"],
            [
                "Dark.Harbor.05.1080p",
                "Dark.Harbor.06.1080p",
                "Dark.Harbor.07.1080p",
            ],
            [
                "Dark Harbor 05 - Low Tide",
                "Dark Harbor 06 - Reef",
                "Dark Harbor 07 - Fog",
            ],
            [
                "Dark Harbor (2017) 05",
                "Dark Harbor (2017) 06",
                "Dark Harbor (2017) 07",
            ],
        ] {
            let names = names.map(|name| format!("{name}.mkv"));
            let paths = names.each_ref().map(|name| format!("Dark Harbor/{name}"));
            let extra_path = format!("Dark Harbor/{extra}");
            let read = read_folder(&[&paths[0], &paths[1], &paths[2], &extra_path]);
            let episode = |n| ("Dark Harbor".to_string(), "episode".to_string(), Some(n));
            assert_eq!(
                read[..3],
                [episode(5), episode(6), episode(7)],
                "{names:?}, {extra}"
            );
            assert_eq!(read[3].1, "extra", "{extra}");

            // `hunch --context` gives the siblings without their folder.
            let siblings = [names[1].as_str(), names[2].as_str(), extra];
            let first = hunch::hunch_with_context(&paths[0], &siblings);
            assert_eq!(first.episode(), Some(5), "{names:?}, {extra}");
            assert_eq!(first.title(), Some("Dark Harbor"), "{names:?}, {extra}");
        }
    }
}

/// The episodes are read the same with and without a sample, and as surely.
#[test]
fn a_sample_changes_nothing_for_the_episodes_beside_it() {
    let pipeline = hunch::Pipeline::new();
    for name in ["Dark Harbor 0", "Dark Harbor E0"] {
        let episodes = [5, 6, 7].map(|n| format!("Dark Harbor/{name}{n}.mkv"));
        let alone = pipeline.run_batch(&episodes, None);
        for sample in ["sample.mkv", "Dark Harbor sample.mkv"] {
            let sample = format!("Dark Harbor/{sample}");
            let files = [&episodes[..], &[sample]].concat();
            let beside = pipeline.run_batch(&files, None);
            for (alone, beside) in alone.iter().zip(&beside) {
                assert_eq!(alone.title(), Some("Dark Harbor"), "{files:?}");
                assert!(alone.is_episode(), "{files:?}");
                assert_eq!(alone.to_flat_map(), beside.to_flat_map(), "{files:?}");
                assert_eq!(alone.confidence(), beside.confidence(), "{files:?}");
            }
        }
    }
}

#[test]
fn films_stay_films_beside_an_extra() {
    for (folder, titles, files) in [
        (
            "Night Ferry (2012)",
            &["Night Ferry"][..],
            &["Night Ferry"][..],
        ),
        ("Room 237 (2012)", &["Room 237"], &["Room 237"]),
        ("films", &["Room 18", "Room 19"], &["Room 18", "Room 19"]),
        ("films", &["Room 18", "Room 45"], &["Room 18", "Room 45"]),
        ("films", &["Room 9", "Room 10"], &["Room 9", "Room 10"]),
        (
            "films",
            &["The 12 Tides", "The 13 Buoys"],
            &["The 12 Tides", "The 13 Buoys"],
        ),
        ("films", &["Room 08", "Room 15"], &["Room 08", "Room 15"]),
        (
            "films",
            &["Night Ferry 01", "Night Ferry 02"],
            &["Night Ferry 01 (2010)", "Night Ferry 02 (2012)"],
        ),
    ] {
        let trailer = match files {
            [film] => format!("{film}-trailer"),
            _ => "Low Tide-trailer".to_string(),
        };
        for extra in [trailer.as_str(), "sample"] {
            let names = files.iter().chain([&extra]);
            let paths: Vec<_> = names.map(|f| format!("{folder}/{f}.mkv")).collect();
            let read = read_folder(&paths.iter().map(String::as_str).collect::<Vec<_>>());
            for (film, title) in read.iter().zip(titles) {
                let expected = (title.to_string(), "movie".to_string(), None);
                assert_eq!(*film, expected, "{paths:?}");
            }
        }
    }
}

#[test]
fn numbered_films_keep_their_titles_and_years() {
    let first = ("Night Ferry (2010)", "Night Ferry", 2010);
    let second = ("Night Ferry 2 (2012)", "Night Ferry 2", 2012);
    let third = ("Night Ferry 3 (2014)", "Night Ferry 3", 2014);
    let pipeline = Pipeline::new();
    for films in [
        &[second, third][..],
        &[
            (
                "Night.Ferry.2.2012.1080p.BluRay.x264-GRP",
                "Night Ferry 2",
                2012,
            ),
            (
                "Night.Ferry.3.2014.1080p.BluRay.x264-GRP",
                "Night Ferry 3",
                2014,
            ),
        ],
        &[
            ("Night Ferry Part 2 (2012)", "Night Ferry Part 2", 2012),
            ("Night Ferry Part 3 (2014)", "Night Ferry Part 3", 2014),
        ],
        &[first, second, third],
        &[second, ("Night Ferry 5 (2017)", "Night Ferry 5", 2017)],
    ] {
        let paths: Vec<_> = films
            .iter()
            .map(|(name, ..)| format!("Movies/{name}.mkv"))
            .collect();
        let batch = pipeline.run_batch(&paths, None);
        assert_eq!(batch.len(), films.len());
        for (&(name, title, year), film) in films.iter().zip(batch) {
            assert!(film.is_movie(), "{name}");
            assert_eq!(film.episode(), None, "{name}");
            assert_eq!(film.title(), Some(title), "{name}");
            assert_eq!(film.year(), Some(year), "{name}");
        }
    }
}

#[test]
fn subtitles_do_not_turn_numbered_films_into_episodes() {
    let files = [
        "Movies/Night Ferry 2 (2012).mkv",
        "Movies/Night Ferry 2 (2012).srt",
        "Movies/Night Ferry 3 (2014).mkv",
    ];
    let batch = Pipeline::new().run_batch(&files, None);
    assert_eq!(batch.len(), files.len());
    for (film, (title, year)) in batch.iter().zip([
        ("Night Ferry 2", 2012),
        ("Night Ferry 2", 2012),
        ("Night Ferry 3", 2014),
    ]) {
        assert!(film.is_movie());
        assert_eq!(film.episode(), None);
        assert_eq!(film.title(), Some(title));
        assert_eq!(film.year(), Some(year));
    }
}

#[test]
fn subtitle_tracks_in_a_film_folder_are_not_episodes() {
    let files = [
        "Night.Ferry.2017.1080p.WEBRip.x264-ABC/Subs/2_English.srt",
        "Night.Ferry.2017.1080p.WEBRip.x264-ABC/Subs/3_English.srt",
        "Night.Ferry.2017.1080p.WEBRip.x264-ABC/Subs/4_Spanish.srt",
    ];
    for film in Pipeline::new().run_batch(&files, None) {
        assert_eq!(film.episode(), None);
        assert!(film.is_movie());
        assert_eq!(film.title(), Some("Night Ferry"));
        assert_eq!(film.year(), Some(2017));
    }
}

#[test]
fn subtitle_tracks_in_an_episode_folder_keep_only_that_episode() {
    let files = [
        "Dark.Harbor.S01/Subs/Dark.Harbor.S01E05.1080p.WEB-ABC/2_English.srt",
        "Dark.Harbor.S01/Subs/Dark.Harbor.S01E05.1080p.WEB-ABC/3_Spanish.srt",
    ];
    for episode in Pipeline::new().run_batch(&files, None) {
        assert_eq!(episode.all(hunch::Property::Episode), ["5"]);
        assert_eq!(episode.season(), Some(1));
    }
}

#[test]
fn subtitle_tracks_in_a_season_folder_still_count_episodes() {
    let pipeline = Pipeline::new();
    for names in [
        ["Subs/01_English.srt", "Subs/02_English.srt"],
        ["Subs/01.srt", "Subs/02.srt"],
        ["Subs/01 - Low Tide.srt", "Subs/02 - High Water.srt"],
        ["01.en.srt", "02.en.srt"],
    ] {
        let files = names.map(|name| format!("Dark Harbor/Season 1/{name}"));
        for (result, n) in pipeline.run_batch(&files, None).iter().zip([1, 2]) {
            assert_eq!(result.episode(), Some(n), "{files:?}");
        }
    }
}

#[test]
fn subtitles_do_not_hide_a_year_shared_by_different_episodes() {
    let files = [
        "Dark Harbor/Dark Harbor 05 (2017).mkv",
        "Dark Harbor/Dark Harbor 05 (2017).srt",
        "Dark Harbor/Dark Harbor 06 (2017).mkv",
    ];
    let batch = Pipeline::new().run_batch(&files, None);
    assert_eq!(batch.len(), files.len());
    for (episode, n) in batch.iter().zip([5, 5, 6]) {
        assert!(episode.is_episode());
        assert_eq!(episode.title(), Some("Dark Harbor"));
        assert_eq!(episode.episode(), Some(n));
    }
}

#[test]
fn episode_numbers_with_a_shared_or_separate_year() {
    let pipeline = Pipeline::new();
    for names in [
        &["Dark Harbor (2017) 05", "Dark Harbor (2017) 06"][..],
        &["Dark Harbor 05 (2017)", "Dark Harbor 06 (2017)"],
        &["Dark Harbor 05 (2017)", "Dark Harbor 06"],
        &[
            "Dark Harbor 05 - Low Tide (2017)",
            "Dark Harbor 06 - Fog (2018)",
        ],
        &[
            "Dark Harbor 05 (2017)",
            "Dark Harbor 06 (2017)",
            "Dark Harbor 07 (2018)",
        ],
    ] {
        let paths: Vec<_> = names
            .iter()
            .map(|name| format!("Dark Harbor/{name}.mkv"))
            .collect();
        let batch = pipeline.run_batch(&paths, None);
        assert_eq!(batch.len(), names.len());
        for (episode, n) in batch.iter().zip(5..) {
            assert!(episode.is_episode(), "{names:?}");
            assert_eq!(episode.title(), Some("Dark Harbor"), "{names:?}");
            assert_eq!(episode.episode(), Some(n), "{names:?}");
        }
    }
}

/// `Trailer.Night.mkv` is a film, no trailer of the numbered ones beside it.
#[test]
fn a_title_that_starts_with_trailer_is_no_extra() {
    let files = [
        "films/Room 08.mkv",
        "films/Room 09.mkv",
        "films/Trailer.Night.mkv",
    ];
    for (film, title) in read_folder(&files).iter().zip(["Room 08", "Room 09"]) {
        assert_eq!(*film, (title.to_string(), "movie".to_string(), None));
    }
}

/// The number of `The 05th Wave` belongs to a word.
#[test]
fn ordinals_are_no_episodes_beside_an_extra() {
    let files = [
        "films/The 05th Wave.mkv",
        "films/The 06th Day.mkv",
        "films/Low Tide-trailer.mkv",
    ];
    for film in &read_folder(&files)[..2] {
        assert_eq!((film.1.as_str(), film.2), ("movie", None));
    }
}

#[test]
fn episode_128_keeps_absolute_numbering() {
    padded_episodes(&(101..=158).collect::<Vec<_>>());
    padded_episodes(&[127, 128, 129]);
}

#[test]
fn videos_of_a_playlist_share_the_title_of_their_show() {
    // `Low Tide | Dark Harbor`: only the other files tell which one is the show.
    let names = [
        "Shows/Low Tide ｜ Dark Harbor ｜ Full Episode [dQw4w9WgXcQ].mp4",
        "Shows/The Reef ｜ Dark Harbor ｜ Full Episode [oT3xK9aLm2Z].mp4",
        "Shows/Fog ｜ Dark Harbor ｜ Full Episode [b7Rq0YpWn5E].mp4",
    ];
    let batch = hunch::Pipeline::new().run_batch(&names, None);
    for (i, name) in names.iter().enumerate() {
        assert_eq!(batch[i].title(), Some("Dark Harbor"), "{name}");
        let others: Vec<_> = names.iter().filter(|other| *other != name).collect();
        let alone = hunch::hunch_with_context(name, &others);
        assert_eq!(alone.to_flat_map(), batch[i].to_flat_map(), "{name}");
    }
}

#[test]
fn films_of_one_channel_keep_their_titles() {
    let names = [
        "Harbor Films/Night Ferry (2017) ｜ Harbor Films [dQw4w9WgXcQ].mp4",
        "Harbor Films/Low Tide (2011) ｜ Harbor Films [oT3xK9aLm2Z].mp4",
        "Harbor Films/Reef ｜ Full Movie ｜ Harbor Films [b7Rq0YpWn5E].mp4",
    ];
    let read = hunch::Pipeline::new().run_batch(&names, None);
    let titles: Vec<_> = read.iter().map(|film| film.title()).collect();
    assert_eq!(
        titles,
        [Some("Night Ferry"), Some("Low Tide"), Some("Reef")]
    );
}

#[test]
fn subtitle_flags_belong_to_each_file() {
    let files = [
        "Night Ferry (2017)/Night Ferry (2017).en.forced.srt",
        "Night Ferry (2017)/Night Ferry (2017).de.sdh.srt",
        "Night Ferry (2017)/Night Ferry (2017).en.cc.forced.srt",
        "Night Ferry (2017)/Night Ferry (2017).hi.srt",
        "Night Ferry (2017)/Night Ferry (2017).en.default.srt",
    ];
    let flags: [&[&str]; 5] = [
        &["Forced Subtitles"],
        &["Hearing Impaired"],
        &["Hearing Impaired", "Forced Subtitles"],
        &[],
        &[],
    ];
    let pipeline = Pipeline::new();
    for (i, result) in pipeline.run_batch(&files, None).iter().enumerate() {
        assert_eq!(result.other(), flags[i], "{}", files[i]);
        let siblings: Vec<_> = files[..i].iter().chain(&files[i + 1..]).copied().collect();
        let context = pipeline.run_with_context(files[i], &siblings);
        assert_eq!(context.other(), flags[i], "{}", files[i]);
    }
    let single = pipeline.run_batch(&[files[0]], Some("Night Ferry"));
    assert_eq!(single[0].other(), flags[0]);
}
