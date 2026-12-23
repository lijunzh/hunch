//! Words that are tags and also belong to titles: `Charlotte's Web`,
//! `The Menu`, `A Complete Unknown`.
//!
//! Up to 2.8.1 such a word ended the title. Every word is tried in every place
//! of a title, and where it is a tag. To find words that are missing here, run
//! a dictionary through the same names.

use hunch::Property::{self, *};
use hunch::hunch;

/// A word and what it says as a tag.
const WORDS: &[(&str, Property, &str)] = &[
    ("Amazon", StreamingService, "Amazon Prime"),
    ("Cam", Source, "Camera"),
    ("Complete", Other, "Complete"),
    ("Convert", Other, "Converted"),
    ("Custom", SubtitleLanguage, "und"),
    ("Extra", Other, "Extras"),
    ("Extras", Other, "Extras"),
    ("Hulu", StreamingService, "Hulu"),
    ("Hybrid", Other, "Hybrid"),
    ("Internal", Other, "Internal"),
    ("Menu", EpisodeDetails, "Menu"),
    ("Opus", AudioCodec, "Opus"),
    ("Pal", Other, "PAL"),
    ("Proper", Other, "Proper"),
    ("Rev", Other, "Revised"),
    ("Ultra", Other, "Ultra HD"),
    ("Web", Source, "Web"),
];

/// `{}` is the word. The title is what stands before the `|`.
const TITLES: &[&str] = &[
    "{}|.2019.1080p.BluRay.x264-GRP.mkv",
    "{}| (2019).mkv",
    "{}|.S01E05.1080p.WEB-DL.x264-GRP.mkv",
    "{}| - S01E05.mkv",
    "The.{}|.2019.1080p.BluRay.x264-GRP.mkv",
    "The {}| - S01E05.mkv",
    "{}.Harbor|.2019.1080p.BluRay.x264-GRP.mkv",
    "{} Harbor| (2019).mkv",
    "{}.Harbor|.S01E05.1080p.WEB-DL.x264-GRP.mkv",
    "{} Harbor| - S01E05.mkv",
    "{}.Harbor|.1080p.BluRay.x264-GRP.mkv",
    "{} Harbor|.mkv",
    "A {} Harbor| (2019).mkv",
    "Night.{}.Harbor|.2019.1080p.BluRay.x264-GRP.mkv",
    "Night {} Harbor| - S01E05.mkv",
];

#[test]
fn words_of_a_title() {
    let mut wrong = Vec::new();
    for &(word, property, value) in WORDS {
        for form in TITLES {
            let (title, rest) = form.split_once('|').expect("a title");
            let title = title.replace("{}", word);
            let name = format!("{title}{rest}");
            let result = hunch(&name);
            // The other tags may say the same: `Web.S01E05.WEB-DL`.
            let is_tag = result.all(property).contains(&value) && !rest.contains("WEB");
            if result.title() != Some(title.replace('.', " ").as_str()) || is_tag {
                wrong.push(format!("{name}: {:?}", result.title()));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// Tags that releases have before the year or at the start of the name.
const IN_CAPITALS: &[&str] = &[
    "CAM", "COMPLETE", "EXTRAS", "HYBRID", "INTERNAL", "PAL", "PROPER", "WEB",
];

#[test]
fn tags_stay_tags() {
    let mut names = Vec::new();
    for &(word, property, value) in WORDS {
        let capitals = word.to_uppercase();
        let mut forms = vec![
            format!("[{word}] Night Harbor (2019).mkv"),
            format!("Night.Harbor.2019.{word}.1080p.x264-GRP.mkv"),
            format!("Night.Harbor.2019.{capitals}.1080p.x264-GRP.mkv"),
        ];
        if IN_CAPITALS.contains(&capitals.as_str()) {
            forms.push(format!("{capitals}.Night.Harbor.2019.1080p.x264-GRP.mkv"));
            forms.push(format!("Night.Harbor.{capitals}.2019.1080p.x264-GRP.mkv"));
        }
        names.extend(forms.into_iter().map(|name| (name, property, value)));
    }
    let mut wrong = Vec::new();
    for (name, property, value) in names {
        let result = hunch(&name);
        let tags = result.all(property);
        if result.title() != Some("Night Harbor") || !tags.contains(&value) {
            wrong.push(format!("{name}: {:?}, {tags:?}", result.title()));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

#[test]
fn abbreviations_of_two_letters_keep_their_dots() {
    // Some of them are tags without the dots: "TS", "DV", "HC".
    for first in 'A'..='Z' {
        for second in 'A'..='Z' {
            let short = format!("{first}.{second}.");
            let film = hunch(&format!("{short} Harbor (2019).mkv"));
            assert_eq!(film.title(), Some(format!("{short} Harbor").as_str()));
            let show = hunch(&format!("Harbor {short} - S01E05.mkv"));
            assert_eq!(show.title(), Some(format!("Harbor {short}").as_str()));
        }
    }
}
