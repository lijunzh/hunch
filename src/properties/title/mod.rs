//! Title extraction — positional rule ("whatever's left" after other matchers).
//!
//! Split into submodules:
//! - `clean` — string cleaning (separators, brackets, casing)
//! - `parent_dir` — the title that a folder gives
//! - `secondary` — episode_title, film_title, alternative_title, media_type
//!
//! ## Why this lives in Rust (not `src/rules/`)
//!
//! Title is the *residual* extractor: it can't be expressed as a
//! pattern because its definition is "the substring no other property
//! claimed". The cleanup phase then applies algorithmic post-processing
//! (separator normalization, bracket stripping, casing rules) that's
//! pure logic, not vocabulary, and depends on every other matcher's
//! output spans.

mod clean;
mod parent_dir;
mod secondary;

pub use secondary::{
    extract_alternative_titles, extract_episode_title, extract_film_title, infer_media_type,
    split_absolute_number, split_at_show_folder, split_double_titles, titles_after_year,
};
pub(crate) use secondary::{
    is_theatrical_film_tag, path_hints_episode, path_hints_movie, says_film,
};

use crate::FILENAME_SEPS as SEPS;
use crate::matcher::span::{MatchSpan, Property};
use clean::clean_dashed_title;
pub(crate) use clean::{
    FOLDERS, clean_title, clean_title_before_year, clean_title_preserve_dashes,
    clean_title_with_part, is_abbreviated, is_generic_dir, is_numbered, is_season_name,
    pick_better_casing, strip_marker_before_number,
};
use parent_dir::title_of_parent;

/// How much the pipeline should trust an extracted title.
///
/// The pipeline orchestrates between three title sources:
///   1. The file's own pass2 extraction (this enum).
///   2. Cross-file invariance (sibling consensus).
///   3. Ancestor fallback (a parent directory's cached title).
///
/// Confidence determines who wins when multiple sources disagree. The
/// general rule: **a structurally-marked self-description beats any
/// external hint, because the file is asserting its own identity.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TitleConfidence {
    /// Positional / residual extraction. The title is whatever bytes
    /// remained after other matchers consumed structural tokens. There
    /// was no explicit syntactic marker (bracket group, structural
    /// separator, etc.) bounding the title — just "the leftover".
    ///
    /// Examples:
    ///   - `Special.720p.mkv` → "Special" (just the bytes before tech)
    ///   - `Interview.720p.mkv` → "Interview"
    ///   - `S01E01.mkv` with no other content → the title of a folder
    ///
    /// Weak signals lose to ancestor fallback and to invariance.
    Weak,

    /// Title bounded by a structural marker that the file author
    /// deliberately placed: a bracket group (`[Title]`), a structural
    /// separator (` - `), an explicit episode/season/year anchor, or a
    /// fansub convention like `[Group][Title][Ep]`.
    ///
    /// Examples:
    ///   - `[DBD-Raws][Otto's Diary][01].mkv` → a bracket of its own
    ///   - `[Group] Title - 01 [tags].mkv` → behind the group
    ///   - `Show.Name.S01E01.mkv` → dotted with explicit episode anchor
    ///
    /// The file is self-describing. Beats invariance and ancestor
    /// fallback — we don't second-guess the author's explicit markup.
    Strong,
}

/// A title extraction result paired with its confidence.
#[derive(Debug, Clone)]
pub struct TitleExtraction {
    pub span: MatchSpan,
    pub confidence: TitleConfidence,
}

impl TitleExtraction {
    pub(crate) fn new(span: MatchSpan, confidence: TitleConfidence) -> Self {
        Self { span, confidence }
    }
}

/// Characters we strip from title boundaries.
const BRACKETS: &[char] = &['(', ')', '[', ']', '{', '}'];

/// Whether a property is a technical metadata property (not a title word).
pub(crate) fn is_tech_property(p: Property) -> bool {
    matches!(
        p,
        Property::VideoCodec
            | Property::AudioCodec
            | Property::Source
            | Property::ScreenSize
            | Property::AudioChannels
            | Property::AudioProfile
            | Property::VideoProfile
            | Property::FrameRate
            | Property::ColorDepth
            | Property::StreamingService
            | Property::Edition
            | Property::Other
            // A leading `www.site.tld - ` prefix: skip it like tech.
            | Property::Website
    )
}

/// The files of every DVD have the same names: `VIDEO_TS.VOB`, `VTS_01_1.VOB`.
pub(crate) fn is_dvd_file(filename: &str) -> bool {
    let (stem, _) = crate::tokenizer::split_extension(filename);
    let stem = stem.to_lowercase();
    stem == "video_ts"
        || stem.strip_prefix("vts_").is_some_and(|numbers| {
            numbers.len() == 4 && numbers.bytes().all(|b| b.is_ascii_digit() || b == b'_')
        })
}

/// Whether a title comes from a folder above the downloads or the library, like
/// "sam" in `/home/sam/Downloads/47.S02E05.mkv`. That isn't the show's folder.
///
/// A TV folder can also be a part of the show, as in `Dark Harbor/TV/S02/`. It
/// is the library in `TV Shows/1936/Season 2/1936.S02E05.mkv`, where the show's
/// folder is in it.
pub(crate) fn is_above_library(input: &str, title: &MatchSpan) -> bool {
    let (folders, filename) = input[title.end..].split_at(crate::filename_start(input) - title.end);
    let mut folders = folders.split(['/', '\\']).peekable();
    while let Some(folder) = folders.next() {
        let holds_show = folders
            .peek()
            .is_some_and(|next| !next.is_empty() && filename.starts_with(next));
        match folder.to_lowercase().as_str() {
            "download" | "downloads" => return true,
            "tv" | "tv shows" | "tvshows" if holds_show => return true,
            _ => {}
        }
    }
    false
}

/// Whether a file or folder name that begins at `start` begins with this year
/// in round brackets: `(2019) Dark Harbor`.
pub(crate) fn is_bracketed_year(input: &str, start: usize, year: &MatchSpan) -> bool {
    year.property == Property::Year
        && input[start..year.start] == *"("
        && input[year.end..].starts_with(')')
}

/// Whether a file is in a season's folder or the specials, or in some folder of
/// a TV library without an episode number of its own.
pub(crate) fn is_in_show(input: &str, filename_start: usize, matches: &[MatchSpan]) -> bool {
    let is_marker = |m: &&MatchSpan| matches!(m.property, Property::Season | Property::Episode);
    let folders = input[..filename_start].trim_end_matches(['/', '\\']);
    let folder = folders[crate::filename_start(folders)..].to_lowercase();
    match folder.as_str() {
        "specials" | "special" | "extras" | "extra" => true,
        season if is_numbered(season) => true,
        "tv" | "tv shows" | "tvshows" | "television" | "series" | "anime" | "donghua" => false,
        _ => {
            let mut markers = matches.iter().filter(is_marker);
            markers.clone().any(|m| m.start < filename_start)
                || (path_hints_episode(input) && markers.next().is_none())
        }
    }
}

/// The number that a show is named after, if nothing else is the title and the
/// season or the episode is right behind it: `1936.S02E05`, `1936 Season 2`. Not
/// a number alone, as in `1957 - 12 Angry Men`.
pub(crate) fn number_of_show(
    input: &str,
    year: &MatchSpan,
    matches: &[MatchSpan],
) -> Option<MatchSpan> {
    let next = matches
        .iter()
        .filter(|m| m.start >= year.end)
        .min_by_key(|m| m.start)?;
    let is_show = year.property == Property::Year
        && matches!(next.property, Property::Season | Property::Episode)
        && input[next.start..next.end].contains(char::is_alphabetic)
        && !input[year.end..next.start].contains(char::is_alphanumeric);
    is_show.then(|| MatchSpan::new(year.start, year.end, Property::Title, &year.value))
}

fn has_parent_dir(input: &str) -> bool {
    input.contains('/') || input.contains('\\')
}

/// Return the byte offset of the **first** structural separator in `raw`,
/// or `None` if the input has no separator that qualifies (or one occurs
/// inside the leading 3 bytes — too short to be a real title prefix).
///
/// "Structural separators" are the punctuation patterns release-naming
/// conventions use to split a title from its trailing metadata: `" ("`,
/// `" - "`, `"--"`, and their `_`/`.`-flanked equivalents.
///
/// # Semantics: first wins
///
/// **All current callers want this**: a parenthesized year, alt-title,
/// or `" - "` segment marks the *end* of the canonical title; everything
/// after it is metadata or a sub-title. So the function returns the
/// EARLIEST qualifying offset (`min` over per-separator `find` results).
///
/// # When NOT to use this
///
/// Some inputs legitimately contain `" - "` *inside* the title:
///
/// - Anime multi-segment releases:
///   `[Group] Show - Sub-arc Part 2 - 13 [tags].mkv` — here the first
///   `" - "` separates two title segments, NOT title from metadata.
/// - Spider-style hyphenated names that survive `normalize_separators`
///   are a separate concern (they keep the `-`, no surrounding spaces).
///
/// In those cases the caller already knows the boundary structurally
/// (e.g. an Episode `MatchSpan` after the title) and should compute the
/// trim point directly rather than asking this function. See
/// [`dashed_title_end`]. See also #124 / #127.
pub(crate) fn find_first_structural_separator(raw: &str) -> Option<usize> {
    // The earliest hit across any separator wins.
    [first_of(raw, DASHES), first_of(raw, OTHER_SEPARATORS)]
        .into_iter()
        .flatten()
        .min()
}

/// Dashes that may split a title from what follows, or sit inside it.
pub(crate) const DASHES: &[&str] = &[" - ", "_-_", ".-."];

/// Structural separators that are never part of a title.
const OTHER_SEPARATORS: &[&str] = &[" (", "_(", ".(", "--"];

/// The first of `separators` in `raw` with a real title before it.
fn first_of(raw: &str, separators: &[&str]) -> Option<usize> {
    /// Minimum length the title prefix must have for a separator to count.
    /// Guards against pathological inputs like `"a - b"` where `" - "`
    /// at offset 1 would yield an empty title.
    const MIN_TITLE_LEN: usize = 3;

    separators
        .iter()
        .filter_map(|sep| {
            let mut found = raw.match_indices(sep).map(|(pos, _)| pos);
            found.find(|&pos| pos >= MIN_TITLE_LEN && !words_follow_bracket(&raw[pos..]))
        })
        .min()
}

/// Whether a bracket is inside a title: `You Are (Not) Alone`. Another title or
/// a country comes last: `Night Ferry (Nachtfähre)`.
pub(crate) fn words_follow_bracket(raw: &str) -> bool {
    clean::BRACKET_IN_TITLE.is_match(raw)
}

/// Whether everything before a match of this property is the title.
///
/// `Show - Subtitle - S01E01` and `Film - Subtitle (2002)` name the whole
/// work before the marker. Before a technical tag the text can be anything:
/// `Echec et Mort - Hard to Kill - Steven Seagal 1080p` lists another title
/// and an actor.
pub(crate) fn ends_title(p: Property) -> bool {
    matches!(
        p,
        Property::Season
            | Property::Episode
            | Property::AbsoluteEpisode
            | Property::Date
            | Property::Year
    )
}

/// Where a title with a dash inside it ends, or `None` if `raw` has no such
/// dash. `raw` is the text before a match that [`ends_title`].
pub(crate) fn dashed_title_end(raw: &str) -> Option<usize> {
    let end = first_of(raw, OTHER_SEPARATORS).unwrap_or(raw.len());
    // The dash before the marker itself is not inside the title.
    let title = raw[..end].trim_end_matches([' ', '.', '_', '-']);
    first_of(title, DASHES).map(|_| title.len())
}

/// [`dashed_title_end`] for a title with exactly one dash. Without an episode
/// or year after it, one dash sets off a subtitle: `Film - Subtitle 1080p`.
/// More list other titles or people: `Echec et Mort - Hard to Kill - Steven
/// Seagal 1080p`.
pub(crate) fn single_dash_title_end(raw: &str) -> Option<usize> {
    let end = dashed_title_end(raw)?;
    let dashes: usize = DASHES.iter().map(|d| raw[..end].matches(d).count()).sum();
    (dashes == 1).then_some(end)
}

/// The title that the folders of `path` give, the closest one first. It keeps
/// its dashes: `Dark Harbor - Night Shift (2015)/`.
pub(crate) fn title_of_folders(path: &str, matches: &[MatchSpan]) -> Option<String> {
    let folder = folder_with_title(path, matches)?;
    let title = clean_dashed_title(&path[folder.start..folder.end]);
    Some(title).filter(|title| !title.is_empty())
}

/// The title of the closest folder that has one.
pub(crate) fn folder_with_title(input: &str, matches: &[MatchSpan]) -> Option<MatchSpan> {
    title_of_parent(input, matches).filter(|_| has_parent_dir(input))
}

/// Clean the name of an extra: `Making.Of` → "Making Of". Dashes stay.
pub(crate) fn clean_bonus_title(raw: &str) -> String {
    clean::clean_title_preserve_dashes(raw)
}

/// Whether the file is in a season's folder, or in a folder named like the
/// text before the first dash: `Show/Show - Low Tide.mkv`.
pub(crate) fn in_folder_of_show(
    input: &str,
    matches: &[MatchSpan],
    filename_start: usize,
    raw_title: &str,
) -> bool {
    let in_season_folder = matches
        .iter()
        .any(|m| m.property == Property::Season && m.start < filename_start);
    let Some(dash) = first_of(raw_title, DASHES).filter(|_| filename_start > 0) else {
        return in_season_folder;
    };
    let folder = &input[crate::filename_start(&input[..filename_start - 1])..filename_start - 1];
    let show = clean_title(&raw_title[..dash]).to_lowercase();
    in_season_folder || clean_title(folder).to_lowercase() == show
}

#[cfg(test)]
mod tests {
    use super::*;

    // ── find_first_structural_separator ──────────────────────────
    //
    // These tests pin the "first wins" semantic. They exist so that
    // anyone tempted to change `min` to `max` (or to add an EpisodeAware
    // mode without a use case) reads this comment first. See the rustdoc
    // on the function for the rationale.

    #[test]
    fn first_separator_wins_picks_earliest_offset() {
        // " - " at offset 4 wins over " (" at offset 12.
        assert_eq!(
            find_first_structural_separator("Show - Subtitle (2020)"),
            Some(4)
        );
    }

    #[test]
    fn first_separator_skips_too_short_prefix() {
        // "a - b": " - " at offset 1 < MIN_TITLE_LEN, so None.
        assert_eq!(find_first_structural_separator("a - b"), None);
        // "abc - d": offset 3 ≥ MIN_TITLE_LEN, accepted.
        assert_eq!(find_first_structural_separator("abc - d"), Some(3));
    }

    #[test]
    fn first_separator_returns_none_on_separatorless_input() {
        assert_eq!(
            find_first_structural_separator("PlainTitleNoSeparator"),
            None
        );
    }

    #[test]
    fn first_separator_caveat_anime_multi_segment() {
        // KNOWN LIMITATION (documented on the function): for anime-style
        // multi-segment titles, the FIRST " - " is INSIDE the title, not at
        // the boundary. Callers facing this case must NOT use this function.
        // This test pins the limitation.
        let raw = "Enen no Shouboutai - San no Shou Part 2";
        assert_eq!(
            find_first_structural_separator(raw),
            Some(18),
            "function returns the first \" - \" (#124 / #127)"
        );
    }

    #[test]
    fn test_infer_episode() {
        let matches = vec![
            MatchSpan::new(0, 5, Property::Season, "1"),
            MatchSpan::new(5, 10, Property::Episode, "3"),
        ];
        assert_eq!(infer_media_type("Show.S01E03.mkv", &matches), "episode");
    }

    #[test]
    fn test_infer_movie() {
        let matches = vec![MatchSpan::new(0, 4, Property::Year, "2024")];
        assert_eq!(infer_media_type("Movie.2024.mkv", &matches), "movie");
    }

    #[test]
    fn test_movie_dir_suppresses_heuristic_episode() {
        // "Movie 10" in a movie/ directory: bare number is a franchise number,
        // not an episode. Path context should win over heuristic episode.
        let matches = vec![
            MatchSpan::new(52, 56, Property::Episode, "10")
                .with_priority(crate::priority::HEURISTIC),
        ];
        assert_eq!(
            infer_media_type(
                "movie/Japanese/Detective Conan/Detective.Conan.Movie.10.mkv",
                &matches
            ),
            "movie"
        );
    }

    #[test]
    fn test_movie_dir_keeps_strong_episode() {
        // SxxExx in a movie/ directory: strong signal overrides path context.
        let matches = vec![
            MatchSpan::new(0, 6, Property::Season, "1"),
            MatchSpan::new(0, 6, Property::Episode, "3").with_priority(crate::priority::STRUCTURAL),
        ];
        assert_eq!(
            infer_media_type("movie/Show.S01E03.mkv", &matches),
            "episode"
        );
    }
}
