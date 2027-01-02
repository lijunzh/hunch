# 🔍 Hunch

[![CI](https://img.shields.io/github/actions/workflow/status/lijunzh/hunch/ci.yml?branch=main&label=CI&logo=github)](https://github.com/lijunzh/hunch/actions/workflows/ci.yml)
[![Crates.io](https://img.shields.io/crates/v/hunch.svg)](https://crates.io/crates/hunch)
[![Docs](https://img.shields.io/docsrs/hunch)](https://docs.rs/hunch)
[![License](https://img.shields.io/crates/l/hunch.svg)](https://github.com/lijunzh/hunch/blob/main/LICENSE)

**hunch reads the file name of a movie, TV episode, anime or song and returns what
it says as data:** title, year, season, episode, artist, codec and more than 50
properties in all. It works offline, as a command line tool and as a Rust library.

## Goal

Get the title, year, season and episode right on the names people really have,
so that media apps don't have to clean them up first. When a name isn't clear,
hunch should say so instead of guessing silently.

The same input always gives the same result, without a network or a database.
hunch is inspired by [guessit](https://github.com/guessit-io/guessit) and
measured against it, with rules of its own.

**Used by** [remux](https://github.com/lostb1t/remux), a media server with a
Jellyfin-compatible API, and by [mediarr](https://github.com/matthewnessworthy/mediarr),
[media-browser](https://github.com/liubsp/media-browser) and
[yokoku](https://github.com/MrEhbr/yokoku), which rename, browse and manage a media library.

## Quick Start

```bash
brew install lijunzh/hunch/hunch   # macOS/Linux
cargo install hunch                 # from source
cargo binstall hunch                # pre-built binary
```

Or download a [binary](https://github.com/lijunzh/hunch/releases/latest) for Linux,
macOS or Windows.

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

A song's folders say whose it is:

```bash
$ hunch "Harbor Lights/Night Ferry (2017)/03 - Low Tide.flac"
{
  "album": "Night Ferry",
  "artist": "Harbor Lights",
  "audio_codec": "FLAC",
  "container": "flac",
  "mimetype": "audio/flac",
  "title": "Low Tide",
  "track": 3,
  "type": "music",
  "year": 2017
}
```

Many names at once give one line of JSON each, with `_confidence` (`high`, `medium`
or `low`):

```bash
# A whole library; episodes in a folder help to read each other
hunch --batch /path/to/tv/ --recursive --json

# One name per line, from a file or another program
hunch --json - < names.txt
```

To call hunch from Python or another language, start with
[this example](https://lijunzh.github.io/hunch/user-guide/user-manual.html#from-python-or-another-language).

## What it reads

| | How well |
|---|---|
| **Movies, TV episodes, anime** | What hunch is made for: [how accurate it is](https://lijunzh.github.io/hunch/user-guide/known-limitations.html). After version 2.16.3, `--style anime` reads [a few more forms](https://lijunzh.github.io/hunch/user-guide/user-manual.html#if-the-names-are-anime) of anime names |
| **Trailers and other extras** | Have the type `extra` if they end in `-trailer`, say [`Official Trailer`](https://lijunzh.github.io/hunch/user-guide/known-limitations.html#titles-of-videos) or are in [a folder such as `Featurettes/`](https://lijunzh.github.io/hunch/user-guide/known-limitations.html#extras-in-folders-with-other-names) |
| **Songs in folders** | Good if they are sorted as `Artist/Album/03 - Song.flac`: [Music](https://lijunzh.github.io/hunch/user-guide/user-manual.html#music) |
| **Albums by name, songs from YouTube** | Weaker. Add `--type music` if the name has no sound file's ending. After version 2.14.0, `FLAC` or `MP3` in an album's name is [mostly enough](https://lijunzh.github.io/hunch/user-guide/user-manual.html#music), and "(Official Audio)" is no longer part of a song's title |
| **Music videos, audiobooks, podcasts, sport** | First versions, and only with `--type`, because they look like other types |

### Limits

- **It reads names only:** not the tags inside a file, and no database. It doesn't
  rename anything either.
- **Some names can mean two things.** `Night Ferry 13.mkv` is read as episode 13. If you
  know better, say so: `--type movie` makes it the film "Night Ferry 13"
  ([all types](https://lijunzh.github.io/hunch/user-guide/user-manual.html#if-you-know-the-type)).
  With `--batch`, every type but `movie` works so far.
- **Some can't be read reliably at all:**
  [what hunch can't read](https://lijunzh.github.io/hunch/user-guide/known-limitations.html#what-hunch-cant-read).

## Rust library

```bash
cargo add hunch --no-default-features   # leaves out what only the command line needs
```

```rust
use hunch::hunch;

let result = hunch("The.Walking.Dead.S05E03.720p.BluRay.x264-DEMAND.mkv");
assert_eq!(result.title(), Some("The Walking Dead"));
assert_eq!(result.episode(), Some(3));
```

## More

- [User Manual](https://lijunzh.github.io/hunch/user-guide/user-manual.html): every option and property, and what stays stable
- [Upgrading](https://lijunzh.github.io/hunch/user-guide/user-manual.html#upgrading) from an older version: what an app may have to change
- [Rust API](https://docs.rs/hunch) · [Changelog](https://github.com/lijunzh/hunch/blob/main/CHANGELOG.md) · [Security](https://github.com/lijunzh/hunch/blob/main/SECURITY.md)
- [Contributing](https://github.com/lijunzh/hunch/blob/main/CONTRIBUTING.md): report a name that hunch gets wrong, or fix it
