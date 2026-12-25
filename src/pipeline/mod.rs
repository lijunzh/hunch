//! Reads a name: `clues` finds what is clear in it, then one of two cores makes sense of it.
//!
//! - [`clues`]: tokens, zones and matches such as `1080p`. Both cores start from them.
//! - [`videos`]: films and shows. The new core tells their titles, or the old one if asked to.
//! - [`reading`]: the new core, for all of them.
//!
//! [`Pipeline::pick`] is the only place that picks the core.

pub(crate) mod clues;
mod reading;
mod videos;

use crate::hunch_result::{HunchResult, MediaType};
use crate::matcher::span::MatchSpan;
use clues::Finder;
use reading::{films::Given, music, named};
use videos::Reader;

/// The two-pass parsing pipeline.
///
/// Orchestrates the full parsing flow: tokenization → zone mapping
/// → TOML + legacy matching → conflict resolution → zone disambiguation
/// → release group / title extraction → result assembly.
///
/// See [`Pipeline::run`] for the main entry point, or use
/// [`hunch`](crate::hunch) / [`hunch_with_context`](crate::hunch_with_context)
/// for convenience.
#[must_use = "a Pipeline is only useful when you call `.run()` / `.run_with_context()` on it"]
pub struct Pipeline {
    finder: Finder,
    reader: Reader,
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
            reader: Reader::New(None),
        }
    }

    /// Read films and shows as hunch 2.13 did, if the new core gets your names wrong.
    /// It goes in the release after the one that brought the new core.
    #[doc(hidden)]
    pub fn with_old_core(self) -> Self {
        let reader = Reader::Classic;
        Self { reader, ..self }
    }

    /// Run the full pipeline on an input string.
    ///
    /// ## Two-pass architecture (v0.3)
    ///
    /// **Pass 1**: Tech property resolution — TOML rules + legacy matchers
    /// (everything except release_group). Conflict resolution + zone
    /// disambiguation produces `resolved_tech_matches`.
    ///
    /// **Pass 2**: Positional property extraction — release_group uses
    /// resolved match positions (no more `is_known_token` exclusion list).
    /// Title, episode_title, alternative_title use all resolved matches.
    pub fn run(&self, input: &str) -> HunchResult {
        self.read_new(input, None)
            .unwrap_or_else(|| videos::read(&self.finder, self.reader, input))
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
        let given = Given::of(media_type);
        let reader = given.map_or(self.reader, |_| Reader::New(given));
        self.read_new(input, Some(media_type))
            .unwrap_or_else(|| videos::read(&self.finder, reader, input))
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
        if let Some(song) = self.read_new(input, None) {
            return song;
        }
        let siblings: Vec<&str> = siblings
            .iter()
            .copied()
            .filter(|s| matches!(self.pick(limit_input(s), None), Core::Videos))
            .collect();
        videos::read_with_siblings(&self.finder, self.reader, input, &siblings, fallback_title)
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
        self.run_batch_inner(&inputs, fallback_title)
    }

    /// Inner implementation of [`Self::run_batch`].
    fn run_batch_inner(&self, inputs: &[&str], fallback_title: Option<&str>) -> Vec<HunchResult> {
        let songs: Vec<_> = inputs
            .iter()
            .map(|input| self.read_new(input, None))
            .collect();
        if songs.iter().any(Option::is_some) {
            let others = inputs.iter().zip(&songs).filter(|(_, song)| song.is_none());
            let others: Vec<&str> = others.map(|(input, _)| *input).collect();
            let mut others = self.run_batch_inner(&others, fallback_title).into_iter();
            let in_order = songs.into_iter();
            return in_order
                .filter_map(|song| song.or_else(|| others.next()))
                .collect();
        }
        videos::read_batch(&self.finder, self.reader, inputs, fallback_title)
    }

    /// What the new core says about a name, or `None` for films and shows.
    fn read_new(&self, input: &str, given: Option<MediaType>) -> Option<HunchResult> {
        let path = limit_input(input);
        match self.pick(path, given) {
            Core::Videos => None,
            Core::Music(tags) => Some(music::result(path, tags)),
            Core::Named(kind) => {
                // The release group and the other tags are found as in films.
                let tags = videos::tags(&self.finder, self.reader, path);
                let reading = named::read(path, kind, &tags);
                Some(named::result(path, kind, reading, &tags))
            }
        }
    }

    /// Pick the core that reads a name. `given` is the type that the caller knows it to be.
    ///
    /// A song's folders and its own name say all there is, so it needs no other file. Nor does
    /// it say anything about the videos beside it.
    fn pick(&self, path: &str, given: Option<MediaType>) -> Core {
        let has_sound = music::ending(path).is_some();
        let is_open = given.is_none_or(|given| given == MediaType::Extra);
        // `Harbor Lights - Night Ferry (2017) [FLAC]` is as good as told.
        let film = || videos::read(&self.finder, self.reader, path);
        let is_told = is_open && !has_sound && named::says_format(path);
        let given = match is_told && named::is_music(path, &film()) {
            true => Some(MediaType::Music),
            false => given,
        };
        let is_music = given == Some(MediaType::Music);
        match given.and_then(named::kind_of) {
            Some(kind) if !(is_music && has_sound) => return Core::Named(kind),
            _ if !has_sound => return Core::Videos,
            _ => {}
        }
        let (tags, ..) = self.finder.pass1(path);
        if is_music || music::is_song(path, &tags) {
            Core::Music(tags)
        } else {
            Core::Videos
        }
    }
}

/// What reads a name. All but the first are parts of the new core.
enum Core {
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
