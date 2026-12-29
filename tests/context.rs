//! Integration tests for cross-file context (run_with_context).
//!
//! Tests the invariance detection algorithm: the title is the text that
//! doesn't change across sibling files.

use hunch::{Confidence, Pipeline, hunch_with_context};

// ── Western filenames ───────────────────────────────────────────────────────

#[test]
fn western_episode_series_cross_file() {
    let target = "Breaking.Bad.S05E16.720p.BluRay.x264-DEMAND.mkv";
    let siblings = &[
        "Breaking.Bad.S05E14.720p.BluRay.x264-DEMAND.mkv",
        "Breaking.Bad.S05E15.720p.BluRay.x264-DEMAND.mkv",
    ];
    let result = hunch_with_context(target, siblings);
    assert_eq!(result.title(), Some("Breaking Bad"));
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

#[test]
fn western_one_sibling() {
    // Even a single sibling should work.
    let target = "Show.S01E03.720p.mkv";
    let siblings = &["Show.S01E01.720p.mkv"];
    let result = hunch_with_context(target, siblings);
    assert_eq!(result.title(), Some("Show"));
}

// ── CJK filenames ───────────────────────────────────────────────────────────

#[test]
fn cjk_fansub_cross_file_title() {
    let target = "(BD)\u{5341}\u{4e8c}\u{56fd}\u{8a18} \u{7b2c}13\u{8a71}\u{300c}\u{6708}\u{306e}\u{5f71} \u{5f71}\u{306e}\u{6d77}\u{3000}\u{7d42}\u{7ae0}\u{300d}(1440x1080 x264-10bpp flac).mkv";
    let siblings = &[
        "(BD)\u{5341}\u{4e8c}\u{56fd}\u{8a18} \u{7b2c}01\u{8a71}\u{300c}\u{6708}\u{306e}\u{5f71} \u{5f71}\u{306e}\u{6d77}\u{3000}\u{4e00}\u{7ae0}\u{300d}(1440x1080 x264-10bpp flac).mkv",
        "(BD)\u{5341}\u{4e8c}\u{56fd}\u{8a18} \u{7b2c}02\u{8a71}\u{300c}\u{6708}\u{306e}\u{5f71} \u{5f71}\u{306e}\u{6d77}\u{3000}\u{4e8c}\u{7ae0}\u{300d}(1440x1080 x264-10bpp flac).mkv",
    ];
    let result = hunch_with_context(target, siblings);
    let title = result.title().expect("title should be detected");
    assert!(
        title.contains('\u{5341}') && title.contains('\u{56fd}'),
        "title should contain 十二国記, got: {title}"
    );
}

// ── Pipeline reuse ──────────────────────────────────────────────────────────

#[test]
fn pipeline_run_with_context_reuse() {
    let pipeline = Pipeline::new();

    let r1 = pipeline.run_with_context(
        "Show.S01E01.720p.mkv",
        &["Show.S01E02.720p.mkv", "Show.S01E03.720p.mkv"],
    );
    assert_eq!(r1.title(), Some("Show"));

    let r2 = pipeline.run_with_context(
        "Other.Show.S02E05.1080p.mkv",
        &["Other.Show.S02E06.1080p.mkv"],
    );
    assert_eq!(r2.title(), Some("Other Show"));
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
        // Photos and recordings have a date, too.
        ("IMG_20240315_101112.mp4", Low),
        // Two titles in one, whatever else is known
        ("暗い港 Dark Harbor S01E05 1080p.mkv", Low),
        ("Night Ferry - The Return (2017).mkv", Low),
    ] {
        assert_eq!(hunch::hunch(name).confidence(), confidence, "{name}");
    }
}

#[test]
fn confidence_high_with_cross_file() {
    let target = "Show.S01E03.720p.mkv";
    let siblings = &["Show.S01E01.720p.mkv", "Show.S01E02.720p.mkv"];
    let result = hunch_with_context(target, siblings);
    assert_eq!(result.confidence(), Confidence::High);
}

#[test]
fn confidence_low_minimal_input() {
    let result = hunch::hunch("x.mkv");
    assert!(result.confidence() <= Confidence::Medium);
}

#[test]
fn confidence_medium_some_anchors() {
    let result = hunch::hunch("SomeShow.720p.mkv");
    assert!(result.confidence() >= Confidence::Medium);
}

#[test]
fn cross_file_preserves_tech_properties() {
    let target = "Show.S01E03.720p.BluRay.x264-GROUP.mkv";
    let siblings = &[
        "Show.S01E01.720p.BluRay.x264-GROUP.mkv",
        "Show.S01E02.720p.BluRay.x264-GROUP.mkv",
    ];
    let result = hunch_with_context(target, siblings);
    assert_eq!(result.title(), Some("Show"));
    assert_eq!(result.season(), Some(1));
    assert_eq!(result.episode(), Some(3));
    assert_eq!(result.screen_size(), Some("720p"));
    assert_eq!(result.source(), Some("Blu-ray"));
    assert_eq!(result.video_codec(), Some("H.264"));
    assert_eq!(result.release_group(), Some("GROUP"));
    assert_eq!(result.container(), Some("mkv"));
}

// ── Phase 3: Year/Episode invariance signal tests ──────────────────────────

// -- Year-in-title suppression --

#[test]
fn invariant_year_suppressed_2001() {
    // "2001" appears in all siblings → invariant → title content, not Year.
    let r = hunch_with_context(
        "2001.A.Space.Odyssey.1080p.BluRay.mkv",
        &["2001.A.Space.Odyssey.720p.BluRay.mkv"],
    );
    let title = r.title().expect("should have title");
    assert!(
        title.contains("2001"),
        "title should contain '2001', got: {title}"
    );
    // Year should NOT be 2001 (it's title content).
    assert_ne!(
        r.year(),
        Some(2001),
        "2001 should not be extracted as year (it's part of the title)"
    );
}

#[test]
fn invariant_year_suppressed_1917() {
    // "1917" is invariant (title) + "2019" is invariant (same release year across siblings).
    let r = hunch_with_context("1917.2019.1080p.BluRay.mkv", &["1917.2019.720p.BluRay.mkv"]);
    let title = r.title().expect("should have title");
    assert!(
        title.contains("1917"),
        "title should contain '1917', got: {title}"
    );
}

#[test]
fn variant_year_preserved() {
    // Different years across siblings → variant → kept as Year.
    let r = hunch_with_context(
        "Movie.Collection.2023.1080p.mkv",
        &["Movie.Collection.2024.1080p.mkv"],
    );
    // The year should vary, so it should NOT be suppressed.
    // Note: the exact year value depends on which file we're parsing.
    assert!(
        r.year().is_some(),
        "variant year should be preserved as metadata"
    );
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

// -- SxxExx still wins when present --

#[test]
fn sxxexx_not_clobbered_by_invariance() {
    // Standard SxxExx pattern should not be overridden by invariance signals.
    let r = hunch_with_context(
        "Show.S01E03.720p.mkv",
        &["Show.S01E01.720p.mkv", "Show.S01E02.720p.mkv"],
    );
    assert_eq!(r.season(), Some(1));
    assert_eq!(r.episode(), Some(3));
    assert_eq!(r.title(), Some("Show"));
}

// ── Phase 5: Source tagging / confidence with heuristics ────────────────

#[test]
fn heuristic_decomposition_caps_confidence() {
    // "Movie.Title.501.720p.BluRay.x264-GROUP.mkv" with NO siblings →
    // digit decomposition fires (heuristic) → confidence should not be High.
    let r = hunch::hunch("Movie.Title.501.720p.BluRay.x264-GROUP.mkv");
    assert!(
        r.confidence() <= Confidence::Medium,
        "heuristic-only decomposition should cap confidence at Medium, got {:?}",
        r.confidence()
    );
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

// -- Mixed: year + episode signals --

#[test]
fn year_and_episode_both_detected() {
    // "Show.2024.03.720p.mkv" — year is invariant, episode varies.
    let r = hunch_with_context(
        "Show.2024.03.720p.mkv",
        &["Show.2024.04.720p.mkv", "Show.2024.05.720p.mkv"],
    );
    let title = r.title().expect("should have title");
    assert!(
        title.contains("Show"),
        "title should contain 'Show', got: {title}"
    );
    assert_eq!(r.episode(), Some(3), "bare episode should be injected");
}

// -- Edge: no siblings → standard fallback --

#[test]
fn no_siblings_no_invariance_signals() {
    // Zero siblings → standard run, no invariance signals.
    let r = hunch_with_context("Show.03.720p.mkv", &[] as &[&str]);
    // Without context, "03" might or might not be episode. Just verify no crash.
    assert!(r.title().is_some());
}

// -- Edge: non-sequential variant numbers not injected --

#[test]
fn non_sequential_variant_not_injected() {
    // "03" and "17" vary but aren't sequential → not injected as episode.
    let r = hunch_with_context("Show.03.720p.mkv", &["Show.17.720p.mkv"]);
    // The bare number varies but isn't sequential, so episode injection
    // should not occur. (Standard heuristics may still claim it though.)
    // Just verify the title is correct and there's no crash.
    assert_eq!(r.title(), Some("Show"));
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
