//! Where the title and the year are in a file's name, for the steps that come after telling the
//! title from the tags. And the tags that are never a word of a title.

use std::ops::Range;

/// Where the title of a file's name is. Byte ranges are offsets into the whole path.
#[derive(Debug, Clone)]
pub struct ZoneMap {
    /// The title, up to the first tag.
    pub title_zone: Range<usize>,

    /// Whether the name has anything that can't be title.
    pub has_anchors: bool,

    /// The year of the film or show.
    pub year: Option<YearInfo>,
}

/// Where the year is, with its brackets.
#[derive(Debug, Clone)]
pub struct YearInfo {
    /// Byte offset start of the year in the input.
    pub start: usize,
    /// Byte offset end (exclusive) of the year in the input.
    pub end: usize,
}

/// Tokens that are virtually never title words.
/// Kept small and precise — false positives here would break title extraction.
const TIER2_TOKENS: &[&str] = &[
    // Video codecs
    "x264", "x265", "h264", "h265", "hevc", "xvid", "divx", "av1", "avc", "vp9",
    // Audio codecs ("opus" is left out: it is also an ordinary word, as in
    // `Something.Opus.2025`)
    "aac", "ac3", "dts", "flac", "truehd", "atmos", "eac3", "pcm",
    // Sources (compound/rip forms)
    "bluray", "bdrip", "brrip", "dvdrip", "webrip", "hdrip", "hdtv", "pdtv", "sdtv", "dsr",
    "dvdscr", "hddvd", // Sources (standalone — unambiguous, never title words)
    "dvd", "dvdr", "bd",
    // Compound sources (matched as multi-token windows by TOML, but
    // single tokens when hyphenated: WEB-DL, WEB-Rip)
    "web-dl", "web-rip", // Broadcast standards (never title words)
    "pal", "ntsc", "secam", // Other unambiguous tech
    "remux", "repack", "proper",
];

/// Whether a word is one of [`TIER2_TOKENS`].
pub fn is_tier2_token(text: &str) -> bool {
    let lower = text.to_lowercase();
    TIER2_TOKENS.contains(&lower.as_str())
}
