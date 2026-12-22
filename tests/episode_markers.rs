//! Names that apps built on hunch had to correct for themselves.

use hunch::{Property, hunch};

#[track_caller]
fn check(name: &str, title: &str, season: Option<i32>, episodes: &[&str]) {
    let r = hunch(name);
    assert_eq!(r.title(), Some(title), "{name}");
    assert_eq!(r.season(), season, "{name}");
    assert_eq!(r.all(Property::Episode), episodes, "{name}");
}

#[test]
fn a_version_after_the_episode() {
    check(
        "Dark.Harbor.S02E05v2.1080p.WEB.mkv",
        "Dark Harbor",
        Some(2),
        &["5"],
    );
    let r = hunch("Dark.Harbor.S02E05v2.1080p.WEB.mkv");
    assert_eq!(r.first(Property::Version), Some("2"));
    assert_eq!(r.episode_title(), None);
    check(
        "Dark Harbor - S02E05v2 [1080p].mkv",
        "Dark Harbor",
        Some(2),
        &["5"],
    );
    check("Dark.Harbor.S02E05V2.mkv", "Dark Harbor", Some(2), &["5"]);
    check(
        "Dark.Harbor.S02E05-E06v2.mkv",
        "Dark Harbor",
        Some(2),
        &["5", "6"],
    );
    check(
        "Dark.Harbor.2x05v2.720p.mkv",
        "Dark Harbor",
        Some(2),
        &["5"],
    );
    check("Dark Harbor E05v2.mkv", "Dark Harbor", None, &["5"]);
    check(
        "Dark.Harbor.S02E05v2.Low.Tide.720p.mkv",
        "Dark Harbor",
        Some(2),
        &["5"],
    );
    let r = hunch("Dark.Harbor.S02E05v2.Low.Tide.720p.mkv");
    assert_eq!(r.episode_title(), Some("Low Tide"));
}

#[test]
fn a_day_is_not_an_episode() {
    check(
        "Late.Desk.2024.03.15.Guest.Name.720p.WEB.mkv",
        "Late Desk",
        None,
        &[],
    );
    let r = hunch("Late.Desk.2024.03.15.Guest.Name.720p.WEB.mkv");
    assert_eq!(r.date(), Some("2024-03-15"));
    assert_eq!(r.episode_title(), Some("Guest Name"));
    // An episode number of its own still counts, and so does one without a date.
    check(
        "Late.Desk.2024.03.15.E05.Guest.Name.mkv",
        "Late Desk",
        None,
        &["5"],
    );
    check("Dark.Harbor.05.Low.Tide.mkv", "Dark Harbor", None, &["5"]);
}

#[test]
fn a_number_and_a_title_in_a_season_folder() {
    for name in [
        "Dark Harbor/Season 2/03.Low.Tide.mkv",
        "Dark Harbor/Season 2/03 Low Tide.mkv",
        "Dark Harbor/Season 2/03_Low_Tide.mkv",
        "Dark Harbor/S02/03.Low.Tide.mkv",
        "Dark Harbor/Staffel 2/03 Low Tide.mkv",
    ] {
        check(name, "Dark Harbor", Some(2), &["3"]);
        let r = hunch(name);
        assert_eq!(r.episode_title(), Some("Low Tide"), "{name}");
    }
}

#[test]
fn numbers_in_a_season_folder_that_are_not_episodes() {
    let episodes = |name: &str| hunch(name).all(Property::Episode).join(",");
    // The show's own name starts with the number.
    assert_eq!(episodes("24/Season 2/24.Redemption.mkv"), "");
    assert_eq!(episodes("12 Angry Hens/Season 1/12.Angry.Hens.mkv"), "");
    // A subtitle numbered by track, and a number that is part of a word.
    assert_eq!(episodes("Dark Harbor/Season 2/Subs/2_English.srt"), "");
    assert_eq!(episodes("Dark Harbor/Season 2/3rd Watch.mkv"), "");
    // No season folder.
    assert_eq!(episodes("Films/12 Angry Hens.mkv"), "");
}

#[test]
fn a_specials_folder_is_season_0() {
    check(
        "Dark Harbor/Specials/02.mkv",
        "Dark Harbor",
        Some(0),
        &["2"],
    );
    check(
        "Dark Harbor/Specials/02 Low Tide.mkv",
        "Dark Harbor",
        Some(0),
        &["2"],
    );
    check(
        "Dark Harbor/Specials/Dark Harbor - E02.mkv",
        "Dark Harbor",
        Some(0),
        &["2"],
    );
    // The file's own season wins.
    check(
        "Dark Harbor/Specials/Dark Harbor S01E02.mkv",
        "Dark Harbor",
        Some(1),
        &["2"],
    );
    // Without an episode number, or as a folder further up, it says nothing.
    assert_eq!(hunch("Dark Harbor/Specials/Interview.mkv").season(), None);
    assert_eq!(
        hunch("Specials/Dark Harbor/Dark Harbor - E02.mkv").season(),
        None
    );
}

#[test]
fn episodes_listed_with_commas() {
    check(
        "Dark.Harbor.S01E29,E35.1080p.mkv",
        "Dark Harbor",
        Some(1),
        &["29", "35"],
    );
    check(
        "Dark Harbor S01E01, E02, E05.mkv",
        "Dark Harbor",
        Some(1),
        &["1", "2", "5"],
    );
    check(
        "Dark Harbor S01E01, Low Tide.mkv",
        "Dark Harbor",
        Some(1),
        &["1"],
    );
    let r = hunch("Dark Harbor S01E01, Low Tide.mkv");
    assert!(r.episode_title().is_some_and(|t| t.contains("Low Tide")));
}

#[test]
fn audio_channels_are_not_an_episode() {
    for name in ["Old Mill (x264 2.0x2).mkv", "Old Mill (AAC 5.1x2).mkv"] {
        check(name, "Old Mill", None, &[]);
    }
    check("Old Mill 7.1x2.mkv", "Old Mill 7", Some(1), &["2"]);
    check("Old Mill 1x2.mkv", "Old Mill", Some(1), &["2"]);
    check("Old.Mill.0x02.mkv", "Old Mill", Some(0), &["2"]);
}
