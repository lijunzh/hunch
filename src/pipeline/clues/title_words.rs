//! Titles that contain a word that is also a tag: `Charlotte's Web`,
//! `The Menu`, `A Complete Unknown`.
//!
//! The title ends at the first tag, so such a word cuts it short, or leaves
//! nothing of it. The words are listed here because most tags, such as
//! `BluRay` or `x264`, are no words at all and mean the same everywhere.
//! (Every word of an English dictionary was tried as a title to find them.)
//!
//! Before the year or the episode, which end the title, such a word is part of
//! it when
//!
//! - more of the title follows: `Internal Affairs (1990)`,
//! - it is all there is: `Hybrid (2010)`, `The Extras - S01E05`, or
//! - it ends the title and isn't a tag that people put there:
//!   `Charlotte's Web (2006)`, but `Show.Name.Proper.S01E05`. In a name with
//!   tags, the only source is one: `Show.Name.Web.S01E05.1080p`.
//!
//! It stays a tag in brackets, after a dash (`Film - Extra (2017)`), and in
//! capitals when the title has none: `PROPER.Show.Name.S01E05`. Without a year
//! or an episode there is less to go by, so fewer words count.
//!
//! Cuts such as `Uncut` have their own rule (`title_words_that_look_like_cuts`)
//! and only come here when they are the whole title.

use log::trace;

use super::zone_rules::{
    after_groups, before_article, in_brackets, is_group, is_in_capitals, unmatched_text,
    year_that_ends_title,
};
use crate::matcher::span::{MatchSpan, Property, Source};
use crate::properties::title::{clean_title, is_generic_dir, is_numbered, title_of_folders};
use crate::tokenizer::TokenStream;
use crate::zone_map::ZoneMap;

/// Words that say something about a release wherever they stand, even at the
/// end of a title: `Show.Name.Complete.S01`.
const RELEASE_WORDS: &[&str] = &[
    "complete", "convert", "extras", "hybrid", "internal", "proper",
];

/// Words that are tags only among other tags.
const WORDS: &[&str] = &[
    "amazon", "cam", "custom", "extra", "hulu", "lame", "legenda", "menu", "mono", "oar", "opus",
    "pal", "rev", "stereo", "subset", "subtitle", "sup", "ultra", "viki", "vod", "web",
];

/// Words that describe an episode. They cut a title only in a name without a
/// year, an episode or tags: `Final Harbor.mkv`.
const EPISODE_WORDS: &[&str] = &["final", "pilot", "premiere", "special", "unaired"];

/// Words that belong to a tag before them: `Complete Series`, `Web Edition`.
const PARTS_OF_TAGS: &[&str] = &[
    "box",
    "boxset",
    "collection",
    "cut",
    "edition",
    "pack",
    "season",
    "seasons",
    "series",
    "set",
    "version",
];

/// What is complete: `The Complete Series`, `Complete Show Name Collection`.
const COMPLETE_THINGS: &[&str] = &[
    "box",
    "boxset",
    "collection",
    "pack",
    "saga",
    "season",
    "seasons",
    "series",
    "set",
    "trilogy",
];

/// What ends a title.
#[derive(Clone, Copy, PartialEq)]
enum End {
    /// `(2010)`
    YearInBrackets,
    Year,
    /// A season, an episode or a date.
    Episode,
    /// The first tag.
    Tag,
    /// The end of the name.
    Name,
}

/// The part of a file or folder name that can only hold a title.
struct Title {
    start: usize,
    end: usize,
    ended_by: End,
    is_file: bool,
}

/// Drop the matches that are words of a title.
pub(super) fn title_words(
    input: &str,
    fn_start: usize,
    zone_map: &ZoneMap,
    token_stream: &TokenStream,
    matches: &mut Vec<MatchSpan>,
) {
    if !matches.iter().any(|m| kind(input, m).is_some()) {
        return;
    }
    let titles = titles(input, fn_start, zone_map, token_stream, matches);
    take_article(input, &titles, matches);
    let mut words: Vec<(usize, usize)> = Vec::new();
    for title in &titles {
        let inside = |m: &&MatchSpan| title.start <= m.start && m.end <= title.end;
        let candidates = matches
            .iter()
            .filter(inside)
            .filter(|m| kind(input, m).is_some());
        for m in candidates {
            if is_word_of_title(input, fn_start, title, m, matches) {
                words.push((m.start, m.end));
            }
        }
    }
    // `Extras/Season 1/Extras - S01E05.mkv`: the file says that the folder is
    // named after a show.
    let whole_title = titles
        .iter()
        .filter(|title| title.is_file && words.iter().any(|&(start, _)| start == title.start))
        .map(|title| clean_title(&input[title.start..title.end]))
        .next();
    if let Some(name) = whole_title {
        let folders = token_stream.segments.iter().filter(|s| s.end <= fn_start);
        words.extend(
            folders
                .map(|segment| (segment.start, segment.end))
                .filter(|&(start, end)| input[start..end].eq_ignore_ascii_case(&name)),
        );
    }
    if words.is_empty() {
        return;
    }
    trace!("zone rules: words of a title: {words:?}");
    matches.retain(|m| {
        kind(input, m).is_none()
            || !words
                .iter()
                .any(|&(start, end)| start <= m.start && m.end <= end)
    });
}

/// `Show Name The Complete Series`: the article belongs to the tag.
fn take_article(input: &str, titles: &[Title], matches: &mut [MatchSpan]) {
    for title in titles {
        for index in 0..matches.len() {
            let m = &matches[index];
            let is_complete = m.property == Property::Other && m.value == "Complete";
            if !is_complete || m.start < title.start || title.end < m.end {
                continue;
            }
            let after = unmatched_text(input, m.end, title.end, matches);
            let before = &input[title.start..m.start];
            let article = before.trim_end_matches([' ', '.', '_']);
            let name = before_article(article);
            let is_tag = words(&after).all(|word| COMPLETE_THINGS.contains(&word.as_str()));
            if name.len() < article.len() && is_tag && words(name).next().is_some() {
                matches[index].start = title.start + name.len();
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Release,
    Word,
    Episode,
    Language,
    Cut,
}

/// What kind of word a match is, or `None` if it can't be one of a title.
fn kind(input: &str, m: &MatchSpan) -> Option<Kind> {
    if m.is_extension {
        return None;
    }
    let text = input.get(m.start..m.end)?;
    // `take_article` has put the article into it, so it's a tag.
    if !text.chars().all(char::is_alphabetic) {
        return None;
    }
    let lower = text.to_lowercase();
    let is_in = |words: &[&str]| words.contains(&lower.as_str());
    match m.property {
        Property::Language => Some(Kind::Language),
        Property::Edition => Some(Kind::Cut),
        _ if is_in(RELEASE_WORDS) => Some(Kind::Release),
        _ if is_in(WORDS) => Some(Kind::Word),
        Property::EpisodeDetails if is_in(EPISODE_WORDS) => Some(Kind::Episode),
        _ => None,
    }
}

/// The titles of the file and of its folders.
fn titles(
    input: &str,
    fn_start: usize,
    zone_map: &ZoneMap,
    token_stream: &TokenStream,
    matches: &[MatchSpan],
) -> Vec<Title> {
    let extension = matches.iter().find(|m| m.is_extension).map(|m| m.start);
    let segments: Vec<(usize, usize)> = token_stream
        .segments
        .iter()
        .map(|segment| (segment.start, segment.end))
        .collect();
    let mut titles = Vec::new();
    for (index, &(segment_start, segment_end)) in segments.iter().enumerate() {
        let is_file = segment_start >= fn_start;
        if !is_file && is_generic_dir(input[segment_start..segment_end].trim()) {
            continue;
        }
        let start = after_groups(input, segment_start);
        let name_end = extension
            .filter(|_| is_file)
            .map_or(segment_end, |end| end.min(segment_end));
        let own = || {
            matches
                .iter()
                .filter(|m| start <= m.start && m.end <= name_end)
        };
        let first = |is_end: &dyn Fn(&MatchSpan) -> bool| {
            own().filter(|m| is_end(m)).map(|m| m.start).min()
        };
        let year = if is_file {
            year_that_ends_title(zone_map).filter(|&year| year > start)
        } else {
            first(&|m| m.property == Property::Year)
        };
        let episode = first(&|m| {
            m.source != Source::Heuristic
                && matches!(
                    m.property,
                    Property::Season | Property::Episode | Property::Date
                )
        });
        let tag = first(&|m| {
            kind(input, m).is_none()
                && matches!(
                    m.property,
                    Property::ScreenSize
                        | Property::VideoCodec
                        | Property::AudioCodec
                        | Property::Source
                )
        });
        // A folder of seasons or discs is named after its show.
        let holds_season = !is_file
            && segments
                .get(index + 1)
                .is_some_and(|&(next, end)| end < fn_start && is_numbered(&input[next..end]));
        let is_open = |at: usize| input[..at].ends_with('(') || input[at..].starts_with('(');
        let ends = [
            year.map(|at| {
                (
                    at,
                    if is_open(at) {
                        End::YearInBrackets
                    } else {
                        End::Year
                    },
                )
            }),
            episode.map(|at| (at, End::Episode)),
            tag.map(|at| (at, End::Tag)),
            Some((
                name_end,
                if holds_season {
                    End::Episode
                } else {
                    End::Name
                },
            )),
        ];
        let Some((end, ended_by)) = ends.into_iter().flatten().min_by_key(|&(at, _)| at) else {
            continue;
        };
        // Without a year or an episode, any other match may end the title too.
        let end = if ended_by == End::Tag || ended_by == End::Name {
            first(&|m| kind(input, m).is_none()).map_or(end, |at| at.min(end))
        } else {
            end
        };
        if start < end {
            titles.push(Title {
                start,
                end,
                ended_by,
                is_file,
            });
        }
    }
    titles
}

fn is_word_of_title(
    input: &str,
    fn_start: usize,
    title: &Title,
    m: &MatchSpan,
    matches: &[MatchSpan],
) -> bool {
    let Some(kind) = kind(input, m) else {
        return false;
    };
    let text = &input[m.start..m.end];
    let before = unmatched_text(input, title.start, m.start, matches);
    let after = unmatched_text(input, m.end, title.end, matches);
    let rest = [
        &input[title.start..m.start],
        &input[m.end..title.end.max(m.end)],
    ];
    let stands_out =
        is_in_capitals(text) && rest.iter().any(|text| text.contains(char::is_lowercase));
    if stands_out || in_brackets(input, title.start, m.start) {
        return false;
    }

    let has_before = has_words(&before, &["a", "an", "the"]);
    let is_first = before.is_empty();
    let ends_at_marker = !matches!(title.ended_by, End::Tag | End::Name);
    // `Night.Ferry.Web-GRP`. A group doesn't stand before a year or an episode.
    let is_before_group = !ends_at_marker && is_group(input, m.end, &after);
    let has_after = !is_before_group
        && has_words(&after, if has_before { PARTS_OF_TAGS } else { &[] })
        // `Menu 01.mkv`
        && (ends_at_marker || after.contains(char::is_alphabetic));
    let is_after_dash = [" - ", "_-_", ".-."]
        .iter()
        .any(|dash| input[title.start..m.start].ends_with(dash));
    let is_kind_of_file = matches!(m.property, Property::EpisodeDetails)
        || (m.property == Property::Other && m.value == "Extras");
    // A file in the folder of a film or show says what it is.
    let is_named_by_folder = || {
        title.is_file
            && if is_kind_of_file {
                other_title(input, fn_start, text, matches)
            } else {
                folder_has_film(input, fn_start, matches)
            }
    };

    match kind {
        // The other rules know when a language or a cut is a word, except here.
        Kind::Language => {
            let is_name = text.starts_with(char::is_uppercase) && !is_in_capitals(text);
            let is_unclear = !ends_at_marker || !title.is_file;
            is_unclear && is_first && has_after && is_name && !is_named_by_folder()
        }
        Kind::Episode => {
            title.ended_by == End::Name && is_first && has_after && !is_named_by_folder()
        }
        Kind::Cut if has_after => !title.is_file && title.ended_by == End::Episode,
        Kind::Cut => {
            let all_are_cuts = is_first && after.is_empty();
            all_are_cuts && is_whole_title(input, fn_start, title, text, matches)
        }
        Kind::Release | Kind::Word if has_after => {
            let is_complete_thing = m.value == "Complete"
                && words(&after).any(|word| COMPLETE_THINGS.contains(&word.as_str()));
            if ends_at_marker {
                !is_complete_thing || !has_before
            } else {
                (!has_before || kind == Kind::Word) && !is_complete_thing && !is_named_by_folder()
            }
        }
        Kind::Release | Kind::Word if !has_before => {
            !is_first || is_whole_title(input, fn_start, title, text, matches)
        }
        Kind::Release => false,
        Kind::Word if is_after_dash || is_before_group => false,
        Kind::Word if ends_at_marker => !is_only_tag_of_its_kind(m, matches),
        // `Film Extra.mkv` and `Film Cam.mkv` are what they say.
        Kind::Word => {
            title.ended_by == End::Name && !is_kind_of_file && !text.eq_ignore_ascii_case("cam")
        }
    }
}

/// Whether a name with tags has no other source than `m`, or service or codec:
/// `Show.Name.Web.S01E05.1080p.x264`, but not `Charlotte's.Web.2006.BluRay`.
fn is_only_tag_of_its_kind(m: &MatchSpan, matches: &[MatchSpan]) -> bool {
    let is_technical = matches!(
        m.property,
        Property::Source | Property::StreamingService | Property::AudioCodec
    ) || matches!(m.value.as_ref(), "PAL" | "Ultra HD");
    let mut others = matches.iter().filter(|other| other.start != m.start);
    let has_tags = others.clone().any(|other| {
        matches!(
            other.property,
            Property::ScreenSize | Property::VideoCodec | Property::AudioCodec | Property::Source
        )
    });
    let is_same_kind =
        |other: &MatchSpan| other.property == m.property && m.property != Property::Other;
    is_technical && has_tags && !others.any(is_same_kind)
}

/// Whether the file's folder names a film or a season: `Film (2017)/`.
fn folder_has_film(input: &str, fn_start: usize, matches: &[MatchSpan]) -> bool {
    let Some(end) = fn_start.checked_sub(1) else {
        return false;
    };
    let start = crate::filename_start(&input[..end]);
    matches.iter().any(|m| {
        matches!(m.property, Property::Year | Property::Season) && start <= m.start && m.end <= end
    })
}

/// Whether a title of one word that is also a tag is a title at all.
fn is_whole_title(
    input: &str,
    fn_start: usize,
    title: &Title,
    text: &str,
    matches: &[MatchSpan],
) -> bool {
    match title.ended_by {
        End::YearInBrackets => true,
        // `EXTENDED.2019`
        End::Year | End::Episode if is_in_capitals(text) => false,
        End::Year | End::Episode => {
            !title.is_file || !other_title(input, fn_start, &input[title.start..title.end], matches)
        }
        End::Tag | End::Name => false,
    }
}

/// Whether the folders give the file another title than `text`:
/// `Night Ferry (2017)/Uncut.2017.mkv`.
fn other_title(input: &str, fn_start: usize, text: &str, matches: &[MatchSpan]) -> bool {
    let path = &input[..fn_start];
    let own = clean_title(text).to_lowercase();
    let folders: Vec<&str> = path.split(['/', '\\']).filter(|f| !f.is_empty()).collect();
    let has_own_folder = folders.iter().enumerate().any(|(index, folder)| {
        let name = folder.split(" (").next().unwrap_or_default().trim();
        // `Show/Extras/` holds the show's extras, `tv/Extras/` is a show.
        let is_in_show = || index > 0 && !is_generic_dir(folders[index - 1]);
        let holds_folders = index + 1 < folders.len();
        name.to_lowercase() == own && (holds_folders || !is_generic_dir(folder) || !is_in_show())
    });
    !has_own_folder
        && title_of_folders(path, matches).is_some_and(|title| title.to_lowercase() != own)
}

/// The words in `text`, in lower case.
fn words(text: &str) -> impl Iterator<Item = String> {
    text.split(|c: char| !c.is_alphanumeric() && c != '\'')
        .filter(|word| word.chars().any(char::is_alphanumeric))
        .map(str::to_lowercase)
}

/// Whether there are words in `text` other than `ignored`.
fn has_words(text: &str, ignored: &[&str]) -> bool {
    words(text).any(|word| !ignored.contains(&word.as_str()))
}
