//! Extras of a film or show: trailers, featurettes, deleted scenes.
//!
//! Media servers know them by the folder they are in
//! (`Film (2017)/Featurettes/On the Set.mkv`) or by the end of their name
//! (`Film (2017)-trailer.mkv`). The names are Jellyfin's
//! (`Emby.Naming/Common/NamingOptions.cs`), and a few that collections use.
//!
//! An extra has the type `extra`, its kind in `other`, the title of the film
//! or show it belongs to, and its own name as the bonus title. A sample is an
//! extra, too, but keeps what its name says about the release.
//!
//! ## Why this lives in Rust (not `src/rules/`)
//!
//! Whether a folder holds extras depends on the folder above it, and the
//! file's own name must be claimed as a whole before its words are read as
//! tags.

use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use crate::matcher::span::{MatchSpan, Property};
use crate::pipeline::clues::zone_rules::{is_in_capitals, year_that_ends_title};
use crate::properties::title::{clean_bonus_title, clean_title, title_of_folders};
use crate::zone_map::ZoneMap;

/// Folders for extras. The names marked `false` are also names of collections
/// (`/media/shorts/Film.mkv`), so the folder above has to name a film.
const FOLDERS: &[(&str, &str, bool)] = &[
    ("trailers", "Trailer", true),
    ("trailer", "Trailer", true),
    ("behind the scenes", "Behind the Scenes", true),
    ("deleted scenes", "Deleted Scene", true),
    ("featurettes", "Featurette", true),
    ("featurette", "Featurette", true),
    ("extras", "Extras", true),
    ("extra", "Extras", true),
    ("bonus", "Extras", true),
    ("特典映像", "Extras", true),
    ("映像特典", "Extras", true),
    ("特典", "Extras", true),
    ("interviews", "Interview", false),
    ("scenes", "Scene", false),
    ("shorts", "Short", false),
    ("clips", "Clip", false),
    ("other", "Extras", false),
];

/// The folder for extras that `name` is. Packs decorate it to have it listed first or
/// last: `...Extras`, `_Extras`, `[Extras]`.
fn folder_for_extras(name: &str) -> Option<&'static (&'static str, &'static str, bool)> {
    let is_decoration =
        |c: char| c.is_whitespace() || matches!(c, '.' | '_' | '[' | ']' | '(' | ')' | '{' | '}');
    let name = name.trim_matches(is_decoration).to_lowercase();
    FOLDERS.iter().find(|(folder, ..)| *folder == name)
}

/// Whether the file is right in a folder that only holds extras.
pub(crate) fn is_in_folder_of_extras(input: &str) -> bool {
    let folder = input.rsplit(['/', '\\']).nth(1).unwrap_or_default();
    only_holds_extras(folder)
}

/// Whether a folder with this name only holds extras, wherever it is.
pub(crate) fn only_holds_extras(folder: &str) -> bool {
    folder_for_extras(folder).is_some_and(|(_, _, is_clear)| *is_clear)
}

/// Endings such as `-featurette`. The words marked `false` can also end a title
/// (`A Crime-scene`) or be a release group. They only count in the folder of a
/// film or after a year or an episode, and not behind tags.
const ENDINGS: &[(&str, &str, bool)] = &[
    ("trailer", "Trailer", true),
    ("behindthescenes", "Behind the Scenes", true),
    ("deletedscene", "Deleted Scene", true),
    ("deletedscenes", "Deleted Scene", true),
    ("featurette", "Featurette", true),
    // What `clutter` writes behind the title of a video.
    ("movieclip", "Clip", true),
    ("interview", "Interview", false),
    ("deleted", "Deleted Scene", false),
    ("scene", "Scene", false),
    ("short", "Short", false),
    ("clip", "Clip", false),
    ("extra", "Extras", false),
    ("other", "Extras", false),
];

/// What the words after a film's year can say: `Film (2017) - Trailer`.
const PHRASES: &[(&str, &str)] = &[
    ("trailer", "Trailer"),
    ("trailers", "Trailer"),
    ("featurette", "Featurette"),
    ("behind the scenes", "Behind the Scenes"),
    ("making of", "Behind the Scenes"),
    ("deleted scene", "Deleted Scene"),
    ("deleted scenes", "Deleted Scene"),
    ("interview", "Interview"),
];

/// The word at the end of a file's name and what may stand before and after
/// it: `-featurette`, ` - Trailer`, `.trailer.en.srt`.
static ENDING: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?P<dash>\s-\s?|[-._])(?P<word>[A-Za-z]+)(?:\.[a-z]{2,3}(?:-[A-Za-z]{2,4})?)?(?:\.[A-Za-z0-9]{2,4})?$",
    )
    .expect("ENDING regex is valid")
});

/// A year and ids between a title and the words after it.
static YEAR_AND_IDS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^[\s._]*(?:[(\[]?(?:19|20)\d{2}[)\]]?)?(?:[\s._]*[\[{][^\[\]{}/\\]*[\]}])*[\s._–—-]*",
    )
    .expect("YEAR_AND_IDS regex is valid")
});

/// Where the ending of an extra starts, with its dash, in a name with tags:
/// `Film.2017.1080p-GRP-trailer.mkv`. The release group is before it.
pub(crate) fn ending_after_tags(input: &str, matches: &[MatchSpan]) -> Option<usize> {
    let fn_start = crate::filename_start(input);
    let (start, ..) = find_ending(input, matches)?;
    let is_tag =
        |m: &MatchSpan| TAGS.contains(&m.property) && fn_start <= m.start && m.end <= start;
    matches.iter().any(is_tag).then_some(start)
}

/// An extra, and the title of its film or show if only a folder names it.
pub(crate) struct Extra {
    pub(crate) title: Option<String>,
}

/// Mark a film's or show's extra: push its kind and its own name, and drop
/// what was read into that name.
pub(crate) fn mark(input: &str, zone_map: &ZoneMap, matches: &mut Vec<MatchSpan>) -> Option<Extra> {
    let fn_start = crate::filename_start(input);
    if is_sample(input, fn_start, matches) {
        // `Dark.Harbor.S01E05.720p-GRP/sample-dark.harbor.s01e05.mkv`
        let is_first = input[fn_start..].to_lowercase().starts_with("sample");
        let title = (is_first && names_film(input, matches))
            .then(|| title_of_folders(&input[..fn_start], matches))
            .flatten();
        return Some(Extra { title });
    }
    // `Trailers/Trailer.mkv` has no name of its own.
    let mut is_nameless = false;
    let (owner, own_name) = if let Some((_, start, end, kind)) = find_ending(input, matches) {
        // The film's folder is this one, or the one above `Trailers/`.
        let folder = find_folder(input, fn_start, matches).map(|(start, ..)| start);
        let owner = folder.or(names_film(input, matches).then_some(fn_start));
        claim(matches, start, end, kind);
        (owner, own_name(input, zone_map, matches, owner, start))
    } else if let Some((start, end, kind)) = find_folder(input, fn_start, matches) {
        claim(matches, start, end, kind);
        let mut own_name = own_name(input, zone_map, matches, Some(start), input.len());
        if let Some((name_start, name_end)) = own_name
            && phrase(&input[name_start..name_end]).is_some_and(|(_, whole)| whole)
        {
            claim(matches, name_start, name_end, kind);
            is_nameless = name_start == fn_start;
            own_name = None;
        }
        (Some(start), own_name)
    } else {
        let (start, end, kind, whole) = find_words(input, fn_start, zone_map, matches)?;
        claim(matches, start, end, kind);
        (None, (!whole).then_some((start, end)))
    };

    let is_nameless = is_nameless
        || matches
            .iter()
            .any(|m| m.start == fn_start && m.property == Property::Other && m.value == "Trailer");
    let title = owner
        .filter(|_| is_nameless || own_name.is_some_and(|(start, _)| start == fn_start))
        .and_then(|owner| title_of_folders(&input[..owner], matches));
    // `Night Ferry (2017) - Season 2 - Trailer`: the season is no name.
    let is_season = |(start, end): &(usize, usize)| {
        let mut seasons = matches.iter().filter(|m| m.property == Property::Season);
        seasons.any(|m| m.start == *start && m.end == *end)
    };
    if let Some((start, end)) = own_name.filter(|name| !is_season(name)) {
        name(input, matches, start, end);
    }
    Some(Extra { title })
}

static WITH_SAMPLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:\b(?:with|incl|including|and|plus|no)[\W_]+|[+&][\W_]*)sample$")
        .expect("WITH_SAMPLE regex is valid")
});

static BARE_SAMPLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(sample[\s_-]?\d?\d?)(?:\.[a-z]{2,3})?(?:\.[a-z][a-z0-9]{1,3})?$")
        .expect("BARE_SAMPLE regex is valid")
});

/// `Film.2017.1080p-GRP-sample.mkv`, `sample-film.2017.1080p-grp.mkv`, and what is in a
/// folder called `Sample` and has the word in its own name. A release `With.Sample` is the film.
fn is_sample(input: &str, fn_start: usize, matches: &mut Vec<MatchSpan>) -> bool {
    let name = &input[fn_start..];
    let is_word = |text: &str| text.eq_ignore_ascii_case("sample");
    let folder_end = input[..fn_start].trim_end_matches(['/', '\\']).len();
    let folder_start = crate::filename_start(&input[..folder_end]);
    let folder = &input[folder_start..folder_end];
    // The folder alone isn't enough: some hold the film itself, too. `Sample/Sample S01E05.mkv`
    // is a show.
    let in_folder = (is_word(folder) || folder.eq_ignore_ascii_case("samples"))
        && name
            .split(|c: char| !c.is_alphanumeric())
            .skip(1)
            .any(is_word);
    // `sample.mkv`, `Sample1.en.srt`, but not `Sample.2019.1080p.mkv`.
    let bare = BARE_SAMPLE.captures(name).and_then(|cap| cap.get(1));
    let own = |m: &&MatchSpan| m.start >= fn_start;
    let is_tag = |m: &MatchSpan| TAGS.contains(&m.property);
    let is_number = |m: &MatchSpan| {
        matches!(
            m.property,
            Property::Year | Property::Season | Property::Episode
        )
    };
    let is_tag_at = |at: usize| {
        matches
            .iter()
            .any(|m| m.start == at && (is_tag(m) || m.is_extension))
    };
    // Not the words of a title: `Dark.Harbor.S01E05.Free.Sample.1080p.mkv`.
    let is_named = matches.iter().filter(own).any(|m| {
        let is_last = input[m.end..].rfind('.').is_none_or(|at| at == 0);
        let before = |other: &&MatchSpan| fn_start <= other.start && other.end <= m.start;
        let last = matches
            .iter()
            .filter(before)
            .filter(|m| is_tag(m) || is_number(m));
        let last = last.max_by_key(|other| other.end);
        m.property == Property::Other
            && m.value == "Sample"
            && last.is_some_and(|other| {
                (is_last && is_tag(other))
                    || (is_number(other) && other.end + 1 == m.start && is_tag_at(m.end + 1))
            })
            && !WITH_SAMPLE.is_match(&input[fn_start..m.end])
    });
    let is_release = matches
        .iter()
        .filter(own)
        .any(|m| is_tag(m) || is_number(m));
    let starts = is_release
        && name
            .split_once('-')
            .is_some_and(|(first, _)| is_word(first));
    if let Some(bare) = bare {
        claim(matches, fn_start, fn_start + bare.end(), "Sample");
    } else if starts {
        claim(matches, fn_start, fn_start + "sample".len(), "Sample");
    } else if in_folder && !is_named {
        claim(matches, folder_start, folder_end, "Sample");
    }
    bare.is_some() || starts || in_folder || is_named
}

/// `Film (2017)-trailer.mkv`: (start with the dash, start, end, kind).
fn find_ending(input: &str, matches: &[MatchSpan]) -> Option<(usize, usize, usize, &'static str)> {
    let fn_start = crate::filename_start(input);
    let cap = ENDING.captures(&input[fn_start..])?;
    let (dash, word) = (cap.name("dash")?, cap.name("word")?);
    let before = &input[fn_start..fn_start + dash.start()];
    let (start, end) = (fn_start + word.start(), fn_start + word.end());
    let is_trailer = word.as_str().eq_ignore_ascii_case("trailer");
    // ` -trailer` is what `clutter` writes behind the title of a video.
    let is_attached = dash.as_str() == "-" || is_trailer && dash.as_str() == " -";
    // Other words are only read as they are documented, `-short`, because
    // `The-Big-Short` ends like that too.
    let (_, kind, is_clear) = *ENDINGS
        .iter()
        .find(|(name, ..)| *name == word.as_str() || (is_trailer && *name == "trailer"))?;
    let has = |properties: &[Property]| {
        let mut own = matches.iter().filter(|m| m.start >= fn_start);
        own.any(|m| properties.contains(&m.property))
    };
    let is_name = match (is_trailer, is_attached) {
        // An episode can be called "Trailer".
        (true, false) => !has(&[Property::Episode]),
        (true, true) => true,
        (false, _) => {
            let has_film = names_film(input, matches)
                || has(&[Property::Year, Property::Season, Property::Episode]);
            is_attached && (is_clear || (has_film && !has(TAGS)))
        }
    };
    let title = clean_title(before).to_lowercase();
    let is_title = matches!(title.as_str(), "" | "a" | "an" | "the");
    (is_name && !is_title).then_some((fn_start + dash.start(), start, end, kind))
}

/// The folder of a film's or show's extras that a file is in, or in a folder
/// of: `Show/Featurettes/Season 1/On the Set.mkv`.
fn find_folder(
    input: &str,
    fn_start: usize,
    matches: &[MatchSpan],
) -> Option<(usize, usize, &'static str)> {
    let has = |property| {
        let mut own = matches.iter().filter(|m| m.start >= fn_start);
        own.any(|m| m.property == property)
    };
    // A file with a season and an episode is one, wherever it is.
    if has(Property::Season) && has(Property::Episode) {
        return None;
    }
    let end = fn_start.checked_sub(1)?;
    let start = crate::filename_start(&input[..end]);
    let parent = start
        .checked_sub(1)
        .map(|end| (crate::filename_start(&input[..end]), end));
    let folders = std::iter::once((start, end, true)).chain(parent.map(|(s, e)| (s, e, false)));
    for (start, end, is_direct) in folders {
        let Some((name, kind, is_clear)) = folder_for_extras(&input[start..end]) else {
            continue;
        };
        // Bonus discs number their files, and that is all there is to go by.
        if (!name.is_ascii() || !is_direct) && has(Property::Episode) {
            return None;
        }
        let owner = &input[..start];
        let is_owned = names_film(owner, matches) || belongs_to_title(owner, matches);
        if is_owned && (*is_clear || (is_direct && names_film(owner, matches))) {
            return Some((start, end, *kind));
        }
    }
    // `trailer.mkv` in the folder of its film.
    let words = own_words(input, fn_start, matches);
    let is_trailer = words.eq_ignore_ascii_case("trailer");
    let is_owned = is_trailer && belongs_to_title(&input[..fn_start], matches);
    is_owned.then_some((fn_start, fn_start + words.len(), "Trailer"))
}

/// `Film (2017) - Trailer`, `Film.2017.Trailer.1080p`, `Show S01 - Trailer`:
/// (start, end, kind, whether the words say nothing else).
fn find_words(
    input: &str,
    fn_start: usize,
    zone_map: &ZoneMap,
    matches: &[MatchSpan],
) -> Option<(usize, usize, &'static str, bool)> {
    let own = |property| {
        let own = matches.iter().filter(|m| m.start >= fn_start);
        own.filter(move |m| m.property == property)
    };
    if own(Property::Episode).next().is_some() || own(Property::Date).next().is_some() {
        return None;
    }
    let season = own(Property::Season).map(|m| m.end).max();
    let year = || {
        year_that_ends_title(zone_map).filter(|&start| start > fn_start)?;
        zone_map.year.as_ref().map(|year| year.end)
    };
    let marker = season.or_else(year)?;
    let gap = YEAR_AND_IDS.find(&input[marker..])?;
    let start = marker + gap.end();
    let words = own_words(input, start, matches);
    let (kind, whole) = phrase(words)?;
    // Without a dash, only "Trailer" is clear enough.
    let has_dash = gap.as_str().contains(['-', '–', '—']);
    (has_dash || kind == "Trailer").then_some((start, start + words.len(), kind, whole))
}

/// The kind that words name, and whether they are no name: "Trailer" is none,
/// but "Official Trailer 2" and "Making Of" are.
fn phrase(words: &str) -> Option<(&'static str, bool)> {
    let words = clean_bonus_title(words).to_lowercase();
    if let Some((_, kind)) = PHRASES.iter().find(|(name, _)| *name == words) {
        return Some((kind, words != "making of"));
    }
    let name = words.trim_end_matches(|c: char| c.is_ascii_digit() || c == ' ' || c == '#');
    name.ends_with("trailer").then_some(("Trailer", false))
}

const TAGS: &[Property] = &[
    Property::ScreenSize,
    Property::VideoCodec,
    Property::AudioCodec,
    Property::Source,
];

/// The words from `start` up to the first tag, bracket or extension.
fn own_words<'a>(input: &'a str, start: usize, matches: &[MatchSpan]) -> &'a str {
    let is_end = |m: &&MatchSpan| {
        let text = &input[m.start..m.end];
        let is_word = m.property == Property::Source
            && (!is_in_capitals(text) || text.eq_ignore_ascii_case("tv"));
        let is_tag = TAGS.contains(&m.property) && !is_word;
        is_tag || m.is_extension || m.property == Property::SubtitleLanguage
    };
    let end = matches
        .iter()
        .filter(|m| m.start >= start)
        .filter(is_end)
        .map(|m| m.start)
        .min()
        .unwrap_or(input.len());
    let words = input[start..end].split(['(', '[', '{']).next();
    words
        .unwrap_or_default()
        .trim_end_matches([' ', '.', '_', '-', '–', '—'])
}

/// The span of a file's own name, without the title of its film or show:
/// "Low Tide" in `Film (2017)/Featurettes/Film - Low Tide.mkv`.
fn own_name(
    input: &str,
    zone_map: &ZoneMap,
    matches: &[MatchSpan],
    owner: Option<usize>,
    limit: usize,
) -> Option<(usize, usize)> {
    let fn_start = crate::filename_start(input);
    let file = &input[fn_start..];
    if file.starts_with('[') {
        return None;
    }
    let owner = owner
        .and_then(|owner| title_of_folders(&input[..owner], matches))
        .map(|title| clean_title(&title).to_lowercase());
    let after_owner = owner.as_ref().and_then(|owner| {
        let cuts = file.match_indices([' ', '.', '_', '-']).map(|(at, _)| at);
        cuts.take_while(|&at| at <= owner.len() + 8)
            .find(|&at| clean_title(&file[..at]).to_lowercase() == *owner)
    });
    let has_own_title = matches
        .iter()
        .any(|m| m.start >= fn_start && matches!(m.property, Property::Year | Property::Season));
    let title_end = match after_owner {
        Some(at) => fn_start + at,
        None if has_own_title => year_that_ends_title(zone_map).filter(|&at| at > fn_start)?,
        None if owner.is_some() => fn_start,
        None => return None,
    };
    let start = if title_end == fn_start {
        fn_start
    } else {
        title_end + YEAR_AND_IDS.find(&input[title_end..])?.end()
    };
    let words = own_words(input, start, matches);
    let end = (start + words.len()).min(limit);
    let words = input
        .get(start..end)?
        .trim_end_matches([' ', '.', '_', '-']);
    words
        .contains(char::is_alphabetic)
        .then_some((start, start + words.len()))
}

/// Whether the folders in `path` say that they hold one film or show: with a
/// year, a season or tags.
fn names_film(path: &str, matches: &[MatchSpan]) -> bool {
    let end = crate::filename_start(path);
    let Some(start) = end
        .checked_sub(1)
        .map(|end| crate::filename_start(&path[..end]))
    else {
        return false;
    };
    matches.iter().any(|m| {
        let is_sign =
            matches!(m.property, Property::Year | Property::Season) || TAGS.contains(&m.property);
        is_sign && start <= m.start && m.end <= end
    })
}

/// Whether the folder that ends `path` can be a title. A user's home is not.
fn belongs_to_title(path: &str, matches: &[MatchSpan]) -> bool {
    let mut folders = path.rsplit(['/', '\\']).filter(|name| !name.is_empty());
    let folder = folders.next().unwrap_or_default();
    let above = folders.next().unwrap_or_default().to_lowercase();
    let is_home = matches!(above.as_str(), "home" | "users");
    let own = path.trim_end_matches(['/', '\\']);
    let start = crate::filename_start(own);
    !is_home
        && !folder.is_empty()
        && title_of_folders(&path[start..], &shifted(matches, start)).is_some()
}

/// Matches as seen from `start`.
fn shifted(matches: &[MatchSpan], start: usize) -> Vec<MatchSpan> {
    let mut shifted: Vec<MatchSpan> = matches
        .iter()
        .filter(|m| m.start >= start)
        .cloned()
        .collect();
    for m in &mut shifted {
        m.start -= start;
        m.end -= start;
    }
    shifted
}

/// Put `kind` in place of whatever was read between `start` and `end`.
fn claim(matches: &mut Vec<MatchSpan>, start: usize, end: usize, kind: &'static str) {
    matches.retain(|m| m.end <= start || end <= m.start);
    matches.push(MatchSpan::new(start, end, Property::Other, kind));
}

/// Make the text between `start` and `end` the bonus title. Its words are not
/// tags and its numbers not episodes; only marks such as `PV` or `NCOP` stay.
fn name(input: &str, matches: &mut Vec<MatchSpan>, start: usize, end: usize) {
    let value = clean_bonus_title(&input[start..end]);
    if value.is_empty() {
        return;
    }
    matches.retain(|m| {
        let is_mark =
            m.property == Property::EpisodeDetails && is_in_capitals(&input[m.start..m.end]);
        let is_kind =
            m.property == Property::Other && m.start >= start && m.end <= end && is_extra(&m.value);
        m.end <= start || end <= m.start || is_mark || is_kind
    });
    matches.push(MatchSpan::new(start, end, Property::BonusTitle, value));
}

/// Whether a mark names what a disc holds beside the episodes. A special or an OVA
/// is an episode for many apps, so it is not one of these.
pub(crate) fn is_extra_of_disc(m: &MatchSpan) -> bool {
    m.property == Property::EpisodeDetails
        && matches!(
            m.value.as_str(),
            "NCOP" | "NCED" | "OP" | "ED" | "PV" | "CM" | "Menu" | "Interview"
        )
}

/// The `01` of `[PV][01]` counts the previews, not the episodes.
pub(crate) fn drop_own_numbers(input: &str, matches: &mut Vec<MatchSpan>) {
    let numbers: Vec<_> = matches
        .iter()
        .filter(|m| is_extra_of_disc(m) && input[..m.start].ends_with('['))
        .filter_map(|m| {
            let start = m.end + input[m.end..].strip_prefix("][").map(|_| 2)?;
            Some(start..start + input[start..].find(']')?)
        })
        .collect();
    matches.retain(|m| {
        let is_own = |number: &Range<usize>| number.start <= m.start && m.end <= number.end;
        m.property != Property::Episode || !numbers.iter().any(is_own)
    });
}

fn is_extra(value: &str) -> bool {
    PHRASES.iter().any(|(_, kind)| *kind == value)
}
