//! Tests for token-matching constraints (not_before, not_after, etc.)
//!
//! These exercise the branching logic in `pipeline/clues/matching.rs` through
//! the full pipeline, using known TOML rules that have these constraints.

use hunch::hunch;

// ── not_before / not_after ────────────────────────────────────────────

#[test]
fn not_before_blocks_match() {
    // "HD" has not_before = ["dvd"] in source rules — "HD-DVD" should NOT
    // produce source: "HD" (it should produce "HD-DVD" via compound match).
    let r = hunch("Movie.HD-DVD.mkv");
    assert_eq!(r.source(), Some("HD-DVD"));
}

#[test]
fn not_after_blocks_match() {
    // "WEB-DL" should be recognized as a compound source.
    let r = hunch("Show.S01E01.WEB-DL.720p.mkv");
    assert_eq!(r.source(), Some("Web"));
}

// ── Audio profile ────────────────────────────────────────────────────

#[test]
fn requires_nearby_satisfied() {
    // "DTS-HD.MA" is a compound that gives audio_profile: "Master Audio".
    let r = hunch("Movie.DTS-HD.MA.1080p.BluRay.mkv");
    assert_eq!(r.audio_codec(), Some("DTS-HD"));
    let ap = r.first(hunch::Property::AudioProfile);
    assert_eq!(ap, Some("Master Audio"));
}

// ── Side effects ─────────────────────────────────────────────────────

#[test]
fn side_effect_emits_extra_property() {
    // "HDR" should emit video_profile side effect along with "other".
    let r = hunch("Movie.2160p.UHD.BluRay.HDR.HEVC.mkv");
    let other = r.other();
    assert!(
        other.contains(&"HDR10"),
        "HDR should emit other: HDR10: {other:?}"
    );
}

// ── Compound window matching ─────────────────────────────────────────

#[test]
fn compound_two_token_match() {
    // "WEB-DL" is a 2-token compound (WEB + DL via dash separator).
    let r = hunch("Show.S01E01.WEB-DL.1080p.H264-GROUP.mkv");
    assert_eq!(r.source(), Some("Web"));
}

#[test]
fn compound_three_token_match() {
    // "DTS-HD.MA" is a 3-token compound (DTS + HD + MA).
    let r = hunch("Movie.1080p.DTS-HD.MA.BluRay.x264-GROUP.mkv");
    assert_eq!(r.audio_codec(), Some("DTS-HD"));
    let ap = r.first(hunch::Property::AudioProfile);
    assert_eq!(ap, Some("Master Audio"));
}

// ── Streaming service ────────────────────────────────────────────────

#[test]
fn tech_only_rule_skips_title_zone() {
    // "AMZN" in the tech part of a name is a streaming service, not title.
    let r = hunch("Show.S01E01.AMZN.WEB-DL.1080p.mkv");
    assert_eq!(r.streaming_service(), Some("Amazon Prime"));
    assert_eq!(r.title(), Some("Show"));
}

// ── Title ────────────────────────────────────────────────────────────

#[test]
fn reclaimable_match_yields_to_title() {
    // "The Flash" stays the title when the name has tags after it.
    let r = hunch("The.Flash.S01E01.720p.mkv");
    assert_eq!(r.title(), Some("The Flash"));
}
