//! Screen size detection — now fully handled by `src/rules/screen_size.toml`.
//!
//! The TOML rule engine handles:
//! - Standard: 720p, 1080p, 2160p, 480i, etc.
//! - Shorthands: 4K, 8K, UHD, FHD, QHD
//! - WxH: 1920x1080, 1280*720
//! - fps-attached: 1080p25, 720p60
//! - Bare res + profile: [720.Hi10p] via requires_after
//! - 4K edition guard: skips "4K Restored/Remastered" via not_before
//!
//! [`classify_dimensions`] then turns the height of a cropped picture into
//! its class: `1920x804` is 1080p.

use std::sync::LazyLock;

use crate::matcher::span::{MatchSpan, Property};
use crate::priority;

/// A width and height with a space around the `x`, or with the sign `×`:
/// `1920 x 1080`, `1920×800`, also with the scan behind it: `1920 x 1080i`. The
/// TOML rules only see one word at a time.
static SPACED_DIMENSIONS: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"[0-9]{3,4}\s*[xX×*]\s*[0-9]{3,4}(?:[iIpP]\b)?")
        .expect("SPACED_DIMENSIONS is valid")
});

/// Find the pictures sized with spaces or `×`, and name them by their class,
/// as [`classify_dimensions`] names the ones with no spaces.
pub fn find_matches(input: &str) -> Vec<MatchSpan> {
    let bytes = input.as_bytes();
    let mut matches = Vec::new();
    for found in SPACED_DIMENSIONS.find_iter(input) {
        let (start, end) = (found.start(), found.end());
        let text = found.as_str();
        // A plain `1920x1080` is the TOML rules' job; a digit next to it is a longer number.
        let is_spaced = text.contains(|c: char| c.is_whitespace() || c == '×');
        let is_whole = (start == 0 || !bytes[start - 1].is_ascii_digit())
            && (end >= bytes.len() || !bytes[end].is_ascii_digit());
        let Some((width, height)) = dimensions(text) else {
            continue;
        };
        if is_spaced && is_whole && !matches!(height, 264..=266) {
            let scan = scan_of(text);
            let value = match class_of(width.max(height), width.min(height)) {
                Some(class) => format!("{class}{scan}"),
                None if STANDARD_HEIGHTS.contains(&height) => format!("{height}{scan}"),
                None => continue,
            };
            matches.push(
                MatchSpan::new(start, end, Property::ScreenSize, value)
                    .with_priority(priority::PATTERN),
            );
        }
    }
    matches
}

/// Heights that are resolutions of their own.
const STANDARD_HEIGHTS: &[u32] = &[
    240, 360, 480, 540, 576, 720, 900, 960, 1080, 1440, 2160, 4320,
];

/// The full picture of each class, by width. SD comes in several widths, and
/// the widest formats of 1080p and 2160p are those of cinemas.
const CLASSES: &[(u32, u32)] = &[
    (640, 480),
    (720, 480),
    (854, 480),
    (1024, 576),
    (1280, 720),
    (2048, 1080),
    (2560, 1440),
    (4096, 2160),
    (8192, 4320),
];

/// The scan behind a size: `i` in `1920x1080i`, and `p` if it isn't said.
fn scan_of(text: &str) -> char {
    if text.ends_with(['i', 'I']) { 'i' } else { 'p' }
}

/// The width and height in `1920x804` or `1920x1080i`.
fn dimensions(text: &str) -> Option<(u32, u32)> {
    let (width, height) = text.split_once(['x', 'X', '*', '×'])?;
    let height = height.strip_suffix(['i', 'I', 'p', 'P']).unwrap_or(height);
    Some((width.trim().parse().ok()?, height.trim().parse().ok()?))
}

/// The class of a picture that lost its black bars, at the top and bottom
/// (1920x804) or at the sides (1440x1072). `None` keeps the height: it's a
/// class already, or the picture isn't a cut one (1920x1200).
fn class_of(width: u32, height: u32) -> Option<u32> {
    if STANDARD_HEIGHTS.contains(&height) {
        return None;
    }
    // Encoders round up to 8 or 16 lines: 1920x1088.
    let fits = |&&(w, h): &&(u32, u32)| width <= w && height <= h + 16;
    let &(full_width, full_height) = CLASSES.iter().find(fits)?;
    let nearly = |part: u32, full: u32| part * 10 >= full * 9;
    (nearly(width, full_width) || nearly(height, full_height)).then_some(full_height)
}

/// Name cropped pictures by their class.
pub(crate) fn classify_dimensions(input: &str, matches: &mut [MatchSpan]) {
    for m in matches {
        if m.property == Property::ScreenSize
            && let Some(text) = input.get(m.start..m.end)
            && let Some((width, height)) = dimensions(text)
        {
            let scan = scan_of(text);
            // A phone's upright video is named by its short side.
            let (long, short) = (width.max(height), width.min(height));
            if let Some(class) = class_of(long, short) {
                m.value = format!("{class}{scan}");
            } else if height > width {
                m.value = format!("{width}{scan}");
            }
        }
    }
}

/// Whether the number that ends at `end` is a width: the 1920 in `1920x1080`
/// or `1920 x 1080`, not the 2017 in `2017x264`, a year and a codec without a
/// dot between them.
pub(crate) fn is_width(input: &[u8], end: usize) -> bool {
    let rest = input.get(end..).unwrap_or_default();
    let rest = rest.strip_prefix(b" ").unwrap_or(rest);
    let Some((b'x' | b'X' | b'*', rest)) = rest.split_first() else {
        return false;
    };
    let rest = rest.strip_prefix(b" ").unwrap_or(rest);
    let height = rest.iter().take_while(|b| b.is_ascii_digit()).count();
    let is_codec = matches!(&rest[..height], b"264" | b"265" | b"266");
    (3..=4).contains(&height) && !is_codec
}

#[cfg(test)]
mod tests {
    use crate::hunch;

    fn screen(input: &str) -> Option<String> {
        let map = hunch(input).to_flat_map();
        map.get("screen_size")
            .and_then(|v| v.as_str())
            .map(String::from)
    }

    #[test]
    fn test_1080p() {
        assert_eq!(screen("Movie.1080p.mkv"), Some("1080p".into()));
    }

    #[test]
    fn test_720p() {
        assert_eq!(screen("Movie.720p.mkv"), Some("720p".into()));
    }

    #[test]
    fn test_4k() {
        assert_eq!(screen("Movie.4K.mkv"), Some("2160p".into()));
    }

    #[test]
    fn test_2160p() {
        assert_eq!(screen("Movie.2160p.mkv"), Some("2160p".into()));
    }

    #[test]
    fn test_1080i() {
        assert_eq!(screen("Movie.1080i.mkv"), Some("1080i".into()));
    }

    #[test]
    fn test_explicit_1920x1080() {
        assert_eq!(screen("Movie.1920x1080.mkv"), Some("1080p".into()));
    }
}

#[cfg(test)]
mod regression_tests {
    use crate::hunch;

    fn screen(input: &str) -> Option<String> {
        let map = hunch(input).to_flat_map();
        map.get("screen_size")
            .and_then(|v| v.as_str())
            .map(String::from)
    }

    #[test]
    fn test_480p_in_brackets() {
        let input = "[Kaylith] Zankyou no Terror - 04 [480p][B4D4514E].mp4";
        assert_eq!(screen(input), Some("480p".into()));
    }
}
