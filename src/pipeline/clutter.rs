//! What people add to the title of a video: `Official Trailer`, `Full Movie HD`, `| Drama`.
//!
//! It falls away before the name is read, so what is left is read like any other name. That
//! only happens to names of videos: those with a video's id or with a phrase such as
//! `Official Trailer`.
//!
//! ## Why this lives in Rust (not `src/rules/`)
//!
//! Which words are clutter depends on what stands around them: `Drama` is part of a title
//! unless it is behind a bar or beside `Full Movie`.

use std::ops::Range;
use std::sync::LazyLock;

use log::debug;
use regex::Regex;

use crate::matcher::span::{MatchSpan, Property};
use crate::properties::episodes::letters;
use crate::properties::extras::is_in_folder_of_extras;
use crate::properties::subtitle_language::language_ending;

type Span = Range<usize>;

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("the patterns of clutter are valid")
}

/// `Low Tide [dQw4w9WgXcQ]`, `Low Tide-dQw4w9WgXcQ`, as yt-dlp and youtube-dl name files.
static VIDEO_ID: LazyLock<Regex> =
    LazyLock::new(|| regex(r"(?:(?:^|\s+)\[(?P<id>[\w-]{11})\]|\s*-(?P<behind_dash>[\w-]{11}))$"));
/// Tags that are as long as an id: `[WEBDL-2160p]`, `[HD_1280x720]`, `-DVDRip-XviD`.
static NO_ID: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"(?i)rip|web|blu-?ray|dvd|hdtv|\d{3,4}[pi]|\d{3,4}x\d{3,4}|[xh]\.?26[45]|xvid|divx|hevc|flac|aac|kbps|s\d\de\d|sub|hdtc|hdcam|remux|bd\d\d|truehd|ac3|dts|\d\dbit|dolby",
    )
});
/// The pieces of an id: `d Qw 4 w 9 Wg Xc Q`. `HarborTeam1` has three.
static PIECE: LazyLock<Regex> = LazyLock::new(|| regex(r"[A-Z][a-z]+|[A-Z]+|[a-z]+|[0-9]+"));
/// `Night.Ferry.2017.` has no spaces, so what is behind the year are tags.
static RELEASE: LazyLock<Regex> =
    LazyLock::new(|| regex(r"^[^\s.]+(?:\.[^\s.]+)*\.(?:19|20)\d\d\."));
/// Words that say what a video is. How often they are beside a title, and how often in one of
/// 80,201 titles: `official trailer` 114, `full movie` 77, `full episode` 22, all nearly never.
static PHRASE: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"(?ix)\b(?:(?:official|teaser)\s(?:teaser|trailer)|trailer\s(?:official|oficial|ufficiale|hd|deutsch|german)
        |full\s(?:hd\s)?(?:movie|film|episode|documentary)|full[\s-]length|(?:short|feature)\sfilm
        |film\scomplet[oa]?|pel[ií]cula\scompleta|ganzer\sfilm|bande[\s-]annonce|(?:offizieller|resmi)\s(?:trailer|fragman)
        |t[üu]rk\sfilmi|tek\sparça|(?:movie|official|exclusive)\sclip|смотреть\sонлайн|художественный\sфильм|tv\sseries|good\squality)\b",
    )
});
/// Phrases that are words of titles, too, so that they need a video's id: `A Short Film About Harbors`, `Good Quality Fish`.
static WEAK: LazyLock<Regex> = LazyLock::new(|| {
    regex(r"(?i)^(?:full[\s-]length|(?:short|feature)\sfilm|tv\sseries|good\squality)$")
});
const BAR: &str = r"\s*[|｜]+\s*|\s+[/⧸]{2,}\s+|\s*[•●·■►➤❖★☆]+\s*";
/// Where a part of a video's title ends: at a bar, a dash or brackets.
static CUT: LazyLock<Regex> =
    LazyLock::new(|| regex(&format!(r"{BAR}|\s+[-–—]+\s+|\s*[()\[\]{{}}【】（）]\s*")));
/// A full stop behind a word, not behind `Mr` or `No`.
static STOP: LazyLock<Regex> = LazyLock::new(|| regex(r"[\w-]{4,}[!?]?(?P<cut>[.!]\s+)"));
static QUOTES: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r#"["“＂«](?P<a>[^"“”＂«»]+)["”＂»]|「(?P<b>[^」]+)」|『(?P<c>[^』]+)』|《(?P<d>[^》]+)》"#,
    )
});
/// `S2 E4`, `Episode 3`, `Folge 3`, `第3集`
static EPISODE: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"(?ix)\bs\d{1,4}[\s,.:_]*(?:e|ep)[\s.]*\d{1,4}(?:-?e?\d{1,4})*(?:v\d)?\b|\s-\s\d{2,3}(?:v\d)?\b|\b\d{1,2}x\d{1,3}\b|\bs\d{1,2}\b|\b(?:season|staffel|saison|temporada|сезон)\s*\d+
        |\b(?:episode|épisode|episodio|folge|bölüm|серия|ep|e|odc)[\s.]*\d{1,4}\b|\b\d{1,3}\s*(?:серия|сезон)|第\s*\d+\s*[集季话話]",
    )
});
static FULL_EPISODE: LazyLock<Regex> = LazyLock::new(|| regex(r"(?i)\bfull\sepisode\b"));
static YEAR: LazyLock<Regex> = LazyLock::new(|| regex(r"\b(?:19[1-9]\d|20[0-3]\d)\b"));
static BARS: LazyLock<Regex> = LazyLock::new(|| regex(BAR));
static EMPTY: LazyLock<Regex> =
    LazyLock::new(|| regex(r"[(\[{【（][\s.–—-]*[)\]}】）]|(?:\s[-–—]+|[-–—]\s)[\s.–—-]*$"));

/// `Night Ferry (2017) - Official Trailer 2`, `Night Ferry (2017) - Season 2 - Trailer` is read as it is.
static NAMED_TRAILER: LazyLock<Regex> = LazyLock::new(|| {
    regex(r"(?i)[(\[ ](?:19|20)\d\d[)\]]?[\s-]+[\w\s-]*\btrailer[\s#\d]*(?:[(\[].*)?$")
});
static TRAILER: LazyLock<Regex> = LazyLock::new(|| {
    regex(r"(?i)\b(?:kino)?trailer\b|\bteaser\b|\bfragman\b|\bbande[\s-]annonce\b|трейлер|予告編")
});
static CLIP: LazyLock<Regex> =
    LazyLock::new(|| regex(r"(?i)\b(?:movie|official|exclusive)\sclip\b"));
/// Parts of the name of a video that say which extra it is, and the ending of such a file.
const EXTRAS: &[(&str, &str)] = &[
    ("behind the scenes", "-behindthescenes"),
    ("deleted scene", "-deletedscene"),
    ("deleted scenes", "-deletedscene"),
    ("featurette", "-featurette"),
];
/// `-short`, as Plex and Jellyfin name extras.
static LIBRARY_ENDING: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"\S-(?:trailer|behindthescenes|deleted|deletedscenes?|featurette|interview|scene|short|clip|extra|other|sample)$",
    )
});
/// `Full Movie 1080p-GRP`, `Full Movie (2017)-GRP`
static GROUP: LazyLock<Regex> = LazyLock::new(|| regex(r"\S-\w+$"));
/// `The Full Movie (2017)` has nothing else for a title.
static ONLY_PHRASE: LazyLock<Regex> = LazyLock::new(|| {
    regex(r"(?i)^(?:the|an?)\s+(?:full|official|teaser|movie|exclusive)\s\w+\s*(?:[(\[]|$)")
});
/// What only the names of releases and libraries have.
const LIBRARY: &[Property] = &[
    Property::VideoCodec,
    Property::Source,
    Property::Crc,
    Property::Cd,
    Property::Disc,
    Property::Part,
    Property::ImdbId,
    Property::TmdbId,
    Property::TvdbId,
    Property::StreamingService,
    Property::AbsoluteEpisode,
];
const TAGS: &[Property] = &[
    Property::ScreenSize,
    Property::ColorDepth,
    Property::AudioCodec,
    Property::AudioChannels,
    Property::Other,
    Property::Season,
    Property::Episode,
];
const SOUND: &[&str] = &[
    "aac", "aiff", "ape", "flac", "m4a", "mp3", "ogg", "opus", "wav", "wma", "wv",
];
/// How many of the files beside a video are asked for the show's title.
const MAX_BESIDE: usize = 24;

/// Where a video's id is at the end of a name.
fn video_id(name: &str) -> Option<Span> {
    let cap = VIDEO_ID.captures(name)?;
    let all = cap.get(0)?.range();
    let id = cap.name("id").or(cap.name("behind_dash"))?.as_str();
    let has = |test: fn(&char) -> bool| id.chars().any(|c| test(&c));
    let before = &name[..all.start];
    // Behind a dash it is more often a release group.
    let is_likely = cap.name("id").is_some()
        || before.contains(' ')
            && !NO_ID.is_match(before)
            && has(char::is_ascii_digit)
            && has(char::is_ascii_uppercase)
            && has(char::is_ascii_lowercase);
    let pieces = PIECE.find_iter(id).count();
    let is_video = !NO_ID.is_match(before)
        && [&PHRASE, &TRAILER, &BARS]
            .iter()
            .any(|sign| sign.is_match(before));
    let is_mixed = pieces >= 5 || pieces >= 3 && is_video;
    (is_likely && is_mixed && !NO_ID.is_match(id)).then_some(all)
}

/// Words that say what a video is. Hardly any title ends with them.
#[rustfmt::skip]
const CLEAR: &[&str] = &[
    "4k", "8k", "hd", "hq", "uhd", "fullhd", "videoclip", "official", "offical", "officiel", "officielle",
    "offizieller", "offizielles", "oficial", "ufficiale", "resmi", "trailer", "teaser", "kinotrailer", "fragman", 
    "premiere", "colorized", "legendado", "subtitled", "subtitles", "complet", "completa", "completo", "documental", "filmi", 
    "онлайн", "реж", "режиссер", "ролях",
    "смотреть", "трейлер", "予告編",
];
/// Words that say so only beside a clearer one: `Comedy Movie HD`.
#[rustfmt::skip]
const BESIDE: &[&str] = &[
    "audio", "clip", "video",
    "action", "adventure", "and", "animated", "animation", "biography", "by", "cartoon", "chinese", "classic",
    "clean", "color", "comedy", "con", "crime", "de", "deutsch", "digital", "documentary", "drama", "edition", "eng",
    "english", "episode", "episodes", "español", "exclusive", "family", "feature", "fi", "film", "films", "français",
    "free", "french", "from", "full", "german", "good", "greek", "high", "hindi", "horror", "in", "italian",
    "italiano", "japanese", "korean", "latin", "length", "malayalam", "movie", "movies", "music", "musical",
    "mystery", "new", "of", "omu", "on", "online", "only", "original", "originale", "picture", "punjabi", "quality",
    "remastered", "retail", "romance", "russian", "scene", "sci", "screen", "series", "short", "song", "spanish",
    "special", "sub", "subs", "subtitle", "tamil", "telugu", "the", "thriller", "tv", "uk", "us", "version", "war",
    "western", "with", "youtube", "в", "военная", "военный", "г", "год", "детектив", "для", "драма", "и", "комедия",
    "короткометражный", "мелодрама", "мультфильм", "на", "фильм", "художественный",
];

/// Words that describe a film where a sentence or a quoted title has them beside it:
/// `Low Tide. Romantic comedy`, `Drama «Low Tide»`. Uploaders of Russian and Spanish films do that.
const DESCRIPTION: &[&str] = &[
    "военный",
    "военная",
    "детектив",
    "драма",
    "комедия",
    "короткометражный",
    "мелодрама",
    "мультфильм",
    "фильм",
    "фильмы",
    "художественный",
    "cortometraje",
];

fn is_description(text: &str) -> bool {
    // Not `Low Tide. Фильм 2. The Return`.
    !text.contains(|c: char| c.is_ascii_digit())
        && words(text).any(|(_, word)| DESCRIPTION.contains(&&*word.to_lowercase()))
}

/// The words of a text, each with its place.
fn words(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let is_word = |c: char| c.is_alphanumeric() || matches!(c, '\'' | '’');
    text.split(move |c| !is_word(c))
        .filter(|word| !word.is_empty())
        .map(move |word| (word.as_ptr() as usize - text.as_ptr() as usize, word))
}

/// The letters behind a number: "p" in `1080p`.
fn unit(word: &str) -> Option<&str> {
    let unit = word.trim_start_matches(|c: char| c.is_ascii_digit());
    (unit.len() < word.len()).then_some(unit)
}

fn is_key(word: &str) -> bool {
    CLEAR.contains(&&*word.to_lowercase()) || matches!(unit(word), Some("p" | "P" | "fps"))
}

fn is_known(word: &str) -> bool {
    is_key(word) || BESIDE.contains(&&*word.to_lowercase()) || unit(word) == Some("")
}

/// Whether a text says what the video is: it has a phrase, or a word that hardly any title ends with.
fn is_clutter(text: &str) -> bool {
    PHRASE.is_match(text) || words(text).any(|(_, word)| is_key(word))
}

/// Whether nothing in a text can be a title. In front of the title it has to start with such
/// a word, so that `Good Kids Official Trailer` keeps its title.
fn is_only_clutter(text: &str, is_first: bool) -> bool {
    let is_all = is_clutter(text) && clutter_from(text, 0).is_some_and(|at| at == 0 || !is_first);
    let is_all = is_all && {
        let rest = PHRASE.replace_all(text, " ");
        words(&rest).all(|(_, word)| is_known(word))
    };
    is_all || !text.contains(char::is_alphanumeric)
}

/// The first word at or behind the word `from` that starts clutter up to the end.
fn clutter_from(text: &str, from: usize) -> Option<usize> {
    let all: Vec<_> = words(text).collect();
    let phrases: Vec<Span> = PHRASE
        .find_iter(text)
        .map(|phrase| phrase.range())
        .collect();
    let in_phrase = |at: usize| phrases.iter().any(|phrase| phrase.contains(&at));
    let named = all
        .iter()
        .rposition(|(at, word)| !is_known(word) && !in_phrase(*at));
    let mut at = named.map_or(0, |at| at + 1).max(from);
    while !(is_key(all.get(at)?.1) || phrases.iter().any(|phrase| phrase.start == all[at].0)) {
        at += 1;
    }
    // `Full Official Trailer`, `New HD Movie`
    while at > from.max(named.map_or(0, |at| at + 1))
        && ["full", "new", "a", "the"].contains(&&*all[at - 1].1.to_lowercase())
    {
        at -= 1;
    }
    Some(at)
}

/// Where the clutter behind a title starts: `Low Tide Official Trailer HD`.
fn tail(text: &str) -> usize {
    let at = clutter_from(text, 1).and_then(|at| words(text).nth(at));
    let title = &text[..at.map_or(text.len(), |(at, _)| at)];
    // `Low Tide A Short Film`
    match words(title).last() {
        Some((at, "a" | "A" | "an" | "An")) if at > 0 && text.len() > title.len() => at,
        _ => title.len(),
    }
}

/// Where a title starts behind the clutter in front of it: `Official Trailer Low Tide`.
fn head(text: &str) -> usize {
    let phrase = PHRASE
        .find(text)
        .filter(|phrase| !text[..phrase.start()].contains(char::is_alphanumeric))
        .filter(|phrase| !WEAK.is_match(phrase.as_str()));
    let rest = phrase.map(|phrase| phrase.end()).filter(|&end| {
        words(&text[end..])
            .next()
            .is_some_and(|(_, word)| !is_known(word))
    });
    // `Full Movie: Low Tide`
    let rest = rest.map(|at| at + text[at..].find(char::is_alphanumeric).unwrap_or(0));
    rest.unwrap_or(0)
}

/// The parts of a video's name, and what each says.
struct Video<'a> {
    name: &'a str,
    parts: Vec<Span>,
    bars: Vec<usize>,
    counts_episodes: bool,
}

impl<'a> Video<'a> {
    fn new(name: &'a str) -> Self {
        let counts_episodes = EPISODE.is_match(name);
        let mut cuts: Vec<Span> = CUT.find_iter(name).map(|cut| cut.range()).collect();
        cuts.extend(EPISODE.find_iter(name).map(|cut| cut.range()));
        if counts_episodes {
            cuts.extend(
                name.match_indices(['"', '“', '”', '＂'])
                    .map(|(at, mark)| at..at + mark.len()),
            );
        }
        cuts.extend(STOP.captures_iter(name).filter_map(|stop| {
            let cut = stop.name("cut")?.range();
            let end = CUT
                .find_at(name, cut.end)
                .map_or(name.len(), |next| next.start());
            is_description(&name[cut.end..end]).then_some(cut)
        }));
        cuts.sort_by_key(|cut| cut.start);
        let mut parts = Vec::new();
        let mut at = 0;
        for cut in cuts {
            if cut.start >= at {
                parts.push(at..cut.start);
            }
            at = at.max(cut.end);
        }
        parts.push(at..name.len());
        let bars = BARS.find_iter(name).map(|bar| bar.start()).collect();
        Self {
            name,
            parts,
            bars,
            counts_episodes,
        }
    }

    /// A part without the clutter in front of it and behind it.
    fn title_in(&self, part: &Span) -> Option<Span> {
        let text = &self.name[part.clone()];
        let start = head(text);
        let title = part.start + start..part.start + start + tail(&text[start..]);
        let is_title = !is_only_clutter(text, true)
            && !matches!(
                &*letters(&self.name[title.clone()]),
                "" | "a" | "an" | "the"
            );
        is_title.then_some(title)
    }

    /// `Low Tide | Dark Harbor`, `Night Ferry | Dark Harbor`
    fn shared(&self, beside: &[Vec<String>]) -> Option<Span> {
        // The films of one channel share its name, but it isn't their title.
        if !self.counts_episodes && !FULL_EPISODE.is_match(self.name) {
            return None;
        }
        let is_shared = |title: &Span| {
            let own = letters(&self.name[title.clone()]);
            let count = beside.iter().filter(|titles| titles.contains(&own)).count();
            own.len() > 1 && count > 0 && count * 4 >= beside.len() * 3
        };
        self.parts
            .iter()
            .filter_map(|part| self.title_in(part))
            .find(is_shared)
    }

    /// `Film "Low Tide" (2017)`, `《夜航》第3集`. In a name that counts episodes, other quotes
    /// have the episode's title.
    fn quoted(&self) -> Option<Span> {
        let cap = QUOTES.captures(self.name)?;
        let inner = ["a", "b", "c", "d"]
            .iter()
            .find_map(|group| cap.name(group))?;
        if self.counts_episodes && cap.name("a").is_some() {
            return None;
        }
        let quote = cap.get(0)?.range();
        // `"Low" Tide (2017)`
        let next = CUT
            .find_at(self.name, quote.end)
            .map_or(self.name.len(), |next| next.start());
        let mut behind = words(&self.name[quote.end..next]);
        if cap.name("a").is_some()
            && self.name[..quote.start].trim().is_empty()
            && behind.any(|(_, word)| !is_known(word))
        {
            return None;
        }
        let before = &self.name[..quote.start];
        let is_short = before.chars().filter(|c| c.is_alphanumeric()).count() < 3;
        let is_described = is_description(before) && words(before).all(|(_, word)| is_known(word));
        (is_only_clutter(before, false) || is_short || is_described).then(|| inner.range())
    }

    /// The first part that doesn't describe the video, rather one outside of brackets:
    /// `[Site] Low Tide - Official Trailer`.
    fn first(&self) -> Option<Span> {
        let title = |is_bracketed: bool| {
            let parts = self.parts.iter().filter(|part| {
                let before = self.name[..part.start].trim_end();
                before.ends_with(['(', '[', '{', '【', '（']) == is_bracketed
            });
            // `001 - Low Tide`, as a playlist counts its videos.
            let is_count = |title: &Span| {
                title.len() <= 3
                    && self.name[title.clone()].bytes().all(|b| b.is_ascii_digit())
                    && self.name[title.end..].trim_start().starts_with('-')
            };
            let mut titles: Vec<_> = parts
                .filter_map(|part| self.title_in(part))
                .filter(|title| !is_bracketed || !YEAR.is_match(&self.name[title.clone()]))
                .collect();
            let named = titles
                .iter()
                .position(|title| !is_count(title))
                .unwrap_or(0);
            (!titles.is_empty()).then(|| titles.swap_remove(named))
        };
        title(false).or_else(|| title(true))
    }

    /// Whether nothing describes the video: `Night Ferry - The Return`.
    fn is_plain(&self) -> bool {
        let mut behind = self.parts.iter().skip(1);
        self.bars.is_empty()
            && !is_clutter(self.name)
            && self.quoted().is_none()
            && !behind.any(|part| is_description(&self.name[part.clone()]))
    }

    /// The ending of an extra, if the name says outside of its title that it is one.
    fn extra(&self, title: &Span, has_id: bool) -> Option<&'static str> {
        let is_behind = |at: usize| at >= title.end || at < title.start;
        let is_trailer = |trailer: regex::Match| {
            let next = words(&self.name[trailer.end()..]).next();
            let in_phrase = PHRASE.find_iter(self.name);
            let mut in_phrase =
                in_phrase.filter(|phrase| phrase.range().contains(&trailer.start()));
            // `Trailer Park` isn't one.
            is_behind(trailer.start())
                && (in_phrase.next().is_some()
                    || next.is_none_or(|(at, word)| {
                        let at = trailer.end() + at;
                        is_known(word) || !is_behind(at) || !self.is_one_part(trailer.end(), at)
                    }))
        };
        if TRAILER.find_iter(self.name).any(is_trailer) {
            return Some(" -trailer");
        }
        if CLIP
            .find(self.name)
            .is_some_and(|clip| is_behind(clip.start()))
        {
            return Some("-movieclip");
        }
        let mut parts = self
            .parts
            .iter()
            .filter(|part| has_id && part.start >= title.end);
        parts.find_map(|part| {
            let text = self.name[part.clone()].trim().to_lowercase();
            let (_, ending) = EXTRAS.iter().find(|(name, _)| *name == text)?;
            Some(*ending)
        })
    }

    fn is_one_part(&self, start: usize, end: usize) -> bool {
        self.parts
            .iter()
            .any(|part| part.start <= start && end <= part.end)
    }

    /// The end of a title that goes on behind a dash. Only brackets and years show that it
    /// does: `Night Ferry - The Return (2017)`, but not `Night Ferry - Mara Quill - Full Movie`.
    fn end_of(&self, title: &Span) -> usize {
        if self.counts_episodes {
            return title.end;
        }
        let year = YEAR.find_iter(self.name).map(|m| m.start());
        let bracket = self.name.match_indices(['(', '[']).map(|(at, _)| at);
        let bars = self.bars.iter().copied();
        let end = year
            .chain(bracket)
            .chain(bars)
            .filter(|&at| at >= title.end)
            .min();
        let Some(end) = end else { return title.end };
        let between = &self.name[title.end..end];
        let is_title = !BARS.is_match(between)
            && !is_clutter(between)
            && !is_description(between)
            && between.trim_start().starts_with(['-', '–', '—'])
            && between.contains(char::is_alphanumeric);
        if is_title {
            title.end + between.trim_end().len()
        } else {
            title.end
        }
    }

    /// The title with the years and episodes, wherever they are, and the episode's title
    /// behind them.
    fn keep(&self, title: Span) -> String {
        let mut keep = Vec::new();
        keep.push(title.start..self.end_of(&title));
        keep.extend(YEAR.find_iter(self.name).map(|m| m.range()));
        keep.extend(EPISODE.find_iter(self.name).map(|m| m.range()));
        let episode = EPISODE.find_iter(self.name).last().map(|m| m.end());
        keep.extend(episode.and_then(|at| {
            let parts = self.parts.iter();
            let mut behind = parts.filter(|part| part.start >= at.max(title.end));
            behind.find_map(|part| self.title_in(part))
        }));
        let is_kept = |at: usize| keep.iter().any(|span| span.contains(&at));
        let is_mark = |c: char| "-–—()[]{}【】（）.".contains(c);
        let mut own = String::with_capacity(self.name.len());
        for (at, c) in self.name.char_indices() {
            if is_kept(at) || is_mark(c) {
                own.push(c);
            } else if !own.is_empty() && !own.ends_with(' ') {
                own.push(' ');
            }
        }
        // Brackets and dashes with nothing left in or behind them.
        while let Some(empty) = EMPTY.find(&own).map(|empty| empty.range()) {
            own.replace_range(empty, " ");
            own.truncate(own.trim_end().len());
        }
        own.trim().to_string()
    }
}

/// Where the title of a video is in its file's name, and where its id. Files of music have
/// titles of their own kind.
fn find(input: &str) -> Option<(Span, Option<Span>)> {
    let start = crate::filename_start(input);
    let name = &input[start..];
    let stem = match name.rsplit_once('.') {
        Some((_, extension)) if SOUND.contains(&&*extension.to_lowercase()) => return None,
        Some((stem, extension))
            if (2..=4).contains(&extension.len())
                && extension.bytes().all(|b| b.is_ascii_alphanumeric())
                // Not `Low Tide - 1.7GB`.
                && !(stem.ends_with(|c: char| c.is_ascii_digit())
                    && extension.starts_with(|c: char| c.is_ascii_digit())) =>
        {
            stem
        }
        _ => name,
    };
    // `Low Tide [dQw4w9WgXcQ].en.vtt`
    let id = [
        name,
        stem,
        &stem[..language_ending(stem).unwrap_or(stem.len())],
    ]
    .into_iter()
    .find_map(video_id);
    let end = id.as_ref().map_or(stem.len(), |id| id.start);
    Some((
        start..start + end,
        id.map(|id| start + id.start..start + id.end),
    ))
}

/// The parts of the name of a file beside a video that can be titles, as letters.
fn titles_of(input: &str) -> Vec<String> {
    let Some((span, _)) = find(input) else {
        return Vec::new();
    };
    let video = Video::new(&input[span]);
    let titles = video.parts.iter().filter_map(|part| video.title_in(part));
    titles.map(|title| letters(&video.name[title])).collect()
}

/// A video's path without what people add to its title.
pub(super) struct Cleaned {
    /// `Low Tide -trailer.mp4`, which is read as an extra.
    pub(super) path: String,
    /// `Low Tide Official Trailer HD.mp4`, which still says that the picture is HD.
    pub(super) before: String,
}

/// Whether a name without an id is that of a release or a file in a library, so that words such
/// as `Short Film` are part of it: `Night Ferry - S01E05 - The Short Film`.
fn is_from_library(name: &str, read: impl Fn(&str) -> Vec<MatchSpan>) -> bool {
    let is_sign = |m: &MatchSpan| match m.property {
        Property::Season | Property::Episode | Property::Date => !FULL_EPISODE.is_match(name),
        // `[Group] Night Ferry [1080p]`
        Property::ScreenSize => name.starts_with('['),
        property => LIBRARY.contains(&property),
    };
    // Not `Low Tide Bande-annonce`.
    let last = PHRASE
        .find_iter(name)
        .last()
        .map_or(0, |phrase| phrase.end());
    GROUP.is_match(&name[last..])
        || LIBRARY_ENDING.is_match(name)
        || ONLY_PHRASE.is_match(name)
        || name.contains('{')
        || read(name).iter().any(is_sign)
}

/// Take away what people add to the title of a video: `Low Tide Official Trailer HD`.
pub(super) fn without_clutter<'a>(
    input: &str,
    beside: impl Iterator<Item = &'a str>,
    read: impl Fn(&str) -> Vec<MatchSpan>,
) -> Option<Cleaned> {
    let (span, id) = find(input)?;
    // `[DV_HDR10_8b]` has tags, not an id.
    let is_tag = |m: &MatchSpan| {
        let id = id.as_ref();
        id.is_some_and(|id| id.start <= m.start && m.end <= id.end)
            && (TAGS.contains(&m.property) || LIBRARY.contains(&m.property))
    };
    if id.is_some() && read(input).iter().any(is_tag) {
        return None;
    }
    let name = &input[span.clone()];
    let mut phrases = PHRASE.find_iter(name);
    let is_video = phrases.any(|phrase| !WEAK.is_match(phrase.as_str()));
    if id.is_none() && (!is_video || RELEASE.is_match(name)) {
        return None;
    }
    // The name of an extra is its own: `Featurettes/Reef - A Short Film.mkv`.
    let is_named = NAMED_TRAILER.is_match(name) || is_in_folder_of_extras(input);
    if id.is_none() && (is_named || is_from_library(name, &read)) {
        return None;
    }
    let video = Video::new(name);
    let beside: Vec<_> = beside.take(MAX_BESIDE).map(titles_of).collect();
    let shared = video.shared(&beside);
    let own = if is_named || shared.is_none() && video.is_plain() {
        name.to_string()
    } else {
        let title = shared
            .or_else(|| video.quoted())
            .or_else(|| video.first())?;
        let ending = video.extra(&title, id.is_some()).unwrap_or_default();
        video.keep(title) + ending
    };
    let start = &input[..span.start];
    let mut end = id.as_ref().map_or(span.end, |id| id.end);
    // `Low Tide [dQw4w9WgXcQ].en`, a subtitle file without its extension.
    if id.is_some()
        && language_ending(&input[span.start..]) == Some(end - span.start)
        && input.len() == end + 3
        && !input.ends_with(".ts")
    {
        end = input.len();
    }
    let cleaned = Cleaned {
        path: format!("{start}{own}{}", &input[end..]),
        before: format!("{start}{name}{}", &input[end..]),
    };
    debug!("title of a video: read {input:?} as {:?}", cleaned.path);
    Some(cleaned)
}
