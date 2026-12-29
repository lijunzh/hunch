//! `Anime`, `English`, `特典映像` or `PV` sort a library. They are no show's title.

use hunch::hunch;

/// Folders that sort a library or hold extras.
const FOLDERS: &[&str] = &[
    "Anime",
    "Chinese",
    "English",
    "Japanese",
    "Documentary",
    "Kids",
    "特典映像",
    "特典",
    "Tokuten",
    "SP",
    "PV",
    "CM",
    "ONA",
    "OP",
    "ED",
    "NCOP",
    "NCED",
    "NCOP&NCED",
    "NCED&NCOP",
    "menu",
    "Menus",
];

#[test]
fn the_show_is_the_folder_above_a_generic_one() {
    for folder in FOLDERS {
        let path = format!("Dark Harbor/{folder}/S01E05.mkv");
        assert_eq!(hunch(&path).title(), Some("Dark Harbor"), "{path}");
    }
}

#[test]
fn a_generic_folder_alone_gives_no_title() {
    for folder in FOLDERS {
        let path = format!("{folder}/S01E05.mkv");
        assert_eq!(hunch(&path).title(), None, "{path}");
    }
}

#[test]
fn the_show_is_the_folder_in_a_generic_one() {
    for (path, title) in [
        ("Anime/Natsume Yuujinchou/S01E01.mkv", "Natsume Yuujinchou"),
        ("Chinese/SomeShow/S01E01.mkv", "SomeShow"),
        ("English/SomeShow/S01E01.mkv", "SomeShow"),
        ("Japanese/SomeShow/S01E01.mkv", "SomeShow"),
        ("Documentary/Planet Earth/S01E01.mkv", "Planet Earth"),
        ("Kids/Paw Patrol/S01E10.mkv", "Paw Patrol"),
    ] {
        assert_eq!(hunch(path).title(), Some(title), "{path}");
    }
}

#[test]
fn a_file_in_a_generic_folder_keeps_its_own_title() {
    for (path, title) in [
        (
            "特典映像/[Group][ShowTitle][Concert][1080P].mkv",
            "ShowTitle",
        ),
        ("特典/bonus.mkv", "bonus"),
        ("SP/Special.720p.mkv", "Special"),
    ] {
        assert_eq!(hunch(path).title(), Some(title), "{path}");
    }
}
