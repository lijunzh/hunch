//! A dash inside a title is part of the title when an episode, date or year
//! follows it. Without one of those, the text after the dash may be anything,
//! and the title ends at the dash.

use hunch::{Pipeline, Property, hunch};

#[test]
fn a_dash_before_an_episode_or_year_belongs_to_the_title() {
    for (name, title) in [
        (
            "Demon Slayer - Kimetsu no Yaiba - S01E01.mkv",
            "Demon Slayer - Kimetsu no Yaiba",
        ),
        (
            "Digimon - Digital Monsters (1999) - S01E45 - Clash.mkv",
            "Digimon - Digital Monsters",
        ),
        (
            "The Lord of the Rings - The Two Towers (2002).mkv",
            "The Lord of the Rings - The Two Towers",
        ),
        (
            "Vampire.Hunter.D.-.Bloodlust.2000.1080p.mkv",
            "Vampire Hunter D - Bloodlust",
        ),
        ("Star_Trek_-_Picard_-_1x02.mkv", "Star Trek - Picard"),
        (
            "Some Show - The Sequel - 2024-03-14.mkv",
            "Some Show - The Sequel",
        ),
        // Bracketed anime names already worked this way.
        (
            "[Group] Garo - Vanishing Line - 01 [1080p].mkv",
            "Garo - Vanishing Line",
        ),
    ] {
        let r = hunch(name);
        assert_eq!(r.title(), Some(title), "{name}");
        assert!(r.all(Property::AlternativeTitle).is_empty(), "{name}");
    }
}

#[test]
fn the_rest_of_the_name_is_read_as_before() {
    let r = hunch("Digimon - Digital Monsters (1999) - S01E45 - The Clash.mkv");
    assert_eq!(
        (r.year(), r.season(), r.episode()),
        (Some(1999), Some(1), Some(45))
    );
    assert_eq!(r.episode_title(), Some("The Clash"));

    // The dash before the marker is not part of the title, and neither is a
    // season or part that the marker repeats.
    for name in [
        "Show - S01E02.mkv",
        "Show - Season 1 - S01E02.mkv",
        "Show - 1x02 - Pilot.mkv",
    ] {
        assert_eq!(hunch(name).title(), Some("Show"), "{name}");
    }
    // An acronym keeps its last dot.
    let r = hunch("Agents.of.S.H.I.E.L.D..S01E06.720p.mkv");
    assert_eq!(r.title(), Some("Agents of S.H.I.E.L.D."));
}

#[test]
fn without_an_episode_or_year_the_title_ends_at_the_dash() {
    let r = hunch("Echec et Mort - Hard to Kill - Steven Seagal Multi 1080p BluRay.avi");
    assert_eq!(r.title(), Some("Echec et Mort"));
    assert_eq!(
        r.all(Property::AlternativeTitle),
        ["Hard to Kill", "Steven Seagal"]
    );
}

#[test]
fn a_batch_gives_the_same_titles() {
    let files = [
        "tv/Demon Slayer - Kimetsu no Yaiba/Season 01/Demon Slayer - Kimetsu no Yaiba - S01E01.mkv",
        "tv/Demon Slayer - Kimetsu no Yaiba/Season 01/Demon Slayer - Kimetsu no Yaiba - S01E02.mkv",
    ];
    for r in Pipeline::new().run_batch(&files, None) {
        assert_eq!(r.title(), Some("Demon Slayer - Kimetsu no Yaiba"));
    }
}
