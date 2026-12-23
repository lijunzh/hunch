//! Regex pattern definitions for season/episode detection.

use crate::matcher::regex_utils::BoundedRegex;
use std::sync::LazyLock;

pub(super) type Regex = BoundedRegex;

// ── SxxExx patterns ──

// A version may follow the episode in all of these: `S01E02v2`, `1x02v2`,
// `E02v2`. The version itself is read elsewhere.

// Patterns with a list or range after the first episode end in an `end`
// group: one character that may follow the marker. It lets the regex try a
// shorter list, so that `S01E05-1080p` is episode 5. A `(?!…)` can't do that,
// because it is only checked once the longest match is found.

/// S01E02, S01E02E03, S01E02-E05, S01E02-05, S01E02+E03, S01.E02.E03,
/// S01E02,E05. The season may be a year: S2018E09.
pub(super) static SXXEXX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?<![a-z0-9])S(?P<season>(?:19[3-9]|20[0-3])\d|\d{1,3})[. ]?E(?:P)?(?P<ep_start>\d{1,5})(?P<ep_rest>(?:(?:[-+]E|[. ]E|, ?E|E)\d{1,5}|[-+]\d{1,4})+)?(?:v\d{1,2})?(?P<end>[^a-z0-9]|$)",
    )
});

/// S03-E01 (dash between S and E).
pub(super) static SXX_DASH_EXX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?<![a-z0-9])S(?P<season>(?:19[3-9]|20[0-3])\d|\d{1,3})[-. ]+E(?P<episode>\d{1,5})(?:v\d{1,2})?(?![a-z0-9])",
    )
});

/// S01E01-S01E21 full range.
pub(super) static SXXEXX_TO_SXXEXX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?<![a-z0-9])S(?P<s1>\d{1,3})E(?P<e1>\d{1,4})[-]S(?P<s2>\d{1,3})E(?P<e2>\d{1,4})(?![a-z0-9])",
    )
});

/// S06xE01 (x separator).
pub(super) static SXX_X_EXX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?<![a-z0-9])S(?P<season>\d{1,3})[xX]E(?P<episode>\d{1,4})(?![a-z0-9])")
});

/// S03-X01 for bonus/extras. Two digits, because `S03.x264` has a codec.
pub(super) static SXX_DASH_XXX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?<![a-z0-9])S(?P<season>\d{1,3})[-. ]+[xX](?P<episode>\d{1,2})(?![a-z0-9])")
});

/// `T02E05` (Temporada), `T02xE05`.
pub(super) static TXX_EXX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?<![a-z0-9])T(?P<season>\d{1,2})x?E(?P<episode>\d{2,3})(?![a-z0-9])")
});

/// `02E05`. Two digits for both, so that it can't be part of a checksum or id.
pub(super) static XX_EXX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?<![a-z0-9])(?P<season>\d{2})E(?P<episode>\d{2,3})(?![a-z0-9])")
});

/// `S2-05`. With as many digits for both it's a run of seasons: `S02-05`.
pub(super) static SX_DASH_XX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?<![a-z0-9])S(?P<season>\d)-(?P<episode>\d{2})(?![a-z0-9])")
});

/// `Episode #2.5`: IMDb's name for an episode without a title.
pub(super) static IMDB_EPISODE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?<![a-z])Ep(?:isode)?[\s._]*#(?P<season>\d{1,2})\.(?P<episode>\d{1,3})(?![a-z0-9])",
    )
});

// ── NxN patterns ──

/// NxN format: 1x03, 5x9, 5x44x45, 4x05-06, 4x05-x06, 2017x118.
pub(super) static NXN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?<![a-z0-9])(?P<season>(?:19[3-9]|20[0-3])\d|\d{1,2})[xX](?P<ep_start>\d{1,4})(?:(?:-[xX]?|[xX])(?P<ep2>\d{1,4}))*(?:v\d{1,2})?(?P<end>[^a-z0-9]|$)",
    )
});

// ── Standalone episode patterns ──

/// E01, Ep01, E02-03, E02-E03, E01 02 03 (space-separated zero-padded), etc.
pub(super) static EP_ONLY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?<![a-z0-9])(?:E|Ep\.?)[\s_]*#?(?P<ep_start>\d{1,5})(?P<ep_rest>(?:(?:[-+]E|[. ]E|E)\d{1,5}|[-+]\d{1,4})+)?(?:v\d{1,2})?(?P<end>[^a-z0-9]|$)",
    )
});

/// Episode 1, Episode.01.
pub(super) static EPISODE_WORD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?<![a-z])Episodes?[\s._]*(?P<episode>\d{1,4})(?:\s*[-~]\s*(?P<ep_end>\d{1,4}))?(?![a-z0-9])",
    )
});

/// `1of4`, `1 of 4`, with the word before it: `Disc 1 of 2` is no episode.
pub(super) static EPISODE_OF: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?:(?P<word>\p{Alphabetic}+)[\s._-]*)?\b(?P<episode>\d{1,3})[\s._]?of[\s._]?(?P<count>\d{1,3})(?![a-z0-9])",
    )
});

/// Versioned episode: `07v4`, `312V1`.
pub(super) static VERSIONED_EPISODE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?<![a-z0-9])(?P<episode>\d{1,4})v\d{1,2}(?![a-z0-9])"));

/// `Title #05`, only in names that start with a group.
pub(super) static NUMBER_SIGN: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"[\s_](?P<mark>#(?P<episode>\d{2,4})(?:v\d{1,2})?)(?:[\s_.\[(]|$)")
        .expect("NUMBER_SIGN regex is valid")
});

/// Season folders in British English: `Show/Series 1/`.
pub(super) static SERIES_DIR: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"(?i)[/\\]Series[\s._]*(?P<season>\d{1,2})[/\\]")
        .expect("SERIES_DIR regex is valid")
});

/// Leading episode number: `01 - Ep Name`, `003. Show Name`.
pub(super) static LEADING_EPISODE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?P<episode>0\d{1,3}|\d{1,3})(?:\s*[-.]\s+[A-Za-z])"));

/// A film with its place in a collection: `01 - Night Ferry (2017)`.
pub(super) static NUMBERED_FILM: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"^\d{1,2}(?:\.|\s*-)\s+(?P<title>\p{Alphabetic}[^\[(]*\((?:19|20)\d{2}\))")
        .expect("NUMBERED_FILM regex is valid")
});

/// Anime episode: `- 01`, `- 001`, and `_-_01_` from releases that write
/// every space as an underscore. A bracket may follow: `- 01(DVD)`.
pub(super) static ANIME_EPISODE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?<![a-z0-9])[-][\s_]+(?P<episode>\d{1,4})(?:[\s_.(\[]|$)"));

/// The same in names with dots: `.-.01.`. Four digits would be a year.
pub(super) static DOTTED_ANIME_EPISODE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\.-\.(?P<episode>\d{2,3})(?:[.(\[]|$)"));

/// What follows an episode number that stands alone, unlike the 100 in
/// `- 100 Nights Walk - 05 [1080p]`.
pub(super) static STANDS_ALONE: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"^[\s_]*(?:-[\s_]|[\[(]|\.[a-zA-Z0-9]{2,4}$|$)")
        .expect("STANDS_ALONE regex is valid")
});

/// A run with spaces around the dash: `Title 01 - 12 [1080p]`. The leading
/// zero tells it from `Title 13 - 24 [1080p]`, episode 24 of "Title 13".
pub(super) static SPACED_RUN_BEFORE_TAGS: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"[\s_](?P<start>0\d{1,3})[\s_]-[\s_](?P<end>\d{2,4})[\s_]*(?:[\[(]|$)")
        .expect("SPACED_RUN_BEFORE_TAGS regex is valid")
});

/// Words, then the year of a film: ` Years Later (2017)`.
pub(super) static WORDS_THEN_YEAR: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"^[\s_.]+\p{Alphabetic}[^\[/\\]*[\s_.(](?:19|20)\d{2}(?:[)\s_.]|$)")
        .expect("WORDS_THEN_YEAR regex is valid")
});

/// Fansub names without a dash: the last number before the tags, or a run of
/// numbers: `Title 05 [1080p]`, `Title (01-12) [1080p]`, `Title 01 ~ 12 [`,
/// `Title_12_v2_[1080p]`.
pub(super) static NUMBER_BEFORE_TAGS: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(
        r"[\s_]\(?(?P<start>\d{2,4})(?:(?:-|[\s_]?~[\s_]?)(?P<end>\d{2,4}))?\)?(?P<version>[\s_]?v\d{1,2})?[\s_]*(?:[\[(]|$)",
    )
    .expect("NUMBER_BEFORE_TAGS regex is valid")
});

/// Anime episode range: `- 01-02`, `_-_16-20_`, `- 01 ~ 12`.
///
/// Spaces are allowed around `~` but not around `-`: in `- 01 - 24 Hours` the
/// second number starts the episode title. `- 01-02-03` is a date.
pub(super) static ANIME_RANGE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?<![a-zA-Z0-9])-[\s_.]+(?P<start>\d{1,4})(?:-|\s?~\s?)(?P<end>\d{1,4})(?![a-zA-Z0-9\-])",
    )
});

/// The start of a file name that is an episode number and a title:
/// `03.Low.Tide`, `03 Low Tide`. Only used in a season folder.
pub(super) static NUMBER_AND_TITLE: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"^(?P<episode>\d{1,3})[\s._]+\p{Alphabetic}")
        .expect("NUMBER_AND_TITLE regex is valid")
});

/// A number behind a name: `Dark Harbor 05`, `Dark Harbor 205`. A single digit
/// can be a sequel's.
pub(super) static NUMBER_AFTER_NAME: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"[\s._-](?P<number>\d{2,4})(?:v\d)?(?:[\s._\-\[(]|$)")
        .expect("NUMBER_AFTER_NAME regex is valid")
});

/// What can't be behind an episode number: a second number, as in `12.25.2015`
/// or `205-206`, and `bit`.
pub(super) static NO_EPISODE_NUMBER: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"(?i)^[\s._-]+(?:\d{2,3}(?:[\s._-]|$)|\d[._-]\d{2}|bits?\b)")
        .expect("NO_EPISODE_NUMBER regex is valid")
});

/// Two numbers for the episodes in one file: `205-206`, `05-06 - Low Tide`.
pub(super) static EPISODE_PAIR: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(
        r"^(?P<first>\d{2,4})-(?P<last>\d{2,4})(?:\.[a-zA-Z0-9]{2,4}$|$|[\s._-]+(?:[\p{Alphabetic}\[(]|\d{3,4}[pi]))",
    )
    .expect("EPISODE_PAIR regex is valid")
});

/// What a folder or file has behind the show's name: `(2015) {tvdb-12345} [1080p]`.
pub(super) static FOLDER_DETAILS: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"[\s._]*[(\[{].*$").expect("FOLDER_DETAILS regex is valid")
});

/// A file name that is only a number, or a number and a title: `205.mkv`,
/// `205v2.mkv`, `205 - Low Tide.mkv`. Not `205 [1080p].mkv` or a date.
pub(super) static LEADING_NUMBER: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(
        r"^(?P<number>\d{1,4})(?:v\d)?(?:\.[a-zA-Z0-9]{2,4}$|$|[\s._-]+\p{Alphabetic})",
    )
    .expect("LEADING_NUMBER regex is valid")
});

/// What comes before `0x2` in `(x264 2.0x2)`: the first digit of an audio
/// channel count, inside brackets. Outside them, `Show 7.1x2` is an episode.
pub(super) static CHANNELS_BEFORE: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"[(\[](?:[^)\]]*\s)?(?P<main>[12567])\.$")
        .expect("CHANNELS_BEFORE regex is valid")
});

/// Bare episode after dots: `Show.05.Title`.
pub(super) static BARE_EPISODE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\.(?P<episode>0\d|\d{2})\.(?![0-9])"));

// ── Season patterns ──

/// What stands between two numbers of a list: `1-3`, `1, 2 & 3`, `1 to 3`,
/// `1 2 3`. `list_numbers` decides which of these is a list.
const BETWEEN: &str = r"(?:(?:[\s._]*[-~&+,][\s._]*|[\s._]+)(?:(?:to|and|a|à|y|(?-i:e)|et|und|и)[\s._]+)?|[\s._]*to[\s._]*)";

/// One of `words` and the numbers behind it, in a `list` group. An `end` group
/// holds the character after them, as in the SxxExx patterns.
pub(super) fn season_list(words: &str) -> regex::Regex {
    regex::Regex::new(&format!(
        r"(?i)(?:{words})[\s._]*(?:[:(№][\s._]*)?(?P<list>\d{{1,2}}(?:{BETWEEN}\d{{1,2}})*)(?P<end>[^\p{{L}}\p{{N}}]|$)"
    ))
    .expect("season list regex is valid")
}

/// `Season 2`, `Temporadas 1-3`, `All Seasons (1-9)`. Other languages are in
/// `multilingual.rs`.
pub(super) static SEASON_LIST: LazyLock<regex::Regex> = LazyLock::new(|| {
    season_list(r"(?:all[\s._]+)?seasons?|saisons?|temporadas?|stagion[ei]|temp?")
});

/// `S01-S09`, `S01S02S03`, `S01-09`, `S01 02 03`. A number without its own S
/// needs two digits, like the first: `S4-24` is an episode.
pub(super) static S_LIST: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"(?i)(?<![a-z0-9])S(?P<list>\d{{1,3}}(?:{BETWEEN}?S\d{{1,3}})+|\d{{2}}(?:{BETWEEN}(?:S\d{{1,3}}|\d{{2}}))+)(?P<end>[^\p{{L}}\p{{N}}]|$)"
    ))
});

/// An episode right behind its season: `Season 2 05`, `S02.05`. Without the
/// zero it could be a title: `Season 2 12 Boats`.
pub(super) static EPISODE_AFTER_SEASON: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"^[\s_.]+(?P<mark>(?P<episode>0\d)(?:v\d{1,2})?)(?:[\s_.\-\[(]|$)")
        .expect("EPISODE_AFTER_SEASON regex is valid")
});

pub(super) static SEASON_ROMAN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?<![a-z])(?:Season|Saison|Temporada|Stagione)[\s._]*(?P<season>(?:X{0,3})(?:IX|IV|V?I{0,3}))(?![a-z])",
    )
});

pub(super) static SEASON_DIR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:Season|Saison|Temporada|Stagione)\s*\.?\s*(?P<season>\d{1,2})(?:[/\\])")
});

/// S01-only without episode.
pub(super) static S_ONLY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?<![a-z0-9])S(?P<season>\d{1,3})"));

/// `2nd Season`.
pub(super) static ORDINAL_SEASON: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?<![a-z0-9])(?P<season>\d{1,2})(?:st|nd|rd|th)[\s._]Season(?![a-z0-9])")
});

// ── Spanish Cap patterns ──

pub(super) static CAP_PATTERN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?<![a-z])Cap\.?\s*(?P<num1>\d{3,4})(?:[_](?P<num2>\d{3,4}))?(?:\.[A-Za-z]|[\]\[]|$)",
    )
});

// ── Digit decomposition ──

pub(super) static THREE_DIGIT: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"[.\-_ ](?P<num>\d{3,4})").expect("episode pattern regex is valid")
});

// ── CJK fansub bracket episode ──

/// Fansub bracket episode: a 1-3 digit number, or a range of them, in
/// brackets of its own: `][01][`, `Title [01] [1080p]`, `][01-12][`,
/// `][13(SP)][`. More brackets, the extension or the end must follow.
pub(super) static BRACKET_EPISODE: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(
        r"[\]\s_]\[(?P<episode>\d{1,3})(?:-(?P<end>\d{1,3}))?(?:v\d+)?(?:\([^)]*\))?\](?:[\s_]?[\[(]|$|\.)",
    )
    .expect("BRACKET_EPISODE regex is valid")
});

// ── CJK fansub Latin-ordinal season+episode ──

/// CJK fansub Latin-ordinal season+episode: `[4th - 01]`, `[2nd - 12]`,
/// `[4th - 01v2]`. Common in Chinese fansub releases that bracket the
/// English ordinal season label alongside the episode number.
///
/// Examples:
/// - `[4th - 01]` → season=4, episode=1
/// - `[2nd - 12v2]` → season=2, episode=12 (the `v2` revision suffix is
///   absorbed by the regex but ignored — the existing `VERSIONED_EPISODE`
///   pattern handles the version separately).
///
/// We only accept ordinals 1st–10th (single digit) to avoid false
/// positives on group names or scene tags that happen to end in those
/// suffixes.
pub(super) static NTH_DASH_EPISODE: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(
        r"\[\s*(?P<season>\d)(?:st|nd|rd|th)\s*[-\u2013\u2014]\s*(?P<episode>\d{1,4})(?:[vV]\d+)?\s*\]",
    )
    .expect("NTH_DASH_EPISODE regex is valid")
});

// ── CJK cumulative episode ──

/// CJK cumulative-episode marker: `[总第NN]` (Chinese: "cumulative
/// episode N"). A common Chinese fansub convention for tagging the
/// absolute episode number of a multi-season series alongside the
/// per-season episode number.
///
/// Examples:
/// - `[总第67]` → absolute_episode=67
/// - `[总第 100]` → absolute_episode=100
///
/// Maps to [`Property::AbsoluteEpisode`] (existing property), not a new
/// variant — the semantics match the existing absolute-episode concept
/// (e.g. anime that runs cumulatively across seasons).
pub(super) static CJK_CUMULATIVE_EPISODE: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"\[\s*总第\s*(?P<absolute_episode>\d{1,4})\s*\]")
        .expect("CJK_CUMULATIVE_EPISODE regex is valid")
});

// ── Week pattern ──

/// Week 45, Week.12, etc.
pub(super) static WEEK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?<![a-z])Week[. ]?(?P<week>\d{1,2})(?![a-z0-9])"));
