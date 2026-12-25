//! # Hunch
//!
//! hunch reads the file name of a movie, TV episode, anime or song and returns
//! what it says as data: title, year, season, episode, artist, codec and more than
//! 50 properties in all. It works offline. Inspired by Python's
//! [guessit](https://github.com/guessit-io/guessit).
//!
//! The [User Manual](https://lijunzh.github.io/hunch/user-guide/user-manual.html)
//! lists every property and says what stays stable.
//!
//! ## Quick Start
//!
//! ```rust
//! use hunch::hunch;
//!
//! let result = hunch("The.Matrix.1999.1080p.BluRay.x264-GROUP.mkv");
//! assert_eq!(result.title(), Some("The Matrix"));
//! assert_eq!(result.year(), Some(1999));
//! assert_eq!(result.screen_size(), Some("1080p"));
//! assert_eq!(result.source(), Some("Blu-ray"));
//! assert_eq!(result.video_codec(), Some("H.264"));
//! assert_eq!(result.release_group(), Some("GROUP"));
//! assert_eq!(result.container(), Some("mkv"));
//! ```
//!
//! ## Accessing Properties
//!
//! [`HunchResult`] provides typed convenience accessors for common
//! properties, plus generic [`first`](HunchResult::first) and
//! [`all`](HunchResult::all) methods for any [`Property`]:
//!
//! ```rust
//! use hunch::hunch;
//! use hunch::Property;
//!
//! let r = hunch("Movie.2024.FRENCH.1080p.BluRay.DTS.x264-GROUP.mkv");
//!
//! // Typed accessors (return the first value):
//! assert_eq!(r.title(), Some("Movie"));
//! assert_eq!(r.year(), Some(2024));
//!
//! // Generic accessor for any property:
//! assert_eq!(r.first(Property::Language), Some("French"));
//! ```
//!
//! ## Multi-Valued Properties
//!
//! Some properties (languages, episodes, "other" flags) can have multiple
//! values. Use [`all`](HunchResult::all) to retrieve them:
//!
//! ```rust
//! use hunch::hunch;
//!
//! let r = hunch("Movie.2024.2160p.UHD.BluRay.Remux.HDR.HEVC.DTS-HD.MA-GROUP.mkv");
//! let flags = r.other();
//! assert!(flags.contains(&"HDR10"));
//! assert!(flags.contains(&"Remux"));
//! ```
//!
//! ## JSON Output
//!
//! Convert results to a JSON-friendly map with [`to_flat_map`](HunchResult::to_flat_map):
//!
//! ```rust
//! use hunch::hunch;
//!
//! let r = hunch("Movie.2024.1080p.BluRay.x264-GROUP.mkv");
//! let map = r.to_flat_map();
//! assert_eq!(map["title"], "Movie");
//! assert_eq!(map["year"], 2024);
//! ```
//!
//! ## Logging / Debugging
//!
//! Hunch uses the [`log`] crate for diagnostic output. Enable it to
//! see how each pipeline stage processes a filename:
//!
//! ```bash
//! # CLI: use --verbose for debug, RUST_LOG for trace
//! hunch --verbose "Movie.2024.1080p.mkv"
//! RUST_LOG=hunch=trace hunch "Movie.2024.1080p.mkv"
//! ```
//!
//! In library usage, attach any [`log`]-compatible subscriber
//! (e.g., `env_logger`, `tracing-log`).

#![warn(missing_docs)]

/// Codec-like bare numbers to skip during number extraction.
///
/// These values appear in filenames as part of codec identifiers
/// (x264, x265, AES-128) and should not be treated as years or episodes.
pub(crate) const CODEC_NUMBERS: &[u32] = &[264, 265, 128];

/// Common separators used in media filenames.
///
/// These characters are treated as word boundaries when normalizing
/// filenames for title extraction and gap analysis. Path separators
/// (`/`, `\`) are intentionally excluded — they are only relevant
/// in the cross-file context module where full paths are analyzed.
pub(crate) const FILENAME_SEPS: &[char] = &['.', ' ', '_', '-', '+'];

// Internal modules. v2.0.0 demoted these from `pub mod` to `pub(crate) mod`
// because the only items downstream consumers should reach are the curated
// re-exports below (`Property`, `HunchResult`, etc.). The 188-item public
// surface that the `pub mod` declarations were leaking was almost entirely
// internal helpers (regex builders, zone-map state, internal property
// matchers) that should not be part of the SemVer contract. See #144.
pub(crate) mod matcher;
pub(crate) mod priority;
pub(crate) mod properties;
pub(crate) mod tokenizer;
pub(crate) mod zone_map;

mod hunch_result;
mod pipeline;

/// Byte offset where the filename starts in a path string.
///
/// Returns the position after the last `/` or `\`, or 0 if no
/// path separator is present. This is the single source of truth
/// for legacy matchers that need to distinguish filename tokens
/// from directory path components.
///
/// Prefer `TokenStream.filename_start` when a token stream is
/// available. This function exists for legacy matchers that only
/// receive the raw input string.
pub(crate) fn filename_start(input: &str) -> usize {
    input.rfind(['/', '\\']).map(|i| i + 1).unwrap_or(0)
}

pub use hunch_result::{Confidence, HunchResult, MediaType};
pub use matcher::span::Property;
pub use pipeline::Pipeline;

/// Parse a media filename and return structured metadata.
///
/// This is the main entry point for the library. It creates a default
/// [`Pipeline`] and runs it against the input string.
///
/// # Input
///
/// `input` is expected to be a single media filename (or release name),
/// typically well under 255 bytes — the POSIX `NAME_MAX` for a path
/// component. Paths work too. At most 4,096 bytes are read, so the cost of
/// a call is bounded: a longer path loses its outermost folders, and a file
/// name that is longer by itself loses its end.
///
/// # Performance
///
/// The rules are compiled once per program, on the first call (about 20 ms).
/// Later calls take well under a millisecond, and a [`Pipeline`] of your own
/// is no faster. For the files of one directory, use [`Pipeline::run_batch`],
/// which reads each with the others as context.
///
/// # Example
///
/// ```rust
/// let result = hunch::hunch("Movie.2024.1080p.BluRay.x264-GROUP.mkv");
/// assert_eq!(result.title(), Some("Movie"));
/// assert_eq!(result.year(), Some(2024));
/// assert_eq!(result.source(), Some("Blu-ray"));
/// assert_eq!(result.video_codec(), Some("H.264"));
/// assert_eq!(result.container(), Some("mkv"));
/// ```
pub fn hunch(input: &str) -> HunchResult {
    Pipeline::default().run(input)
}

/// Read a name as the type of media that you know it to be. See [`Pipeline::run_as`].
///
/// ```rust
/// use hunch::{MediaType, hunch_as};
///
/// let book = hunch_as("The Night Ferry by Mara Quill.m4b", MediaType::Audiobook);
/// assert_eq!(book.author(), Some("Mara Quill"));
/// assert_eq!(book.title(), Some("The Night Ferry"));
/// ```
pub fn hunch_as(input: &str, media_type: MediaType) -> HunchResult {
    Pipeline::default().run_as(input, media_type)
}

/// Parse a media filename using sibling filenames for improved title detection.
///
/// When you have sibling files from the same directory, pass them here to
/// enable cross-file invariance detection. The **invariant text** across all
/// files is identified as the title — no language translation needed.
///
/// Falls back to standard [`hunch`] behavior when no invariant is found
/// or when `siblings` is empty.
///
/// Accepts any iterable of string-like types (`&[&str]`, `&[String]`,
/// `Vec<String>`, etc.).
///
/// # Example
///
/// ```rust
/// // Works with &[&str]:
/// let result = hunch::hunch_with_context(
///     "Show.S01E03.720p.mkv",
///     &["Show.S01E01.720p.mkv", "Show.S01E02.720p.mkv"],
/// );
/// assert_eq!(result.title(), Some("Show"));
///
/// // Also works with Vec<String>:
/// let siblings = vec!["Show.S01E01.720p.mkv".to_string()];
/// let result = hunch::hunch_with_context("Show.S01E03.720p.mkv", &siblings);
/// assert_eq!(result.title(), Some("Show"));
/// ```
pub fn hunch_with_context<S: AsRef<str>>(input: &str, siblings: &[S]) -> HunchResult {
    let sibs: Vec<&str> = siblings.iter().map(|s| s.as_ref()).collect();
    Pipeline::default().run_with_context(input, &sibs)
}
