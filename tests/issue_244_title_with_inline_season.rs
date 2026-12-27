//! Regression tests for issue #244: anime filenames in bracket format
//! fail to extract title field when the title bracket contains an
//! inline season marker like `S2`.
//!
//! Symptom (v2.0.1):
//!   `[DBD-Raws][Re Zero kara Hajimeru Isekai Seikatsu S2][01]…`
//!   → title MISSING, season=2, episode=1
//!
//! Root cause: the `S2` token inside the title bracket created a
//! `Property::Season` match that overlapped the bracket. Bracket-based
//! title steps treated that overlap as a competing "claim" on the bracket
//! and skipped it as a title candidate. Those steps are gone; the names stay.

use hunch::hunch;

// ── 1. The exact case from the issue ──────────────────────────────────

#[test]
fn issue_244_headline_case() {
    let r = hunch(
        "[DBD-Raws][Re Zero kara Hajimeru Isekai Seikatsu S2][01][1080P][BDRip][HEVC-10bit][FLACx2].mkv",
    );
    assert_eq!(r.title(), Some("Re Zero kara Hajimeru Isekai Seikatsu"));
    assert_eq!(r.season(), Some(2));
    assert_eq!(r.episode(), Some(1));
    assert_eq!(r.release_group(), Some("DBD-Raws"));
}

// ── 2. With an episode in its own bracket ─────────────────────────────

#[test]
fn cjk_bracket_strips_short_season() {
    let r = hunch("[Group][Show Name S3][05][1080p].mkv");
    assert_eq!(r.title(), Some("Show Name"));
    assert_eq!(r.season(), Some(3));
}

#[test]
fn cjk_bracket_strips_long_season() {
    let r = hunch("[Group][Show Name Season 2][05][1080p].mkv");
    assert_eq!(r.title(), Some("Show Name"));
    assert_eq!(r.season(), Some(2));
}

#[test]
fn cjk_bracket_strips_double_digit_season() {
    let r = hunch("[Group][Show Name S10][05][1080p].mkv");
    assert_eq!(r.title(), Some("Show Name"));
    assert_eq!(r.season(), Some(10));
}

#[test]
fn cjk_bracket_lowercase_s2() {
    let r = hunch("[Group][Show Name s2][05][1080p].mkv");
    assert_eq!(r.title(), Some("Show Name"));
    assert_eq!(r.season(), Some(2));
}

// ── 3. Without an episode ─────────────────────────────────────────────

#[test]
fn unclaimed_bracket_strips_trailing_season() {
    let r = hunch("[Group][My Show S2][1080p][BDRip][HEVC-10bit][FLAC].mkv");
    assert_eq!(r.title(), Some("My Show"));
    assert_eq!(r.season(), Some(2));
}

// ── 4. Anti-regression: titles WITHOUT inline season markers ──────────

#[test]
fn no_season_marker_unchanged() {
    let r = hunch("[DBD-Raws][Re Zero kara Hajimeru Isekai Seikatsu][01][1080P][BDRip].mkv");
    assert_eq!(r.title(), Some("Re Zero kara Hajimeru Isekai Seikatsu"));
    assert_eq!(r.season(), None);
}

#[test]
fn mini_animation_without_season_unchanged() {
    let r = hunch(
        "[DBD-Raws][Re Zero Kara Hajimeru Break Time Otto's Diary][01][1080P][BDRip][HEVC-10bit][FLAC].mkv",
    );
    assert_eq!(
        r.title(),
        Some("Re Zero Kara Hajimeru Break Time Otto's Diary")
    );
}

// ── 5. Anti-regression: titles where the trailing `S` is genuinely     ─
//    part of the title (e.g. `S` as a name suffix, no digits after).   ─

#[test]
fn bare_s_not_stripped() {
    // `S` alone (no digits) is NOT a season marker; must not be stripped.
    let r = hunch("[Group][Battlestar Galactica S][01].mkv");
    assert_eq!(r.title(), Some("Battlestar Galactica S"));
}
