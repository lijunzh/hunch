//! Episode numbers without an `S01E01` marker: ranges after a dash
//! (`Show - 01-02`) and numbers in brackets of their own (`Show [02]`).

use hunch::{MediaType, Property, hunch};

#[track_caller]
fn check(name: &str, title: &str, episodes: &[&str]) {
    let r = hunch(name);
    assert_eq!(r.title(), Some(title), "{name}");
    assert_eq!(r.all(Property::Episode), episodes, "{name}");
    assert_eq!(r.media_type(), Some(MediaType::Episode), "{name}");
    assert_eq!(r.episode_title(), None, "{name}");
}

#[test]
fn a_range_after_a_dash() {
    check(
        "[Group] Bocchi the Rock! - 01-02 [720p].mkv",
        "Bocchi the Rock!",
        &["1", "2"],
    );
    check(
        "Legend - 88-89 [720p][95CC54A1].mkv",
        "Legend",
        &["88", "89"],
    );
    check(
        "[Group] Hunter x Hunter (2011) - 126-127 [1080p].mkv",
        "Hunter x Hunter",
        &["126", "127"],
    );
    check(
        "[Group]_Fairy_Tail_2_-_16-18_[720p][10bit].mkv",
        "Fairy Tail 2",
        &["16", "17", "18"],
    );
    check(
        "Show.Name.-.476-479.(2007).[720p].mkv",
        "Show Name",
        &["476", "477", "478", "479"],
    );
    check(
        "[Group] Mob Psycho 100 II - 08-09 [720p].mkv",
        "Mob Psycho 100 II",
        &["8", "9"],
    );
    check(
        "[Group] Show - 01 ~ 03 [720p].mkv",
        "Show",
        &["1", "2", "3"],
    );
}

#[test]
fn a_number_in_its_own_brackets() {
    check("[Group] Dororo [15] [1080p].mkv", "Dororo", &["15"]);
    check("[Group] 86 [01] [1080p].mkv", "86", &["1"]);
    check("[Group] Show [02v2] [1080p].mkv", "Show", &["2"]);
    check("[Group] Show [01-03] [1080p].mkv", "Show", &["1", "2", "3"]);
    check("[Group][Show][01-03][1080p].mkv", "Show", &["1", "2", "3"]);
}

#[test]
fn numbers_that_are_not_a_range_or_an_episode() {
    let episodes = |name: &str| hunch(name).all(Property::Episode).join(",");
    // An episode, then a title that starts with a number: not 1 to 24.
    assert!(!episodes("Show - 01 - 24 Hours.mkv").contains("2,3"));
    assert_eq!(episodes("9-1-1 - 05 [720p].mkv"), "5");
    // Dates, years, and numbers that go down.
    for name in [
        "Show - 01-02-03 [720p].mkv",
        "Date.Show.-.03-29-2012.HDTV.mkv",
        "Show - 1999-2003 [DVD].mkv",
        "Show - 24-7 [720p].mkv",
        "[Group] Akira [1988] [1080p].mkv",
        "[Group] Film [720] [BD].mkv",
        "Film [10] [1080p].mkv",
    ] {
        assert_eq!(episodes(name), "", "{name}");
    }
}

/// In the name of a pack, `S01-09` is a run of seasons.
#[test]
fn a_dash_between_two_seasons_is_a_run() {
    for (name, seasons) in [
        ("Show.S01-03.1080p.WEB-DL", &["1", "2", "3"][..]),
        ("Show.S01-03.2019.1080p.WEB-DL", &["1", "2", "3"]),
        // A list, a date and an episode.
        ("Show.S01-03-05", &["1", "3", "5"]),
        ("Show.S02-05.12.2019.1080p.WEB-DL", &["2"]),
        ("Show (2010)/Season 01/Show (2010) S01-05 1080p.mkv", &["1"]),
    ] {
        assert_eq!(hunch(name).all(Property::Season), seasons, "{name}");
    }
}
