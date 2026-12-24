# 🔍 Hunch

[![CI](https://img.shields.io/github/actions/workflow/status/lijunzh/hunch/ci.yml?branch=main&label=CI&logo=github)](https://github.com/lijunzh/hunch/actions/workflows/ci.yml)
[![Crates.io](https://img.shields.io/crates/v/hunch.svg)](https://crates.io/crates/hunch)
[![Docs](https://img.shields.io/docsrs/hunch)](https://docs.rs/hunch)
[![License](https://img.shields.io/crates/l/hunch.svg)](https://github.com/lijunzh/hunch/blob/main/LICENSE)

**A fast, offline media filename parser: title, year, season, episode, codec,
language and more than 50 properties in all, from messy file names.**

Inspired by Python's [guessit](https://github.com/guessit-io/guessit), but a
parser of its own, with its own rules. The same name always gives the same
result: no network, no database, one binary, and only linear-time regexes
(ReDoS-immune).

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

**From Python or another language:** keep one `hunch -j -` open, write one name
per line and read one line of JSON for each. Start with the
[example in Python](https://lijunzh.github.io/hunch/user-guide/user-manual.html#from-python-or-another-language).

**Videos from YouTube:** `Official Trailer`, `Full Movie` and the like are no part
of the title, and trailers have the type `extra`. See
[Titles of videos](https://lijunzh.github.io/hunch/user-guide/known-limitations.html#titles-of-videos).

### Library

```bash
cargo add hunch
```

```rust
use hunch::hunch;

let result = hunch("The.Walking.Dead.S05E03.720p.BluRay.x264-DEMAND.mkv");
assert_eq!(result.title(), Some("The Walking Dead"));
assert_eq!(result.season(), Some(5));
assert_eq!(result.episode(), Some(3));
```

## Documentation

| Document | What's there |
|---|---|
| [**User Manual**](https://lijunzh.github.io/hunch/user-guide/user-manual.html) | Every option and property, whole libraries, the Rust API with examples, what stays stable |
| [**Accuracy and Limitations**](https://lijunzh.github.io/hunch/user-guide/known-limitations.html) | How accurate hunch is, how it compares with guessit, what it can't read |
| [**API Reference**](https://docs.rs/hunch) | Every type and function |
| [**Changelog**](https://github.com/lijunzh/hunch/blob/main/CHANGELOG.md) | What changed in each version, and how to move from 1.x to 2.x |
| [**Contributing**](https://github.com/lijunzh/hunch/blob/main/CONTRIBUTING.md) | Report a name that hunch gets wrong, or fix it |
| [**Security**](https://github.com/lijunzh/hunch/blob/main/SECURITY.md) | Report a vulnerability |
