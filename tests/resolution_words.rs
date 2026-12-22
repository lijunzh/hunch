//! `UHD` and `4K` often name the disc a file was made from. A resolution
//! written in numbers next to them is the resolution of the file.

use hunch::{Property, hunch};

#[track_caller]
fn check(name: &str, sizes: &[&str]) {
    assert_eq!(hunch(name).all(Property::ScreenSize), sizes, "{name}");
}

#[test]
fn a_written_resolution_wins_over_a_word() {
    for name in [
        "Film.2024.UHD.BluRay.1080p.x265-GRP.mkv",
        "Film.2024.1080p.UHD.BluRay.x265-GRP.mkv",
        "Film.2024.4K.1080p.BluRay.x265-GRP.mkv",
        "Film.2024.4K.UHD.1080p.BluRay.x265-GRP.mkv",
        "Film.2024.UHD.1080p.WEB-DL.x265-GRP.mkv",
        "Film (2024) [1080p] [4K Remaster].mkv",
        "Film.2024.UHD.1920x1080.x265-GRP.mkv",
    ] {
        check(name, &["1080p"]);
    }
    check("Film.2024.UHD.720p.BluRay.x264-GRP.mkv", &["720p"]);
}

#[test]
fn a_word_counts_when_no_resolution_is_written() {
    check("Film.2024.UHD.BluRay.x265-GRP.mkv", &["2160p"]);
    check("Film.2024.4K.WEB-DL.x265-GRP.mkv", &["2160p"]);
    check("Film.2024.4K.UHD.BluRay.2160p.x265-GRP.mkv", &["2160p"]);
    check("Film.2024.8K.x265-GRP.mkv", &["4320p"]);
}

#[test]
fn folders_give_way_to_the_file_name() {
    check("Films 4K/Film.2024.1080p.BluRay.x264-GRP.mkv", &["1080p"]);
    // The folder's number says nothing about a file that names its own.
    let sizes = hunch("Films.1080p/Film.2024.UHD.BluRay.x265-GRP.mkv");
    assert!(sizes.all(Property::ScreenSize).contains(&"2160p"));
}

#[test]
fn the_rest_of_the_name_is_read_as_before() {
    let r = hunch("Film.2024.UHD.BluRay.1080p.x265-GRP.mkv");
    assert_eq!(r.title(), Some("Film"));
    assert_eq!(r.source(), Some("Ultra HD Blu-ray"));
    assert_eq!(r.release_group(), Some("GRP"));
    // The word is still not part of the title.
    assert_eq!(hunch("Film.4K.1080p.x265-GRP.mkv").title(), Some("Film"));
    // Two written resolutions are both kept.
    check("Film.2024.1080p.720p.x264-GRP.mkv", &["1080p", "720p"]);
}
