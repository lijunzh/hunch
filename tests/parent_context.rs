//! Which title wins: the file's own, the one its neighbors share, or the one
//! handed down from a folder above, as `--batch -r` does.

use hunch::Pipeline;

/// The title of `file` with its neighbors and the title handed down to it.
fn title(file: &str, neighbors: &[&str], handed_down: Option<&str>) -> Option<String> {
    let result = Pipeline::new().run_with_context_and_fallback(file, neighbors, handed_down);
    result.title().map(String::from)
}

#[test]
fn a_title_in_brackets_beats_one_from_above() {
    for (file, neighbors, handed_down, own) in [
        // Short films beside a show: some share a title, but none has the show's.
        (
            "迷你动画/[DBD-Raws][Re Zero Kara Hajimeru Break Time Otto's Diary][01][1080P][BDRip][HEVC-10bit][FLAC].mkv",
            &[
                "迷你动画/[DBD-Raws][Re Zero Kara Hajimeru Break Time Maid's Days][01][1080P][BDRip][HEVC-10bit][FLAC].mkv",
                "迷你动画/[DBD-Raws][Re Zero Kara Hajimeru Break Time Otto's Diary][02][1080P][BDRip][HEVC-10bit][FLAC].mkv",
            ][..],
            "Re Zero kara Hajimeru Isekai Seikatsu",
            "Re Zero Kara Hajimeru Break Time Otto's Diary",
        ),
        (
            "shorts/[Group][Show D][01][1080p].mkv",
            &[
                "shorts/[Group][Show A][01][1080p].mkv",
                "shorts/[Group][Show B][01][1080p].mkv",
                "shorts/[Group][Show C][01][1080p].mkv",
            ],
            "Inherited Wrong Title",
            "Show D",
        ),
        (
            "shorts/[Group][Show D][01][1080p].mkv",
            &[],
            "Inherited Wrong Title",
            "Show D",
        ),
    ] {
        let read = title(file, neighbors, Some(handed_down));
        assert_eq!(read.as_deref(), Some(own), "{file}, {neighbors:?}");
    }
}

#[test]
fn a_title_the_neighbors_share_beats_one_from_above() {
    for (file, neighbors, shared) in [
        (
            "Show/Season 2/Show.S02E04.720p.mkv",
            &[
                "Show/Season 2/Show.S02E01.720p.mkv",
                "Show/Season 2/Show.S02E02.720p.mkv",
                "Show/Season 2/Show.S02E03.720p.mkv",
            ][..],
            "Show",
        ),
        // Alone it is `Dark Harbor Low Tide`.
        (
            "Disc 1/Dark.Harbor.Low.Tide.720p.mkv",
            &["Disc 1/Dark.Harbor.Reef.720p.mkv"],
            "Dark Harbor",
        ),
    ] {
        let read = title(file, neighbors, Some("Night Ferry"));
        assert_eq!(read.as_deref(), Some(shared), "{file}");
    }
}

#[test]
fn a_title_from_above_beats_a_weak_one_of_the_file() {
    for (file, neighbors, handed_down) in [
        ("Paw Patrol/SP/Special.720p.mkv", &[][..], "Paw Patrol"),
        ("Disc 1/Low.Tide.720p.mkv", &[], "Night Ferry"),
        // The neighbors share nothing.
        (
            "Disc 1/Low.Tide.720p.mkv",
            &["Disc 1/Reef.720p.mkv"],
            "Night Ferry",
        ),
        (
            "ShowName/Extras/Making.Of.720p.mkv",
            &["ShowName/Extras/Gag.Reel.720p.mkv"],
            "ShowName",
        ),
        (
            "ShowName/Extras/Interview.720p.mkv",
            &[
                "ShowName/Extras/Behind.The.Scenes.720p.mkv",
                "ShowName/Extras/Visual.Effects.720p.mkv",
            ],
            "ShowName",
        ),
        (
            "Show/Extras/Interview.720p.mkv",
            &[
                "Show/Extras/Making.Of.720p.mkv",
                "Show/Extras/Gag.Reel.720p.mkv",
            ],
            "Natsume Yuujinchou Shichi",
        ),
    ] {
        let read = title(file, neighbors, Some(handed_down));
        assert_eq!(read.as_deref(), Some(handed_down), "{file}, {neighbors:?}");
    }
}

#[test]
fn a_year_makes_the_title_of_the_file_a_sure_one() {
    let film = "Some.Movie.2024.720p.mkv";
    for handed_down in [None, Some("Night Ferry")] {
        let read = title(film, &[], handed_down);
        assert_eq!(read.as_deref(), Some("Some Movie"), "{handed_down:?}");
    }
}

/// All files of a folder have its name in their path. That is no title they share.
#[test]
fn the_name_of_a_folder_is_not_a_shared_title() {
    for (file, neighbors, own) in [
        (
            "night_reels2/Low.Tide.720p.mkv",
            &["night_reels2/Reef.720p.mkv"][..],
            "Low Tide",
        ),
        (
            "hunch_show2/[Group][Real Show Name S2][01][1080p].mkv",
            &[
                "hunch_show2/[Group][Real Show Name S2][02][1080p].mkv",
                "hunch_show2/[Group][Real Show Name S2][03][1080p].mkv",
                "hunch_show2/[Group][Real Show Name S2][04][1080p].mkv",
            ],
            "Real Show Name",
        ),
        (
            "tv/Anime/Show/[Group][Title][01][1080P].mkv",
            &[
                "tv/Anime/Show/[Group][Title][02][1080P].mkv",
                "tv/Anime/Show/[Group][Title][03][1080P].mkv",
            ],
            "Title",
        ),
        (
            "tv/Anime/ShowDir/特典映像/[Group][Title][Concert][1080P].mkv",
            &[
                "tv/Anime/ShowDir/特典映像/[Group][Title][NC.Ver][1080P].mkv",
                "tv/Anime/ShowDir/特典映像/[Group][Title][TalkShow][1080P].mkv",
            ],
            "Title",
        ),
        (
            "夏目友人帐/特典映像/[DBD-Raws][Natsume.Yuujinchou.Shichi][劇伴コンサート][1080P].mkv",
            &[
                "夏目友人帐/特典映像/[DBD-Raws][Natsume.Yuujinchou.Shichi][NC.Ver][1080P].mkv",
                "夏目友人帐/特典映像/[DBD-Raws][Natsume.Yuujinchou.Shichi][TalkShow][1080P].mkv",
            ],
            "Natsume Yuujinchou Shichi",
        ),
    ] {
        let read = title(file, neighbors, None);
        assert_eq!(read.as_deref(), Some(own), "{file}");
    }
}

/// Only what stands before the season and episode can be the show's title.
#[test]
fn words_that_episode_titles_share_are_not_the_show() {
    let first = "S01E10 - Pups Save Ryder's Robot.mkv";
    let second = "S01E11 - Pups and the Ghost Pirate.mkv";
    let in_folder = |name: &str| format!("Paw Patrol/{name}");
    let read = title(&in_folder(first), &[&in_folder(second)], None);
    assert_eq!(read.as_deref(), Some("Paw Patrol"), "in the show's folder");
    let read = title(first, &[second], Some("Paw Patrol"));
    assert_eq!(read.as_deref(), Some("Paw Patrol"), "handed down");

    let neighbors = ["Show.S01E02.720p.mkv", "Show.S01E03.720p.mkv"];
    let read = title("Show.S01E01.720p.mkv", &neighbors, None);
    assert_eq!(read.as_deref(), Some("Show"), "before the episode");
}
