//! Tags beside each other.
//!
//! A tag has to say the same next to any other tag. Bugs of this kind hide
//! well, because each tag is right on its own: up to 2.8.0, `MULTi` was lost
//! beside `WEB-DL`, and the codec in `DTS-HD.MA.5.1.H.264`.
//!
//! Every pair of common tags is put into one name, as a film and as an
//! episode, in the ways that releases are written: with dots, spaces or
//! underscores, and with the same name for the folder and the file.

use hunch::Property::{self, *};
use hunch::{HunchResult, hunch};

#[path = "helpers/known_wrong.rs"]
#[allow(dead_code)]
mod known_wrong;

/// A tag and what it says.
type Tag = (&'static str, &'static [(Property, &'static str)]);

/// The tags in the order that releases have them. A name takes one of a kind.
const KINDS: &[&[Tag]] = &[
    &[
        ("Extended", &[(Edition, "Extended")]),
        ("UNRATED", &[(Edition, "Unrated")]),
        ("Directors.Cut", &[(Edition, "Director's Cut")]),
        ("THEATRICAL", &[(Edition, "Theatrical")]),
        ("REMASTERED", &[(Edition, "Remastered")]),
        ("IMAX", &[(Edition, "IMAX")]),
        ("Final.Cut", &[(Edition, "Final Cut")]),
        ("Special.Edition", &[(Edition, "Special")]),
        ("LiMiTED", &[(Edition, "Limited")]),
    ],
    &[
        ("REPACK", &[(Other, "Proper")]),
        ("PROPER", &[(Other, "Proper")]),
        ("RERIP", &[(Other, "Proper")]),
        ("INTERNAL", &[(Other, "Internal")]),
    ],
    &[
        ("FRENCH", &[(Language, "French")]),
        ("GERMAN", &[(Language, "German")]),
        ("iTA", &[(Language, "Italian")]),
        ("SPANISH", &[(Language, "Spanish")]),
        ("RUSSIAN", &[(Language, "Russian")]),
        ("Hindi", &[(Language, "Hindi")]),
        ("MULTi", &[(Language, "mul")]),
        ("MULTi.FRENCH", &[(Language, "mul"), (Language, "French")]),
        ("German.DL", &[(Language, "German"), (Language, "mul")]),
        ("iTA.ENG", &[(Language, "Italian"), (Language, "English")]),
        ("Dual.Audio", &[(Language, "und"), (Other, "Dual Audio")]),
        ("VOSTFR", &[(SubtitleLanguage, "French")]),
        ("SUBBED", &[(SubtitleLanguage, "und")]),
        ("NORDiC", &[(SubtitleLanguage, "und")]),
        ("NORDIC", &[(SubtitleLanguage, "und")]),
        ("DUBBED", &[(Other, "Dubbed")]),
    ],
    &[
        ("1080p", &[(ScreenSize, "1080p")]),
        ("720p", &[(ScreenSize, "720p")]),
        ("2160p", &[(ScreenSize, "2160p")]),
        ("4K", &[(ScreenSize, "2160p")]),
        ("1080i", &[(ScreenSize, "1080i")]),
        ("480p", &[(ScreenSize, "480p")]),
    ],
    &[
        ("AMZN", &[(StreamingService, "Amazon Prime")]),
        ("NF", &[(StreamingService, "Netflix")]),
        ("DSNP", &[(StreamingService, "Disney+")]),
        ("HULU", &[(StreamingService, "Hulu")]),
    ],
    &[
        ("BluRay", &[(Source, "Blu-ray")]),
        ("UHD.BluRay", &[(Source, "Ultra HD Blu-ray")]),
        ("BluRay.REMUX", &[(Source, "Blu-ray"), (Other, "Remux")]),
        ("BDRemux", &[(Source, "Blu-ray"), (Other, "Remux")]),
        ("BDRip", &[(Source, "Blu-ray"), (Other, "Rip")]),
        ("WEB-DL", &[(Source, "Web")]),
        ("WEB", &[(Source, "Web")]),
        ("WEBRip", &[(Source, "Web"), (Other, "Rip")]),
        ("HDTV", &[(Source, "HDTV")]),
        ("DVDRip", &[(Source, "DVD"), (Other, "Rip")]),
        ("HDTS", &[(Source, "HD Telesync")]),
    ],
    &[
        ("HDR", &[(Other, "HDR10")]),
        ("HDR10Plus", &[(Other, "HDR10+")]),
        ("DV", &[(Other, "Dolby Vision")]),
        ("HLG", &[(Other, "HLG")]),
        ("HYBRID", &[(Other, "Hybrid")]),
        ("Open.Matte", &[(Other, "Open Matte")]),
        ("10bit", &[(ColorDepth, "10-bit")]),
        ("Hi10P", &[(ColorDepth, "10-bit")]),
        ("60fps", &[(FrameRate, "60fps")]),
    ],
    &[
        (
            "DDP5.1",
            &[(AudioCodec, "Dolby Digital Plus"), (AudioChannels, "5.1")],
        ),
        (
            "DDP.5.1",
            &[(AudioCodec, "Dolby Digital Plus"), (AudioChannels, "5.1")],
        ),
        (
            "DTS-HD.MA.5.1",
            &[(AudioCodec, "DTS-HD"), (AudioChannels, "5.1")],
        ),
        (
            "TrueHD.7.1.Atmos",
            &[(AudioCodec, "Dolby TrueHD"), (AudioChannels, "7.1")],
        ),
        (
            "TrueHD.Atmos.7.1",
            &[(AudioCodec, "Dolby Atmos"), (AudioChannels, "7.1")],
        ),
        ("AAC2.0", &[(AudioCodec, "AAC"), (AudioChannels, "2.0")]),
        ("FLAC.2.0", &[(AudioCodec, "FLAC"), (AudioChannels, "2.0")]),
        ("AC3", &[(AudioCodec, "Dolby Digital")]),
        ("DTS", &[(AudioCodec, "DTS")]),
    ],
    &[
        ("x264", &[(VideoCodec, "H.264")]),
        ("x265", &[(VideoCodec, "H.265")]),
        ("H.264", &[(VideoCodec, "H.264")]),
        ("H.265", &[(VideoCodec, "H.265")]),
        ("HEVC", &[(VideoCodec, "H.265")]),
        ("AV1", &[(VideoCodec, "AV1")]),
        ("XviD", &[(VideoCodec, "Xvid")]),
    ],
];

/// What a name has where a pair has nothing: `1080p`, `BluRay` and `x264`.
const USUAL: &[usize] = &[3, 5, 8];

#[derive(Clone, Copy, Debug)]
enum Written {
    Dots,
    Spaces,
    Underscores,
    FolderAndFile,
}

const WAYS: [Written; 4] = [
    Written::Dots,
    Written::Spaces,
    Written::Underscores,
    Written::FolderAndFile,
];

fn write(name: &str, how: Written) -> String {
    match how {
        Written::Dots => format!("{name}.mkv"),
        Written::Spaces => format!("{}.mkv", name.replace('.', " ")),
        Written::Underscores => format!("{}.mkv", name.replace('.', "_")),
        Written::FolderAndFile => format!("{name}/{name}.mkv"),
    }
}

/// What is wrong with the reading of a name that has `tags`.
fn wrong(result: &HunchResult, is_film: bool, tags: &[Tag]) -> Vec<String> {
    let mut wrong = Vec::new();
    let title = if is_film {
        "Night Ferry"
    } else {
        "Dark Harbor"
    };
    let episode_title = (!is_film).then_some("Low Tide");
    if result.title() != Some(title) {
        wrong.push(format!("title {:?}", result.title()));
    }
    if result.episode_title() != episode_title {
        wrong.push(format!("episode title {:?}", result.episode_title()));
    }
    if result.release_group() != Some("GRP") {
        wrong.push(format!("group {:?}", result.release_group()));
    }
    let said: Vec<(Property, &str)> = tags.iter().flat_map(|tag| tag.1).copied().collect();
    for &(property, value) in &said {
        // A 2160p Blu-ray is an "Ultra HD Blu-ray".
        let is_said = |v: &&str| *v == value || (property == Source && v.ends_with(value));
        if !result.all(property).iter().any(is_said) {
            wrong.push(format!("no {property:?} {value}"));
        }
    }
    // Nothing may appear that no tag says.
    for property in [
        Language,
        SubtitleLanguage,
        Edition,
        VideoCodec,
        AudioChannels,
        FrameRate,
    ] {
        for value in result.all(property) {
            if !said.contains(&(property, value)) {
                wrong.push(format!("{property:?} {value} from nowhere"));
            }
        }
    }
    wrong
}

#[test]
fn a_tag_says_the_same_beside_any_other() {
    let mut names: Vec<(String, bool, Vec<Tag>)> = Vec::new();
    for (i, kind_a) in KINDS.iter().enumerate() {
        for (j, kind_b) in KINDS.iter().enumerate().skip(i + 1) {
            for a in *kind_a {
                for b in *kind_b {
                    let tags: Vec<Tag> = (0..KINDS.len())
                        .filter_map(|kind| match kind {
                            k if k == i => Some(*a),
                            k if k == j => Some(*b),
                            k => USUAL.contains(&k).then_some(KINDS[k][0]),
                        })
                        .collect();
                    let text: Vec<&str> = tags.iter().map(|tag| tag.0).collect();
                    let text = text.join(".");
                    let film = format!("Night.Ferry.2017.{text}-GRP");
                    let episode = format!("Dark.Harbor.S01E05.Low.Tide.{text}-GRP");
                    for how in WAYS {
                        names.push((write(&film, how), true, tags.clone()));
                        names.push((write(&episode, how), false, tags.clone()));
                    }
                }
            }
        }
    }
    assert!(names.len() > 15_000, "only {} names", names.len());

    let results = known_wrong::parallel(&names, |(name, is_film, tags)| {
        let wrong = wrong(&hunch(name), *is_film, tags);
        (!wrong.is_empty()).then(|| format!("{name}: {}", wrong.join(", ")))
    });
    let wrong: Vec<String> = results.into_iter().flatten().collect();
    assert!(
        wrong.is_empty(),
        "{} of {} names are read wrong:\n  {}",
        wrong.len(),
        names.len(),
        wrong[..wrong.len().min(40)].join("\n  ")
    );
}

/// `www.site.fr` says where a file is from, and not that it is French.
#[test]
fn a_sites_ending_is_no_tag() {
    for name in [
        "www.Harbor.fr - Night Ferry (2017) WEB-DL - 1080p - AVC.mkv",
        "www.Harbor.tc - Night Ferry (2017) 1080p.mkv",
        "www.Harbor.lc - Night Ferry (2017) 1080p.mkv",
        "[www.Harbor.es] Night Ferry (2017) 1080p.mkv",
        "Night Ferry (2017) 1080p [www.Harbor.fr].mkv",
    ] {
        let result = hunch(name);
        assert_eq!(result.title(), Some("Night Ferry"), "{name}");
        assert!(result.first(Website).is_some(), "{name}");
        assert_eq!(result.languages(), Vec::<&str>::new(), "{name}");
        assert_eq!(result.subtitle_language(), None, "{name}");
        assert_eq!(result.first(AudioProfile), None, "{name}");
    }
}

/// The languages in brackets behind `Sub` are those of the subtitles.
#[test]
fn subtitle_languages_in_brackets_are_no_audio() {
    for (name, audio) in [
        ("Night Ferry (2016) BDRip 1080p Sub (Rus Eng)", &[][..]),
        ("Night Ferry (2016) BDRip 1080p Sub(Rus Eng)", &[]),
        ("Night Ferry (2016) BDRip 1080p Sub Rus Eng", &[]),
        (
            "Night Ferry [2016 BDRip 1080p] Dub + Original (Eng) + Sub (Rus Eng)",
            &["English"],
        ),
    ] {
        let result = hunch(name);
        assert_eq!(result.languages(), audio, "{name}");
        assert_eq!(
            result.subtitle_languages(),
            ["Russian", "English"],
            "{name}"
        );
    }
    let result = hunch("Night Ferry (2016) BDRip 1080p (Rus Eng)");
    assert_eq!(result.languages(), ["Russian", "English"]);
    assert_eq!(result.subtitle_language(), None);

    // `E-Subs` are English subtitles, and the bracket has the audio.
    let result = hunch("Night Ferry (2016) 720p HDRip x264 E-Subs [Hindi + Eng].mkv");
    assert_eq!(result.languages(), ["Hindi", "English"]);
    // The `E` itself is not read, so their language stays unknown.
    assert_eq!(result.subtitle_language(), Some("und"));
}

/// The `GB` of a size is no country, and the `5.1` of `5.1 GB` no channels.
#[test]
fn a_size_is_nothing_else() {
    for (name, size) in [
        ("Night Ferry (2016) 1080p BluRay x265 6.9 GB.mkv", "6.9 GB"),
        ("Night Ferry (2016) 1080p BluRay x265 5.1 GB.mkv", "5.1 GB"),
        ("Night Ferry (2016) 1080p BluRay x265 6.9GB.mkv", "6.9GB"),
    ] {
        let result = hunch(name);
        assert_eq!(result.first(Size), Some(size), "{name}");
        assert_eq!(result.first(Country), None, "{name}");
        assert_eq!(result.first(AudioChannels), None, "{name}");
    }
    for name in [
        "Night Ferry GB (2016) 1080p.mkv",
        "Night Ferry 2016 GB 1080p.mkv",
    ] {
        assert_eq!(hunch(name).first(Country), Some("GB"), "{name}");
    }
}
