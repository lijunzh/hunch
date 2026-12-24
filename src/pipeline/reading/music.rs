//! Songs in folders: `Artist/Album (2016)/Disc 1/03 - Low Tide.flac`.
//!
//! The folders say whose song it is. In the file's name the number comes first, then the
//! artist if the name has one, and the title is what is left.

use std::ops::Range;
use std::sync::LazyLock;

use regex::{Captures, Regex};

use super::numbers::{InFront, in_front};
use super::{Reading, names, year_of};
use crate::hunch_result::{Confidence, HunchResult};
use crate::matcher::span::{MatchSpan, Property};
use crate::pipeline::clutter::video_id;
use crate::properties::episodes::letters;
use crate::properties::year;

/// The endings of sound files. Not `mka` and `ac3`, which are more often the sound of a video
/// beside them.
pub(crate) const ENDINGS: &[&str] = &[
    "aac", "aif", "aiff", "ape", "dff", "dsf", "flac", "m4a", "m4b", "mp3", "oga", "ogg", "opus",
    "wav", "wma", "wv",
];

/// What the artist of an album by many is called.
const MANY: &str = "Various Artists";

/// Folders that only say where files are kept. What is above them isn't about the song.
const ROOTS: &[&str] = &[
    "completed",
    "desktop",
    "documents",
    "download",
    "downloads",
    "incoming",
    "itunes",
    "itunes media",
    "itunes music",
    "music",
    "musik",
    "my music",
    "temp",
    "tmp",
    "torrents",
];

/// Folders that sort songs. Only in front of an artist: an album can be called "Home".
const SHELVES: &[&str] = &[
    "anime",
    "arabic",
    "audio",
    "audiobooks",
    "blues",
    "chinese",
    "classical",
    "classics",
    "country",
    "data",
    "electronic",
    "english",
    "film",
    "films",
    "folk",
    "french",
    "german",
    "hindi",
    "hip hop",
    "hip-hop",
    "home",
    "italian",
    "japanese",
    "jazz",
    "korean",
    "media",
    "metal",
    "mnt",
    "movie",
    "movies",
    "ost",
    "podcasts",
    "pop",
    "portuguese",
    "rock",
    "russian",
    "series",
    "share",
    "shows",
    "songs",
    "soundtrack",
    "soundtracks",
    "spanish",
    "thai",
    "tv",
    "tv shows",
    "usb",
    "users",
    "video",
    "videos",
    "volumes",
];

/// Folders that sort what an artist has made.
const KINDS: &[&str] = &[
    "albums",
    "discography",
    "eps",
    "live albums",
    "singles",
    "studio albums",
];

const NUMBERS: &[&str] = &["one", "two", "three", "four", "five", "six"];

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("the patterns of music are valid")
}

/// `CD1`, `[CD2]`, `Disc Two`, `CD 2 - Live`, `Digital Media 02`
static DISC: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"(?i)^[\[(]?(?:cd|dis[ck]|digital media)[\s._-]*0*(?P<disc>[1-9]\d?|one|two|three|four|five|six)(?:[\s._]+of[\s._]+\d+)?(?:[\])]|[\s._]*[-–:(\[].*)?$",
    )
});

/// The disc behind an album's name: `Night Ferry CD2`, `Night Ferry - Disc 2`, but not the
/// title in `Special CD 07`.
static LAST_DISC: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"(?i)(?:[\s._]*-[\s._]*|[\s._]+)(?P<disc>cd\d{1,2}|disc[\s._]*\d{1,2}|disk[\s._]*\d{1,2})\s*$",
    )
});

/// `Various Artists`, `VA`, `V.A.`, the same in other languages, and what iTunes calls their
/// folder
static MANY_ARTISTS: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"(?i)^(?:v\.?\s?a\.?|aa\.?\s?vv\.?|various(?:\s+artists)?|compilations|verschiedene(?:\s+interpreten)?|artistes\s+divers|varios\s+artistas|artisti\s+vari|群星|合[輯辑]|オムニバス)$",
    )
});

/// All that an artist has made: `Harbor Lights - Discography (1987-2017)`
static DISCOGRAPHY: LazyLock<Regex> =
    LazyLock::new(|| regex(r"(?i)[\s._-]+(?:complete[\s._-]+|full[\s._-]+)?discography\b.*$"));

/// Something in brackets at the end of a name.
static LAST_BRACKET: LazyLock<Regex> = LazyLock::new(|| {
    regex(r"[\s._-]*(?:\((?P<round>[^()]*)\)|[\[{](?P<square>[^\[\]{}]*)[\]}])[\s._-]*$")
});

/// Which release of an album it is: `(Deluxe Edition)`, `(2011 Remaster)`.
static EDITION: LazyLock<Regex> = LazyLock::new(|| {
    regex(r"(?i)\b(?:edition|deluxe|expanded|remaster(?:ed)?|reissue|anniversary)\b")
});

/// What the sound is, which is never part of a title: `[FLAC]`, `[24bit 96kHz]`, `(320)`.
static FORMAT: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"(?i)^(?:[\s,._/-]|flac|mp3|m4a|aac|alac|ape|wav|dsd\d*|lossless|hi-?res|cbr|vbr|v0|320|web|vinyl|sacd|\d+cd|\d+\s?(?:kbps|bits?|khz)|\d{2}-\d{2,3}(?:\.\d)?)+$",
    )
});

/// Which recording of a song it is: `Low Tide - Live`, `Low Tide - Radio Edit`.
static VERSION: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"(?i)^(?:live|acoustic|demo|instrumental|remaster(?:ed)?|reprise|unplugged|bonus)\b|\b(?:live|mix|remix|remaster(?:ed)?|version|ver|edit|part \w+|pt\.? ?\d+)\.?$",
    )
});

/// A version and nothing else, so that no song is called this: `Radio Edit`, `2011 Remaster`
static ONLY_VERSION: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"(?i)^(?:live\s(?:at|from)\s.+|(?:(?:\d{4}|acoustic|album|bonus|club|demo|edit|extended|instrumental|live|mix|mono|original|radio|remaster(?:ed)?|remix|reprise|single|stereo|track|unplugged|ver|version|part \w+|pt\.? ?\d+)(?:[\s.]+|$))+)$",
    )
});

/// A movement behind its work: `Symphony No. 5 - I. Allegro`
static MOVEMENT: LazyLock<Regex> = LazyLock::new(|| regex(r"^[IVX]{1,5}[.:]\s"));

/// What stands behind a film's name: `Night Ferry - Original Motion Picture Soundtrack`. Not
/// `Harbor Lights - The Score` and `Harbor Lights - Soundtrack to a Harbor`.
static OF_FILM: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"(?i)^(?:(?:(?:the\s+)?(?:original|motion\s+picture|film|game|movie|series|television|tv)\s+)+(?:ost|score|soundtrack)\b|(?:ost|score|(?:the\s+)?soundtrack)\s*(?:$|[^\sa-z]|vol|cd|disc))",
    )
});

/// Which recording of an album it is, behind its year: `Night Ferry (2017) (Live)`
static RECORDING: LazyLock<Regex> =
    LazyLock::new(|| regex(r"(?i)\b(?:acoustic|demos?|instrumental|live|mono|stereo)\b"));

/// The mark of an episode, which no song has: `S01E05`, `1x05`.
static EPISODE: LazyLock<Regex> = LazyLock::new(|| {
    regex(r"(?i)(?:^|[^a-z0-9])(?:s\d{1,2}[\s._-]*e\d{1,4}|\d{1,2}x\d{2,3})(?:[^0-9]|$)")
});

/// Whether a file is a song. The ending of a sound file says so, unless something is clearer:
///
/// - an episode's mark or a season's folder: `Dark Harbor S01E05.mp3`, `Season 1/05.mp3`;
/// - the id of a film or show: `Night Ferry (2017) {tmdb-12345}.mp3`;
/// - a release's name, where the codec is the last of its tags: `Night.Ferry.2017.x264.AAC`.
pub(crate) fn is_song(path: &str, matches: &[MatchSpan]) -> bool {
    use Property::*;
    let Some(ending) = ending(path) else {
        return false;
    };
    let start = crate::filename_start(path);
    let name = &path[start..path.len() - ending.len() - 1];
    let own: Vec<_> = matches.iter().filter(|m| m.start >= start).collect();
    // `Season 1/`, `Season 1 (2017)/`, but not `Season 1 Soundtrack/` and `Special/`
    let folder = names(path).0.pop().unwrap_or_default();
    let is_digit = |c: char| c.is_ascii_digit();
    let is_season = |m: &MatchSpan| {
        let behind = path.get(m.end..folder.end).map(letters);
        m.property == Season
            && m.start == folder.start
            && path[m.start..m.end].contains(is_digit)
            && behind.is_some_and(|behind| behind.chars().all(is_digit))
    };
    let is_id = |m: &&MatchSpan| matches!(m.property, ImdbId | TmdbId | TvdbId);
    if EPISODE.is_match(name) || matches.iter().any(is_season) || own.iter().any(is_id) {
        return false;
    }
    // `272p`, `DivX5` and `R5`, which hunch has no such property for
    static PICTURE: LazyLock<Regex> =
        LazyLock::new(|| regex(r"(?i)\b(?:\d{3,4}[pi]|divx\d?|r5)\b"));
    let is_of_picture = |m: &&MatchSpan| matches!(m.property, ScreenSize | VideoCodec);
    let is_source = |m: &&MatchSpan| is_of_picture(m) || m.property == Source;
    let is_tag = |m: &&MatchSpan| {
        is_source(m) || matches!(m.property, Container | Year | Date | Season | Episode)
    };
    let count = |is_it: &dyn Fn(&&MatchSpan) -> bool| own.iter().filter(|m| is_it(m)).count();
    let of_picture = count(&is_of_picture).max(PICTURE.find_iter(name).count());
    // `Night.Ferry.2017`, `Night Ferry.2017_BluRay`
    let ends_in_tag = own.iter().any(|m| {
        let is_last = m.end == start + name.len() && is_source(m);
        is_last && path[start..m.start].ends_with(['.', '_'])
    });
    let is_release = name.contains('.') && !name.contains([' ', '_']) || ends_in_tag;
    let is_numbered = in_front(name).is_some_and(|number| number.has_name);
    match is_release {
        // `03.Low.Tide.Live.DVD.flac`, but not `12.Harbors.2017.WEB-DL.AAC`
        true if is_numbered => of_picture == 0 && count(&is_tag) < 2,
        true => of_picture + count(&is_tag) == 0,
        // `Low Tide (Live DVD)` and `Low Tide [4K]`, but not `Night Ferry (2017) 720p BluRay`
        false => of_picture == 0 || of_picture + count(&|m| m.property == Source) < 2,
    }
}

/// The ending of a sound file, if a path has one.
///
/// Not of `theme.mp3` and `theme.flac`: media servers play them behind the menu of the film or
/// show beside them. Nor the last word of `Mr.Harbors.Opus`.
pub(crate) fn ending(path: &str) -> Option<&str> {
    let (stem, ending) = path[crate::filename_start(path)..].rsplit_once('.')?;
    let is_sound = ENDINGS
        .iter()
        .any(|sound| sound.eq_ignore_ascii_case(ending));
    let is_word = ["Ape", "Opus"].contains(&ending);
    (is_sound && !is_word && stem != "theme").then_some(ending)
}

/// What hunch says about a song. `tags` are the matches in its path; those about the sound
/// count, unless they are in a title.
pub(crate) fn result(path: &str, tags: Vec<MatchSpan>) -> HunchResult {
    let reading = read(path, &tags);
    let says = |property| reading.get(property).is_some();
    let is_placed = says(Property::Artist) && says(Property::Album);
    let confidence = match (is_placed, says(Property::Track)) {
        (true, true) => Confidence::High,
        (false, false) => Confidence::Low,
        _ => Confidence::Medium,
    };
    let mut found = reading.into_matches(path);
    let is_of_sound = |tag: &MatchSpan| {
        let is_about = matches!(tag.property, Property::AudioCodec | Property::AudioBitRate);
        is_about && !found.iter().any(|part| part.overlaps(tag))
    };
    let mut of_sound: Vec<_> = tags.into_iter().filter(is_of_sound).collect();
    found.append(&mut of_sound);
    if let Some(ending) = ending(path) {
        let start = path.len() - ending.len();
        let container = ending.to_lowercase();
        found.push(
            MatchSpan::new(start, path.len(), Property::Container, container).with_extension(),
        );
    }
    let mut result = HunchResult::from_matches(&found);
    result.set(Property::MediaType, "music");
    result.set_confidence(confidence);
    result
}

/// Read a song's path.
fn read(path: &str, tags: &[MatchSpan]) -> Reading {
    let mut reading = Reading::default();
    let (folders, mut file) = names(path);
    if let Some(ending) = ending(path) {
        file.end -= ending.len() + 1;
    }
    // `Low Tide.mp4.mp3`, but not `Low Tide feat.RM.mp3`
    let is_ending = |tag: &&MatchSpan| {
        tag.property == Property::Container
            && tag.end == file.end
            && tag.start > file.start + 1
            && tag.end - tag.start > 2
            && path[..tag.start].ends_with('.')
    };
    if let Some(tag) = tags.iter().find(is_ending) {
        file.end = tag.start - 1;
    }
    // `03 - Low Tide` and `Harbor Lights - Low Tide` are on an album. The folder of
    // `mara/Low Tide.mp3` can be anything.
    let is_on_album = in_front(&path[file.clone()]).is_some() || divide(path, &file).is_some();
    let album = Album::read(path, folders, tags, is_on_album, &mut reading);
    read_song(path, file, &album, &mut reading);
    reading
}

/// What the folders say about a song.
#[derive(Default)]
struct Album {
    title: Option<String>,
    artist: Option<String>,
    /// Whether each song has an artist of its own.
    is_by_many: bool,
}

impl Album {
    /// `Artist/Album (2016)/CD1/`
    fn read(
        path: &str,
        mut folders: Vec<Range<usize>>,
        tags: &[MatchSpan],
        is_on_album: bool,
        reading: &mut Reading,
    ) -> Self {
        let mut album = Self::default();
        if let Some(folder) = folders.last()
            && let Some(disc) = disc_in(&path[folder.clone()])
        {
            reading.add(
                Property::Disc,
                folder.clone(),
                disc,
                "the folder is a disc's",
            );
            folders.pop();
        }
        let (mut folders, has_album) = named(path, folders);
        // `Night Ferry (2017)/Bonus Songs/`: only albums have a year behind their name.
        if let [.., above, last] = &*folders
            && AlbumName::new(path, above.clone(), tags).has_year_behind()
            && AlbumName::new(path, last.clone(), tags).year.is_none()
        {
            folders.pop();
        }
        let Some(last) = folders.pop() else {
            return album;
        };
        let mut artist = folders
            .pop()
            .map(|folder| (folder, "it is the folder above the album"));
        if !has_album {
            artist = Some((last, "it is the folder above the songs"));
        } else {
            let mut name = AlbumName::new(path, last.clone(), tags);
            let folder_above = artist
                .as_ref()
                .map(|(folder, _)| value(&path[folder.clone()]));
            if let Some((first, second)) = name.artist.take().or_else(|| divide(path, &name.title))
            {
                let own = value(&path[first.clone()]);
                match folder_above.map(|above| same(&own, &above)) {
                    // `Night Ferry - Original Soundtrack/` is called after its film, and a
                    // folder of that name above it is the film's, too.
                    None | Some(true) if OF_FILM.is_match(&path[second.clone()]) => {
                        name.title = first.start..second.end;
                        album.is_by_many = true;
                    }
                    // `Harbor Lights/Harbor Lights - Night Ferry/`
                    Some(true) => name.title = second,
                    Some(false) => name.title = first.start..second.end,
                    // `Harbor Lights - Night Ferry (2016) [FLAC]/`
                    None => {
                        artist = Some((first, "it is in front of the album's title"));
                        name.title = second;
                    }
                }
            }
            if artist.is_none() && !name.is_marked() && !is_on_album {
                return album;
            }
            album.title = Some(value(&path[name.title.clone()]));
            name.add_to(path, reading);
        }
        if let Some((folder, why)) = artist {
            let name = value(&DISCOGRAPHY.replace(&path[folder.clone()], ""));
            let is_many = MANY_ARTISTS.is_match(&name);
            album.is_by_many |= is_many;
            let name = if is_many { MANY.to_string() } else { name };
            reading.add(Property::Artist, folder, &name, why);
            album.artist = Some(name);
        }
        album
    }
}

/// The folders that can name the artist and the album, and whether the last one is an album.
fn named(path: &str, folders: Vec<Range<usize>>) -> (Vec<Range<usize>>, bool) {
    let is_in = |folder: &Range<usize>, list: &[&str]| {
        list.contains(&&*path[folder.clone()].trim().to_lowercase())
    };
    let root = folders.iter().rposition(|folder| is_in(folder, ROOTS));
    let below = folders.into_iter().skip(root.map_or(0, |root| root + 1));
    // `FLAC/Harbor Lights/`
    let below = below.filter(|folder| !FORMAT.is_match(&path[folder.clone()]));
    let names: Vec<_> = below.skip_while(|folder| is_in(folder, SHELVES)).collect();
    // `Harbor Lights/Albums/Night Ferry/`, `Harbor Lights/Singles/`. An album and a band can
    // be called "Live", but not between two names.
    let has_album = names.last().is_some_and(|folder| !is_in(folder, KINDS));
    let last = names.len().saturating_sub(1);
    let is_name = |(at, folder): &(usize, Range<usize>)| {
        let is_between = *at > 0 && *at < last;
        !is_in(folder, KINDS) && !(is_between && is_in(folder, &["compilations", "live"]))
    };
    let names = names.into_iter().enumerate().filter(is_name);
    (names.map(|(_, folder)| folder).collect(), has_album)
}

/// The number of a disc: `CD2`, `Disc Two`.
fn disc_in(text: &str) -> Option<String> {
    let disc = DISC.captures(text)?;
    let disc = &disc["disc"];
    let word = NUMBERS
        .iter()
        .position(|number| number.eq_ignore_ascii_case(disc));
    Some(word.map_or(disc.to_string(), |at| (at + 1).to_string()))
}

/// The parts of an album's name. The title is what is left.
struct AlbumName {
    title: Range<usize>,
    /// The artist and the title, if the year stands between them:
    /// `Harbor Lights - 2016 - Night Ferry`
    artist: Option<(Range<usize>, Range<usize>)>,
    year: Option<(Range<usize>, &'static str)>,
    /// The day of a concert: `1999-05-12 - Night Ferry`
    date: Option<MatchSpan>,
    editions: Vec<Range<usize>>,
    disc: Option<(Range<usize>, String)>,
}

impl AlbumName {
    fn new(path: &str, folder: Range<usize>, tags: &[MatchSpan]) -> Self {
        let mut name = Self {
            title: folder,
            artist: None,
            year: None,
            date: None,
            editions: Vec::new(),
            disc: None,
        };
        name.drop_tags(path);
        name.find_year(path, tags);
        name.drop_tags(path);
        name
    }

    fn has_year_behind(&self) -> bool {
        let year = self.year.as_ref();
        year.is_some_and(|(year, _)| year.start >= self.title.end)
    }

    /// Whether something in the name says that it is an album's.
    fn is_marked(&self) -> bool {
        self.year.is_some() || self.disc.is_some() || !self.editions.is_empty()
    }

    /// Take the edition, the disc and what the sound is from the end of the name.
    fn drop_tags(&mut self, path: &str) {
        while let Some((start, inner)) = last_bracket(path, &self.title) {
            match &path[inner.clone()] {
                text if EDITION.is_match(text) => self.editions.push(inner),
                text if FORMAT.is_match(text) => {}
                text => match disc_in(text) {
                    Some(disc) => self.disc = Some((inner, disc)),
                    None => break,
                },
            }
            self.title.end = start;
        }
        if let Some(found) = LAST_DISC.captures(&path[self.title.clone()])
            && let (Some(all), Some(disc)) = (found.get(0), found.name("disc"))
            && let Some(number) = disc_in(disc.as_str())
            && all.start() > 0
        {
            let start = self.title.start;
            self.disc = Some((start + disc.start()..start + disc.end(), number));
            self.title.end = start + all.start();
        }
    }

    fn find_year(&mut self, path: &str, tags: &[MatchSpan]) {
        // `1987 - Night Ferry (2017)`: the first one is the album's, the other a reissue's.
        static FRONT: LazyLock<Regex> = LazyLock::new(|| regex(r"^(?P<year>\d{4})\s+[-–—]\s"));
        static BEHIND: LazyLock<Regex> =
            LazyLock::new(|| regex(r"\s*[(\[]\d{4}[)\]][^()\[\]\w]*$"));
        let Range { start, end } = self.title;
        let is_dash = |c: char| matches!(c, '-' | '–' | '—');
        let is_word = |c: char| c.is_alphanumeric();

        let is_own =
            |m: &&MatchSpan| m.property == Property::Date && start <= m.start && m.end <= end;
        let dates: Vec<_> = tags.iter().filter(is_own).collect();
        let days: Vec<_> = dates.iter().map(|date| date.start..date.end).collect();
        let years: Vec<_> = year::find_matches(path)
            .iter()
            .map(|m| m.start..m.end)
            .collect();
        let in_front = FRONT
            .captures(&path[start..end])
            .and_then(|found| found.name("year"));
        let in_front = in_front.map(|year| start + year.start()..start + year.end());
        let year = match in_front.filter(|year| years.contains(year)) {
            Some(year) => Some((year, "it is in front of the album's title")),
            None => year_of(path, &self.title, years, &days),
        };
        let Some((year, why)) = year.filter(|(year, _)| year.len() == 4) else {
            return;
        };
        // The day of a concert stands where the year does: `1999-05-12 - Night Ferry`
        let is_day = |date: &&&MatchSpan| date.start <= year.start && year.end <= date.end;
        let date = dates.iter().find(is_day).map(|date| (*date).clone());
        let at = date
            .as_ref()
            .map_or(year.clone(), |date| date.start..date.end);

        let before = path[start..at.start].trim_end_matches(['(', '[']);
        let behind = path[at.end..end].trim_start_matches([')', ']']);
        let is_in_brackets = before.len() < at.start - start;
        let is_behind_dash = before.trim_end().ends_with(is_dash);
        let is_before_dash = behind.trim_start().starts_with(is_dash);
        let next = end - behind.trim_start_matches(|c| !is_word(c)).len();
        // `(2016) FLAC`, `(2016) - Deluxe Edition`, but not `(2003) Theme Songs`
        let tail = behind.trim();
        let is_tail = !tail.starts_with(|c| is_word(c) || is_dash(c))
            || FORMAT.is_match(tail)
            || EDITION.is_match(tail);
        let is_first = before.trim().is_empty();
        if is_first && next < end && (is_in_brackets || is_before_dash || date.is_some()) {
            // `1971 - Night Ferry`, `(1971) Night Ferry`
            self.title.start = next;
            if let Some(behind) = BEHIND.find(&path[next..end]).filter(|m| m.start() > 0) {
                self.title.end = next + behind.start();
            }
        } else if !is_first && is_tail && (is_in_brackets || is_behind_dash) {
            self.title.end = start + before.len();
            self.editions
                .extend(editions(path, end - behind.len()..end));
        } else if before.ends_with(' ') && is_behind_dash && (is_before_dash || is_in_brackets) {
            // `Harbor Lights - 2016 - Night Ferry`, `Harbor Lights - (2016) Night Ferry`
            self.artist = Some((start..start + before.len(), next..end));
            self.title.start = next;
        } else if !is_in_brackets {
            return;
        }
        self.year = Some((year, why));
        self.date = date;
    }

    fn add_to(self, path: &str, reading: &mut Reading) {
        let behind = "it is behind the album's title";
        let text = value(&path[self.title.clone()]);
        reading.add(
            Property::Album,
            self.title,
            text,
            "it is what is left of its folder's name",
        );
        if let Some((year, why)) = self.year {
            let text = &path[year.clone()];
            reading.add(Property::Year, year, text, why);
        }
        if let Some(date) = self.date {
            let day = date.start..date.end;
            reading.add(
                Property::Date,
                day,
                date.value,
                "it is in front of the album's title",
            );
        }
        for edition in self.editions {
            let text = value(&path[edition.clone()]);
            reading.add(Property::Edition, edition, text, behind);
        }
        if let Some((text, disc)) = self.disc.filter(|_| reading.get(Property::Disc).is_none()) {
            reading.add(Property::Disc, text, disc, behind);
        }
    }
}

/// The editions in what follows an album's year: ` (Deluxe Edition) [FLAC]`, ` - Deluxe Edition`.
fn editions(path: &str, tail: Range<usize>) -> Vec<Range<usize>> {
    static PART: LazyLock<Regex> = LazyLock::new(|| regex(r"[^()\[\]{}\s–—-][^()\[\]{}]*"));
    let is_edition = |part: &Range<usize>| {
        let text = &path[part.clone()];
        EDITION.is_match(text) || RECORDING.is_match(text)
    };
    let parts = PART.find_iter(&path[tail.clone()]);
    let parts = parts.map(|part| tail.start + part.start()..tail.start + part.end());
    parts.filter(is_edition).collect()
}

/// The brackets at the end of a name: where they start, and what is in them. Not if they are
/// all there is.
fn last_bracket(path: &str, name: &Range<usize>) -> Option<(usize, Range<usize>)> {
    let bracket = LAST_BRACKET.captures(&path[name.clone()])?;
    let inner = bracket.name("round").or(bracket.name("square"))?;
    let start = name.start + bracket.get(0)?.start();
    let inner = name.start + inner.start()..name.start + inner.end();
    (!path[name.start..start].trim().is_empty()).then_some((start, inner))
}

/// The two sides of the first dash in a name.
fn divide(path: &str, name: &Range<usize>) -> Option<(Range<usize>, Range<usize>)> {
    let (first, second) = dashes(path, name).into_iter().next()?;
    let is_name = |part: &Range<usize>| !letters(&path[part.clone()]).is_empty();
    (is_name(&first) && is_name(&second)).then_some((first, second))
}

/// The two sides of every dash in a name.
fn dashes(path: &str, name: &Range<usize>) -> Vec<(Range<usize>, Range<usize>)> {
    // `Harbor - Tide`, and `港灯-夜航` in scripts that have no spaces
    static DASH: LazyLock<Regex> = LazyLock::new(|| {
        regex(r"[\s_]+[-–—]+[\s_]+|(?P<before>[\p{Han}\p{Hiragana}\p{Katakana}])[-–—]")
    });
    let sides = |dash: Captures<'_>| {
        let (all, before) = (dash.get(0)?, dash.name("before"));
        let end = before.map_or(all.start(), |before| before.end());
        Some((
            name.start..name.start + end,
            name.start + all.end()..name.end,
        ))
    };
    let dashes = DASH.captures_iter(&path[name.clone()]);
    dashes.filter_map(sides).collect()
}

fn read_song(path: &str, file: Range<usize>, album: &Album, reading: &mut Reading) {
    let mut title = file.clone();
    // `22 [dQw4w9WgXcQ].m4a`, as yt-dlp writes it, is called "22".
    let id = video_id(&path[file.clone()]);
    if let Some(id) = &id {
        title.end = file.start + id.start;
    }
    // `22`, but not `22 - Low Tide`
    let is_all = |name: &Range<usize>| {
        let number = in_front(&path[name.clone()]);
        number.is_some_and(|number| !number.has_name)
    };
    let is_artist = |own: &Range<usize>| {
        let own = value(&path[own.clone()]);
        let artist = album.artist.as_ref();
        MANY_ARTISTS.is_match(&own) || artist.is_some_and(|artist| same(&own, artist))
    };
    // `Night Ferry (Live)`, and `Night Ferry (2017)` without its year
    let is_album = |own: &Range<usize>| {
        let is_title = |end: usize| {
            let own = value(&path[own.start..end]);
            album.title.as_ref().is_some_and(|title| same(&own, title))
        };
        is_title(own.end) || last_bracket(path, own).is_some_and(|(start, _)| is_title(start))
    };
    // What is behind the album's name, which can have a dash itself: `Night Ferry - EP - 03`
    let behind_album = |title: &Range<usize>| {
        let mut dashes = dashes(path, title).into_iter().take(4);
        Some(dashes.find(|(first, _)| is_album(first))?.1)
    };
    // What the folders say, too, and the number: `Harbor Lights - Night Ferry - 03 Low Tide`,
    // `03 - Harbor Lights - Low Tide`, but not the 21 of `Harbor Lights - 21 Harbors`.
    let mut says_artist = false;
    let mut has_number = false;
    for _ in 0..2 {
        if let Some((_, rest)) = divide(path, &title).filter(|(first, _)| is_artist(first)) {
            title = rest;
            says_artist = true;
        }
        // The album comes before the number, because it can be called "21".
        if !has_number
            && let Some(mut song) = behind_album(&title)
            && read_number(path, &mut song, true, reading)
        {
            title = song;
            has_number = true;
        }
        let is_on_album = album.title.is_some() && !says_artist;
        has_number = has_number
            || !(id.is_some() && is_all(&title))
                && !(says_artist && is_all(&title))
                && read_number(path, &mut title, is_on_album, reading);
    }
    if says_artist && !has_number {
        // What stands between the artist and a number is the album, however the folder writes it.
        let is_song = |(_, rest): &(Range<usize>, Range<usize>)| {
            let number = in_front(&path[rest.clone()]);
            number.is_some_and(|number| {
                number.has_name && number.digits.len() > 1 && is_track(&number, false)
            })
        };
        if let Some((_, song)) = dashes(path, &title).into_iter().find(is_song) {
            title = song;
            has_number = read_number(path, &mut title, false, reading);
        }
    }
    // `Live`, but not `Long Live`
    let is_only_version = |name: &Range<usize>| {
        let text = &path[name.clone()];
        VERSION.is_match(text) && ONLY_VERSION.is_match(text)
    };
    // `Night Ferry - Live` is the song that the album is called after.
    let is_song = |name: &Range<usize>| !is_only_version(name);
    if says_artist && let Some(song) = behind_album(&title).filter(is_song) {
        title = song;
    }
    // `Low Tide - Harbor Lights`
    if let Some((first, last)) = dashes(path, &title).pop()
        && is_artist(&last)
        && !letters(&path[first.clone()]).is_empty()
    {
        title = first;
    }
    // `2017 - Low Tide`
    if let Some((first, second)) = divide(path, &title).filter(|(first, _)| {
        let years = year::find_matches(&path[first.clone()]);
        !has_number && years.iter().any(|year| year.len() == first.len())
    }) {
        if reading.get(Property::Year).is_none() {
            let text = &path[first.clone()];
            reading.add(Property::Year, first, text, "it is in front of the song");
        }
        title = second;
    }
    // `03 - Song - Part` in an artist's folder is all title. If nobody has said who the artist
    // is, or without a number, he is in front.
    let has_artist = album.artist.is_some() && !album.is_by_many;
    let is_whole = |(_, second): &(Range<usize>, Range<usize>)| {
        let text = &path[second.clone()];
        let is_said = has_number || says_artist || VERSION.is_match(text);
        MOVEMENT.is_match(text) || is_only_version(second) || has_artist && is_said
    };
    if let Some((first, second)) = divide(path, &title).filter(|parts| !is_whole(parts)) {
        // The side and place of a song on a record: `A1 - Low Tide`
        static SIDE: LazyLock<Regex> = LazyLock::new(|| regex(r"^[A-H]\d{1,2}$"));
        let own = value(&path[first.clone()]);
        if !SIDE.is_match(&own) {
            let mut found = reading.found.iter_mut();
            if let Some(found) = found.find(|found| found.property == Property::Artist) {
                found.property = Property::AlbumArtist;
            }
            reading.add(
                Property::Artist,
                first,
                own,
                "it is in front of the song's title",
            );
        }
        // `Mara Quill - Harbor Hits - 03 - Low Tide`
        title = behind_album(&second).filter(is_song).unwrap_or(second);
        // `Harbor Lights - 03 - Low Tide`, but not `Harbor Lights - 22`
        if !has_number && !is_all(&title) {
            read_number(path, &mut title, false, reading);
        }
    }
    // `Low Tide (1963) [320]`
    while let Some((start, inner)) = last_bracket(path, &title) {
        let text = &path[inner.clone()];
        if text.len() == 4 && !year::find_matches(text).is_empty() {
            if reading.get(Property::Year).is_none() {
                reading.add(Property::Year, inner, text, "it is behind the song");
            }
        } else if !FORMAT.is_match(text) {
            break;
        }
        title.end = start;
    }
    let text = value(&path[title.clone()]);
    reading.add(Property::Title, title, text, "it is what is left");
}

/// Take a track, and a disc in front of it, from the start of a name.
fn read_number(
    path: &str,
    name: &mut Range<usize>,
    is_on_album: bool,
    reading: &mut Reading,
) -> bool {
    // `Track 03 - Low Tide`. If that is all, it is the title, too.
    static TRACK: LazyLock<Regex> = LazyLock::new(|| regex(r"(?i)^track[\s._-]*[0-9]"));
    let word = TRACK
        .find(&path[name.clone()])
        .map_or(0, |word| word.end() - 1);
    let start = name.start + word;
    let number = in_front(&path[start..name.end]);
    let Some(number) = number.filter(|number| word > 0 || is_track(number, is_on_album)) else {
        return false;
    };
    let text = name.start..start + number.text.end;
    let (disc, track) = disc_and_track(&number, reading);
    if let Some(disc) = disc.filter(|_| reading.get(Property::Disc).is_none()) {
        reading.add(
            Property::Disc,
            text.clone(),
            disc.to_string(),
            "it is in front of the track",
        );
    }
    reading.add(
        Property::Track,
        text,
        track.to_string(),
        "it is in front of the song",
    );
    if number.has_name || word == 0 {
        name.start = start + number.text.end;
    }
    true
}

/// Whether the number in front of a song is its track. If only a space is behind it, as in
/// `24 Hours`, an album's folder has to say so, and `7 Harbors` is a title even there.
fn is_track(number: &InFront<'_>, is_in_album: bool) -> bool {
    let is_counted = number.is_padded() || is_in_album && number.digits.len() == 2;
    // `00` is hidden in front of the first song.
    (number.value() > 0 || number.digits == "00")
        && number.digits.len() < 4
        && (number.set.is_some() || !number.has_name || number.is_set_off() || is_counted)
}

/// `1-03`, and `103 - Low Tide` as Plex wants it for disc 1. `103. Low Tide` is the last song
/// of a long list, and `003` its third.
fn disc_and_track(number: &InFront<'_>, reading: &Reading) -> (Option<u32>, u32) {
    // `Harbor Top 500`
    static LONG: LazyLock<Regex> = LazyLock::new(|| regex(r"(?i)\btop[\s._-]*\d{3,4}\b"));
    let album = reading.get(Property::Album);
    let is_long = album.is_some_and(|album| LONG.is_match(&album.value));
    let value = number.value();
    let is_split = number.digits.len() == 3
        && !number.is_padded()
        && !is_long
        && (1..60).contains(&(value % 100))
        && (number.mark == " - " || number.mark.starts_with(['-', '_']));
    match is_split {
        true => (Some(value / 100), value % 100),
        false => (number.set, value),
    }
}

/// Whether two names of an artist are the same: `The Harbor Lights`, `Harbor Lights`.
fn same(a: &str, b: &str) -> bool {
    let plain = |name: &str| {
        let name = name.to_lowercase().replace('&', "and");
        letters(name.strip_prefix("the ").unwrap_or(&name))
    };
    !plain(a).is_empty() && plain(a) == plain(b)
}

/// A name as people write it: `low_tide` and `Let.It.Be` have spaces, `S.O.S` and `will.i.am`
/// have none.
fn value(text: &str) -> String {
    let text = text.trim_matches(['-', '–', '—', '_', ' ']);
    // `Let.It.Be`, but not `12.05.1999`
    let is_word = |part: &str| part.chars().filter(|c| c.is_alphabetic()).count() > 1;
    let long = text.split('.').filter(|part| part.chars().count() > 2);
    let is_dotted =
        long.count() > 1 || text.matches('.').count() > 1 && text.split('.').all(is_word);
    let text = match text {
        _ if text.contains(' ') => text.to_string(),
        _ if text.contains('_') => text.replace('_', " "),
        _ if is_dotted => text.replace('.', " "),
        _ => text.to_string(),
    };
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the matchers find in a path that counts for a song.
    fn tags_of(path: &str) -> Vec<MatchSpan> {
        crate::properties::date::find_matches(path)
    }

    /// The artist, album, year, disc, track and title of a song, `-` where there is none.
    fn song(path: &str) -> String {
        let reading = read(path, &tags_of(path));
        let wanted = [
            Property::Artist,
            Property::Album,
            Property::Year,
            Property::Disc,
            Property::Track,
            Property::Title,
        ];
        let value = |property| reading.get(property).map_or("-", |found| &*found.value);
        wanted.map(value).join(" | ")
    }

    #[test]
    fn folders_say_whose_song_it_is() {
        for (path, wanted) in [
            (
                "Music/Harbor Lights/Night Ferry/03 - Low Tide.flac",
                "Harbor Lights | Night Ferry | - | - | 3 | Low Tide",
            ),
            (
                "Music/English/Harbor Lights/1999 (2017)/05. 24 Hours.flac",
                "Harbor Lights | 1999 | 2017 | - | 5 | 24 Hours",
            ),
            (
                "Harbor Lights/Night Ferry (2017)/CD2/02 - Low Tide.flac",
                "Harbor Lights | Night Ferry | 2017 | 2 | 2 | Low Tide",
            ),
            (
                "Harbor Lights/Season 2 Original Soundtrack (2017)/02. Low Tide.flac",
                "Harbor Lights | Season 2 Original Soundtrack | 2017 | - | 2 | Low Tide",
            ),
            (
                "Downloads/Harbor Lights - Night Ferry (2016) [FLAC]/03 - Low Tide.flac",
                "Harbor Lights | Night Ferry | 2016 | - | 3 | Low Tide",
            ),
            (
                "Harbor Lights - 2016 - Night Ferry/Disc One/03 - Low Tide.flac",
                "Harbor Lights | Night Ferry | 2016 | 1 | 3 | Low Tide",
            ),
            (
                "Harbor Lights/Night Ferry/CD 2 - Live/03 - Low Tide.flac",
                "Harbor Lights | Night Ferry | - | 2 | 3 | Low Tide",
            ),
            // An album can be called like a folder that sorts things, or have a number for a name.
            (
                "Music/Harbor Lights/Home/03 - Low Tide.flac",
                "Harbor Lights | Home | - | - | 3 | Low Tide",
            ),
            (
                "Harbor Lights/21/03 - Low Tide.flac",
                "Harbor Lights | 21 | - | - | 3 | Low Tide",
            ),
            (
                "Harbor Lights/Albums/2017 - Night Ferry/03 - Low Tide.flac",
                "Harbor Lights | Night Ferry | 2017 | - | 3 | Low Tide",
            ),
            (
                "Harbor Lights/Singles/Low Tide.flac",
                "Harbor Lights | - | - | - | - | Low Tide",
            ),
            (
                "Music/Compilations/Harbor Hits/03 Low Tide.m4a",
                "Various Artists | Harbor Hits | - | - | 3 | Low Tide",
            ),
            (
                r"E:\FLAC\Harbor Lights - Night Ferry (2017)\[CD2]\03 - Low Tide.flac",
                "Harbor Lights | Night Ferry | 2017 | 2 | 3 | Low Tide",
            ),
            (
                "Harbor Lights/Night Ferry (2017)/Bonus Songs/03 - Low Tide.flac",
                "Harbor Lights | Night Ferry | 2017 | - | 3 | Low Tide",
            ),
            (
                "Harbor Lights/Harbor Lights - Night Ferry/03 - Low Tide.flac",
                "Harbor Lights | Night Ferry | - | - | 3 | Low Tide",
            ),
            (
                "Harbor Lights - Discography (1987-2017) [FLAC]/2017 - Night Ferry/03 - Low Tide.flac",
                "Harbor Lights | Night Ferry | 2017 | - | 3 | Low Tide",
            ),
            (
                "Harbor Lights/Live/2017 - Night Ferry/Disc 2 of 3/03 - Low Tide.flac",
                "Harbor Lights | Night Ferry | 2017 | 2 | 3 | Low Tide",
            ),
            (
                "Harbor Lights/Live/03 - Low Tide.flac",
                "Harbor Lights | Live | - | - | 3 | Low Tide",
            ),
            (
                "Live/Night Ferry/03 - Low Tide.flac",
                "Live | Night Ferry | - | - | 3 | Low Tide",
            ),
            ("港灯-夜航/03-潮汐.mp3", "港灯 | 夜航 | - | - | 3 | 潮汐"),
            ("Music/03 - Low Tide.flac", "- | - | - | - | 3 | Low Tide"),
            (
                "Harbor Lights - 1999-05-12 - Night Ferry/03 - Low Tide.flac",
                "Harbor Lights | Night Ferry | 1999 | - | 3 | Low Tide",
            ),
            (
                "Harbor Lights - (2017) Night Ferry/03 - Low Tide.flac",
                "Harbor Lights | Night Ferry | 2017 | - | 3 | Low Tide",
            ),
            (
                "iTunes/iTunes Music/Compilations/Harbor Hits/03 Low Tide.mp3",
                "Various Artists | Harbor Hits | - | - | 3 | Low Tide",
            ),
            (
                "Movies/Night Ferry (2017)/Soundtrack/03 - Low Tide.flac",
                "- | Night Ferry | 2017 | - | 3 | Low Tide",
            ),
            (
                "Harbor.Lights/Night.Ferry.(2017)/03 - Low Tide.flac",
                "Harbor Lights | Night Ferry | 2017 | - | 3 | Low Tide",
            ),
            (
                "will.i.am/Night Ferry/03 - Low Tide.flac",
                "will.i.am | Night Ferry | - | - | 3 | Low Tide",
            ),
            // Any folder can have a song in it.
            ("/home/mara/Low Tide.flac", "- | - | - | - | - | Low Tide"),
            ("Low Tide.flac", "- | - | - | - | - | Low Tide"),
        ] {
            assert_eq!(song(path), wanted, "{path}");
        }
    }

    #[test]
    fn a_number_in_front_is_the_track() {
        for (file, wanted) in [
            ("302 - Low Tide", "3 | 2 | Low Tide"),
            ("1-03 Low Tide", "1 | 3 | Low Tide"),
            ("103. Low Tide", "- | 103 | Low Tide"),
            ("003. Low Tide", "- | 3 | Low Tide"),
            ("12 Low Tide", "- | 12 | Low Tide"),
            ("05", "- | 5 | -"),
            ("00 - Low Tide", "- | 0 | Low Tide"),
            ("Track 03 - Low Tide", "- | 3 | Low Tide"),
            ("Track 03", "- | 3 | Track 03"),
            ("03.Low.Tide", "- | 3 | Low Tide"),
            // Titles with a number of their own
            ("7 Harbors", "- | - | 7 Harbors"),
            ("24K Harbor", "- | - | 24K Harbor"),
        ] {
            let read = song(&format!("Harbor Lights/Night Ferry/{file}.flac"));
            assert_eq!(
                read,
                format!("Harbor Lights | Night Ferry | - | {wanted}"),
                "{file}"
            );
        }
    }

    #[test]
    fn a_songs_name_can_have_its_artist() {
        for (path, wanted) in [
            (
                "Harbor Lights/Night Ferry/03 - The Harbor Lights - Low Tide.mp3",
                "Harbor Lights | Night Ferry | - | - | 3 | Low Tide",
            ),
            (
                "Harbor Lights/Night Ferry/Harbor Lights - Night Ferry - 03 Low Tide.mp3",
                "Harbor Lights | Night Ferry | - | - | 3 | Low Tide",
            ),
            // A number behind the artist counts only if something sets it off.
            ("Mara Quill - 22.mp3", "Mara Quill | - | - | - | - | 22"),
            (
                "Harbor Lights/Night Ferry/Harbor Lights - 21 Harbors.mp3",
                "Harbor Lights | Night Ferry | - | - | - | 21 Harbors",
            ),
            (
                "Harbor Lights/Night Ferry (2017)/Harbor Lights - Night Ferry (2017) - 03 Low Tide.mp3",
                "Harbor Lights | Night Ferry | 2017 | - | 3 | Low Tide",
            ),
            (
                "R.E.M./Night Ferry/R.E.M. - Night Ferry - 03 - Low Tide.mp3",
                "R.E.M. | Night Ferry | - | - | 3 | Low Tide",
            ),
            // The version belongs to the song, whoever sings it.
            (
                "VA/Harbor Hits/03 - Mara Quill - Low Tide - Live.mp3",
                "Mara Quill | Harbor Hits | - | - | 3 | Low Tide - Live",
            ),
            (
                "VA/Harbor Hits/03 - Low Tide - Live.mp3",
                "Various Artists | Harbor Hits | - | - | 3 | Low Tide - Live",
            ),
            (
                "Mara Quill - Long Live.mp3",
                "Mara Quill | - | - | - | - | Long Live",
            ),
            (
                "Night Ferry (2017)/03 - Low Tide - Remastered 2011.flac",
                "- | Night Ferry | 2017 | - | 3 | Low Tide - Remastered 2011",
            ),
            (
                "Night Ferry (2017)/03 - Low Tide - Live at the Harbor.flac",
                "- | Night Ferry | 2017 | - | 3 | Low Tide - Live at the Harbor",
            ),
            (
                "Night Ferry (2017)/03 - Mara Quill - Radio.flac",
                "Mara Quill | Night Ferry | 2017 | - | 3 | Radio",
            ),
            // Dots are spaces between words only.
            ("03.Let.It.Be.flac", "- | - | - | - | 3 | Let It Be"),
            ("03.S.O.S.flac", "- | - | - | - | 3 | S.O.S"),
            ("12.05.1999.flac", "- | - | - | - | - | 12.05.1999"),
            // A work and its movement
            (
                "Symphonies (1984)/01 - Symphony No. 5, Op. 67 - I. Allegro.mp3",
                "- | Symphonies | 1984 | - | 1 | Symphony No. 5, Op. 67 - I. Allegro",
            ),
            (
                "Harbor Lights/Night Ferry/A1 - Low Tide.mp3",
                "Harbor Lights | Night Ferry | - | - | - | Low Tide",
            ),
            (
                "Harbor Hits/06_-_Mara_Quill_-_Low_Tide.mp3",
                "Mara Quill | Harbor Hits | - | - | 6 | Low Tide",
            ),
            (
                "50 Harbors/Night Ferry/50 Harbors - Low Tide.mp3",
                "50 Harbors | Night Ferry | - | - | - | Low Tide",
            ),
            (
                "Harbor Lights - 03 - Low Tide.mp3",
                "Harbor Lights | - | - | - | 3 | Low Tide",
            ),
            (
                "Harbor Top 500/101 - Mara Quill - Low Tide.mp3",
                "Mara Quill | Harbor Top 500 | - | - | 101 | Low Tide",
            ),
            // The folder is a film's, and then a composer's.
            (
                "Night Ferry - Original Soundtrack (2017)/03 - Mara Quill - Low Tide.mp3",
                "Mara Quill | Night Ferry - Original Soundtrack | 2017 | - | 3 | Low Tide",
            ),
            (
                "Harbor Lights - The Score (2017)/03 - Low Tide.flac",
                "Harbor Lights | The Score | 2017 | - | 3 | Low Tide",
            ),
            (
                "Harbor Lights - Soundtrack to a Harbor (2017)/03 - Low Tide.flac",
                "Harbor Lights | Soundtrack to a Harbor | 2017 | - | 3 | Low Tide",
            ),
            (
                "Night Ferry - Soundtrack Vol. 2/03 - Low Tide.flac",
                "- | Night Ferry - Soundtrack Vol. 2 | - | - | 3 | Low Tide",
            ),
            (
                "Night Ferry - OST 1988 [FLAC] - Sam/Mara Quill - 03 - Low Tide.flac",
                "Mara Quill | Night Ferry - OST 1988 [FLAC] - Sam | - | - | 3 | Low Tide",
            ),
            (
                "Mara Quill/Mara Quill - Night Ferry (Original Soundtrack)/03 - Main Title - Fog.mp3",
                "Mara Quill | Night Ferry (Original Soundtrack) | - | - | 3 | Main Title - Fog",
            ),
            (
                "OST/Night Ferry/Night Ferry - Original Soundtrack/07 - Mara Quill - Low Tide.mp3",
                "Mara Quill | Night Ferry - Original Soundtrack | - | - | 7 | Low Tide",
            ),
            (
                "Mara Quill/Night Ferry (Original Soundtrack)/07 - Low Tide - Harbor.mp3",
                "Mara Quill | Night Ferry (Original Soundtrack) | - | - | 7 | Low Tide - Harbor",
            ),
            (
                "Harbor Lights/Night Ferry/03 - Low Tide - Harbor Lights.mp3",
                "Harbor Lights | Night Ferry | - | - | 3 | Low Tide",
            ),
            (
                "合輯/Harbor Hits/03 - Mara Quill - Low Tide.mp3",
                "Mara Quill | Harbor Hits | - | - | 3 | Low Tide",
            ),
            // All of it is the title.
            (
                "Harbor Lights/Night Ferry/Low Tide - Live.mp3",
                "Harbor Lights | Night Ferry | - | - | - | Low Tide - Live",
            ),
            (
                "Harbor Lights/Night Ferry/03 - Night Ferry - Live.mp3",
                "Harbor Lights | Night Ferry | - | - | 3 | Night Ferry - Live",
            ),
            (
                "Harbor Lights/Night Ferry/03 - Low Tide - Part 2.mp3",
                "Harbor Lights | Night Ferry | - | - | 3 | Low Tide - Part 2",
            ),
            (
                "VA/Harbor Hits (2012)/06 - Mara Quill - Low Tide.mp3",
                "Mara Quill | Harbor Hits | 2012 | - | 6 | Low Tide",
            ),
        ] {
            assert_eq!(song(path), wanted, "{path}");
        }
        let reading = read("VA/Harbor Hits (2012)/06 - Mara Quill - Low Tide.mp3", &[]);
        let of_album = reading
            .get(Property::AlbumArtist)
            .map(|found| &*found.value);
        assert_eq!(of_album, Some("Various Artists"));
    }

    #[test]
    fn a_songs_name_can_have_its_album() {
        for (path, expected) in [
            (
                "Harbor Lights/Night Ferry (Live) (2017)/Harbor Lights - Night Ferry (Live) - 03 - Low Tide.flac",
                "Harbor Lights | Night Ferry (Live) | 2017 | - | 3 | Low Tide",
            ),
            (
                "Harbor Lights/Night Ferry (Deluxe Edition) [Remastered]/Harbor Lights - Night Ferry (Deluxe Edition) [Remastered] - 03 - Low Tide.flac",
                "Harbor Lights | Night Ferry | - | - | 3 | Low Tide",
            ),
            // It can be a number, or have a dash.
            (
                "Harbor Lights/21 (2017)/Harbor Lights - 21 - 03 - Low Tide.flac",
                "Harbor Lights | 21 | 2017 | - | 3 | Low Tide",
            ),
            (
                "Harbor Lights/21 (2017)/21 - 03 - Low Tide.flac",
                "Harbor Lights | 21 | 2017 | - | 3 | Low Tide",
            ),
            (
                "Harbor Lights/Night Ferry - EP/Harbor Lights - Night Ferry - EP - 03 - Low Tide.m4a",
                "Harbor Lights | Night Ferry - EP | - | - | 3 | Low Tide",
            ),
            (
                "Harbor Lights/Night Ferry - EP/Harbor Lights - Night Ferry - EP - Low Tide.m4a",
                "Harbor Lights | Night Ferry - EP | - | - | - | Low Tide",
            ),
            // The song that the album is called after, and one that isn't its version
            (
                "Harbor Lights/Night Ferry/Harbor Lights - Night Ferry - Live.flac",
                "Harbor Lights | Night Ferry | - | - | - | Night Ferry - Live",
            ),
            (
                "Harbor Lights/Night Ferry/Harbor Lights - Night Ferry - Long Live.flac",
                "Harbor Lights | Night Ferry | - | - | - | Long Live",
            ),
            (
                "VA/Harbor Hits/VA - Harbor Hits - 03 - Mara Quill - Low Tide.flac",
                "Mara Quill | Harbor Hits | - | - | 3 | Low Tide",
            ),
            (
                "VA/Harbor Hits/Mara Quill - Harbor Hits - 03 - Low Tide.flac",
                "Mara Quill | Harbor Hits | - | - | 3 | Low Tide",
            ),
            // Behind the artist comes no other artist.
            (
                "Harbor Lights/Night Ferry/Harbor Lights - Low Tide - 1999.flac",
                "Harbor Lights | Night Ferry | - | - | - | Low Tide - 1999",
            ),
            (
                "Harbormann/Symphonies/Harbormann - Symphony No. 5 - 1. Allegro.flac",
                "Harbormann | Symphonies | - | - | - | Symphony No. 5 - 1. Allegro",
            ),
            (
                "Harbor Lights/Night Ferry/Harbor Lights - 03 - 21 - Fog.flac",
                "Harbor Lights | Night Ferry | - | - | 3 | 21 - Fog",
            ),
        ] {
            assert_eq!(song(path), expected, "{path}");
        }
    }

    #[test]
    fn an_album_has_a_title_without_its_year_edition_and_format() {
        let album = |folder: &str| {
            let path = format!("Harbor Lights/{folder}/03 - Low Tide.flac");
            let reading = read(&path, &tags_of(&path));
            let value = |property| reading.get(property).map_or("-", |found| &*found.value);
            [Property::Album, Property::Year, Property::Edition]
                .map(value)
                .join(" | ")
        };
        for (folder, wanted) in [
            (
                "Night Ferry (Deluxe Edition) (2017)",
                "Night Ferry | 2017 | Deluxe Edition",
            ),
            (
                "Night Ferry (2017) [24bit 96kHz FLAC]",
                "Night Ferry | 2017 | -",
            ),
            (
                "Night Ferry (2017) (Deluxe) [FLAC]",
                "Night Ferry | 2017 | Deluxe",
            ),
            ("1971 - Night Ferry", "Night Ferry | 1971 | -"),
            ("(1971) Night Ferry", "Night Ferry | 1971 | -"),
            (
                "Night Ferry (Live at the Harbor)",
                "Night Ferry (Live at the Harbor) | - | -",
            ),
            (
                "1987 - Night Ferry (2017 Remaster)",
                "Night Ferry | 1987 | 2017 Remaster",
            ),
            ("1987 - Night Ferry (2017) [FLAC]", "Night Ferry | 1987 | -"),
            ("2017 - Live 1999", "Live 1999 | 2017 | -"),
            ("1999-05-12 - Night Ferry", "Night Ferry | 1999 | -"),
            (
                "Harbor Tour - 1999-05-12 - Night Ferry",
                "Harbor Tour - 1999-05-12 - Night Ferry | 1999 | -",
            ),
            ("Night Ferry (2017-05-12)", "Night Ferry | 2017 | -"),
            (
                "Night Ferry - 2017 - Live",
                "Night Ferry - 2017 - Live | 2017 | -",
            ),
            ("Night Ferry (2017) (Live)", "Night Ferry | 2017 | Live"),
            ("Night Ferry (2017) FLAC", "Night Ferry | 2017 | -"),
            ("Night Ferry CD2", "Night Ferry | - | -"),
            ("Special CD 07 (2011)", "Special CD 07 | 2011 | -"),
            ("Best of 1992", "Best of 1992 | - | -"),
            (
                "Harbor Songs 1963-1970 (2025)",
                "Harbor Songs 1963-1970 | 2025 | -",
            ),
            (
                "Night Ferry (2003) Theme Songs",
                "Night Ferry (2003) Theme Songs | 2003 | -",
            ),
            ("= (2021)", "= | 2021 | -"),
        ] {
            assert_eq!(album(folder), wanted, "{folder}");
        }
    }

    /// The name was cut at the id, but the number looked for behind it.
    #[test]
    fn a_song_with_a_videos_id_can_be_a_number() {
        for (file, wanted) in [
            ("22 [dQw4w9WgXcQ]", "22"),
            ("1-03 [dQw4w9WgXcQ]", "1-03"),
            ("Low Tide [dQw4w9WgXcQ]", "Low Tide"),
        ] {
            let path = format!("Songs/{file}.m4a");
            assert_eq!(
                song(&path),
                format!("- | - | - | - | - | {wanted}"),
                "{path}"
            );
        }
        assert_eq!(
            song("03 - Low Tide [dQw4w9WgXcQ].m4a"),
            "- | - | - | - | 3 | Low Tide"
        );
    }

    #[test]
    fn a_year_behind_a_song_is_no_title() {
        for (path, wanted) in [
            (
                "Harbor Hits/03 - Mara Quill - Low Tide (1963).mp3",
                "Mara Quill | Harbor Hits | 1963 | - | 3 | Low Tide",
            ),
            (
                "Harbor Lights/Night Ferry (2017)/03 - Low Tide (1963) [320].mp3",
                "Harbor Lights | Night Ferry | 2017 | - | 3 | Low Tide",
            ),
            (
                "Harbor Lights/Night Ferry (2017)/03 - 1963.mp3",
                "Harbor Lights | Night Ferry | 2017 | - | 3 | 1963",
            ),
        ] {
            assert_eq!(song(path), wanted, "{path}");
        }
    }

    #[test]
    fn films_and_theme_songs_are_no_songs() {
        let tag = |path: &str, text: &str, property| {
            let start = path.find(text).unwrap();
            MatchSpan::new(start, start + text.len(), property, text)
        };
        let is_song = |path: &str, tags: &[(&str, Property)]| {
            let tags: Vec<_> = tags.iter().map(|(text, p)| tag(path, text, *p)).collect();
            super::is_song(path, &tags)
        };
        use Property::*;
        for (path, tags) in [
            // Names of releases, where the codec stands last
            ("Night.Ferry.1080p.AAC", vec![("1080p", ScreenSize)]),
            ("Night.Ferry.x264.AAC", vec![("x264", VideoCodec)]),
            ("Night.Ferry.WEB-DL.AAC", vec![("WEB-DL", Source)]),
            ("Night.Ferry.MPEG.MP3", vec![("MPEG", Container)]),
            ("Night.Ferry.2017.AAC", vec![("2017", Year)]),
            ("Night.Ferry.4K.AAC", vec![("4K", ScreenSize)]),
            ("Harbor.Show.05-12.AAC", vec![("05-12", Date)]),
            ("Dark.Harbor.E05.AAC", vec![("E05", Episode)]),
            ("Dark.Harbor.S01.AAC", vec![("S01", Season)]),
            ("03.Night.Ferry.1080p.AAC", vec![("1080p", ScreenSize)]),
            (
                "12.Harbors.2017.WEB-DL.AAC",
                vec![("2017", Year), ("WEB-DL", Source)],
            ),
            ("Night Ferry.2017_BluRay.FLAC", vec![("BluRay", Source)]),
            ("Night.Ferry.272p.MP3", vec![]),
            (
                "Night Ferry (2017) 720p BluRay.mp3",
                vec![("720p", ScreenSize), ("BluRay", Source)],
            ),
            // An episode's mark, a season's folder, a film's id
            ("Harbor Lights/Night Ferry/Dark Harbor S01E05.mp3", vec![]),
            ("Dark Harbor/Season 1/05.mp3", vec![("Season 1", Season)]),
            (
                "Dark Harbor/Season 1 (2017)/05.mp3",
                vec![("Season 1", Season)],
            ),
            (
                "Night Ferry {tmdb-12345}.mp3",
                vec![("{tmdb-12345}", TmdbId)],
            ),
            // Not sound, or no medium of its own
            ("Dark Harbor (2005)/theme.mp3", vec![]),
            ("Dark Harbor (2005)/theme.flac", vec![]),
            ("Mr.Harbors.Opus", vec![]),
            ("Night Ferry (2017).mkv", vec![]),
        ] {
            assert!(!is_song(path, &tags), "{path}");
        }
        for (path, tags) in [
            ("Harbor Lights/03 - Low Tide.FLAC", vec![]),
            ("Harbor Lights/Theme.mp3", vec![]),
            ("Low.Tide.mp3", vec![]),
            ("Low_Tide_1999.mp3", vec![("1999", Year)]),
            (
                "R.E.M. - Night Ferry - 03 - Low Tide.mp3",
                vec![("03", Episode)],
            ),
            ("Harbor Lights/Special/05.mp3", vec![("Special", Season)]),
            // What the folders say isn't about the file.
            (
                "Night.Ferry.1080p.BluRay {tmdb-1}/Low.Tide.mp3",
                vec![
                    ("1080p", ScreenSize),
                    ("BluRay", Source),
                    ("{tmdb-1}", TmdbId),
                ],
            ),
            ("Low Tide (Live DVD).mp3", vec![("DVD", Source)]),
            ("Low Tide [4K].mp3", vec![("4K", ScreenSize)]),
            ("Low Tide 1080p.mp3", vec![("1080p", ScreenSize)]),
            ("Low Tide (feat. RM).mp3", vec![("RM", Container)]),
            (
                "03 - Low Tide.mp4.mp3",
                vec![("03", Episode), ("mp4", Container)],
            ),
            ("Low Tide 2x4.mp3", vec![("2x4", Season), ("2x4", Episode)]),
            ("Theme of Season 2.mp3", vec![("Season 2", Season)]),
            ("03.Low.Tide.Live.DVD.mp3", vec![("DVD", Source)]),
            (
                "Show/Season 1 Soundtrack/05 - Low Tide.mp3",
                vec![("Season 1", Season)],
            ),
        ] {
            assert!(is_song(path, &tags), "{path}");
        }
    }
}
