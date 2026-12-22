//! Once a year or an episode marker ends the title, the words before it are
//! the title, even when one of them looks technical.

use hunch::{MediaType, Property, hunch};

#[test]
fn words_before_the_year_are_the_film_title() {
    for (name, title) in [
        (
            "Blade.Runner.2049.2017.2160p.WEB-DL.mkv",
            "Blade Runner 2049",
        ),
        ("Dune Part Two (2024).mkv", "Dune Part Two"),
        (
            "movies/Dune Part Two (2024)/Dune Part Two (2024).mkv",
            "Dune Part Two",
        ),
        (
            "Back.to.the.Future.Part.II.1989.480p.mkv",
            "Back to the Future Part II",
        ),
        (
            "Harry Potter and the Deathly Hallows - Part 1 (2010) - 2160p.mkv",
            "Harry Potter and the Deathly Hallows - Part 1",
        ),
        (
            "Evangelion.2.0.You.Can.Not.Advance.2009.720p.mkv",
            "Evangelion 2 0 You Can Not Advance",
        ),
        ("T-34 [2018] [1080p].mkv", "T-34"),
        (
            "[Group] The Godfather Part II (1974) [1080p].mkv",
            "The Godfather Part II",
        ),
    ] {
        let r = hunch(name);
        assert_eq!(r.title(), Some(title), "{name}");
        assert_eq!(r.media_type(), Some(MediaType::Movie), "{name}");
        for p in [
            Property::Part,
            Property::AudioChannels,
            Property::Season,
            Property::Episode,
        ] {
            assert_eq!(r.first(p), None, "{p:?} in {name}");
        }
        assert_ne!(r.release_group(), Some("34"), "{name}");
    }
}

#[test]
fn a_series_name_before_its_episode_has_no_edition() {
    for (name, title) in [
        ("Hellsing Ultimate - 06 (1080p).mkv", "Hellsing Ultimate"),
        (
            "Special.Forces.Ultimate.Hell.Week.S01E02.720p.mkv",
            "Special Forces Ultimate Hell Week",
        ),
    ] {
        let r = hunch(name);
        assert_eq!(r.title(), Some(title), "{name}");
        assert_eq!(r.edition(), None, "{name}");
    }
}

#[test]
fn technical_tags_keep_their_meaning_elsewhere() {
    // Channels written onto a codec, even before the year.
    assert_eq!(hunch("Movie.AAC2.0.2008.mkv").audio_channels(), Some("2.0"));
    assert_eq!(
        hunch("Movie.2008.1080p.DD5.1.x264.mkv").audio_channels(),
        Some("5.1")
    );
    // A part after the year, or without one, is a part.
    assert_eq!(hunch("Movie.2008.Part.2.1080p.mkv").part(), Some(2));
    assert_eq!(hunch("The Godfather Part 3.mkv").part(), Some(3));
    assert_eq!(hunch("Movie (2008)/Part 2.mkv").part(), Some(2));
    // Explicit markers before a year, and a film's edition after it.
    let r = hunch("Show.S01E02.2016.720p.mkv");
    assert_eq!((r.season(), r.episode()), (Some(1), Some(2)));
    assert!(
        hunch("Blade.Runner.1982.Extended.1080p.mkv")
            .edition()
            .is_some()
    );
    // Three digits after a show's year are still an episode.
    let r = hunch("Some.Show.2016.305.720p.HDTV.mkv");
    assert_eq!((r.season(), r.episode()), (Some(3), Some(5)));
    // A group before a bracket that isn't the year.
    assert_eq!(
        hunch("Movie.2008.x264-GRP.[site.com].mkv").release_group(),
        Some("GRP")
    );
}
