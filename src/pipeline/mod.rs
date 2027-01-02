//! Reads a name: `clues` finds what is clear in it, then a reader makes sense of it.
//!
//! - [`clues`]: tokens and matches such as `1080p`. Every reader starts from them.
//! - [`videos`]: films and shows, alone or with the files beside them.
//! - [`reading`]: tells the title from the tags, for films and shows, songs and named types.
//!
//! [`Pipeline::pick`] is the only place that picks the reader.

pub(crate) mod clues;
mod reading;
mod videos;

use crate::hunch_result::{HunchResult, MediaType};
use crate::matcher::span::MatchSpan;
use clues::{Finder, styles};
use reading::{films::Given, music, named};

/// The two-pass parsing pipeline.
///
/// Orchestrates the full parsing flow: tokenization → TOML + legacy matching
/// → conflict resolution → telling the title from the tags
/// → release group / title extraction → result assembly.
///
/// See [`Pipeline::run`] for the main entry point, or use
/// [`hunch`](crate::hunch) / [`hunch_with_context`](crate::hunch_with_context)
/// for convenience.
#[must_use = "a Pipeline is only useful when you call `.run()` / `.run_with_context()` on it"]
pub struct Pipeline {
    finder: Finder,
}

impl Default for Pipeline {
    fn default() -> Self {
        Self::new()
    }
}

impl Pipeline {
    /// Create a new pipeline.
    ///
    /// Prefer [`hunch`](crate::hunch) for one-shot parsing.
    /// Construct a `Pipeline` directly when you want to reuse the same
    /// configuration across many inputs.
    pub fn new() -> Self {
        Self {
            finder: Finder::new(),
        }
    }

    /// Read names in a style: with more rules, for names of one kind, such as `anime`.
    /// [`styles`](Self::styles) has them all.
    ///
    /// Such rules would read other names wrong: `#05` is an episode of an anime, but part of the
    /// title in `Harbor Bus #17`. So use a style only if you know that the names are of its
    /// kind. The type can be given as well, as in [`run_as`](Self::run_as). So far, styles only count
    /// for films, shows and their extras, not for songs and types such as
    /// [`MediaType::Audiobook`].
    ///
    /// Gives `None` if there is no style of that name.
    ///
    /// # Example
    ///
    /// ```rust
    /// use hunch::Pipeline;
    ///
    /// let pipeline = Pipeline::new().with_style("anime").expect("there is a style for anime");
    /// let result = pipeline.run("[Group] Night Ferry #05 [1080p].mkv");
    /// assert_eq!(result.title(), Some("Night Ferry"));
    /// assert_eq!(result.episode(), Some(5));
    /// ```
    pub fn with_style(mut self, name: &str) -> Option<Self> {
        self.finder.styles.push(styles::named(name)?);
        Some(self)
    }

    /// The styles that [`with_style`](Self::with_style) takes.
    pub fn styles() -> Vec<&'static str> {
        styles::names().collect()
    }

    /// Run the full pipeline on an input string.
    ///
    /// ## Two passes
    ///
    /// **Pass 1**: find everything that could be a clue — TOML rules + legacy matchers
    /// (everything except release_group) — and drop what turns out to be title.
    ///
    /// **Pass 2**: Positional property extraction — release_group uses
    /// resolved match positions (no more `is_known_token` exclusion list).
    /// Title, episode_title, alternative_title use all resolved matches.
    pub fn run(&self, input: &str) -> HunchResult {
        self.read_other(input, None)
            .unwrap_or_else(|| videos::read(&self.finder, None, input))
    }

    /// Read a name as the type of media that the caller knows it to be.
    ///
    /// Music videos, audiobooks, podcasts and sport need it, because their names look like films,
    /// episodes or songs. For [`MediaType::Music`] it helps names without a sound file's ending.
    ///
    /// [`MediaType::Movie`] and [`MediaType::Episode`] settle what a name leaves open: `Night Ferry
    /// 13.mkv` is a film called that, or episode 13. A clear mark such as `S01E05` still makes it
    /// an episode, and a trailer stays an extra. [`MediaType::Extra`] changes nothing.
    pub fn run_as(&self, input: &str, media_type: MediaType) -> HunchResult {
        self.read_other(input, Some(media_type))
            .unwrap_or_else(|| videos::read(&self.finder, Given::of(media_type), input))
    }

    /// Parse a filename using sibling filenames for cross-file title detection.
    ///
    /// Both `input` and `siblings` can include directory path components
    /// (e.g., `"Show Name/Season 1/S01E03.720p.mkv"`). When paths are
    /// provided, `extract_title_from_parent` uses them for title fallback
    /// (walking parent directories, skipping generic names like "Season 1").
    ///
    /// Siblings should be files from the **same directory** as the target.
    /// Even 1–2 siblings can dramatically improve title extraction for CJK
    /// and non-standard formats.
    ///
    /// Accepts any slice of string-like types (`&[&str]`, `&[String]`, etc.).
    /// Even 1–2 siblings can dramatically improve title extraction for CJK
    /// and non-standard formats.
    ///
    /// Cross-file analysis produces an `InvarianceReport` that informs:
    /// - **Title**: invariant text across files
    /// - **Year signals**: year-like numbers classified as title vs metadata
    /// - **Episode signals**: sequential variant numbers as episode evidence
    ///
    /// # Example
    ///
    /// ```rust
    /// use hunch::Pipeline;
    ///
    /// let pipeline = Pipeline::new();
    /// let result = pipeline.run_with_context(
    ///     "Show.S01E03.720p.mkv",
    ///     &["Show.S01E01.720p.mkv", "Show.S01E02.720p.mkv"],
    /// );
    /// assert_eq!(result.title(), Some("Show"));
    /// ```
    ///
    /// # Example with paths
    ///
    /// ```rust
    /// use hunch::Pipeline;
    ///
    /// let pipeline = Pipeline::new();
    /// let result = pipeline.run_with_context(
    ///     "Paw Patrol/S01E10 - Pups Save Ryder's Robot.mkv",
    ///     &["Paw Patrol/S01E11 - Pups and the Ghost Pirate.mkv"],
    /// );
    /// assert_eq!(result.title(), Some("Paw Patrol"));
    /// ```
    pub fn run_with_context<S: AsRef<str>>(&self, input: &str, siblings: &[S]) -> HunchResult {
        let sibs: Vec<&str> = siblings.iter().map(|s| s.as_ref()).collect();
        self.run_with_context_inner(input, &sibs)
    }

    /// Inner implementation with concrete `&[&str]` to avoid monomorphization bloat.
    fn run_with_context_inner(&self, input: &str, siblings: &[&str]) -> HunchResult {
        self.run_with_context_and_fallback_inner(input, siblings, None)
    }

    /// Parse with sibling context and an optional fallback title.
    ///
    /// When `fallback_title` is `Some(...)`, it is used as the title hint
    /// if and only if the invariance analysis does not produce one. This
    /// allows parent directory context to propagate to child directories
    /// (e.g., `Extras/`, `SP/`) that have too few files for independent
    /// invariance detection.
    ///
    /// The fallback informs but does not force: if the child directory
    /// has strong invariance of its own, it wins.
    pub fn run_with_context_and_fallback<S: AsRef<str>>(
        &self,
        input: &str,
        siblings: &[S],
        fallback_title: Option<&str>,
    ) -> HunchResult {
        let sibs: Vec<&str> = siblings.iter().map(|s| s.as_ref()).collect();
        self.run_with_context_and_fallback_inner(input, &sibs, fallback_title)
    }

    /// Inner implementation for context + fallback.
    fn run_with_context_and_fallback_inner(
        &self,
        input: &str,
        siblings: &[&str],
        fallback_title: Option<&str>,
    ) -> HunchResult {
        if let Some(song) = self.read_other(input, None) {
            return song;
        }
        let siblings: Vec<&str> = siblings
            .iter()
            .copied()
            .filter(|s| matches!(self.pick(limit_input(s), None), Reader::Videos))
            .collect();
        videos::read_with_siblings(&self.finder, None, input, &siblings, fallback_title)
    }

    /// Parse all files of one directory, each with the others as context.
    ///
    /// Returns one result per input, in the same order. Each result is the
    /// same as [`run_with_context_and_fallback`] with every other input as a
    /// sibling, but each file is matched only once instead of once per
    /// sibling, so prefer this when you need results for the whole directory.
    ///
    /// `inputs` should be files from the **same directory**. See
    /// [`run_with_context_and_fallback`] for `fallback_title`.
    ///
    /// # Example
    ///
    /// ```rust
    /// use hunch::Pipeline;
    ///
    /// let pipeline = Pipeline::new();
    /// let results = pipeline.run_batch(
    ///     &["Show.S01E01.720p.mkv", "Show.S01E02.720p.mkv"],
    ///     None,
    /// );
    /// assert_eq!(results.len(), 2);
    /// assert_eq!(results[1].title(), Some("Show"));
    /// assert_eq!(results[1].episode(), Some(2));
    /// ```
    ///
    /// [`run_with_context_and_fallback`]: Self::run_with_context_and_fallback
    pub fn run_batch<S: AsRef<str>>(
        &self,
        inputs: &[S],
        fallback_title: Option<&str>,
    ) -> Vec<HunchResult> {
        let inputs: Vec<&str> = inputs.iter().map(|s| s.as_ref()).collect();
        self.run_batch_inner(&inputs, None, fallback_title)
    }

    /// Parse all files of one directory as the type of media that the caller knows them to be.
    ///
    /// [`run_batch`] with a type, which means the same as in [`run_as`]: a clear mark such as
    /// `S01E05` still makes an episode, and a trailer stays an extra.
    ///
    /// So far, [`MediaType::Movie`] reads each file by itself, as [`run_as`] does: numbered films
    /// beside each other look like episodes.
    ///
    /// # Example
    ///
    /// ```rust
    /// use hunch::{MediaType, Pipeline};
    ///
    /// let pipeline = Pipeline::new();
    /// let books = ["The Night Ferry by Mara Quill.m4b", "Low Tide by Mara Quill.m4b"];
    /// let results = pipeline.run_batch_as(&books, MediaType::Audiobook, None);
    /// assert_eq!(results[1].title(), Some("Low Tide"));
    /// assert_eq!(results[1].author(), Some("Mara Quill"));
    /// ```
    ///
    /// [`run_batch`]: Self::run_batch
    /// [`run_as`]: Self::run_as
    pub fn run_batch_as<S: AsRef<str>>(
        &self,
        inputs: &[S],
        media_type: MediaType,
        fallback_title: Option<&str>,
    ) -> Vec<HunchResult> {
        let inputs = inputs.iter().map(|s| s.as_ref());
        if media_type == MediaType::Movie {
            return inputs.map(|input| self.run_as(input, media_type)).collect();
        }
        let inputs: Vec<&str> = inputs.collect();
        self.run_batch_inner(&inputs, Some(media_type), fallback_title)
    }

    /// Inner implementation of [`Self::run_batch`] and [`Self::run_batch_as`].
    fn run_batch_inner(
        &self,
        inputs: &[&str],
        given: Option<MediaType>,
        fallback_title: Option<&str>,
    ) -> Vec<HunchResult> {
        let songs: Vec<_> = inputs
            .iter()
            .map(|input| self.read_other(input, given))
            .collect();
        if songs.iter().any(Option::is_some) {
            let others = inputs.iter().zip(&songs).filter(|(_, song)| song.is_none());
            let others: Vec<&str> = others.map(|(input, _)| *input).collect();
            let mut others = self
                .run_batch_inner(&others, given, fallback_title)
                .into_iter();
            let in_order = songs.into_iter();
            return in_order
                .filter_map(|song| song.or_else(|| others.next()))
                .collect();
        }
        let given = given.and_then(Given::of);
        videos::read_batch(&self.finder, given, inputs, fallback_title)
    }

    /// What a name is read as if it is a song or a named type, or `None` for films and shows.
    fn read_other(&self, input: &str, given: Option<MediaType>) -> Option<HunchResult> {
        let path = limit_input(input);
        match self.pick(path, given) {
            Reader::Videos => None,
            Reader::Music(tags) => Some(music::result(path, tags)),
            Reader::Named(kind) => {
                // The release group and the other tags are found as in films.
                let tags = videos::tags(&self.finder, None, path);
                let reading = named::read(path, kind, &tags);
                Some(named::result(path, kind, reading, &tags))
            }
        }
    }

    /// Pick what reads a name. `given` is the type that the caller knows it to be.
    ///
    /// A song's folders and its own name say all there is, so it needs no other file. Nor does
    /// it say anything about the videos beside it.
    fn pick(&self, path: &str, given: Option<MediaType>) -> Reader {
        let has_sound = music::ending(path).is_some();
        let is_open = given.is_none_or(|given| given == MediaType::Extra);
        // `Harbor Lights - Night Ferry (2017) [FLAC]` is as good as told.
        let film = || videos::read(&self.finder, None, path);
        let is_told = is_open && !has_sound && named::says_format(path);
        let given = match is_told && named::is_music(path, &film()) {
            true => Some(MediaType::Music),
            false => given,
        };
        let is_music = given == Some(MediaType::Music);
        match given.and_then(named::kind_of) {
            Some(kind) if !(is_music && has_sound) => return Reader::Named(kind),
            _ if !has_sound => return Reader::Videos,
            _ => {}
        }
        let (tags, ..) = reading::films::pass1(&self.finder, path, None);
        if is_music || music::is_song(path, &tags) {
            Reader::Music(tags)
        } else {
            Reader::Videos
        }
    }
}

/// What reads a name.
enum Reader {
    /// Films and shows
    Videos,
    /// Songs, with the clues in their path
    Music(Vec<MatchSpan>),
    /// A type that the caller gave
    Named(named::Kind),
}

/// Longest input that is read, in bytes: the longest path Linux accepts.
///
/// Some steps compare matches with each other, so without a limit the time
/// for one input would grow with the square of its length.
const MAX_INPUT_BYTES: usize = 4096;

/// Cut an input longer than [`MAX_INPUT_BYTES`].
///
/// A path keeps its end: the file name and as many of its closest folders as
/// fit. A file name that is too long by itself keeps its beginning, where the
/// title is.
fn limit_input(input: &str) -> &str {
    let Some(excess) = input.len().checked_sub(MAX_INPUT_BYTES + 1) else {
        return input;
    };
    let name = &input[crate::filename_start(input)..];
    if name.len() > MAX_INPUT_BYTES {
        let mut end = MAX_INPUT_BYTES;
        while !name.is_char_boundary(end) {
            end -= 1;
        }
        return &name[..end];
    }
    // The first separator from here on leaves a rest that fits. There is one:
    // the separator before the file name.
    let bytes = &input.as_bytes()[excess..];
    match bytes.iter().position(|b| matches!(b, b'/' | b'\\')) {
        Some(i) => &input[excess + i + 1..],
        None => name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limit_input_keeps_what_fits() {
        let fits = format!("{}/x.mkv", "a".repeat(MAX_INPUT_BYTES - 6));
        assert_eq!(fits.len(), MAX_INPUT_BYTES);
        assert_eq!(limit_input(&fits), fits);

        // One byte too many costs the first folder, whichever separator ends it.
        for sep in ["/", "\\"] {
            let rest = format!("{}/x.mkv", "a".repeat(MAX_INPUT_BYTES - 6));
            assert_eq!(limit_input(&format!("é{sep}{rest}")), rest);
        }
        let folder = "a".repeat(MAX_INPUT_BYTES);
        assert_eq!(limit_input(&format!("{folder}/x.mkv")), "x.mkv");

        let name = "話".repeat(MAX_INPUT_BYTES);
        let cut = limit_input(&name);
        assert_eq!(cut.len(), MAX_INPUT_BYTES / 3 * 3);
        assert!(name.starts_with(cut));
    }
}
