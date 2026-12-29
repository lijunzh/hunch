//! Songs in folders: `Artist/Album (2016)/Disc 1/03 - Low Tide.flac`.
//!
//! The folders say whose song it is. In the file's name the number comes first, then the
//! artist if the name has one, and the title is what is left.

use std::ops::Range;
use std::sync::LazyLock;

use regex::{Captures, Regex};

use super::named::end_behind_year;
use super::numbers::{InFront, in_front};
use super::{Reading, names, year_of};
use crate::hunch_result::{Confidence, HunchResult};
use crate::matcher::span::{MatchSpan, Property};
use crate::pipeline::clues::{SOUND_ENDINGS, clutter::video_id};
use crate::properties::episodes::{self, letters};
use crate::properties::{date, website, year};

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
    "musica",
    "musik",
    "musique",
    "muziek",
    "my music",
    "música",
    "temp",
    "tmp",
    "torrents",
    "музыка",
    "音乐",
    "音楽",
    "音樂",
];

/// Folders that sort songs. Only in front of an artist: an album can be called "Home".
const SHELVES: &[&str] = &[
    "alternative",
    "ambient",
    "anime",
    "arabic",
    "audio",
    "audiobooks",
    "bandcamp",
    "blues",
    "cds",
    "chinese",
    "christmas",
    "classical",
    "classics",
    "collection",
    "complete",
    "country",
    "dance",
    "data",
    "electronic",
    "english",
    "film",
    "films",
    "finished",
    "flacs",
    "folk",
    "french",
    "funk",
    "german",
    "hi-res",
    "hindi",
    "hip hop",
    "hip-hop",
    "home",
    "import",
    "inbox",
    "indie",
    "italian",
    "japanese",
    "jazz",
    "kids",
    "korean",
    "latin",
    "library",
    "lossless",
    "media",
    "metal",
    "mnt",
    "movie",
    "movies",
    "mp3s",
    "music library",
    "new",
    "new music",
    "non-album",
    "ost",
    "podcasts",
    "pop",
    "portuguese",
    "punk",
    "r&b",
    "rap",
    "reggae",
    "rock",
    "russian",
    "seeding",
    "series",
    "share",
    "shows",
    "songs",
    "soul",
    "soulseek",
    "soundtrack",
    "soundtracks",
    "spanish",
    "techno",
    "thai",
    "tv",
    "tv shows",
    "unsorted",
    "usb",
    "users",
    "video",
    "videos",
    "vinyl",
    "volumes",
    "world",
];

const NUMBERS: &[&str] = &["one", "two", "three", "four", "five", "six"];

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("the patterns of music are valid")
}

/// `CD1`, `[CD2]`, `Disc Two`, `CD 2 - Live`, `Digital Media 02`
static DISC: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"(?i)^[\[(]?(?:cd|dis[ck]|disque|диск|digital media)[\s._-]*0*(?P<disc>[1-9]\d?|one|two|three|four|five|six)(?:[\s._]+of[\s._]+\d+)?(?:[\])]|[\s._]*[-–:(\[].*)?$",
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
        r"(?i)^(?:v\.?\s?a\.?|aa\.?\s?vv\.?|various(?:\s+artists)?|compilations|verschiedene(?:\s+interpreten)?|artistes\s+divers|v[aá]rios\s+artistas|artisti\s+vari|vari\s+artisti|разные\s+исполнители|群星|合[輯辑]|オムニバス)$",
    )
});

/// All that an artist has made: `Harbor Lights - Discography (1987-2017)`, `Harbor Lights -
/// The Complete Albums`
static DISCOGRAPHY: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"(?i)(?:[\s._(\[-]+(?:complete[\s._-]+|full[\s._-]+)?discography|\s+[-–—]\s+(?:the\s+)?(?:complete\s+)?(?:studio\s+)?(?:albums|collection|works))\b.*$",
    )
});

/// Folders that sort what an artist has made: `Albums`, `Singles & EPs`
static KIND: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"(?i)^(?:discography|(?:(?:live|studio)\s+)?(?:albums|singles|eps)(?:\s*(?:&|\+|,|and)\s*(?:albums|singles|eps))*)$",
    )
});

/// The same between an artist and an album, where it can't be an album or a band called "Live":
/// `Live`, `EP`, `01. Studio Albums`, `2017`
static KIND_BETWEEN: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"(?i)^(?:(?:19|20)\d{2}|(?:\d{1,2}[\s._-]+)?(?:bootlegs?|compilations?|demos?|eps?|live|remixes|singles?|(?:(?:live|studio)\s+)?albums?))$",
    )
});

/// What an album's title can end with, but not an artist's: `Night Ferry - EP`
static KIND_OF_ALBUM: LazyLock<Regex> = LazyLock::new(|| {
    regex(r"(?i)^(?:e\.?p\.?|(?:maxi[\s-]+)?single|(?:the\s+)?remix(?:es)?(?:\s+e\.?p\.?)?)$")
});

/// Folders that sort by year or letter: `2017`, `80s`, `H`, `A-F`
static DRAWER: LazyLock<Regex> =
    LazyLock::new(|| regex(r"(?i)^(?:\d{4}s?|\d0s|[a-z#]|[a-z0-9]\s?-\s?[a-z0-9])$"));

/// What counts the parts of a work, and is nobody's name: `Chapter 3`, `Vol. 2`, `05`
static PART: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"(?i)^(?:#?\d{1,2}|#\d+|(?:act|band|book|chapter|kapitel|lesson|part|scene|side|teil|vol(?:ume)?)(?:[\s._-]*\d+|[\s._-]+(?:[a-z]|[ivx]+|one|two|three|four|five|six)))$",
    )
});

/// Something in brackets at the end of a name.
static LAST_BRACKET: LazyLock<Regex> = LazyLock::new(|| {
    regex(r"[\s._-]*(?:\((?P<round>[^()]*)\)|[\[{](?P<square>[^\[\]{}]*)[\]}])[\s._-]*$")
});

/// Something in brackets anywhere in a name.
static BRACKET: LazyLock<Regex> =
    LazyLock::new(|| regex(r"[\s._-]*(?:\((?P<round>[^()]*)\)|[\[{](?P<square>[^\[\]{}]*)[\]}])"));

/// Which release of an album it is: `(Deluxe Edition)`, `(2011 Remaster)`.
static EDITION: LazyLock<Regex> = LazyLock::new(|| {
    regex(r"(?i)\b(?:edition|deluxe|expanded|remaster(?:ed)?|reissue|anniversary)\b")
});

/// An edition and nothing else: `Deluxe Edition`, `2011 Remaster`, but not `Night Ferry Remastered`
static ONLY_EDITION: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"(?i)^\W*(?:(?:\d+(?:st|nd|rd|th)?|anniversary|bonus|collector'?s|deluxe|digital|edition|expanded|limited|reissue|remaster(?:ed)?|special|super|tour|tracks?|version)\b\W*)+$",
    )
});

/// What the sound is, which is never part of a title: `[FLAC]`, `[16Bit-44.1kHz]`, `(320)`,
/// `[5.1]`.
static FORMAT: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"(?i)^(?:[\s,._/@-]|flac|mp3|m4a|aac|alac|ape|wav|dsd\d*|lossless|hi-?res|upsampled|cbr|vbr|v0|320|web|vinyl|sacd|\d+cd|[57]\.1(?:\s?ch)?|\d+(?:\.\d)?\s?(?:kbps|bits?|khz)|\d{2,4}\s?k\b|\d{2}[-_]\d{2,3}(?:\.\d)?)+$",
    )
});

/// What an upload is and nothing about the song: `(Official Video)`, `[Lyrics]`, `(HD)`. Not
/// `(Official Remix)` and `(Live Video)`, which say which recording it is.
static UPLOAD: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"(?i)^[\W_]*(?:(?:official|oficial|officiel|ufficiale|offizielles|(?:music[\s_]|musik)?v[ií]d[eé]o|(?:v[ií]d[eé]o)?clipe?|m[/⧸]?v|audio(?:[\s_]only)?|(?:with[\s_])?lyrics?|letra|visuali[sz]er|hd|hq|4k)(?:[\W_]+|$))+$",
    )
});

/// Which recording of a song it is: `Low Tide - Live`, `Low Tide - Radio Edit`.
static VERSION: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"(?i)^(?:live|acoustic|demo|instrumental|remaster(?:ed)?|reprise|unplugged|bonus|slowed|sped\s+up)\b|\b(?:live|mix|remix|remaster(?:ed)?|version|ver|edit|part \w+|pt\.? ?\d+)\.?$",
    )
});

/// A version and nothing else, so that no song is called this: `Radio Edit`, `2011 Remaster`
static ONLY_VERSION: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"(?i)^(?:live\s(?:at|from)\s.+|(?:(?:\d{4}|acoustic|album|bonus|club|demo|edit|extended|instrumental|live|mix|mono|original|radio|remaster(?:ed)?|remix|reprise|single|slowed(?:\s*(?:\+|&|and)\s*reverb)?|sped\s+up|stereo|tiktok|track|unplugged|ver|version|part \w+|pt\.? ?\d+)(?:[\s.]+|$))+)$",
    )
});

/// A movement behind its work: `Symphony No. 5 - I. Allegro`
static MOVEMENT: LazyLock<Regex> = LazyLock::new(|| regex(r"^[IVX]{1,5}[.:]\s"));

/// What stands behind a film's name: `Night Ferry - Original Motion Picture Soundtrack`. Not
/// `Harbor Lights - The Score` and `Harbor Lights - Soundtrack to a Harbor`.
static OF_FILM: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"(?i)^(?:(?:(?:the\s+)?(?:original|motion\s+picture|film|game|movie|series|television|tv)\s+)+(?:ost|score|soundtrack)\b|music\s+from\s+the\s+(?:original\s+)?(?:motion\s+picture|film|movie|series|show|game|television|tv)\b|(?:ost|score|(?:the\s+)?soundtrack)\s*(?:$|[^\sa-z]|vol|cd|disc))",
    )
});

/// Which recording of an album it is, behind its year: `Night Ferry (2017) (Live)`
static RECORDING: LazyLock<Regex> =
    LazyLock::new(|| regex(r"(?i)\b(?:acoustic|demos?|instrumental|live|mono|stereo)\b"));

/// Whether the text inside brackets is a year followed by a genre, such as `2017 Rock` or
/// `2017 - Pop Rock`, rather than an edition (`2017 Remaster`) or recording (`2017 Live`).
pub(super) fn year_with_genre(text: &str) -> Option<Range<usize>> {
    static YEAR_WITH_GENRE: LazyLock<Regex> =
        LazyLock::new(|| regex(r"^(?P<year>(?:19|20)\d{2})(?:\s+[-–—]\s+|\s+)\D.*$"));
    if EDITION.is_match(text) || RECORDING.is_match(text) || ONLY_EDITION.is_match(text) {
        return None;
    }
    let y = YEAR_WITH_GENRE.captures(text)?.name("year")?;
    Some(y.start()..y.end())
}

/// The mark of an episode, which no song has: `S01E05`, `1x05`.
static EPISODE: LazyLock<Regex> = LazyLock::new(|| {
    regex(r"(?i)(?:^|[^a-z0-9])(?:s\d{1,2}[\s._-]*e\d{1,4}|\d{1,2}x\d{2,3})(?:[^0-9]|$)")
});

/// The same in words, `Harbor Talk - Episode 12`. A song has it behind its track:
/// `05 - Episode 12`.
static EPISODE_WORD: LazyLock<Regex> = LazyLock::new(|| {
    regex(r"(?:^|[\s_-])(?:(?i:episode)[\s_.]*|(?i:ep)\.[\s_]*|Ep[\s_]?|(?i:ep))\d{1,4}\b")
});

/// Whether a file is a song. The ending of a sound file says so, unless something is clearer:
///
/// - an episode's mark, a season's folder or one for podcasts: `Dark Harbor S01E05.mp3`,
///   `Season 1/05.mp3`, `Podcasts/Harbor Talk/2017-05-12 - Low Tide.mp3`;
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
    let is_numbered = in_front(name).is_some_and(|number| number.has_name);
    let is_id = |m: &&MatchSpan| matches!(m.property, ImdbId | TmdbId | TvdbId);
    if EPISODE.is_match(name)
        || !is_numbered && EPISODE_WORD.is_match(name)
        || own.iter().any(is_id)
        || is_in_shows_folder(path, name, matches)
    {
        return false;
    }
    // `272p`, `DivX5` and `R5`, which hunch has no such property for
    static PICTURE: LazyLock<Regex> =
        LazyLock::new(|| regex(r"(?i)\b(?:\d{3,4}[pi]|divx\d?|r5)\b"));
    let is_tag = |m: &&MatchSpan| {
        is_of_film(m) || matches!(m.property, Container | Year | Date | Season | Episode)
    };
    // The number in front is a track or a part of the title.
    let behind = own.iter().filter(|m| !is_numbered || m.start > start);
    let count = |is_it: &dyn Fn(&&MatchSpan) -> bool| behind.clone().filter(|m| is_it(m)).count();
    let is_of_picture = |m: &&MatchSpan| is_of_film(m) && m.property != Source;
    let of_picture = count(&is_of_picture).max(PICTURE.find_iter(name).count());
    // `Night.Ferry.2017`, `Night Ferry.2017_BluRay`
    let ends_in_tag = own.iter().any(|m| {
        let is_last = m.end == start + name.len() && is_of_film(m);
        is_last && path[start..m.start].ends_with(['.', '_'])
    });
    let is_release = name.contains('.') && !name.contains([' ', '_']) || ends_in_tag;
    match is_release {
        // `03.Low.Tide.Live.DVD.flac`, but not `12.Harbors.2017.WEB-DL.AAC`
        true if is_numbered => of_picture == 0 && count(&is_tag) < 2,
        true => of_picture + count(&is_tag) == 0,
        // `Low Tide (Live DVD)` and `Low Tide [4K]`, but not `Night Ferry (2017) 720p BluRay`
        false => of_picture == 0 || of_picture + count(&|m| m.property == Source) < 2,
    }
}

/// Whether a tag is about the picture or where it comes from.
fn is_of_film(tag: &MatchSpan) -> bool {
    use Property::*;
    matches!(tag.property, ScreenSize | VideoCodec | Source)
}

/// Whether a folder says that a file is an episode: `Season 1/`, `Season 1 [1080p]/`,
/// `Dark Harbor S01/`, `Dark Harbor/Dark Harbor Season 1/`, and `Podcasts/` for one with an
/// episode's number or a day. Not `Season 1 Soundtrack/`, `Special/` and `Mara Quill/Dark Harbor Season 1/`.
fn is_in_shows_folder(path: &str, name: &str, tags: &[MatchSpan]) -> bool {
    static OF_MUSIC: LazyLock<Regex> =
        LazyLock::new(|| regex(r"(?i)\b(?:album|music|ost|score|songs?|soundtracks?)\b"));
    static MARK: LazyLock<Regex> = LazyLock::new(|| regex(r"(?i)^s\d"));
    let folders = names(path).0;
    let Some(last) = folders.last() else {
        return false;
    };
    let above = folders
        .len()
        .checked_sub(2)
        .map(|at| &path[folders[at].clone()]);
    let own = tags
        .iter()
        .filter(|tag| last.start <= tag.start && tag.end <= last.end);
    let has_picture = own.clone().any(is_of_film);
    let is_digit = |c: char| c.is_ascii_digit();
    let mut seasons = own.filter(|tag| tag.property == Property::Season);
    let is_season = seasons.any(|season| {
        let text = &path[season.start..season.end];
        let show = &path[last.start..season.start];
        let is_first = show.is_empty() || above.is_some_and(|above| same(show, above));
        let is_last = letters(&path[season.end..last.end]).chars().all(is_digit);
        text.contains(is_digit) && (is_first || MARK.is_match(text)) && (is_last || has_picture)
    });
    let mut folders = folders.iter().map(|folder| &path[folder.clone()]);
    let is_podcast = folders.any(|folder| folder.eq_ignore_ascii_case("podcasts"))
        && (in_front(name).is_some()
            || !date::find_matches(name).is_empty()
            // Also a number without a marker, which is no tag yet: `Harbor Talk 112 - Low Tide`
            || episodes::find_matches(path).iter().any(|found| {
                found.property == Property::Episode && found.start >= crate::filename_start(path)
            }));
    is_podcast || is_season && !OF_MUSIC.is_match(&path[last.clone()])
}

/// The ending of a sound file, if a path has one.
///
/// Not of `theme.mp3` and `theme.flac`: media servers play them behind the menu of the film or
/// show beside them. Nor the last word of `Mr.Harbors.Opus`.
pub(crate) fn ending(path: &str) -> Option<&str> {
    let (stem, ending) = path[crate::filename_start(path)..].rsplit_once('.')?;
    let is_sound = SOUND_ENDINGS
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
    let is_placed = says(Property::Artist) && says(Property::Album) && !reading.is_guess;
    let confidence = match (is_placed, says(Property::Track)) {
        (true, true) => Confidence::High,
        (false, false) => Confidence::Low,
        _ => Confidence::Medium,
    };
    let mut found = reading.into_matches(path);
    let is_of_sound = |tag: &MatchSpan| {
        let is_about = matches!(
            tag.property,
            Property::AudioCodec | Property::AudioBitRate | Property::AudioChannels
        );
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

/// Whether a bracketed text is a site's address: `[www.example.com]`, `{example.org}`. The
/// website detector looks for an address in square brackets, so the text is put in them. Two-part
/// names such as `example.org` are found only with the few TLDs of its inline form.
fn is_site_address(text: &str) -> bool {
    let site = text.trim_matches(['.', ' ']);
    if site.is_empty() {
        return false;
    }
    // With `www.` in front, any ending is an address: `www.example.club` and
    // `www.example.pk` count even though those endings are not in the detector's
    // list. Words with a dot between them (`Feat.Quill`, `Pt.II`) have no `www.`
    // and stay part of the title.
    let lower = site.to_lowercase();
    if let Some(rest) = lower.strip_prefix("www.") {
        let labels: Vec<&str> = rest.split('.').collect();
        let label_ok = |label: &str| {
            !label.is_empty()
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        };
        if labels.len() >= 2
            && labels.iter().all(|label| label_ok(label))
            && labels
                .last()
                .is_some_and(|tld| tld.len() >= 2 && tld.chars().all(|c| c.is_ascii_alphabetic()))
        {
            return true;
        }
    }
    // `.Com` is the same as `.com`, so ask the detector about the lowercased form.
    website::find_matches(&format!("[{lower}]"))
        .iter()
        .any(|found| found.value == lower)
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
    let album = Album::read(path, folders, &file, tags, &mut reading);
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
        file: &Range<usize>,
        tags: &[MatchSpan],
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
        // `Harbor Lights/Singles/`, `Various Artists/Mara Quill - Low Tide.mp3`
        if !has_album || artist.is_none() && MANY_ARTISTS.is_match(&path[last.clone()]) {
            artist = Some((last, "it is the folder above the songs"));
        } else {
            let mut name = AlbumName::new(path, last, tags);
            let by_year = name.artist.take();
            let has_year_between = by_year.is_some();
            // The dash in `Best 1991 - 2004` belongs to the title, not between artist and album.
            let by_dash = || {
                divide(path, &name.title)
                    .or_else(|| symbol_album(path, &name.title))
                    .filter(|(first, second)| {
                        !name.year_range.as_ref().is_some_and(|years| {
                            years.start < first.end && second.start < years.end
                        })
                    })
            };
            if let Some((first, second)) = by_year.or_else(by_dash) {
                let own = artist_in(path, &first);
                let above = artist.as_ref().map(|(folder, _)| artist_in(path, folder));
                let is_same = above.as_ref().is_some_and(|above| same(&own, above));
                // `Various Artists/`, `Harbor Lights - Discography/`
                let says_whose = artist.as_ref().is_some_and(|(folder, _)| {
                    let whole = value(&path[folder.clone()]);
                    above
                        .as_ref()
                        .is_some_and(|above| *above == MANY || *above != whole)
                });
                // `Harbor Lights/05 - Night Ferry/` is called "Night Ferry", and
                // `Harbor Lights/Vol. 2 - Night Ferry/` all of it.
                let is_part = PART.is_match(&own);
                let is_volume = is_part && own.contains(char::is_alphabetic);
                // Whether the album is by the folder above: `Harbor Lights/Night Ferry - EP/`,
                // but not `complete/Harbor Lights - Night Ferry [FLAC]/` and
                // `2017/Harbor Lights - Night Ferry/`. If nothing says so, it is a guess.
                let is_by_above = above.filter(|_| !is_same && !is_part).is_some_and(|above| {
                    let text = path[second.clone()].trim();
                    let is_sure = says_whose
                        || KIND_OF_ALBUM.is_match(text)
                        || EDITION.is_match(text) && ONLY_EDITION.is_match(text)
                        || is_in_front(path, file, &above)
                        || same(&artist_in(path, &second), &above);
                    // An album can be called "Live", and "Night Ferry - Live" can be one.
                    let is_release =
                        (name.has_format || has_year_between) && !ONLY_VERSION.is_match(text);
                    let is_stored = DRAWER.is_match(&above)
                        || SHELVES.contains(&&*above.to_lowercase())
                        || own == MANY
                        || is_in_front(path, file, &own);
                    reading.is_guess = !is_sure && !is_stored;
                    is_sure || !is_stored && !is_release
                });
                name.title = second.clone();
                if is_by_above || is_volume {
                    name.title.start = first.start;
                } else if OF_FILM.is_match(&path[second]) {
                    // `Night Ferry - Original Soundtrack/` is called after its film, and a
                    // folder of that name above it is the film's, too.
                    name.title.start = first.start;
                    album.is_by_many = true;
                    artist = artist.filter(|_| is_same);
                } else if !is_same && !is_part {
                    // `Harbor Lights - Night Ferry (2016) [FLAC]/`
                    artist = Some((first, "it is in front of the album's title"));
                }
            }
            // `03 - Low Tide` and `Harbor Lights - Low Tide` are on an album. The folder of
            // `mara/Low Tide.mp3` can be anything.
            let is_on_album =
                || in_front(&path[file.clone()]).is_some() || divide(path, file).is_some();
            if artist.is_none() && !name.is_marked() && !is_on_album() {
                return album;
            }
            album.title = Some(value(&path[name.title.clone()]));
            name.add_to(path, reading);
        }
        if let Some((folder, why)) = artist {
            let name = artist_in(path, &folder);
            album.is_by_many |= name == MANY;
            reading.add(Property::Artist, folder, &name, why);
            album.artist = Some(name);
        }
        album
    }
}

/// Whether a text only says what the sound is: `FLAC`, `MP3 320`.
pub(super) fn is_format(text: &str) -> bool {
    FORMAT.is_match(text)
}

/// Whose folder it is: `VA`, `Harbor Lights (1987-2017) [FLAC]`, `Harbor Lights - Discography`.
pub(super) fn artist_in(path: &str, folder: &Range<usize>) -> String {
    static YEARS: LazyLock<Regex> = LazyLock::new(|| regex(r"^\d{4}\s?[-–]\s?(?:\d{2}){0,2}$"));
    let mut name = folder.clone();
    while let Some((start, inner)) = last_bracket(path, &name)
        && (FORMAT.is_match(&path[inner.clone()]) || YEARS.is_match(&path[inner]))
    {
        name.end = start;
    }
    let name = value(&DISCOGRAPHY.replace(&path[name], ""));
    if MANY_ARTISTS.is_match(&name) {
        return MANY.to_string();
    }
    name
}

/// Whether a file has this name in front of its song's: `03 - Harbor Lights - Low Tide`.
fn is_in_front(path: &str, file: &Range<usize>, name: &str) -> bool {
    // `03 Harbor Lights`, but `50 Harbors`
    let number = in_front(&path[file.clone()]).map_or(0, |number| number.text.end);
    let is_it = |part: Range<usize>| !part.is_empty() && same(&artist_in(path, &part), name);
    let mut start = file.start;
    dashes(path, file).into_iter().any(|(first, second)| {
        let part = start.min(first.end)..first.end;
        start = second.start;
        // `Night Ferry - Live` is a song.
        if ONLY_VERSION.is_match(&path[second]) {
            return false;
        }
        is_it((file.start + number).max(part.start)..part.end) || is_it(part)
    })
}

/// A folder that only says how a song is stored. Without a codec or a unit such as
/// `kbps` or `kHz`, only usual bit rates and depth/rate pairs are format folders.
fn is_format_folder(text: &str) -> bool {
    static BARE_RATE: LazyLock<Regex> =
        LazyLock::new(|| regex(r"(?i)^(?:\d{2,4}\s?k|\d{2}[-_]\d{2,3}(?:\.\d)?)$"));
    static USUAL_RATE: LazyLock<Regex> = LazyLock::new(|| {
        regex(
            r"(?i)^(?:(?:32|40|48|56|64|80|96|112|128|144|160|192|224|256|320|384|448|512|576|640)\s?k|(?:16|20|24|32)[-_](?:44(?:\.1)?|48|88(?:\.2)?|96|176(?:\.4)?|192|352(?:\.8)?|384|705(?:\.6)?|768))$",
        )
    });
    let text = text.trim();
    if BARE_RATE.is_match(text) {
        USUAL_RATE.is_match(text)
    } else {
        FORMAT.is_match(text) && !matches!(text, "5.1" | "7.1")
    }
}

/// The folders that can name the artist and the album, and whether the last one is an album.
pub(super) fn named(path: &str, folders: Vec<Range<usize>>) -> (Vec<Range<usize>>, bool) {
    let is_in = |folder: &Range<usize>, list: &[&str]| {
        list.contains(&&*path[folder.clone()].trim().to_lowercase())
    };
    let root = folders.iter().rposition(|folder| is_in(folder, ROOTS));
    // `/home/mara/`, `C:\Users\Mara\`
    let is_whole_path = path.starts_with('/') || path.as_bytes().get(1) == Some(&b':');
    let has_home = |folder: &Range<usize>| is_whole_path && is_in(folder, &["home", "users"]);
    let of_user = if folders.first().is_some_and(has_home) {
        2
    } else {
        0
    };
    let below = folders
        .into_iter()
        .skip(root.map_or(of_user, |root| root + 1));
    // `FLAC/Harbor Lights/`, but not an album called `7.1/` or `24K/`
    let below = below.filter(|folder| !is_format_folder(&path[folder.clone()]));
    let names: Vec<_> = below.skip_while(|folder| is_in(folder, SHELVES)).collect();
    // `Harbor Lights/Albums/Night Ferry/`, `Harbor Lights/Singles/`
    let is_kind = |folder: &Range<usize>| KIND.is_match(path[folder.clone()].trim());
    let has_album = names.last().is_some_and(|folder| !is_kind(folder));
    let last = names.len().saturating_sub(1);
    let is_name = |(at, folder): &(usize, Range<usize>)| {
        let is_between = *at > 0 && *at < last;
        !is_kind(folder) && !(is_between && KIND_BETWEEN.is_match(&path[folder.clone()]))
    };
    let names = names.into_iter().enumerate().filter(is_name);
    (names.map(|(_, folder)| folder).collect(), has_album)
}

/// The number of a disc: `CD2`, `Disc Two`.
pub(super) fn disc_in(text: &str) -> Option<String> {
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
    /// A range of years that is part of the title but still marks an album.
    year_range: Option<Range<usize>>,
    /// The day of a concert: `1999-05-12 - Night Ferry`
    date: Option<MatchSpan>,
    editions: Vec<Range<usize>>,
    disc: Option<(Range<usize>, String)>,
    /// Whether it says what the sound is: `[FLAC]`
    has_format: bool,
}

impl AlbumName {
    fn new(path: &str, folder: Range<usize>, tags: &[MatchSpan]) -> Self {
        let mut name = Self {
            title: folder,
            artist: None,
            year: None,
            year_range: None,
            date: None,
            editions: Vec::new(),
            disc: None,
            has_format: false,
        };
        name.drop_tags(path);
        // `Night Ferry (2017) MP3 320kbps [Mara]`, but `(2017) FLAC (2019 Remaster) [Mara]` and
        // `(2017) [FLAC] (Live)` have an edition there, which `find_year` takes.
        if let Some(end) = end_behind_year(path, &name.title, tags)
            && let behind = &path[end..name.title.end]
            && !EDITION.is_match(behind)
            && !RECORDING.is_match(behind)
        {
            name.title.end = end;
            name.has_format = true;
            name.drop_tags(path);
        }
        name.find_year(path, tags);
        name.drop_after_format(path);
        name
    }

    fn has_year_behind(&self) -> bool {
        self.year.as_ref().map_or_else(
            || self.year_range.is_some(),
            |(year, _)| year.start >= self.title.end,
        )
    }

    /// Whether something in the name says that it is an album's.
    fn is_marked(&self) -> bool {
        self.year.is_some()
            || self.year_range.is_some()
            || self.disc.is_some()
            || !self.editions.is_empty()
    }

    /// Take the edition, the disc, what the sound is, and a trailing `(2017 Rock)` year-with-genre
    /// bracket from the end of the name.
    fn drop_tags(&mut self, path: &str) {
        while let Some((start, inner)) = last_bracket(path, &self.title) {
            match &path[inner.clone()] {
                text if EDITION.is_match(text) => self.editions.push(inner),
                text if FORMAT.is_match(text) => self.has_format = true,
                text => match disc_in(text) {
                    Some(disc) => self.disc = Some((inner, disc)),
                    None if self.year.is_none() => {
                        let Some(y) = year_with_genre(text) else {
                            break;
                        };
                        let range = inner.start + y.start..inner.start + y.end;
                        self.year = Some((
                            range,
                            "it is in front of the genre behind the album's title",
                        ));
                    }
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

    /// Drop what stands behind a format: `[FLAC] [Marlow]`, `[MP3 320 kbps] Marlow`.
    fn drop_after_format(&mut self, path: &str) {
        loop {
            self.drop_tags(path);
            let Some((start, end)) = last_format(path, &self.title) else {
                break;
            };
            let old_end = self.title.end;
            self.editions.extend(editions(path, end..old_end));
            self.title.end = start;
            self.has_format = true;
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
        let mut years: Vec<_> = year::find_matches(path)
            .iter()
            .map(|m| m.start..m.end)
            .filter(|year| start <= year.start && year.end <= end)
            .collect();
        // `Best 1991 - 2004` is the title, like `Best 1991-2004`. A third
        // year after a range (`Best 1991 - 2004 - 2017`) can be the album's.
        let between = |first: &Range<usize>, last: &Range<usize>| &path[first.end..last.start];
        let ends_in_range = if let [earlier @ .., first, last] = years.as_slice() {
            let dash = between(first, last);
            let follows_range = earlier
                .last()
                .is_some_and(|other| matches!(between(other, first).trim(), "-" | "–" | "—"));
            let before = path[start..first.start].trim_end();
            !follows_range
                && path[first.clone()] < path[last.clone()]
                && !before.is_empty()
                && !before.ends_with(is_dash)
                && path[last.end..end].trim().is_empty()
                && dash.starts_with(char::is_whitespace)
                && dash.ends_with(char::is_whitespace)
                && matches!(dash.trim(), "-" | "–" | "—")
        } else {
            false
        };
        if ends_in_range
            && let Some(last) = years.pop()
            && let Some(first) = years.last_mut()
        {
            first.end = last.end;
            self.year_range = Some(first.clone());
        }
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
            || EDITION.is_match(tail)
                && (is_in_brackets && !is_behind_dash || ONLY_EDITION.is_match(tail));
        let is_first = before.trim().is_empty();
        if is_first && next < end && (is_in_brackets || is_before_dash || date.is_some()) {
            // `1971 - Night Ferry`, `(1971) Night Ferry`
            self.title.start = next;
            if let Some(behind) = BEHIND.find(&path[next..end]).filter(|m| m.start() > 0) {
                self.title.end = next + behind.start();
            }
        } else if !is_first && is_tail && (is_in_brackets || is_behind_dash) {
            self.has_format |= !letters(tail).is_empty() && FORMAT.is_match(tail);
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
        // `Night Ferry (2011 Remix) (1998 Rock)`: the year beside the genre is the album's, unless
        // another one is in front or alone in brackets, as in `(1999) (2017 Rock)`.
        let is_alone = path[..at.start].ends_with('(') && path[at.end..].starts_with(')');
        if self.year.is_some() && year.start >= self.title.start && !is_alone {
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
    static WORDS: LazyLock<Regex> = LazyLock::new(|| regex(r"[^()\[\]{}\s–—-][^()\[\]{}]*"));
    let is_edition = |part: &Range<usize>| {
        let text = &path[part.clone()];
        EDITION.is_match(text) || RECORDING.is_match(text)
    };
    let parts = WORDS.find_iter(&path[tail.clone()]);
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

/// Where the last bracketed format in a name starts and ends: `[FLAC]`, `(FLAC)`.
fn last_format(path: &str, name: &Range<usize>) -> Option<(usize, usize)> {
    let text = &path[name.clone()];
    BRACKET
        .captures_iter(text)
        .filter_map(|found| {
            let inner = found.name("round").or_else(|| found.name("square"))?;
            if !FORMAT.is_match(&text[inner.start()..inner.end()]) {
                return None;
            }
            let all = found.get(0)?;
            Some((name.start + all.start(), name.start + all.end()))
        })
        .filter(|(start, _)| !path[name.start..*start].trim().is_empty())
        .filter(|(_, end)| dashes(path, &(*end..name.end)).is_empty())
        .last()
}

/// The years at the end of an album title, as in `Best 1991 - 2004`.
pub(super) fn album_year_range(
    path: &str,
    name: Range<usize>,
    tags: &[MatchSpan],
) -> Option<Range<usize>> {
    AlbumName::new(path, name, tags).year_range
}

/// Read a standalone `Artist - + (2017) [FLAC]` as we would a folder of songs.
pub(super) fn read_symbol_album(
    path: &str,
    file: Range<usize>,
    tags: &[MatchSpan],
) -> Option<Reading> {
    if !path[file.clone()].contains(['-', '–', '—']) {
        return None;
    }
    let mut name = AlbumName::new(path, file, tags);
    let (artist, title) = symbol_album(path, &name.title)?;
    let mut reading = Reading::default();
    let who = artist_in(path, &artist);
    reading.add(
        Property::Artist,
        artist,
        who,
        "it is in front of the album's title",
    );
    name.title = title;
    name.add_to(path, &mut reading);
    Some(reading)
}

/// An album can be called just `÷` or `+`. Keep requiring letters on the artist's side
/// and leave the rule for a dash in a song's name alone.
fn symbol_album(path: &str, name: &Range<usize>) -> Option<(Range<usize>, Range<usize>)> {
    static SYMBOLS: LazyLock<Regex> = LazyLock::new(|| regex(r"^\p{S}+$"));
    let (artist, mut title) = dashes(path, name).into_iter().next()?;
    let text = path[title.clone()].trim_end();
    title.end = title.start + text.len();
    (SYMBOLS.is_match(text) && !letters(&path[artist.clone()]).is_empty())
        .then_some((artist, title))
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
    // An uploader or a shop behind brackets: `Low Tide (Live)-MARLOW`.
    // A word that names a recording, as in `Low Tide (Live)-Remix`, stays.
    static SUFFIX: LazyLock<Regex> =
        LazyLock::new(|| regex(r"[)\]}](?P<dash>-)(?P<suffix>[\p{L}\p{N}]+)\s*$"));
    if let Some(found) = SUFFIX.captures(&path[title.clone()])
        && let (Some(dash), Some(suffix)) = (found.name("dash"), found.name("suffix"))
        && !VERSION.is_match(suffix.as_str())
    {
        title.end = title.start + dash.start();
    }
    // `CD1-03 - Low Tide` is `1-03 - Low Tide`.
    static CD: LazyLock<Regex> =
        LazyLock::new(|| regex(r"^(?i:cd|dis[ck])[\s._-]*(?P<number>\d{1,2}[-.]\d{2}\D)"));
    let cd = CD.captures(&path[title.clone()]);
    if let Some(number) = cd.and_then(|cd| cd.name("number")) {
        title.start += number.start();
    }
    // `Disc 1 - 03 - Low Tide`
    if let Some((first, rest)) = divide(path, &title)
        && let Some(disc) = disc_in(&path[first.clone()])
    {
        if reading.get(Property::Disc).is_none() {
            reading.add(Property::Disc, first, disc, "it is in front of the track");
        }
        title = rest;
    }
    // The side and place of a song on a record: `A1 - Low Tide`, `A1. Low Tide`, `A1 Low Tide`
    static SIDE: LazyLock<Regex> =
        LazyLock::new(|| regex(r"^(?:[A-H]0?[1-9]\s*[-–.)]+\s*|[A-D][1-9]\s+)(?P<rest>\w)"));
    if let Some(side) = SIDE.captures(&path[title.clone()])
        && let (Some(all), Some(rest)) = (side.get(0), side.name("rest"))
        && (album.title.is_some() || all.as_str().contains(['-', '–', '.', ')']))
    {
        title.start += rest.start();
    }
    read_date(path, &mut title, reading);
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
    // `Harbor Lights feat. Mara Quill`
    let has_guest = |own: &Range<usize>| {
        static GUEST: LazyLock<Regex> =
            LazyLock::new(|| regex(r"^\s*(?:[,;&+]|(?:and|feat|featuring|ft|vs|with|x)\b)"));
        let own = value(&path[own.clone()]).to_lowercase();
        let artist = album.artist.as_ref().map(|artist| artist.to_lowercase());
        artist.is_some_and(|artist| {
            own.strip_prefix(&artist)
                .is_some_and(|own| GUEST.is_match(own))
        })
    };
    // `03 - Song - Part` in an artist's folder is all title. If nobody has said who the artist
    // is, or without a number, he is in front.
    let has_artist = album.artist.is_some() && !album.is_by_many;
    let is_whole = |(first, second): &(Range<usize>, Range<usize>)| {
        let text = &path[second.clone()];
        let is_said = has_number || says_artist || VERSION.is_match(text);
        MOVEMENT.is_match(text)
            || is_only_version(second)
            || PART.is_match(&path[first.clone()])
            || has_artist && is_said && !has_guest(first)
    };
    if let Some((first, second)) = divide(path, &title).filter(|parts| !is_whole(parts)) {
        let mut found = reading.found.iter_mut();
        if let Some(found) = found.find(|found| found.property == Property::Artist) {
            found.property = Property::AlbumArtist;
        }
        let own = value(&path[first.clone()]);
        reading.add(
            Property::Artist,
            first,
            own,
            "it is in front of the song's title",
        );
        // `Mara Quill - Harbor Hits - 03 - Low Tide`
        title = behind_album(&second).filter(is_song).unwrap_or(second);
        read_date(path, &mut title, reading);
        // `Harbor Lights - 03 - Low Tide`, but not `Harbor Lights - 22`
        if !has_number && !is_all(&title) {
            read_number(path, &mut title, false, reading);
        }
    }
    // `Low Tide (1963) [320]`, `Low Tide (Official Video)`
    while let Some((start, inner)) = last_bracket(path, &title) {
        let text = &path[inner.clone()];
        if text.len() == 4 && !year::find_matches(text).is_empty() {
            if reading.get(Property::Year).is_none() {
                reading.add(Property::Year, inner, text, "it is behind the song");
            }
        } else if !FORMAT.is_match(text) && !UPLOAD.is_match(text) && !is_site_address(text) {
            break;
        }
        // In `S.O.S. (1999)` the space separates the year. In `Low.Tide.(1999)` the dot does.
        title.end = start;
        if let Some(rest) = path[start..].strip_prefix('.')
            && rest.starts_with(|c: char| c.is_whitespace() || c == '_')
        {
            title.end += 1;
        }
    }
    let text = value(&path[title.clone()]);
    reading.add(Property::Title, title, text, "it is what is left");
}

/// Take a day from the start of a name: `2017-05-12 - Low Tide`.
fn read_date(path: &str, name: &mut Range<usize>, reading: &mut Reading) {
    let text = &path[name.clone()];
    let dates = date::find_matches(text);
    let Some(date) = dates.into_iter().find(|date| date.start == 0) else {
        return;
    };
    let rest = text[date.end..].trim_start_matches([' ', '-', '–', '—', '_', '.']);
    if rest.is_empty() {
        return;
    }
    if reading.get(Property::Date).is_none() {
        let day = name.start..name.start + date.end;
        reading.add(
            Property::Date,
            day,
            date.value,
            "it is in front of the song",
        );
    }
    name.start = name.end - rest.len();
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
    // `1, 2, 3` is the title. A comma between two numbers is not the end of a track.
    // `01, Low Tide` still is a track, because a name follows the comma.
    if number.mark.contains(',')
        && path[start + number.text.end..name.end].starts_with(|c: char| c.is_ascii_digit())
    {
        return false;
    }
    // In `22 (Live) [Lyrics]` the number is the title. Leave the brackets for
    // read_song to decide which ones belong to it. In `12 (Intro)` it is the track,
    // because a song can be called "Intro", or "Long Live".
    if word == 0 && number.has_name && !number.is_set_off() && !number.digits.starts_with('0') {
        let mut bare = name.clone();
        let mut first = "";
        while let Some((end, inner)) = last_bracket(path, &bare) {
            bare.end = end;
            first = &path[inner];
        }
        let is_version = VERSION.is_match(first) && ONLY_VERSION.is_match(first);
        let is_label = is_version || UPLOAD.is_match(first) || is_site_address(first);
        if is_label && &path[bare] == number.digits {
            return false;
        }
    }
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
pub(super) fn value(text: &str) -> String {
    let text = text.trim_matches(['-', '–', '—', '_', ' ']);
    let text = text.trim_end_matches(',');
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
                "Harbor Lights - Songs for the Harbor (1987)/03 - Low Tide.flac",
                "Harbor Lights | Songs for the Harbor | 1987 | - | 3 | Low Tide",
            ),
            (
                "Night Ferry - Music from the Motion Picture/03 - Mara Quill - Low Tide.flac",
                "Mara Quill | Night Ferry - Music from the Motion Picture | - | - | 3 | Low Tide",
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
    fn the_folder_above_an_album_can_be_its_artist_or_a_store() {
        for (path, expected) in [
            // A store: its name says so, or the album's folder or the file names the artist.
            (
                "complete/Harbor Lights - Night Ferry (2017)/03 - Low Tide.flac",
                "Harbor Lights | Night Ferry | 2017 | - | 3 | Low Tide",
            ),
            (
                "Music/2017/Harbor Lights - Night Ferry/03 - Low Tide.flac",
                "Harbor Lights | Night Ferry | - | - | 3 | Low Tide",
            ),
            (
                "Backup/Harbor Lights - Night Ferry [FLAC]/03 - Low Tide.flac",
                "Harbor Lights | Night Ferry | - | - | 3 | Low Tide",
            ),
            (
                "Backup/Harbor Lights - 2017 - Night Ferry/03 - Low Tide.flac",
                "Harbor Lights | Night Ferry | 2017 | - | 3 | Low Tide",
            ),
            (
                "Backup/Harbor Lights - Night Ferry/Harbor Lights - Night Ferry - 03 Low Tide.flac",
                "Harbor Lights | Night Ferry | - | - | 3 | Low Tide",
            ),
            (
                "Backup/Night Ferry - Original Soundtrack [FLAC]/03 - Mara Quill - Low Tide.flac",
                "Mara Quill | Night Ferry - Original Soundtrack | - | - | 3 | Low Tide",
            ),
            (
                "/data/usenet/complete/Harbor Lights - Night Ferry (2017)/03 - Low Tide.flac",
                "Harbor Lights | Night Ferry | 2017 | - | 3 | Low Tide",
            ),
            (
                "Backup/VA - Harbor Hits/03 - Mara Quill - Low Tide.flac",
                "Mara Quill | Harbor Hits | - | - | 3 | Low Tide",
            ),
            (
                "Backup/Harbor Lights - Night Ferry/03 Harbor Lights - Low Tide.flac",
                "Harbor Lights | Night Ferry | - | - | 3 | Low Tide",
            ),
            (
                "2017/Harbor Lights - Night Ferry Deluxe Edition/03 - Low Tide.flac",
                "Harbor Lights | Night Ferry Deluxe Edition | - | - | 3 | Low Tide",
            ),
            // The artist's: the album's title has a dash itself.
            (
                "Harbor Lights/Night Ferry - EP [FLAC]/03 - Low Tide.flac",
                "Harbor Lights | Night Ferry - EP | - | - | 3 | Low Tide",
            ),
            (
                "Harbor Lights/Night Ferry - Live [FLAC]/03 - Low Tide.flac",
                "Harbor Lights | Night Ferry - Live | - | - | 3 | Low Tide",
            ),
            (
                "Various Artists/Harbor Hits - Fog [FLAC]/03 - Mara Quill - Low Tide.flac",
                "Mara Quill | Harbor Hits - Fog | - | - | 3 | Low Tide",
            ),
            (
                "Harbor Lights - Discography/2017 - Night Ferry - Fog [FLAC]/03 - Low Tide.flac",
                "Harbor Lights | Night Ferry - Fog | 2017 | - | 3 | Low Tide",
            ),
            (
                "Harbor Lights/Night Ferry - Deluxe Edition [FLAC]/03 - Low Tide.flac",
                "Harbor Lights | Night Ferry - Deluxe Edition | - | - | 3 | Low Tide",
            ),
            (
                "Harbor Lights/Night Ferry - Live at the Harbor/03 - Night Ferry - Live.flac",
                "Harbor Lights | Night Ferry - Live at the Harbor | - | - | 3 | Night Ferry - Live",
            ),
            (
                "Harbor Lights/Night Ferry - Fog (2017)/03 - Night Ferry.flac",
                "Harbor Lights | Night Ferry - Fog | 2017 | - | 3 | Night Ferry",
            ),
            (
                "Harbor Lights/Night Ferry - Fog [FLAC]/Harbor Lights - 03 - Low Tide.flac",
                "Harbor Lights | Night Ferry - Fog | - | - | 3 | Low Tide",
            ),
            (
                "50 Harbors/Night Ferry - Fog/50 Harbors - Night Ferry - Fog - 03 - Low Tide.flac",
                "50 Harbors | Night Ferry - Fog | - | - | 3 | Low Tide",
            ),
            (
                "Harbor Lights/Low Tide - Harbor Lights/03 Low Tide - Fog.flac",
                "Harbor Lights | Low Tide - Harbor Lights | - | - | 3 | Low Tide - Fog",
            ),
        ] {
            assert_eq!(song(path), expected, "{path}");
        }
        let is_guess = |path: &str| read(path, &tags_of(path)).is_guess;
        assert!(is_guess(
            "Backup/Harbor Lights - Night Ferry/03 - Low Tide.flac"
        ));
        assert!(!is_guess(
            "2017/Harbor Lights - Night Ferry/03 - Low Tide.flac"
        ));
        assert!(!is_guess(
            "Harbor Lights/Night Ferry - EP/03 - Low Tide.flac"
        ));
    }

    #[test]
    fn folders_can_hold_all_that_somebody_made() {
        for (path, expected) in [
            (
                "Harbor Lights - Discography (1987-2017)/Harbor Lights - 1987 - Night Ferry/03 - Low Tide.mp3",
                "Harbor Lights | Night Ferry | 1987 | - | 3 | Low Tide",
            ),
            (
                "Harbor Lights - Discography/Harbor Lights - Night Ferry (1987)/03 - Low Tide.mp3",
                "Harbor Lights | Night Ferry | 1987 | - | 3 | Low Tide",
            ),
            (
                "Harbor Lights (1987-2017) [FLAC]/Singles & EPs/1987 - Night Ferry/03 - Low Tide.flac",
                "Harbor Lights | Night Ferry | 1987 | - | 3 | Low Tide",
            ),
            (
                "Harbor Lights (Discography)/Night Ferry (1987)/03 - Low Tide.mp3",
                "Harbor Lights | Night Ferry | 1987 | - | 3 | Low Tide",
            ),
            (
                "Harbor Lights - The Complete Albums (2012)/05 - Night Ferry (1987)/03 - Low Tide.flac",
                "Harbor Lights | Night Ferry | 1987 | - | 3 | Low Tide",
            ),
            (
                "Harbor Lights/01 - 1987 - Night Ferry [FLAC]/03 - Low Tide.mp3",
                "Harbor Lights | Night Ferry | 1987 | - | 3 | Low Tide",
            ),
            (
                "Harbor Lights/Vol. 2 - Night Ferry [FLAC]/03 - Low Tide.mp3",
                "Harbor Lights | Vol. 2 - Night Ferry | - | - | 3 | Low Tide",
            ),
            (
                "Harbor Lights - Discography/01. Studio Albums/1987 - Night Ferry/03 - Low Tide.mp3",
                "Harbor Lights | Night Ferry | 1987 | - | 3 | Low Tide",
            ),
            (
                "Harbor Lights/2017/Night Ferry/03 - Low Tide.mp3",
                "Harbor Lights | Night Ferry | - | - | 3 | Low Tide",
            ),
            (
                "Various Artists/VA - Harbor Hits (2017)/03 - Mara Quill - Low Tide.mp3",
                "Mara Quill | Harbor Hits | 2017 | - | 3 | Low Tide",
            ),
            (
                "Vários Artistas/Harbor Hits/03 - Mara Quill - Low Tide.mp3",
                "Mara Quill | Harbor Hits | - | - | 3 | Low Tide",
            ),
            (
                "Various Artists/Mara Quill - Low Tide.mp3",
                "Mara Quill | - | - | - | - | Low Tide",
            ),
            (
                "Harbor Lights/Harbor Box/CD05 - Night Ferry/03 - Low Tide.flac",
                "Harbor Lights | Harbor Box | - | 5 | 3 | Low Tide",
            ),
            (
                "MyMusic/1717/Night Ferry/03 - Low Tide.flac",
                "1717 | Night Ferry | - | - | 3 | Low Tide",
            ),
            (
                r"C:\Users\Mara\Harbor Lights - Low Tide.mp3",
                "Harbor Lights | - | - | - | - | Low Tide",
            ),
            (
                "Harbor Lights/Night Ferry, Disc 2/03 - Low Tide.flac",
                "Harbor Lights | Night Ferry | - | 2 | 3 | Low Tide",
            ),
            (
                "/home/mara/Harbor Lights - Low Tide.mp3",
                "Harbor Lights | - | - | - | - | Low Tide",
            ),
            (
                "Harbor Lights/Home/03 - Low Tide.mp3",
                "Harbor Lights | Home | - | - | 3 | Low Tide",
            ),
        ] {
            assert_eq!(song(path), expected, "{path}");
        }
    }

    #[test]
    fn other_things_can_stand_in_front_of_a_song() {
        for (path, expected) in [
            (
                "Harbor Lights/Night Ferry/Disc 2 - 03 - Low Tide.flac",
                "Harbor Lights | Night Ferry | - | 2 | 3 | Low Tide",
            ),
            (
                "Harbor Lights/Night Ferry/A1 Low Tide.flac",
                "Harbor Lights | Night Ferry | - | - | - | Low Tide",
            ),
            (
                "Harbor Lights/Night Ferry/CD2-03 - Low Tide.flac",
                "Harbor Lights | Night Ferry | - | 2 | 3 | Low Tide",
            ),
            (
                "Harbor Lights/Night Ferry/A01 - Low Tide.flac",
                "Harbor Lights | Night Ferry | - | - | - | Low Tide",
            ),
            ("D12 - Low Tide.mp3", "D12 | - | - | - | - | Low Tide"),
            (
                "VA/Harbor Hits/03 - Party - Low Tide.mp3",
                "Party | Harbor Hits | - | - | 3 | Low Tide",
            ),
            (
                "Harbor Lights/Night Ferry/F1 Race.flac",
                "Harbor Lights | Night Ferry | - | - | - | F1 Race",
            ),
            ("#12 - Low Tide.mp3", "- | - | - | - | - | #12 - Low Tide"),
            (
                "VA/Harbor Hits/B2. Mara Quill - Low Tide.flac",
                "Mara Quill | Harbor Hits | - | - | - | Low Tide",
            ),
            (
                "Harbor Lights/Night Ferry/03 - Harbor Lights feat. Mara Quill - Low Tide.mp3",
                "Harbor Lights feat. Mara Quill | Night Ferry | - | - | 3 | Low Tide",
            ),
            (
                "Mara Quill/Night Ferry/Chapter 3 - Low Tide.mp3",
                "Mara Quill | Night Ferry | - | - | - | Chapter 3 - Low Tide",
            ),
            (
                "Harbor Lights/Night Ferry/2017-05-12 - 03 - Low Tide.mp3",
                "Harbor Lights | Night Ferry | - | - | 3 | Low Tide",
            ),
            (
                "Harbor Lights/Night Ferry/03 - Low Tide (in 1999).mp3",
                "Harbor Lights | Night Ferry | - | - | 3 | Low Tide (in 1999)",
            ),
            (
                "Harbor Lights/Night Ferry (2017)/03 - Low Tide (1999).mp3",
                "Harbor Lights | Night Ferry | 2017 | - | 3 | Low Tide",
            ),
            (
                "Harbor Lights/Night Ferry/Low Tide.rm.mp3",
                "Harbor Lights | Night Ferry | - | - | - | Low Tide.rm",
            ),
        ] {
            assert_eq!(song(path), expected, "{path}");
        }
        let path = "Harbor Talk/2017-05-12 - Low Tide.mp3";
        let reading = read(path, &tags_of(path));
        assert_eq!(reading.get(Property::Date).unwrap().value, "2017-05-12");
        assert_eq!(song(path), "- | Harbor Talk | - | - | - | Low Tide");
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
                "Night Ferry | 1999 | -",
            ),
            ("Night Ferry (2017-05-12)", "Night Ferry | 2017 | -"),
            (
                "Night Ferry (2017) - Deluxe Edition",
                "Night Ferry | 2017 | Deluxe Edition",
            ),
            (
                "Night Ferry (2011 Remaster) [CD FLAC]",
                "Night Ferry | 2011 | Remaster",
            ),
            (
                "Night Ferry (1987) Japanese Edition",
                "Night Ferry | 1987 | Japanese Edition",
            ),
            (
                "Harbor Lights - 2017 - Night Ferry Remastered",
                "Night Ferry Remastered | 2017 | -",
            ),
            (
                "Night Ferry - 2017 - Live",
                "Night Ferry - 2017 - Live | 2017 | -",
            ),
            ("Night Ferry (2017) (Live)", "Night Ferry | 2017 | Live"),
            ("Night Ferry (2017) FLAC", "Night Ferry | 2017 | -"),
            ("Night Ferry [FLAC 5.1]", "Night Ferry | - | -"),
            ("Night Ferry (7.1ch)", "Night Ferry | - | -"),
            ("Night Ferry [24bit 96kHz]", "Night Ferry | - | -"),
            (
                "(2016) Night Ferry [16Bit-44.1kHz]",
                "Night Ferry | 2016 | -",
            ),
            ("7.0", "7.0 | - | -"),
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
    fn a_dot_in_the_title_survives_a_trailing_tag() {
        for (name, title, year) in [
            ("S.O.S.", "S.O.S.", "-"),
            ("S.O.S. (1999)", "S.O.S.", "1999"),
            ("S.O.S. [320]", "S.O.S.", "-"),
            ("S.O.S. (Official Video)", "S.O.S.", "-"),
            ("Low Tide Jr. (1999)", "Low Tide Jr.", "1999"),
            ("Low Tide Jr. (1999) [320]", "Low Tide Jr.", "1999"),
            ("Low Tide (1999)", "Low Tide", "1999"),
            ("Low_Tide_(1999)", "Low Tide", "1999"),
            ("Low_Tide_Jr._(1999)", "Low Tide Jr.", "1999"),
            ("Low Tide.(1999)", "Low Tide", "1999"),
            ("Low.Tide.(1999)", "Low Tide", "1999"),
        ] {
            let path = format!("Harbor Lights - {name}.mp3");
            let wanted = format!("Harbor Lights | - | {year} | - | - | {title}");
            assert_eq!(song(&path), wanted, "{path}");
        }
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
    fn a_number_before_only_labels_is_the_title() {
        for (path, track, title) in [
            ("Harbor Lights/22 (Official Video).mp3", "-", "22"),
            ("Harbor Lights/22 (Live).mp3", "-", "22 (Live)"),
            ("Harbor Lights/22 (Live) [Lyrics].mp3", "-", "22 (Live)"),
            (
                "Harbor Lights/Harbor Lights - 22 (Official Video).mp3",
                "-",
                "22",
            ),
            ("Harbor Lights - 22 (Official Video).mp3", "-", "22"),
            (
                "Harbor Lights/Night Ferry (2017)/03 - 22 (Lyrics).mp3",
                "3",
                "22",
            ),
            ("Harbor Lights/03 - Low Tide.mp3", "3", "Low Tide"),
            ("Harbor Lights/03 - (Intro).mp3", "3", "(Intro)"),
            ("Harbor Lights/12 (Intro).mp3", "12", "(Intro)"),
            ("Harbor Lights/12 (Long Live).mp3", "12", "(Long Live)"),
            (
                "Harbor Lights/Night Ferry (2017)/12 [Intro] [Live].mp3",
                "12",
                "[Intro] [Live]",
            ),
            (
                "Harbor Lights/03 (Live) Low Tide.mp3",
                "3",
                "(Live) Low Tide",
            ),
        ] {
            let reading = read(path, &tags_of(path));
            let value = |property| reading.get(property).map_or("-", |found| &*found.value);
            assert_eq!(
                (value(Property::Track), value(Property::Title)),
                (track, title),
                "{path}"
            );
        }
    }

    #[test]
    fn what_an_upload_is_belongs_to_no_song() {
        for (name, wanted) in [
            ("Low Tide (Official Video)", "Low Tide"),
            ("Low Tide [Official Music Video] [HD]", "Low Tide"),
            ("Low Tide (Official Lyric Video)", "Low Tide"),
            ("Low Tide (Official Audio) [dQw4w9WgXcQ]", "Low Tide"),
            ("Low Tide (Clip Officiel)", "Low Tide"),
            ("Low Tide (Vídeo Oficial)", "Low Tide"),
            ("Low_Tide_(Official_Video)", "Low Tide"),
            ("Low Tide (With Lyrics)", "Low Tide"),
            ("1973 (Official Video)", "1973"),
            ("22 (Official Video)", "22"),
            // which recording it is, and who sings
            ("Low Tide (Live) (Official Video)", "Low Tide (Live)"),
            (
                "Low Tide (feat. Mara Quill) [Lyrics]",
                "Low Tide (feat. Mara Quill)",
            ),
            ("Low Tide (Official Remix)", "Low Tide (Official Remix)"),
            ("Low Tide (Live Video)", "Low Tide (Live Video)"),
            ("Low Tide (HD Remaster)", "Low Tide (HD Remaster)"),
            ("Low Tide (Video Mix)", "Low Tide (Video Mix)"),
            ("Low Tide (Alternate Lyrics)", "Low Tide (Alternate Lyrics)"),
            // a title of its own
            ("Low Tide Video", "Low Tide Video"),
            ("(Lyrics)", "(Lyrics)"),
        ] {
            let path = format!("Harbor Lights - {name}.m4a");
            let wanted = format!("Harbor Lights | - | - | - | - | {wanted}");
            assert_eq!(song(&path), wanted, "{path}");
        }
        assert_eq!(
            song("Harbor Lights/Night Ferry (2017)/03 - Low Tide (1963) (Official Audio).mp3"),
            "Harbor Lights | Night Ferry | 2017 | - | 3 | Low Tide"
        );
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
            ("Night.Ferry.DivX5.MP3", vec![]),
            ("Night.Ferry.R5.MP3", vec![]),
            (
                "Night Ferry (2017) 720p BluRay.mp3",
                vec![("720p", ScreenSize), ("BluRay", Source)],
            ),
            // An episode's mark, a season's folder, a film's id
            ("Harbor Lights/Night Ferry/Dark Harbor S01E05.mp3", vec![]),
            ("Dark Harbor/Season 1/05.mp3", vec![("Season 1", Season)]),
            ("Dark Harbor S01/05.mp3", vec![("S01", Season)]),
            (
                "Dark Harbor/Dark Harbor Season 1/05.mp3",
                vec![("Season 1", Season)],
            ),
            (
                "Dark Harbor/Season 1 [1080p]/05.mp3",
                vec![("Season 1", Season), ("1080p", ScreenSize)],
            ),
            ("Podcasts/Harbor Talk/112 - Low Tide.mp3", vec![]),
            (
                "Podcasts/Harbor Talk/Harbor Talk - 226 - Low Tide.mp3",
                vec![("226", Episode)],
            ),
            ("Harbor Talk/Episode 12 - Low Tide.mp3", vec![]),
            ("Harbor Talk - Ep. 12.mp3", vec![]),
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
            ("Harbor Lights/Night Ferry/05 - Episode 12.mp3", vec![]),
            ("Podcasts/Harbor Talk/Low Tide.mp3", vec![]),
            (
                "Mara Quill/Dark Harbor Season 2/05 - Low Tide.mp3",
                vec![("Season 2", Season)],
            ),
            ("Harbor Lights/Night Ferry/EP 2 - Low Tide.mp3", vec![]),
            ("Low Tide.DVD Live.mp3", vec![("DVD", Source)]),
            (
                "03.Low.Tide.Live.DVD.mp3",
                vec![("03", Episode), ("DVD", Source)],
            ),
            ("05.Web.mp3", vec![("05", Episode), ("Web", Source)]),
            (
                "Show/Season 1 Soundtrack/05 - Low Tide.mp3",
                vec![("Season 1", Season)],
            ),
        ] {
            assert!(is_song(path, &tags), "{path}");
        }
    }
}
