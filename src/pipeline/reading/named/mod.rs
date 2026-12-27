//! Types that a name doesn't give away, so that the caller names them: music videos,
//! audiobooks, podcasts and sport. A music video looks like a film, an audiobook like an album.
//! Music without a sound file's ending is read here, too. Its name can give it away ([`is_music`]).
//!
//! One reading serves all of them. It takes a name apart once: into the names between its dashes
//! and pipes, and the marks among them: a day, a number or a year ([`marks`]). The type only
//! says which part is whose ([`sides`]).

mod folders;
mod marks;
mod sides;
mod tags;

use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use self::folders::Folders;
use self::marks::{is_glued, year_behind};
use self::sides::{Part, Parts, track_at_end};
pub(super) use self::tags::end_behind_year;
use self::tags::{is_whole_book, tags_of, title_part};
use super::music::{self, value};
use super::{Reading, names};
use crate::hunch_result::{Confidence, HunchResult, MediaType};
use crate::matcher::span::{MatchSpan, Property};
use crate::properties::episodes::letters;

/// `\d` is only 0 to 9 here, because numbers like `１２` can't be read as such.
fn regex(pattern: &str) -> Regex {
    Regex::new(&pattern.replace(r"\d", "[0-9]")).expect("the regex is valid")
}

const OPEN: [char; 4] = ['(', '[', '{', '【'];
const CLOSED: [char; 4] = [')', ']', '}', '】'];

/// The bracket that is still open at the end of a text.
fn open_bracket(text: &str) -> Option<usize> {
    let open = text.rfind(OPEN)?;
    (!text[open..].contains(CLOSED)).then_some(open)
}

/// Which part of a name is whose.
#[derive(Clone, Copy, PartialEq)]
enum Sides {
    /// `Harbor Lights - Low Tide`: the artist and the song
    ArtistFirst,
    /// `Night Ferry - Mara Quill`, `Night Ferry by Mara Quill`: the author is the side that looks
    /// more like a person, or else the first
    Author,
    /// `Harbor Talk 12 - Low Tide`: the show or league and its episode or game
    AroundNumber,
}

/// What sets a type apart.
#[derive(Clone, Copy)]
pub(crate) struct Kind {
    media_type: MediaType,
    sides: Sides,
    /// Words that say what the file is
    words: &'static Regex,
}

/// `None` for films, episodes and extras.
pub(crate) fn kind_of(media_type: MediaType) -> Option<Kind> {
    // `Official Video`, `[Audiobook]`: the title ends in front of them.
    fn words(words: &str) -> Regex {
        regex(&format!(r"(?i)(?:^|[\s._(\[{{-]+)(?:{words})\b"))
    }
    static OF_VIDEO: LazyLock<Regex> = LazyLock::new(|| {
        words("official|music video|video|full song|full hd|hd|hq|lyrics?|explicit")
    });
    static OF_BOOK: LazyLock<Regex> = LazyLock::new(|| {
        words("audio ?book|unabridged|abridged|audible|narrated|mp3|m4b|full cast")
    });
    static OF_PODCAST: LazyLock<Regex> = LazyLock::new(|| words(r"\d{2,3} ?kbps"));
    static OF_SPORT: LazyLock<Regex> = LazyLock::new(|| words("ppv|web|a?hdtv|full race|multi"));
    let (sides, words) = match media_type {
        MediaType::Music | MediaType::MusicVideo => (Sides::ArtistFirst, &OF_VIDEO),
        MediaType::Audiobook => (Sides::Author, &OF_BOOK),
        MediaType::Podcast => (Sides::AroundNumber, &OF_PODCAST),
        MediaType::Sport => (Sides::AroundNumber, &OF_SPORT),
        _ => return None,
    };
    Some(Kind {
        media_type,
        sides,
        words,
    })
}

/// Read a name as the type that the caller gave.
pub(crate) fn read(path: &str, kind: Kind, tags: &[MatchSpan]) -> Reading {
    let (folders, file) = names(path);
    let mut reading = Reading::default();
    let mut folders = Folders::new(path, folders, kind);
    let is_album = kind.media_type == MediaType::Music && is_album(path, tags);
    let mut whole = file.clone();
    let mut name = title_part(path, file.clone(), tags, kind.sides);
    let mut parts = Parts::new(path, name.clone(), kind, !folders.names.is_empty());
    // Keep both years of `Best 1991 - 2004` in the title, as in a folder of songs.
    if is_album
        && let Some(year) = &parts.marks.year
        && year.end == name.end
        && let Some(title) = parts.names.last_mut()
        && path[title.text.clone()].ends_with(|c: char| c.is_ascii_digit())
        && let Some(range) = music::album_year_range(path, title.text.start..name.end, tags)
    {
        title.text.end = range.end;
        parts.marks.year = None;
    }
    // The usual split drops a title made of signs, leaving just the artist.
    if is_album
        && parts.names.len() == 1
        && let Some(album) = music::read_symbol_album(path, file.clone(), tags)
    {
        return album;
    }
    let stem = trim(path, name.clone());
    let text_of = |part: &Range<usize>| clean(path, part.clone(), kind, &stem);
    // `Mara Quill/Night Ferry/03 - Low Tide.mp3` is a part of the book "Night Ferry", and so are
    // `03.m4b` and `Mara Quill - 2017 - Night Ferry/Night Ferry - Harbor 2.m4b`, but
    // `Mara Quill/Harbor/02 - Night Ferry.m4b` is a book.
    let letters_of = |part: &Part| letters(&text_of(&part.text));
    let own: String = parts.names.iter().map(letters_of).collect();
    let is_of_book = |book: &Range<usize>| {
        let title = title_part(path, book.clone(), tags, kind.sides);
        let names = Parts::new(path, title.clone(), kind, false).names;
        let is_title = |part: &Part| names.len() > 1 && own.starts_with(&letters_of(part));
        letters(&text_of(&title)).ends_with(&own) || names.last().is_some_and(is_title)
    };
    let is_part = folders.names.last().is_some_and(is_of_book)
        || !is_whole_book(path) && (parts.track.is_some() || folders.names.len() > 1);
    if kind.sides == Sides::Author && parts.track.is_none() {
        let book = folders.names.last().filter(|_| is_part);
        parts.track = track_at_end(&path[stem.clone()], book.map(|book| &path[book.clone()]))
            .map(|track| stem.start + track.start..stem.start + track.end);
    }
    reading.add_track(path, &parts);
    let disc = parts.disc.take();
    // `Mara Quill/Night Ferry/Night Ferry (2017) - 03.mp3`
    let of_file = parts.marks.year.clone();
    let of_file = of_file.filter(|year| path[..year.start].ends_with(OPEN));
    if kind.sides == Sides::Author
        && is_part
        && let Some(book) = folders.take_book()
    {
        whole = book;
        name = title_part(path, whole.clone(), tags, kind.sides);
        parts = Parts::new(path, name.clone(), kind, !folders.names.is_empty());
    }

    let marks = &parts.marks;
    if let Some((text, day)) = &marks.day {
        reading.add(Property::Date, text.clone(), day, "it is a day");
    }
    let numbers = [
        (Property::Season, marks.season.as_ref()),
        (Property::Season, folders.season.as_ref()),
        (Property::Episode, marks.episode.as_ref()),
        (Property::Disc, folders.disc.as_ref()),
        (Property::Disc, disc.as_ref()),
    ];
    for (property, number) in numbers {
        if let Some((text, number)) = number
            && reading.get(property).is_none()
        {
            reading.add(property, text.clone(), number, "a number says so");
        }
    }
    let behind = || year_behind(path, name.end..whole.end);
    let year = marks.year.clone().or_else(behind);
    let of_folder = || {
        let year = folders.year.clone()?;
        let mut names = parts.names.iter();
        let is_title = names.any(|part| path[part.text.clone()] == path[year.clone()]);
        (marks.day.is_none() && !is_title).then_some(year)
    };
    if let Some(year) = year.or_else(of_folder).or(of_file) {
        let text = path.get(year.start..year.start + 4).unwrap_or_default();
        reading.add(Property::Year, year.clone(), text, "it is a year");
    }

    let (who, title) = match kind.sides {
        Sides::ArtistFirst => parts.artist_and_song(path, &folders),
        Sides::Author => parts.author_and_book(path, &folders, &text_of),
        Sides::AroundNumber => parts.show_and_episode(&folders, &text_of),
    };
    let (whose, what) = match kind.sides {
        Sides::ArtistFirst if is_album => (Property::Artist, Property::Album),
        Sides::ArtistFirst => (Property::Artist, Property::Title),
        Sides::Author => (Property::Author, Property::Title),
        Sides::AroundNumber => (Property::Title, Property::EpisodeTitle),
    };
    for (part, property) in [(who, whose), (title, what)] {
        if let Some(part) = part {
            let text = match kind.media_type {
                // `VA`
                MediaType::Music if property == whose => music::artist_in(path, &part),
                _ => text_of(&part),
            };
            let why = "it is what the type has in this place";
            let part = without_brackets(path, part);
            reading.add(property, part, text, why);
        }
    }
    reading
}

impl Reading {
    /// The number in front of a song or a part of a book.
    fn add_track(&mut self, path: &str, parts: &Parts) {
        if let Some(track) = &parts.track {
            let number: u32 = path[track.clone()].parse().unwrap_or(0);
            let why = "it is in front of the title";
            self.add(Property::Track, track.clone(), number.to_string(), why);
        }
    }
}

/// Whether a name of music is an album's: it has no ending, and says what its sound is:
/// `Harbor Lights - Night Ferry (2017) [FLAC]`.
fn is_album(path: &str, tags: &[MatchSpan]) -> bool {
    let is_ending = |tag: &MatchSpan| tag.property == Property::Container && tag.end == path.len();
    let is_of_sound =
        |tag: &MatchSpan| matches!(tag.property, Property::AudioCodec | Property::AudioBitRate);
    !tags.iter().any(is_ending) && (says_format(path) || tags.iter().any(is_of_sound))
}

/// How music is stored: `[FLAC]`, `MP3@320`, `256 kbps`, `24Bit-96kHz`.
static STORED: LazyLock<Regex> = LazyLock::new(|| {
    regex(concat!(
        r"(?i)(?:\b|_)(?:(?:flac|mp3)(?:\b|_)|(?:16|24)[\s-]?bits?\b",
        r"|(?:128|160|192|224|256|320)\s?kbps\b|\d{2,3}(?:\.\d)?\s?khz\b)",
    ))
});

/// Whether a name says how music is stored. Only then is it worth asking whether it [`is_music`].
pub(crate) fn says_format(path: &str) -> bool {
    STORED.is_match(&path[names(path).1])
}

/// Whether a name that [`says_format`] is music's, though it has no ending:
/// `Harbor Lights - Night Ferry (2017) [FLAC]`. `film` is what it says if read as a film or show.
///
/// Films and shows name their sound, too. But then they are episodes or extras, or say something
/// about the picture or the file: `Dark Harbor - 05 [FLAC]`, `Night Ferry 1080p BluRay FLAC`.
pub(crate) fn is_music(path: &str, film: &HunchResult) -> bool {
    use Property::*;
    const OF_VIDEO: &[Property] = &[
        ScreenSize,
        VideoCodec,
        VideoProfile,
        ColorDepth,
        FrameRate,
        Container,
        Other,
        ImdbId,
        TmdbId,
        TvdbId,
    ];
    // What hunch has no tag of its own for: `432p`, `~xvid~mp3~`, `DvdRipXviD`, `WEB-DL`. And
    // `theme.mp3` is a file.
    static WORDS: LazyLock<Regex> = LazyLock::new(|| {
        regex(concat!(
            r"(?i)divx|xvid|hevc|dvd|esub|web-?(?:dl|rip)|(?:^|\D)\d{3,4}[pi]\b",
            r"|\.(?:flac|mp3)$",
        ))
    });
    let name = &path[names(path).1];
    let is_only = |property, known: &[&str]| {
        let found = film.all(property);
        found.iter().all(|value| known.contains(value))
    };
    film.is_movie()
        && !OF_VIDEO.iter().any(|&property| film.first(property).is_some())
        && is_only(Source, &["Web", "CD", "Vinyl"])
        && is_only(AudioCodec, &["FLAC", "MP3"])
        && !WORDS.is_match(name)
        // `MP3: The Night Ferry (2017)` is a title.
        && STORED.find(name).is_some_and(|word| word.start() > 0)
}

/// What hunch says about a name of the type that the caller gave. `tags` are all matches in it,
/// of which only those outside its titles count.
pub(crate) fn result(path: &str, kind: Kind, reading: Reading, tags: &[MatchSpan]) -> HunchResult {
    let says = |property| reading.get(property).is_some();
    let is_whole = [
        Property::Artist,
        Property::Author,
        Property::Episode,
        Property::Date,
    ]
    .into_iter()
    .any(says);
    let mut found = reading.into_matches(path);
    let mut about = tags_of(path, kind, &found, tags);
    found.append(&mut about);
    let mut result = HunchResult::from_matches(&found);
    result.set(Property::MediaType, kind.media_type.as_str());
    result.set_confidence(if is_whole {
        Confidence::Medium
    } else {
        Confidence::Low
    });
    result
}

/// A part without the separators around it, and without half a bracket that belongs to the mark
/// beside it: `Harbor Talk (`. The dot of `M. J.` stays.
fn trim(path: &str, part: Range<usize>) -> Range<usize> {
    static INITIAL: LazyLock<Regex> = LazyLock::new(|| regex(r"\s(?:\p{Lu}\.)?\s?\p{Lu}\.$"));
    let is_edge = |c: char| c.is_whitespace() || "-–—_.,:：~+".contains(c);
    let text = &path[part.clone()];
    let front = text.trim_start_matches(|c| is_edge(c) || CLOSED.contains(&c));
    let start = part.end - front.len();
    let text = front.trim_end_matches(|c| is_edge(c) || OPEN.contains(&c));
    let has_dot = front[text.len()..].starts_with('.');
    let end = start + text.len() + usize::from(has_dot);
    if INITIAL.is_match(&path[start..end]) {
        return start..end;
    }
    start..start + text.len()
}

/// A part without the brackets at its end: `Low Tide (Live (2017)) [HD]`.
fn without_brackets(path: &str, mut part: Range<usize>) -> Range<usize> {
    let is_space = |c: char| c.is_whitespace() || "._-".contains(c);
    loop {
        let text = path[part.clone()].trim_end_matches(is_space);
        let mut depth = 0;
        let open = text.rfind(|c| {
            depth += i32::from(CLOSED.contains(&c)) - i32::from(OPEN.contains(&c));
            depth <= 0
        });
        let before = open.map(|open| text[..open].trim_end_matches(is_space));
        match before.filter(|_| text.ends_with(CLOSED)) {
            Some(before) => part.end = part.start + before.len(),
            None => return part,
        }
    }
}

/// Whether a part of a name has more than brackets and words that say what the file is.
fn is_name(path: &str, part: Range<usize>, words: &Regex) -> bool {
    let text = &path[trim(path, without_brackets(path, part))];
    !letters(text).is_empty() && !are_words(words, text)
}

/// Whether a text has nothing but words that say what the file is.
fn are_words(words: &Regex, text: &str) -> bool {
    letters(&words.replace_all(text, "")).is_empty()
}

/// Where the title in front of such words ends.
fn end_of_title(words: &Regex, text: &str) -> usize {
    let mut found = words.find_iter(text);
    let word = found.find(|word| word.start() > 0);
    word.map_or(text.len(), |word| word.start())
}

/// A title without the words behind it that say what the file is, and without what stands in
/// brackets in front of it. `stem` is the file's name.
fn clean(path: &str, mut part: Range<usize>, kind: Kind, stem: &Range<usize>) -> String {
    // `[MV] Harbor Lights`, `(Harbor 2) Night Ferry`, but a song can be called `[Not] Low Tide`
    static FRONT: LazyLock<Regex> = LazyLock::new(|| {
        regex(r"^[\s._-]*[\[(【](?P<inner>[^\[\]()【】]*)[\])】][\s._-]*(?P<name>\S)")
    });
    part.end = part.start + end_of_title(kind.words, &path[part.clone()]);
    // `Low Tide (Video (Remastered))`
    if let Some(open) = open_bracket(&path[part.clone()]) {
        part.end = part.start + open;
    }
    if let Some(front) = FRONT.captures(&path[part.clone()])
        && let (inner, Some(name)) = (front["inner"].trim(), front.name("name"))
        && (are_words(kind.words, inner)
            || !inner.contains(char::is_lowercase)
            || inner.ends_with(|c: char| c.is_ascii_digit()))
    {
        part.start += name.start();
    }
    let text = plain_title(path, part.clone());
    let name = &path[stem.clone()];
    if part.start < stem.start || !is_glued(name) {
        return text;
    }
    // `HarborTalkEp12-LowTide`, `harbor-talk_episode_12`
    static JOINED: LazyLock<Regex> = LazyLock::new(|| regex(r"(\p{Ll})(\p{Lu})"));
    let text = text.replace(['_', '.', '-'], " ");
    if text.contains(' ') {
        return text.split_whitespace().collect::<Vec<_>>().join(" ");
    }
    JOINED.replace_all(&text, "$1 $2").into_owned()
}

/// A title without the brackets at its end and the quotes around it, and with spaces.
fn plain_title(path: &str, part: Range<usize>) -> String {
    const QUOTES: [char; 4] = ['"', '“', '”', '＂'];
    let text = &path[trim(path, without_brackets(path, trim(path, part)))];
    let quoted = text
        .strip_prefix(QUOTES)
        .and_then(|text| text.strip_suffix(QUOTES));
    value(quoted.filter(|text| !text.contains(QUOTES)).unwrap_or(text))
}
