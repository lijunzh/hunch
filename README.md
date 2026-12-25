# 🔍 Hunch

[![CI](https://img.shields.io/github/actions/workflow/status/lijunzh/hunch/ci.yml?branch=main&label=CI&logo=github)](https://github.com/lijunzh/hunch/actions/workflows/ci.yml)
[![Crates.io](https://img.shields.io/crates/v/hunch.svg)](https://crates.io/crates/hunch)
[![Docs](https://img.shields.io/docsrs/hunch)](https://docs.rs/hunch)
[![License](https://img.shields.io/crates/l/hunch.svg)](https://github.com/lijunzh/hunch/blob/main/LICENSE)

**hunch reads the file name of a movie, TV episode or anime and returns what it
says as data:** title, year, season, episode, codec and more than 50 properties
in all. It works offline, as a command line tool and as a Rust library.

## Goal

Get the title, year, season and episode right on the names people really have,
so that media apps don't have to clean them up first. When a name isn't clear,
hunch should say so instead of guessing silently.

The same input always gives the same result, without a network or a database.
hunch is inspired by [guessit](https://github.com/guessit-io/guessit) and
measured against it, with rules of its own:
[how accurate it is, and what it can't read](https://lijunzh.github.io/hunch/user-guide/known-limitations.html).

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

**A whole library:** `hunch --batch /path/to/tv/ -r -j` prints one JSON object per
media file, with `_confidence` (`high`, `medium` or `low`). The files of a folder
help to read each other.

**From Python or another language:** keep one `hunch -j -` open, write one name
per line and read one line of JSON for each. Start with the
[example in Python](https://lijunzh.github.io/hunch/user-guide/user-manual.html#from-python-or-another-language).

**Songs in folders** (from version 2.12 on): `Harbor Lights/Night Ferry (2017)/03 - Low
Tide.flac` has the type `music`, with artist, album, year and track. So does an album's
name that says `FLAC` or `MP3` (after version 2.14.0). See
[Music](https://lijunzh.github.io/hunch/user-guide/user-manual.html#music).

**Films and episodes, if you know which:** `hunch --type movie "Night Ferry 13.mkv"`
is the film "Night Ferry 13", `--type episode` makes it episode 13.

**Audiobooks, podcasts, music videos and sport** (from version 2.13 on) look like
other types, so say what they are: `hunch --type audiobook "The Night Ferry by Mara
Quill.m4b"`. See [If you know the
type](https://lijunzh.github.io/hunch/user-guide/user-manual.html#if-you-know-the-type).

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
assert_eq!(result.episode(), Some(3));
```

## More

- [User Manual](https://lijunzh.github.io/hunch/user-guide/user-manual.html): every option and property, and what stays stable
- [Rust API](https://docs.rs/hunch) · [Changelog](https://github.com/lijunzh/hunch/blob/main/CHANGELOG.md) · [Security](https://github.com/lijunzh/hunch/blob/main/SECURITY.md)
- [Contributing](https://github.com/lijunzh/hunch/blob/main/CONTRIBUTING.md): report a name that hunch gets wrong, or fix it
