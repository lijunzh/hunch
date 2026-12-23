//! Every way to write one or several seasons, beside every kind of number that
//! tags bring: `Season 1-3 5.1`, `Season.02.DVDRip`, `S02.x264`. None of those
//! numbers is a season, an episode or a date.

use hunch::{Pipeline, Property};

const ONE: &[&str] = &["2"];
const THREE: &[&str] = &["1", "2", "3"];

const SEASONS: &[(&str, &[&str])] = &[
    ("S02", ONE),
    ("S2", ONE),
    ("Season 2", ONE),
    ("Season 02", ONE),
    ("Season II", ONE),
    ("2nd Season", ONE),
    ("Staffel 2", ONE),
    ("Temporada 2", ONE),
    ("Saison 2", ONE),
    ("Сезон 2", ONE),
    ("S01-S03", THREE),
    ("S01-03", THREE),
    ("S01S02S03", THREE),
    ("S01 S02 S03", THREE),
    ("Season 1-3", THREE),
    ("Season 1 to 3", THREE),
    ("Season 1 2 3", THREE),
    ("Seasons 1, 2 & 3", THREE),
    ("Temporadas 1-3", THREE),
    ("Staffel 1-3", THREE),
    ("Сезон 1-3", THREE),
];

const TAGS: &[&str] = &[
    "DVDRip",
    "COMPLETE",
    "1080p",
    "720p",
    "480p",
    "2160p",
    "4K",
    "1080",
    "720",
    "1920x1080",
    "x264",
    "x265",
    "H.264",
    "H 265",
    "MPEG-4",
    "MPEG4",
    "VP9",
    "AV1",
    "10bit",
    "8bit",
    "24fps",
    "23.976fps",
    "50Hz",
    "3D",
    "HDR10",
    "2.0",
    "5.1",
    "7.1",
    "2CH",
    "6CH",
    "DD5.1",
    "DDP 5.1",
    "AAC2.0",
    "AC3 5.1",
    "DTS-HD MA 5.1",
    "TrueHD 7.1",
    "320Kbps",
    "100Mbps",
    "700MB",
    "1.4GB",
    "2 GB",
    "2.39:1",
    "v2",
    "2019",
    "(2019)",
];

#[test]
fn numbers_in_tags_are_no_seasons_episodes_or_dates() {
    let pipeline = Pipeline::new();
    let mut wrong = Vec::new();
    for (marker, seasons) in SEASONS {
        for tag in TAGS {
            for separator in [" ", ".", "_"] {
                let name = format!("Dark Harbor {marker} {tag}").replace(' ', separator);
                let r = pipeline.run(&name);
                let is_right = r.title() == Some("Dark Harbor")
                    && r.all(Property::Season) == *seasons
                    && r.first(Property::Episode).is_none()
                    && r.first(Property::Date).is_none();
                if !is_right {
                    wrong.push(name);
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} names: {wrong:#?}", wrong.len());
}
