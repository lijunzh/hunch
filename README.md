# 🔍 Hunch

[![CI](https://img.shields.io/github/actions/workflow/status/lijunzh/hunch/ci.yml?branch=main&label=CI&logo=github)](https://github.com/lijunzh/hunch/actions/workflows/ci.yml)
[![Crates.io](https://img.shields.io/crates/v/hunch.svg)](https://crates.io/crates/hunch)
[![Docs](https://img.shields.io/docsrs/hunch)](https://docs.rs/hunch)
[![License](https://img.shields.io/crates/l/hunch.svg)](LICENSE)

**A fast, offline media filename parser for Rust — extract title, year,
season, episode, codec, language and more than 50 properties in all from
messy filenames.**

A Rust rewrite of Python's [guessit](https://github.com/guessit-io/guessit).
Pure, deterministic, single-binary, linear-time regex only (ReDoS-immune).

The 2.x API is stable, and no breaking release is planned. See
[SECURITY.md](SECURITY.md) to report a vulnerability.

## Quick Start

```bash
brew install lijunzh/hunch/hunch   # macOS/Linux
cargo install hunch                 # from source
cargo binstall hunch                # pre-built binary
```

### CLI

```bash
$ hunch "The.Walking.Dead.S05E03.720p.BluRay.x264-DEMAND.mkv"
{
  "container": "mkv",
  "episode": 3,
  "mimetype": "video/x-matroska",
  "release_group": "DEMAND",
  "screen_size": "720p",
  "season": 5,
  "source": "Blu-ray",
  "title": "The Walking Dead",
  "type": "episode",
  "video_codec": "H.264"
}
```

For batch parsing across a media library and cross-file context for
ambiguous CJK / anime filenames, see the
[User Manual](https://lijunzh.github.io/hunch/user-guide/user-manual.html).

**From scripts and AI agents:** `hunch -j` prints one JSON object per
line, with `_confidence` (`high`, `medium` or `low`) so the caller knows
when to retry with `--context` or check the result. Plex/Jellyfin tags
such as `{tmdb-12345}` and `{imdb-tt0133093}` come back as `tmdb_id` and
`imdb_id`. See
[Scripts and AI agents](https://lijunzh.github.io/hunch/user-guide/user-manual.html#scripts-and-ai-agents).

### Library

```rust
use hunch::hunch;

let result = hunch("The.Walking.Dead.S05E03.720p.BluRay.x264-DEMAND.mkv");
assert_eq!(result.title(), Some("The Walking Dead"));
assert_eq!(result.season(), Some(5));
assert_eq!(result.episode(), Some(3));
```

## Documentation

📖 **Full documentation site:** <https://lijunzh.github.io/hunch>

| Document | What's there |
|---|---|
| [**User Manual**](https://lijunzh.github.io/hunch/user-guide/user-manual.html) | Install, CLI, library API, every property, batch parsing, cross-file context |
| [**guessit Compatibility**](https://lijunzh.github.io/hunch/user-guide/compatibility.html) | Pass rates per property, methodology |
| [**Known Limitations**](https://lijunzh.github.io/hunch/user-guide/known-limitations.html) | Edge cases that remain difficult to handle |
| [**Migrating to v2.0.0**](https://lijunzh.github.io/hunch/about/migration-v2.html) | Breaking-change guide |
| [**Design**](https://lijunzh.github.io/hunch/about/design.html) | Principles, architecture, key decisions |
| [**API Reference**](https://docs.rs/hunch) | Full Rust API docs |
| [**Changelog**](CHANGELOG.md) | Version history |

## Accuracy

hunch passes **79.8%** of guessit v4.5.5's 1,629 test cases (December
2026); per-property rates and the intentional divergences are in the
[compatibility report](https://lijunzh.github.io/hunch/user-guide/compatibility.html).
That suite is a reference, not the goal: hunch's own set of labelled names
decides what is right. Every change is checked against both, and against 4,404
generated names from [Kinolune](https://github.com/DenisHumen/kinolune), and
fails if any name gets worse unnoticed.

A monthly workflow compares the guessit copy with its latest release, and
`cargo test compatibility_report --release -- --ignored --nocapture`
reproduces the numbers. Edge cases that remain difficult are documented
under
[Known Limitations](https://lijunzh.github.io/hunch/user-guide/known-limitations.html).
