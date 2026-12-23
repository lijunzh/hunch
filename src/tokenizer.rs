//! Tokenizer: splits a media filename into a stream of tokens.
//!
//! Tokens are the atomic units that matchers operate on. By tokenizing first,
//! we get position awareness (title zone vs tech zone) for free, and matchers
//! can work on isolated tokens without needing lookaround assertions.
//!
//! # Design
//!
//! The tokenizer handles:
//! - Separator splitting (`.`, `-`, `_`, ` `)
//! - Dot-acronym preservation (`S.H.I.E.L.D` → one token)
//! - Bracket group detection (`[group]`, `(group)`)
//! - Path separator handling (`/`, `\`)
//! - File extension stripping

/// A single token extracted from the input string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token<'a> {
    /// The token text (original casing preserved), borrowed from the input.
    pub text: &'a str,
    /// Byte offset of the token start in the original input.
    pub start: usize,
    /// Byte offset of the token end (exclusive) in the original input.
    pub end: usize,
    /// What separator preceded this token.
    pub separator: Separator,
    /// Whether this token is inside brackets `[...]` or parentheses `(...)`.
    pub in_brackets: bool,
}

impl<'a> Token<'a> {
    /// Create a new token.
    pub(crate) fn new(
        text: &'a str,
        start: usize,
        end: usize,
        separator: Separator,
        in_brackets: bool,
    ) -> Self {
        Self {
            text,
            start,
            end,
            separator,
            in_brackets,
        }
    }
}

/// The separator that preceded a token.
///
/// `#[non_exhaustive]` so future separator kinds (e.g. `Comma`, `Tab`) can
/// be added in minor releases without a SemVer break.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Separator {
    /// No separator (start of input, or inside a compound token).
    None,
    /// `.` separator.
    Dot,
    /// `-` separator.
    Dash,
    /// ` ` separator.
    Space,
    /// `_` separator.
    Underscore,
    /// `/` or `\` path separator.
    PathSep,
}

/// Which part of the path a segment represents.
///
/// `#[non_exhaustive]` so future variants (e.g. `Volume` for disk-image
/// roots, `Archive` for in-archive paths) can be added in minor releases
/// without a SemVer break. Downstream `match`es must include a wildcard arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SegmentKind {
    /// A directory component (e.g., "Movies", "Season 01").
    Directory,
    /// The final filename component (e.g., "movie.720p.mkv").
    Filename,
}

/// A tokenized path segment (one directory or the filename).
#[derive(Debug, Clone)]
pub struct PathSegment {
    /// What kind of segment this is.
    pub kind: SegmentKind,
    /// Range of this segment's tokens in [`TokenStream::tokens`].
    pub token_range: std::ops::Range<usize>,
    /// Byte offset where this segment starts in the original input.
    pub start: usize,
    /// Byte offset where this segment ends (exclusive) in the original input.
    pub end: usize,
    /// Depth from root (0 = first segment, increases toward filename).
    /// Currently unused by any consumer — retained because every
    /// `PathSegment` constructor sets it and removal would cascade through
    /// all tokenizer call-sites. Flagged dead under `pub(crate)` after the
    /// v2.0.0 module demotion (#144).
    #[allow(dead_code)]
    pub depth: usize,
}

/// A bracket-delimited group in the input.
///
/// Tracks matched bracket pairs like `[1080p]`, `(2019)`, `{Fr-Eng}`.
/// Used by Pass 2 extractors for context-aware parsing of bracket content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BracketGroup<'a> {
    /// The bracket type.
    pub kind: BracketKind,
    /// Byte offset of the opening bracket in the original input.
    pub open: usize,
    /// Byte offset of the closing bracket (inclusive) in the original input.
    pub close: usize,
    /// The raw content between the brackets (excluding the brackets themselves).
    pub content: &'a str,
    /// Which path segment this bracket group belongs to.
    pub segment_idx: usize,
}

impl BracketGroup<'_> {
    // v2.0.0 (#144): removed unused `span()` and `content_span()` methods.
    // The byte-range fields (`open`, `close`) are still public for direct
    // access — callers that need a `Range<usize>` can construct one
    // inline (`open..close + 1`).
}

/// The type of bracket delimiter.
///
/// `#[non_exhaustive]` so future bracket kinds (e.g. `Angle` `<...>`) can
/// be added in minor releases without a SemVer break.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum BracketKind {
    /// `[...]`
    Square,
    /// `(...)`
    Round,
    /// `{...}`
    Curly,
}

/// Result of tokenizing an input string.
#[derive(Debug, Clone)]
pub struct TokenStream<'a> {
    /// The original input string.
    #[allow(dead_code)]
    pub input: &'a str,
    /// Flattened view of ALL tokens across all segments, ordered by byte position.
    pub tokens: Vec<Token<'a>>,
    /// Structured view by path segment.
    pub segments: Vec<PathSegment>,
    /// Byte offset where the filename starts (after last `/` or `\`).
    pub filename_start: usize,
    /// File extension if detected (lowercase, without the dot).
    pub extension: Option<std::borrow::Cow<'a, str>>,
    /// All matched bracket groups in the input, ordered by position.
    pub bracket_groups: Vec<BracketGroup<'a>>,
}

impl<'a> TokenStream<'a> {
    /// Tokens belonging to one path segment.
    pub fn segment_tokens(&self, segment: &PathSegment) -> &[Token<'a>] {
        &self.tokens[segment.token_range.clone()]
    }
}

/// Tokenize a media filename/path into a stream of tokens.
///
/// Splits the input at path separators (`/`, `\`) into segments, tokenizes each
/// segment independently, and produces both a structured segment view and a
/// flattened token view for backward compatibility.
///
/// Dot-acronyms like `S.H.I.E.L.D.` are preserved as single tokens.
/// Bracket groups like `[rarbg]` are marked with `in_brackets: true`.
pub fn tokenize(input: &str) -> TokenStream<'_> {
    let filename_start = crate::filename_start(input);

    // Split input into raw path segments.
    let raw_parts = split_path_segments(input);

    let mut segments = Vec::new();
    let mut tokens = Vec::new();
    let mut extension = None;
    let last_idx = raw_parts.len().saturating_sub(1);

    for (depth, &(seg_text, seg_start)) in raw_parts.iter().enumerate() {
        // Skip empty segments (e.g., leading `/`).
        if seg_text.is_empty() {
            continue;
        }

        // Skip Windows drive letter segments like "D:".
        if is_drive_letter(seg_text) {
            continue;
        }

        let is_filename = depth == last_idx;
        let kind = if is_filename {
            SegmentKind::Filename
        } else {
            SegmentKind::Directory
        };

        // Only strip extension from the filename segment.
        let (name_part, seg_ext) = if is_filename {
            split_extension(seg_text)
        } else {
            (seg_text, None)
        };

        if is_filename {
            extension = seg_ext;
        }

        let protected = find_dot_acronyms(name_part);
        let segment_tokens = split_into_tokens(name_part, seg_start, &protected);

        let token_start = tokens.len();
        tokens.extend(segment_tokens);
        let actual_depth = segments.len();
        segments.push(PathSegment {
            kind,
            token_range: token_start..tokens.len(),
            start: seg_start,
            end: seg_start + seg_text.len(),
            depth: actual_depth,
        });
    }

    // Extract bracket groups from the full input.
    let bracket_groups = extract_bracket_groups(input, &segments);

    TokenStream {
        input,
        tokens,
        segments,
        filename_start,
        extension,
        bracket_groups,
    }
}

/// Extract all matched bracket groups from the input string.
fn extract_bracket_groups<'a>(input: &'a str, segments: &[PathSegment]) -> Vec<BracketGroup<'a>> {
    let mut groups = Vec::new();
    let bytes = input.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        let (open_char, close_char, kind) = match bytes[i] {
            b'[' => (b'[', b']', BracketKind::Square),
            b'(' => (b'(', b')', BracketKind::Round),
            b'{' => (b'{', b'}', BracketKind::Curly),
            _ => {
                i += 1;
                continue;
            }
        };
        let _ = open_char; // suppress unused warning

        // Find matching close bracket (no nesting support — flat scan).
        if let Some(close_offset) = input[i + 1..].find(close_char as char) {
            let close_pos = i + 1 + close_offset;
            let content = &input[i + 1..close_pos];

            // Determine which segment this bracket belongs to.
            let segment_idx = segments
                .iter()
                .position(|seg| i >= seg.start && i < seg.end)
                .unwrap_or(segments.len().saturating_sub(1));

            groups.push(BracketGroup {
                kind,
                open: i,
                close: close_pos,
                content,
                segment_idx,
            });

            i = close_pos + 1;
        } else {
            i += 1;
        }
    }

    groups
}

/// Split input at path separators, returning `(segment_text, byte_offset)` pairs.
fn split_path_segments(input: &str) -> Vec<(&str, usize)> {
    let mut parts = Vec::new();
    let mut start = 0;

    for (i, ch) in input.char_indices() {
        if ch == '/' || ch == '\\' {
            parts.push((&input[start..i], start));
            start = i + 1;
        }
    }
    // Final segment (the filename).
    parts.push((&input[start..], start));
    parts
}

/// Check if a path segment is a Windows drive letter (e.g., "D:").
fn is_drive_letter(seg: &str) -> bool {
    let bytes = seg.as_bytes();
    bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

/// Split off a file extension if it looks like a media/subtitle/archive extension.
pub(crate) fn split_extension(filename: &str) -> (&str, Option<std::borrow::Cow<'_, str>>) {
    if let Some(dot_pos) = filename.rfind('.') {
        let ext = &filename[dot_pos + 1..];
        if !ext.is_empty() && ext.len() <= 7 && is_known_extension(ext) {
            // Borrow the common already-lowercase case; only non-ASCII case
            // folding needs an owned string.
            let ext = if ext.chars().any(char::is_uppercase) {
                std::borrow::Cow::Owned(ext.to_lowercase())
            } else {
                std::borrow::Cow::Borrowed(ext)
            };
            return (&filename[..dot_pos], Some(ext));
        }
    }
    (filename, None)
}

/// Check if a string looks like a known file extension.
///
/// Extensions are at most seven bytes, so the ASCII lowercase form lives on
/// the stack: no allocation per file.
fn is_known_extension(ext: &str) -> bool {
    let mut buf = [0u8; 7];
    if ext.len() > buf.len() || !ext.is_ascii() {
        return false;
    }
    let lower = &mut buf[..ext.len()];
    for (dst, src) in lower.iter_mut().zip(ext.bytes()) {
        *dst = src.to_ascii_lowercase();
    }
    let lower = std::str::from_utf8(lower).unwrap_or(ext);
    matches!(
        lower,
        "mkv"
            | "mp4"
            | "avi"
            | "wmv"
            | "flv"
            | "mov"
            | "webm"
            | "ogm"
            | "ogv"
            | "ts"
            | "m2ts"
            | "m4v"
            | "mpg"
            | "mpeg"
            | "mts"
            | "vob"
            | "divx"
            | "3gp"
            | "3g2"
            | "asf"
            | "rm"
            | "rmvb"
            | "mk3d"
            | "srt"
            | "sub"
            | "ssa"
            | "ass"
            | "idx"
            | "sup"
            | "vtt"
            | "smi"
            | "nfo"
            | "sfv"
            | "txt"
            | "jpg"
            | "jpeg"
            | "png"
            | "nzb"
            | "par"
            | "par2"
            | "iso"
            | "img"
            | "rar"
            | "zip"
            | "7z"
            | "tar"
            | "gz"
            | "tgz"
            | "bz2"
            | "xz"
            | "ace"
            | "torrent"
            | "strm"
    ) || is_split_rar_volume(ext)
}

/// `r00`..`r99`: the numbered volumes of a split RAR archive.
fn is_split_rar_volume(ext: &str) -> bool {
    let b = ext.as_bytes();
    b.len() == 3
        && b[0].eq_ignore_ascii_case(&b'r')
        && b[1].is_ascii_digit()
        && b[2].is_ascii_digit()
}

/// Find byte ranges of dot-acronyms (e.g., `S.H.I.E.L.D.`) that should
/// be preserved as single tokens. Letters and digits don't mix in one, or the
/// "5.1.H" of `DTS-HD.MA.5.1.H.264` would be one.
fn find_dot_acronyms(s: &str) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let bytes = s.as_bytes();
    let len = bytes.len();
    let mut i = 0;

    while i < len {
        // Look for pattern: single char, dot, single char, dot, ...
        // Minimum: X.Y.Z (5 chars, 3 letters + 2 dots)
        // The char must be "isolated" — not preceded by another alphanumeric.
        let preceded_by_alpha = i > 0 && bytes[i - 1].is_ascii_alphanumeric();
        if bytes[i].is_ascii_alphanumeric()
            && !preceded_by_alpha
            && i + 2 < len
            && bytes[i + 1] == b'.'
        {
            let start = i;
            let mut end = i + 1; // after first char
            let is_digit = bytes[i].is_ascii_digit();

            // Consume .X pairs (dot + single alphanumeric).
            while end < len
                && bytes[end] == b'.'
                && end + 1 < len
                && bytes[end + 1].is_ascii_alphanumeric()
                && bytes[end + 1].is_ascii_digit() == is_digit
            {
                end += 2; // skip dot + char
            }

            // If the last consumed char is the start of a multi-char word
            // (followed by another alphanumeric), roll it back.
            if end < len && bytes[end].is_ascii_alphanumeric() {
                end -= 2;
            }

            // Need at least 3 letters (X.Y.Z).
            let letter_count = (end - start).div_ceil(2);
            if letter_count >= 3 {
                // Do NOT consume trailing dot — it acts as a separator
                // between the acronym and the next token.
                ranges.push((start, end));
                i = end;
                continue;
            }
        }
        i += 1;
    }

    ranges
}

/// Check if a byte position falls within a protected dot-acronym range.
fn in_protected(pos: usize, protected: &[(usize, usize)]) -> bool {
    protected.iter().any(|(s, e)| pos >= *s && pos < *e)
}

/// Split a filename (without extension) into tokens at separator boundaries.
fn split_into_tokens<'a>(
    name: &'a str,
    base_offset: usize,
    protected: &[(usize, usize)],
) -> Vec<Token<'a>> {
    split_into_tokens_inner(name, base_offset, protected, 0)
}

fn split_into_tokens_inner<'a>(
    name: &'a str,
    base_offset: usize,
    protected: &[(usize, usize)],
    depth: u32,
) -> Vec<Token<'a>> {
    // Guard against pathological nesting.
    if depth > 3 {
        if !name.is_empty() {
            return vec![Token::new(
                name,
                base_offset,
                base_offset + name.len(),
                Separator::None,
                true,
            )];
        }
        return Vec::new();
    }
    let mut tokens = Vec::new();
    let bytes = name.as_bytes();
    let len = bytes.len();

    let mut i = 0;
    let mut current_sep = Separator::None;
    let mut bracket_depth: u32 = 0;

    while i < len {
        // Handle bracket opens.
        if matches!(bytes[i], b'[' | b'(' | b'{') {
            bracket_depth += 1;
            let close_char = match bytes[i] {
                b'[' => b']',
                b'(' => b')',
                _ => b'}',
            };
            let content_start = i + 1; // skip the bracket
            let mut j = content_start;
            while j < len && bytes[j] != close_char {
                j += 1;
            }
            // Recursively tokenize the bracket content, marking tokens as in_brackets.
            let bracket_content = &name[content_start..j];
            if !bracket_content.is_empty() {
                // Don't pass protected ranges into bracket recursion — they
                // reference byte positions in the outer string, not the bracket substring.
                let inner_tokens = split_into_tokens_inner(
                    bracket_content,
                    base_offset + content_start,
                    &[],
                    depth + 1,
                );
                for mut t in inner_tokens {
                    t.in_brackets = true;
                    tokens.push(t);
                }
            }
            // Skip past close bracket.
            i = if j < len { j + 1 } else { j };
            current_sep = Separator::None;
            bracket_depth = bracket_depth.saturating_sub(1);
            continue;
        }

        // Handle bracket closes (unmatched).
        if matches!(bytes[i], b']' | b')' | b'}') {
            bracket_depth = bracket_depth.saturating_sub(1);
            i += 1;
            continue;
        }

        // Handle separators.
        if is_separator(bytes[i]) && !in_protected(i, protected) {
            current_sep = byte_to_separator(bytes[i]);
            i += 1;
            // Consume consecutive separators (e.g., `..` or `- `).
            while i < len && is_separator(bytes[i]) && !in_protected(i, protected) {
                // Keep the "most significant" separator.
                let next_sep = byte_to_separator(bytes[i]);
                if sep_priority(next_sep) > sep_priority(current_sep) {
                    current_sep = next_sep;
                }
                i += 1;
            }
            continue;
        }

        // Collect a token: run of non-separator, non-bracket chars.
        let token_start = i;
        while i < len && !is_separator(bytes[i]) || in_protected(i, protected) {
            if matches!(bytes[i], b'[' | b'(' | b'{' | b']' | b')' | b'}') {
                break;
            }
            i += 1;
        }
        // Every byte is handled above or collected here. Should one ever be
        // neither, skip it: a name must not hang the parser.
        if i == token_start {
            i += 1;
            continue;
        }

        let text = &name[token_start..i];
        if !text.is_empty() {
            tokens.push(Token::new(
                text,
                base_offset + token_start,
                base_offset + i,
                current_sep,
                bracket_depth > 0,
            ));
            current_sep = Separator::None;
        }
    }

    tokens
}

fn is_separator(b: u8) -> bool {
    matches!(b, b'.' | b'-' | b'_' | b' ' | b',')
}

fn byte_to_separator(b: u8) -> Separator {
    match b {
        b'.' => Separator::Dot,
        b'-' => Separator::Dash,
        b'_' => Separator::Underscore,
        b' ' | b',' => Separator::Space,
        b'/' | b'\\' => Separator::PathSep,
        _ => Separator::None,
    }
}

/// Priority for choosing between consecutive separators.
/// Higher = more significant.
fn sep_priority(s: Separator) -> u8 {
    match s {
        Separator::None => 0,
        Separator::Dot => 1,
        Separator::Underscore => 2,
        Separator::Dash => 3,
        Separator::Space => 4,
        Separator::PathSep => 5,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_basic_dot_separated() {
        let ts = tokenize("The.Walking.Dead.S05E03.720p.mkv");
        let texts: Vec<&str> = ts.tokens.iter().map(|t| t.text).collect();
        assert_eq!(texts, vec!["The", "Walking", "Dead", "S05E03", "720p"]);
        assert_eq!(ts.extension.as_deref(), Some("mkv"));
    }

    #[test]
    fn test_space_separated() {
        let ts = tokenize("The Walking Dead S05E03 720p.mkv");
        let texts: Vec<&str> = ts.tokens.iter().map(|t| t.text).collect();
        assert_eq!(texts, vec!["The", "Walking", "Dead", "S05E03", "720p"]);
    }

    #[test]
    fn test_underscore_separated() {
        let ts = tokenize("The_Walking_Dead_S05E03_720p.mkv");
        let texts: Vec<&str> = ts.tokens.iter().map(|t| t.text).collect();
        assert_eq!(texts, vec!["The", "Walking", "Dead", "S05E03", "720p"]);
    }

    #[test]
    fn test_dot_acronym_shield() {
        let ts = tokenize("Marvels.Agents.of.S.H.I.E.L.D.S01E06.720p.mkv");
        let texts: Vec<&str> = ts.tokens.iter().map(|t| t.text).collect();
        assert_eq!(
            texts,
            vec!["Marvels", "Agents", "of", "S.H.I.E.L.D", "S01E06", "720p"]
        );
    }

    #[test]
    fn test_bracket_group() {
        let ts = tokenize("Movie.720p.x264-GROUP[rarbg].mkv");
        let texts: Vec<&str> = ts.tokens.iter().map(|t| t.text).collect();
        assert_eq!(texts, vec!["Movie", "720p", "x264", "GROUP", "rarbg"]);
        // "rarbg" should be in_brackets
        assert!(!ts.tokens[3].in_brackets); // GROUP
        assert!(ts.tokens[4].in_brackets); // rarbg
    }

    #[test]
    fn test_dash_release_group() {
        let ts = tokenize("Movie.720p.BluRay.x264-DEMAND.mkv");
        let texts: Vec<&str> = ts.tokens.iter().map(|t| t.text).collect();
        assert_eq!(texts, vec!["Movie", "720p", "BluRay", "x264", "DEMAND"]);
        assert_eq!(ts.tokens[4].separator, Separator::Dash);
    }

    #[test]
    fn test_path_with_directory() {
        let ts = tokenize("/media/movies/Movie.720p.mkv");
        let texts: Vec<&str> = ts.tokens.iter().map(|t| t.text).collect();
        // Flattened tokens now include directory segments too.
        assert_eq!(texts, vec!["media", "movies", "Movie", "720p"]);
        assert_eq!(ts.filename_start, 14); // after "/media/movies/"
    }

    #[test]
    fn test_consecutive_separators() {
        let ts = tokenize("Movie..720p.mkv");
        let texts: Vec<&str> = ts.tokens.iter().map(|t| t.text).collect();
        assert_eq!(texts, vec!["Movie", "720p"]);
    }

    #[test]
    fn test_mixed_separators() {
        let ts = tokenize("Movie.Name - 720p.mkv");
        let texts: Vec<&str> = ts.tokens.iter().map(|t| t.text).collect();
        assert_eq!(texts, vec!["Movie", "Name", "720p"]);
        // Space has higher priority than dot, so the separator before "720p" is Space.
        assert_eq!(ts.tokens[2].separator, Separator::Space);
    }

    #[test]
    fn test_no_extension() {
        let ts = tokenize("Movie.Name.S01E02");
        let texts: Vec<&str> = ts.tokens.iter().map(|t| t.text).collect();
        assert_eq!(texts, vec!["Movie", "Name", "S01E02"]);
        assert_eq!(ts.extension, None);
    }

    #[test]
    fn test_parenthesized_year() {
        let ts = tokenize("Movie Name (2024) 720p.mkv");
        let texts: Vec<&str> = ts.tokens.iter().map(|t| t.text).collect();
        assert_eq!(texts, vec!["Movie", "Name", "2024", "720p"]);
        assert!(ts.tokens[2].in_brackets);
    }

    #[test]
    fn test_anime_brackets() {
        let ts = tokenize("[SubGroup] Series Name - 01 [720p].mkv");
        let texts: Vec<&str> = ts.tokens.iter().map(|t| t.text).collect();
        assert_eq!(texts, vec!["SubGroup", "Series", "Name", "01", "720p"]);
        assert!(ts.tokens[0].in_brackets); // SubGroup
        assert!(!ts.tokens[1].in_brackets); // Series
        assert!(ts.tokens[4].in_brackets); // 720p
    }

    #[test]
    fn test_dot_acronym_minimum() {
        // X.Y is NOT an acronym (only 2 letters), X.Y.Z is (3 letters)
        let ts = tokenize("A.B.Movie.mkv");
        let texts: Vec<&str> = ts.tokens.iter().map(|t| t.text).collect();
        assert_eq!(texts, vec!["A", "B", "Movie"]);
    }

    #[test]
    fn test_dot_acronym_three_letters() {
        let ts = tokenize("A.B.C.Movie.mkv");
        let texts: Vec<&str> = ts.tokens.iter().map(|t| t.text).collect();
        assert_eq!(texts, vec!["A.B.C", "Movie"]);
    }

    #[test]
    fn test_separator_types() {
        let ts = tokenize("A.B-C_D E.mkv");
        assert_eq!(ts.tokens[0].separator, Separator::None); // A
        assert_eq!(ts.tokens[1].separator, Separator::Dot); // B
        assert_eq!(ts.tokens[2].separator, Separator::Dash); // C
        assert_eq!(ts.tokens[3].separator, Separator::Underscore); // D
        assert_eq!(ts.tokens[4].separator, Separator::Space); // E
    }

    #[test]
    fn test_empty_input() {
        let ts = tokenize("");
        assert!(ts.tokens.is_empty());
        assert_eq!(ts.extension, None);
    }

    #[test]
    fn test_extension_only() {
        let ts = tokenize("movie.mkv");
        let texts: Vec<&str> = ts.tokens.iter().map(|t| t.text).collect();
        assert_eq!(texts, vec!["movie"]);
        assert_eq!(ts.extension.as_deref(), Some("mkv"));
    }

    #[test]
    fn test_dts_hd_ma_tokens() {
        // DTS-HD.MA should tokenize as ["DTS", "HD", "MA"]
        // The pipeline will handle multi-token matching.
        let ts = tokenize("Movie.DTS-HD.MA.5.1.mkv");
        let texts: Vec<&str> = ts.tokens.iter().map(|t| t.text).collect();
        assert_eq!(texts, vec!["Movie", "DTS", "HD", "MA", "5", "1"]);
    }

    #[test]
    fn test_web_dl_tokens() {
        let ts = tokenize("Movie.WEB-DL.1080p.mkv");
        let texts: Vec<&str> = ts.tokens.iter().map(|t| t.text).collect();
        assert_eq!(texts, vec!["Movie", "WEB", "DL", "1080p"]);
    }

    // --- Path segment tests ---

    #[test]
    fn test_path_segments_basic() {
        let ts = tokenize("Movies/Movie.720p.mkv");
        assert_eq!(ts.segments.len(), 2);
        assert_eq!(ts.segments[0].kind, SegmentKind::Directory);
        assert_eq!(ts.segment_tokens(&ts.segments[0])[0].text, "Movies");
        assert_eq!(ts.segments[0].depth, 0);
        assert_eq!(ts.segments[1].kind, SegmentKind::Filename);
        assert_eq!(ts.segments[1].depth, 1);
        // Flattened tokens include directory tokens.
        assert!(ts.tokens.iter().any(|t| t.text == "Movies"));
    }

    #[test]
    fn test_path_segments_deep() {
        let ts = tokenize("TV/Show Name/Season 01/Show.S01E01.720p.mkv");
        assert_eq!(ts.segments.len(), 4);
        assert_eq!(ts.segments[0].kind, SegmentKind::Directory);
        assert_eq!(ts.segments[3].kind, SegmentKind::Filename);
        assert_eq!(ts.segments[0].depth, 0);
        assert_eq!(ts.segments[3].depth, 3);
    }

    #[test]
    fn test_path_segments_no_path() {
        let ts = tokenize("Movie.720p.mkv");
        assert_eq!(ts.segments.len(), 1);
        assert_eq!(ts.segments[0].kind, SegmentKind::Filename);
        assert_eq!(ts.segments[0].depth, 0);
    }

    #[test]
    fn test_path_segments_dir_metadata() {
        let ts = tokenize("movies/Movie Name (2009) BRrip 720p/abbreviated.avi");
        assert_eq!(ts.segments.len(), 3);
        let dir_tokens: Vec<&str> = ts
            .segment_tokens(&ts.segments[1])
            .iter()
            .map(|t| t.text)
            .collect();
        assert!(dir_tokens.contains(&"BRrip"));
        assert!(dir_tokens.contains(&"720p"));
        assert!(dir_tokens.contains(&"2009"));
    }

    #[test]
    fn test_windows_path() {
        let ts = tokenize("D:\\TV\\Show.S01E01.mkv");
        // Drive letter "D:" should be skipped.
        assert_eq!(ts.segments.last().unwrap().kind, SegmentKind::Filename);
        let filename_tokens: Vec<&str> = ts
            .segment_tokens(ts.segments.last().unwrap())
            .iter()
            .map(|t| t.text)
            .collect();
        assert!(filename_tokens.contains(&"Show"));
        assert!(filename_tokens.contains(&"S01E01"));
    }

    #[test]
    fn test_leading_slash_skips_empty() {
        let ts = tokenize("/movies/Movie.mkv");
        // Leading empty segment from "/" should be skipped.
        assert!(ts.segments.iter().all(|s| !ts.segment_tokens(s).is_empty()));
        assert_eq!(ts.segments.last().unwrap().kind, SegmentKind::Filename);
    }

    #[test]
    fn test_dir_no_extension_stripping() {
        // Directory "movie.2009" should NOT have "2009" stripped as extension.
        let ts = tokenize("movie.2009/file.mkv");
        let dir_tokens: Vec<&str> = ts
            .segment_tokens(&ts.segments[0])
            .iter()
            .map(|t| t.text)
            .collect();
        assert!(dir_tokens.contains(&"2009"));
    }

    #[test]
    fn test_bracket_groups() {
        let ts = tokenize("[SubGroup] Title - 01 [1080p][DEADBEEF].mkv");
        assert_eq!(ts.bracket_groups.len(), 3);
        assert_eq!(ts.bracket_groups[0].content, "SubGroup");
        assert_eq!(ts.bracket_groups[0].kind, BracketKind::Square);
        assert_eq!(ts.bracket_groups[1].content, "1080p");
        assert_eq!(ts.bracket_groups[2].content, "DEADBEEF");
    }

    #[test]
    fn test_bracket_groups_mixed() {
        let ts = tokenize("Movie (2019) {Fr-Eng} [Group].mkv");
        assert_eq!(ts.bracket_groups.len(), 3);
        assert_eq!(ts.bracket_groups[0].kind, BracketKind::Round);
        assert_eq!(ts.bracket_groups[0].content, "2019");
        assert_eq!(ts.bracket_groups[1].kind, BracketKind::Curly);
        assert_eq!(ts.bracket_groups[1].content, "Fr-Eng");
        assert_eq!(ts.bracket_groups[2].kind, BracketKind::Square);
        assert_eq!(ts.bracket_groups[2].content, "Group");
    }

    #[test]
    fn test_compound_bracket_groups() {
        let ts = tokenize("Movie (1080p BluRay x265 HEVC 10bit AAC 7.1 Tigole) [QxR].mkv");
        assert_eq!(ts.bracket_groups.len(), 2);
        assert_eq!(
            ts.bracket_groups[0].content,
            "1080p BluRay x265 HEVC 10bit AAC 7.1 Tigole"
        );
        assert_eq!(ts.bracket_groups[1].content, "QxR");
    }
}
