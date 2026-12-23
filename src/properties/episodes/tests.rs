use super::*;

#[test]
fn test_s01e02() {
    let m = find_matches("Show.S01E02.mkv");
    assert!(
        m.iter()
            .any(|x| x.property == Property::Season && x.value == "1")
    );
    assert!(
        m.iter()
            .any(|x| x.property == Property::Episode && x.value == "2")
    );
}

#[test]
fn test_multi_episode_e01e02() {
    let m = find_matches("Show.S01E01E02.mkv");
    assert!(
        m.iter()
            .any(|x| x.property == Property::Episode && x.value == "1")
    );
    assert!(
        m.iter()
            .any(|x| x.property == Property::Episode && x.value == "2")
    );
}

#[test]
fn test_multi_episode_e01_dash_02() {
    let m = find_matches("Show.S03E01-02.mkv");
    assert!(
        m.iter()
            .any(|x| x.property == Property::Episode && x.value == "1")
    );
    assert!(
        m.iter()
            .any(|x| x.property == Property::Episode && x.value == "2")
    );
}

#[test]
fn test_multi_episode_e01_dash_e02() {
    let m = find_matches("Show.S03E01-E02.mkv");
    assert!(
        m.iter()
            .any(|x| x.property == Property::Episode && x.value == "1")
    );
    assert!(
        m.iter()
            .any(|x| x.property == Property::Episode && x.value == "2")
    );
}

#[test]
fn test_1x03() {
    let m = find_matches("Show.1x03.mkv");
    assert!(
        m.iter()
            .any(|x| x.property == Property::Season && x.value == "1")
    );
    assert!(
        m.iter()
            .any(|x| x.property == Property::Episode && x.value == "3")
    );
}

#[test]
fn test_s03_dash_e01() {
    let m = find_matches("Parks_and_Recreation-s03-e01.mkv");
    assert!(
        m.iter()
            .any(|x| x.property == Property::Season && x.value == "3")
    );
    assert!(
        m.iter()
            .any(|x| x.property == Property::Episode && x.value == "1")
    );
}

#[test]
fn test_s06xe01() {
    let m = find_matches("The Office - S06xE01.avi");
    assert!(
        m.iter()
            .any(|x| x.property == Property::Season && x.value == "6")
    );
    assert!(
        m.iter()
            .any(|x| x.property == Property::Episode && x.value == "1")
    );
}

#[test]
fn test_episode_word() {
    let m = find_matches("Show Season 2 Episode 5");
    assert!(
        m.iter()
            .any(|x| x.property == Property::Season && x.value == "2")
    );
    assert!(
        m.iter()
            .any(|x| x.property == Property::Episode && x.value == "5")
    );
}

#[test]
fn test_standalone_ep() {
    let m = find_matches("Show.E05.mkv");
    assert!(
        m.iter()
            .any(|x| x.property == Property::Episode && x.value == "5")
    );
}

#[test]
fn test_season_dir() {
    let m = find_matches("TV/Show/Season 6/file.avi");
    assert!(
        m.iter()
            .any(|x| x.property == Property::Season && x.value == "6")
    );
}

#[test]
fn test_s01_only() {
    let m = find_matches("Show.S01Extras.mkv");
    assert!(
        m.iter()
            .any(|x| x.property == Property::Season && x.value == "1")
    );
}

#[test]
fn test_s03_dash_x01() {
    let m = find_matches("Parks_and_Recreation-s03-x01.mkv");
    assert!(
        m.iter()
            .any(|x| x.property == Property::Season && x.value == "3")
    );
    assert!(
        m.iter()
            .any(|x| x.property == Property::Episode && x.value == "1")
    );
}

#[test]
fn test_three_digit_501() {
    let m = find_matches("the.mentalist.501.hdtv.mkv");
    assert!(
        m.iter()
            .any(|x| x.property == Property::Season && x.value == "5")
    );
    assert!(
        m.iter()
            .any(|x| x.property == Property::Episode && x.value == "1")
    );
}

#[test]
fn test_three_digit_117() {
    let m = find_matches("new.girl.117.hdtv.mkv");
    assert!(
        m.iter()
            .any(|x| x.property == Property::Season && x.value == "1")
    );
    assert!(
        m.iter()
            .any(|x| x.property == Property::Episode && x.value == "17")
    );
}

#[test]
fn test_four_digit_2401() {
    let m = find_matches("the.simpsons.2401.hdtv.mkv");
    assert!(
        m.iter()
            .any(|x| x.property == Property::Season && x.value == "24")
    );
    assert!(
        m.iter()
            .any(|x| x.property == Property::Episode && x.value == "1")
    );
}

#[test]
fn test_anime_dash_episode() {
    let m = find_matches("Show Name - 03 Vostfr HD");
    assert!(
        m.iter()
            .any(|x| x.property == Property::Episode && x.value == "3")
    );
}

#[test]
fn test_anime_dash_episode_underscores() {
    // Fansub releases often write every space as `_`, including the ones
    // around the dash before the episode number.
    let m = find_matches("[Grp]_Show_Name_-_12_(1080p)_[4D5E6F70].mkv");
    assert!(
        m.iter()
            .any(|x| x.property == Property::Episode && x.value == "12")
    );
}

#[test]
fn test_bare_dot_episode() {
    let m = find_matches("Neverwhere.05.Down.Street.avi");
    assert!(
        m.iter()
            .any(|x| x.property == Property::Episode && x.value == "5")
    );
}

#[test]
fn test_cap_single() {
    let m = find_matches("Show.Name.-.Temporada.1.720p.HDTV.x264[Cap.102]SPANISH.AUDIO");
    assert!(
        m.iter()
            .any(|x| x.property == Property::Season && x.value == "1")
    );
    assert!(
        m.iter()
            .any(|x| x.property == Property::Episode && x.value == "2")
    );
}

#[test]
fn test_cap_range() {
    let m = find_matches("Show.Name.-.Temporada.1.720p.HDTV.x264[Cap.102_104]SPANISH.AUDIO");
    assert!(
        m.iter()
            .any(|x| x.property == Property::Episode && x.value == "2")
    );
    assert!(
        m.iter()
            .any(|x| x.property == Property::Episode && x.value == "3")
    );
    assert!(
        m.iter()
            .any(|x| x.property == Property::Episode && x.value == "4")
    );
}

#[test]
fn test_cap_four_digit() {
    let m = find_matches("Show.Name.-.Temporada.15.720p.HDTV.x264[Cap.1503]SPANISH.AUDIO");
    assert!(
        m.iter()
            .any(|x| x.property == Property::Season && x.value == "15")
    );
    assert!(
        m.iter()
            .any(|x| x.property == Property::Episode && x.value == "3")
    );
}

#[test]
fn test_cap_four_digit_range() {
    let m = find_matches("Show.Name.-.Temporada.15.720p.HDTV.x264[Cap.1503_1506]SPANISH.AUDIO");
    assert!(
        m.iter()
            .any(|x| x.property == Property::Episode && x.value == "3")
    );
    assert!(
        m.iter()
            .any(|x| x.property == Property::Episode && x.value == "6")
    );
}

#[test]
fn test_s_range() {
    let m = find_matches("Friends.S01-S10.COMPLETE.720p.BluRay.x264-PtM");
    let seasons: Vec<&str> = m
        .iter()
        .filter(|x| x.property == Property::Season)
        .map(|x| x.value.as_str())
        .collect();
    assert!(
        seasons.len() >= 2,
        "Expected multi-season, got: {:?}",
        seasons
    );
}

#[test]
fn test_s_concat() {
    let m = find_matches("Some Series S01S02S03");
    let seasons: Vec<&str> = m
        .iter()
        .filter(|x| x.property == Property::Season)
        .map(|x| x.value.as_str())
        .collect();
    assert_eq!(seasons.len(), 3, "Expected 3 seasons, got: {:?}", seasons);
}

#[test]
fn test_s_multi_num() {
    let m = find_matches("Some Series S01-02-03");
    let seasons: Vec<&str> = m
        .iter()
        .filter(|x| x.property == Property::Season)
        .map(|x| x.value.as_str())
        .collect();
    assert_eq!(seasons.len(), 3, "Expected 3 seasons, got: {:?}", seasons);
}

#[test]
fn test_season_range_word() {
    let m = find_matches("Show.Name.-.Season.1.to.3.-.Mp4.1080p");
    let seasons: Vec<&str> = m
        .iter()
        .filter(|x| x.property == Property::Season)
        .map(|x| x.value.as_str())
        .collect();
    assert_eq!(seasons.len(), 3, "Expected 3 seasons, got: {:?}", seasons);
}

// ── Issue #212: CJK fansub patterns ──────────────────────────────

#[test]
fn test_nth_dash_episode_basic() {
    // [4th - 01] → season 4, episode 1
    let m = find_matches("[Group][Title][4th - 01][1080P].mkv");
    assert!(
        m.iter()
            .any(|x| x.property == Property::Season && x.value == "4"),
        "Expected season 4, got: {:?}",
        m.iter()
            .filter(|x| x.property == Property::Season)
            .collect::<Vec<_>>()
    );
    assert!(
        m.iter()
            .any(|x| x.property == Property::Episode && x.value == "1"),
        "Expected episode 1, got: {:?}",
        m.iter()
            .filter(|x| x.property == Property::Episode)
            .collect::<Vec<_>>()
    );
}

#[test]
fn test_nth_dash_episode_all_ordinals() {
    // 1st through 9th should all parse.
    for (label, season) in [
        ("1st", "1"),
        ("2nd", "2"),
        ("3rd", "3"),
        ("4th", "4"),
        ("5th", "5"),
        ("9th", "9"),
    ] {
        let filename = format!("[Group][Title][{} - 03][1080P].mkv", label);
        let m = find_matches(&filename);
        assert!(
            m.iter()
                .any(|x| x.property == Property::Season && x.value == season),
            "Expected season {} for {:?}, got: {:?}",
            season,
            filename,
            m
        );
    }
}

#[test]
fn test_nth_dash_episode_with_version() {
    // [4th - 01v2] — the v2 is a revision suffix; episode is still 1.
    let m = find_matches("[Group][Title][4th - 01v2][1080P].mkv");
    assert!(
        m.iter()
            .any(|x| x.property == Property::Season && x.value == "4")
    );
    assert!(
        m.iter()
            .any(|x| x.property == Property::Episode && x.value == "1")
    );
}

#[test]
fn test_nth_dash_episode_em_dash() {
    // Some fansubs use em-dash (—) or en-dash (–) instead of hyphen.
    let m = find_matches("[Group][Title][3rd – 12][1080P].mkv");
    assert!(
        m.iter()
            .any(|x| x.property == Property::Season && x.value == "3")
    );
    assert!(
        m.iter()
            .any(|x| x.property == Property::Episode && x.value == "12")
    );
}

#[test]
fn test_nth_dash_episode_ignores_two_digit_ordinals() {
    // We deliberately only match single-digit ordinals (1st-9th) to
    // avoid false positives on group names / scene tags.
    let m = find_matches("[Group][Title][10th - 05][1080P].mkv");
    assert!(
        !m.iter()
            .any(|x| x.property == Property::Season && x.value == "10"),
        "Should NOT match two-digit ordinals like '10th', got: {:?}",
        m.iter()
            .filter(|x| x.property == Property::Season)
            .collect::<Vec<_>>()
    );
}

#[test]
fn test_cjk_cumulative_episode_basic() {
    // [总第67] → absolute_episode 67
    let m = find_matches("[Group][Title][4th - 01][总第67][1080P].mkv");
    assert!(
        m.iter()
            .any(|x| x.property == Property::AbsoluteEpisode && x.value == "67"),
        "Expected absolute_episode 67, got: {:?}",
        m.iter()
            .filter(|x| x.property == Property::AbsoluteEpisode)
            .collect::<Vec<_>>()
    );
}

#[test]
fn test_cjk_cumulative_episode_with_whitespace() {
    // [总第 100] with space — should still match.
    let m = find_matches("[Group][Title][总第 100][1080P].mkv");
    assert!(
        m.iter()
            .any(|x| x.property == Property::AbsoluteEpisode && x.value == "100")
    );
}

#[test]
fn test_cjk_cumulative_episode_independent_of_episode() {
    // The cumulative pattern emits AbsoluteEpisode even when no
    // regular Episode is present in the filename.
    let m = find_matches("[Group][Title][总第42][1080P].mkv");
    assert!(
        m.iter()
            .any(|x| x.property == Property::AbsoluteEpisode && x.value == "42")
    );
}

#[test]
fn test_212_full_filename_regression() {
    // The exact filenames from issue #212. Pins season + episode +
    // absolute_episode + (implicitly) `type: episode` via the
    // cascading effect on type classification.
    let cases = [
        (
            "[晚街与灯][Re Zero kara Hajimeru Isekai Seikatsu][4th - 01][总第67][WEB-DL Remux][1080P_AVC_AAC][简繁日内封PGS][V2].mkv",
            "4",
            "1",
            "67",
        ),
        (
            "[晚街与灯][Re Zero kara Hajimeru Isekai Seikatsu][4th - 02][总第68][WEB-DL Remux][1080P_AVC_AAC][简繁日内封PGS].mkv",
            "4",
            "2",
            "68",
        ),
    ];
    for (filename, season, episode, abs_ep) in cases {
        let m = find_matches(filename);
        assert!(
            m.iter()
                .any(|x| x.property == Property::Season && x.value == season),
            "Expected season {} in {:?}",
            season,
            filename
        );
        assert!(
            m.iter()
                .any(|x| x.property == Property::Episode && x.value == episode),
            "Expected episode {} in {:?}",
            episode,
            filename
        );
        assert!(
            m.iter()
                .any(|x| x.property == Property::AbsoluteEpisode && x.value == abs_ep),
            "Expected absolute_episode {} in {:?}",
            abs_ep,
            filename
        );
    }
}

#[test]
fn concatenated_seasons_accept_the_long_s() {
    // Case-insensitive `S` also matches `ſ` (U+017F), which is two bytes long.
    let m = find_matches("Show.S01ſ02ſ03.mkv");
    let seasons: Vec<&str> = m
        .iter()
        .filter(|x| x.property == Property::Season)
        .map(|x| x.value.as_ref())
        .collect();
    assert_eq!(seasons, ["1", "2", "3"]);
}

/// Episode values in `input`, in order.
fn episodes(input: &str) -> Vec<String> {
    find_matches(input)
        .into_iter()
        .filter(|m| m.property == Property::Episode)
        .map(|m| m.value.to_string())
        .collect()
}

#[test]
fn long_real_episode_runs_expand_in_full() {
    for name in ["Show.S01E0001-E1200.mkv", "Show.1x01-1200.mkv"] {
        assert_eq!(episodes(name).len(), 1200, "{name}");
    }
}

#[test]
fn an_implausible_episode_run_keeps_only_its_ends() {
    for name in [
        "Show.S01E01-E9999.mkv",
        "Show.S01E01-S01E9999.mkv",
        "Show.1x01-9999.mkv",
        "Show.E01-E9999.mkv",
        "Show Episodes 1-9999.mkv",
    ] {
        // Two patterns can match one run; the duplicates are merged later.
        let found: std::collections::BTreeSet<String> = episodes(name).into_iter().collect();
        assert_eq!(Vec::from_iter(found), ["1", "9999"], "{name}");
    }
}

#[test]
fn repeated_episode_runs_share_one_limit() {
    // Each run is plausible; 23 of them made 20,700 matches from 255 bytes.
    let many_markers = "S01E1-900.".repeat(23);
    let one_marker = format!("S01{}", "E1-900".repeat(23));
    for name in [many_markers, one_marker] {
        let count = episodes(&name).len();
        assert!((900..2200).contains(&count), "{count} matches in {name}");
    }
}

#[test]
fn numbers_of_a_list() {
    for (list, numbers) in [
        ("1-3", vec![1, 2, 3]),
        ("01-03", vec![1, 2, 3]),
        ("1 to 3", vec![1, 2, 3]),
        ("01.to.S03", vec![1, 2, 3]),
        ("01-S02-S03", vec![1, 2, 3]),
        ("01S02S04", vec![1, 2, 4]),
        ("1, 2 & 4", vec![1, 2, 4]),
        ("1+2", vec![1, 2]),
        ("1 2 3", vec![1, 2, 3]),
        ("1.3.4", vec![1, 3, 4]),
        ("1.2.3~5", vec![1, 2, 3, 4, 5]),
        // An episode.
        ("2 - 08", vec![2]),
        ("2-08", vec![2]),
        ("2 05", vec![2]),
        // Channels, a bit depth, and numbers that go down.
        ("2.5.1", vec![2]),
        ("1-3 5", vec![1, 2, 3]),
        ("1 2 3 10", vec![1, 2, 3]),
        ("1-5 + 4", vec![1, 2, 3, 4, 5]),
    ] {
        assert_eq!(list_numbers(list).0, numbers, "{list}");
    }
    // The end is that of the last number that counts.
    assert_eq!(list_numbers("1-3 5.1").1, 3);
}
