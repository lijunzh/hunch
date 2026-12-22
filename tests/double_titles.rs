//! Names that give two titles, usually a translation and the original:
//! `Гавань | Harbor (2013)`. The first is the title.

use hunch::{Pipeline, Property, hunch};

#[track_caller]
fn check(name: &str, title: &str, others: &[&str]) {
    let r = hunch(name);
    assert_eq!(r.title(), Some(title), "{name}");
    assert_eq!(r.all(Property::AlternativeTitle), others, "{name}");
}

#[test]
fn two_titles_in_a_file_name() {
    // `/` can't be in a file name, so look-alikes stand in for it.
    for bar in ["|", "｜", "∕", "⁄", "／", "⧸"] {
        check(
            &format!("Гавань {bar} Harbor (2013) 1080p.mkv"),
            "Гавань",
            &["Harbor"],
        );
    }
    check(
        "Dunkler Hafen | Dark Harbor 2013 720p.mkv",
        "Dunkler Hafen",
        &["Dark Harbor"],
    );
    check("Гавань_|_Harbor_(2013).mkv", "Гавань", &["Harbor"]);
    check("Гавань | Harbor.mkv", "Гавань", &["Harbor"]);
    check(
        "Гавань | Harbor | 항구 (2013).mkv",
        "Гавань",
        &["Harbor", "항구"],
    );
    check("[Group] Гавань | Harbor [1080p].mkv", "Гавань", &["Harbor"]);
    check(
        "Гавань | Dark Harbor - The Return (1973).mkv",
        "Гавань",
        &["Dark Harbor - The Return"],
    );
    check(
        "Гавань 2049 ∕ Harbor 2049 (2017) 1080p.mkv",
        "Гавань 2049",
        &["Harbor 2049"],
    );
}

#[test]
fn two_titles_of_a_show() {
    let name = "Гавань | Harbor S01E05 720p.mkv";
    check(name, "Гавань", &["Harbor"]);
    assert_eq!(hunch(name).episode(), Some(5));
    for name in [
        "Гавань ∕ Harbor/Season 2/05.mkv",
        "Гавань ∕ Harbor/Сезон 2/05 серия.mkv",
    ] {
        check(name, "Гавань", &["Harbor"]);
        assert_eq!(hunch(name).season(), Some(2), "{name}");
    }
}

#[test]
fn two_titles_in_a_batch() {
    let names = [
        "Гавань | Harbor S01E01.mkv",
        "Гавань | Harbor S01E02.mkv",
        "Гавань | Harbor S01E03.mkv",
    ];
    for r in Pipeline::new().run_batch(&names, None) {
        assert_eq!(r.title(), Some("Гавань"));
        assert_eq!(r.all(Property::AlternativeTitle), ["Harbor"]);
    }
}

#[test]
fn one_title() {
    // Without spaces around it, the character is part of the name.
    check("Day∕Night (1997).mkv", "Day∕Night", &[]);
    // The bar only sets off the episode here.
    check("Dark Harbor | S01E05 | Low Tide.mkv", "Dark Harbor", &[]);
    check("Dark Harbor | Dark Harbor (2013).mkv", "Dark Harbor", &[]);
}

#[test]
fn episode_titles_stay_whole() {
    let title = |name: &str| hunch(name).episode_title().map(str::to_string);
    assert_eq!(
        title("Dark Harbor | S01E05 | Low Tide.mkv").as_deref(),
        Some("Low Tide")
    );
    assert_eq!(
        title("Dark Harbor S01E05 Low Tide ∕ High Water.mkv").as_deref(),
        Some("Low Tide ∕ High Water")
    );
}
