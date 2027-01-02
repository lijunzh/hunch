# User Manual — Hunch

> Every option and property, the Rust API, and what stays stable. To install
> hunch, see [the first page](../introduction.md).

---

## CLI Usage

### Basic

One name, or several:

```bash
hunch "The.Walking.Dead.S05E03.720p.BluRay.x264-DEMAND.mkv"
hunch "Movie.2024.1080p.mkv" "Show.S01E01.mkv"
```

To use hunch from a program of yours, or for a long list of names, start with
[From Python or another language](#from-python-or-another-language).

### Cross-file context

For CJK, anime, or ambiguous filenames, sibling files improve accuracy:

```bash
# Single file with context from its directory
hunch --context ./Season1/ "(BD)十二国記 第13話「月の影 影の海　終章」(1440x1080 x264-10bpp flac).mkv"

# Batch mode: parse a show with all its seasons (mutual context)
hunch --batch "Dark Harbor/" --recursive --json

# Recursive batch: parse an entire media library (RECOMMENDED)
hunch --batch /path/to/tv/ --recursive --json
hunch --batch /path/to/movies/ --recursive --json
```

> **💡 Important:** For media libraries, always use `--batch --recursive` from the
> library root (e.g., `tv/`, `movies/`) rather than running `--batch` on
> each subdirectory individually. The `--recursive` flag preserves full relative
> paths like `tv/Anime/Show/Extra/Menu.mkv`, which gives the parser
> critical context from directory names (`tv/`, `Anime/`, `Season 1/`)
> for accurate type detection and title extraction.
>
> Without `--recursive`, files in deep subdirectories lose their path context.
> For example, `Extras/On the Set.mkv` would be classified as a movie,
> but `tv/Anime/Show/Extras/On the Set.mkv` is an extra of "Show", because
> the parser sees the folder it belongs to.
>
> Start at the show's folder or above it. From `--batch "Dark Harbor/Season 2/"`,
> hunch can't see the show's name, so files such as `05.mkv` get no title.

### Options

| Flag | Description |
|---|---|
| `--context <DIR>` | Use sibling files for better title detection |
| `--batch <DIR>` | Parse all media files in a directory |
| `-r`, `--recursive` | Recurse into subdirectories (with `--batch`). Symlinks are skipped (loop-safe, sandbox-safe), and traversal stops at 32 levels deep. |
| `--type <TYPE>` | What you know the names to be ([more](#if-you-know-the-type)). Films, shows and songs can do without it |
| `--style <STYLE>` | More rules for names of one kind, such as `anime` ([more](#if-the-names-are-anime)) |
| `-j`, `--json` | How results are printed: one line of JSON each, with [`_filename` and `_confidence`](#scripts-and-ai-agents). Without it, each is JSON over several lines. (`--batch` is about which files are read, not how they are printed.) |
| `--json -` | Read the names from standard input, one per line ([example](#from-python-or-another-language)) |
| `-v`, `--verbose` | Enable debug logging |

### If you know the type

hunch tells films, episodes and songs apart by itself. If you know which one a name
is, say so, because some names leave it open:

```bash
hunch --type movie "Night Ferry 13.mkv"    # the film "Night Ferry 13"
hunch --type episode "Night Ferry 13.mkv"  # episode 13 of "Night Ferry"
```

- **What the name says clearly counts more:** `S01E05`, `Episode 5`, ` - 05`, `S02` or
  a season's folder make it an episode also with `--type movie`. Trailers and other
  extras stay extras.
- **With `movie`, no other number counts an episode:** `Harbor Collection/01 - Night
  Ferry.mkv` is the film "Night Ferry".
- **With `episode`, a number or a part counts even if it could belong to a film:**
  `Night Ferry 5.mkv`, `Night Ferry Part 2.mkv`.

Some other types look like one of these, so hunch can only read them if you say what
they are:

```bash
hunch --type audiobook "The Night Ferry by Mara Quill.m4b"
hunch --type sport --json - < matches.txt
```

| Type | What hunch takes it for without `--type` | What it gives |
|---|---|---|
| `music_video` | A film, or an episode if it has a number in front | `artist`, `title` |
| `audiobook` | A song, or a film if the name has no sound file's ending | `author`, `title`; for the parts of a book `track` and `disc`, too |
| `podcast` | A song, an episode, or a film | `title` (the podcast's), `episode` or `date`, `episode_title` |
| `sport` | A film, an episode, or an extra (`Final`) | `title` (the league or event), `date` or `episode` (the round), `episode_title` (the game) |
| `music` | A film, if the name has no sound file's ending and doesn't [say how it is stored](#music) | `artist` and `title`, or `album` if the name says what its sound is, such as `[FLAC]` |

- **These are first versions.** On small sets of real names, 70 to 80 of 100 are
  read right. `_confidence` is `medium` at most, except for sound files read as
  `music`.
- **An audiobook's name rarely says which side is the author.** hunch takes the one
  that looks more like a person's name. If both do, it takes the first:
  `Low Tide - Mara Quill` has the author "Low Tide".
- **A league and its game need something between them,** such as a year, a day, a
  number or a dash. `Harbor League All-Star Game 2017` has the title "Harbor League All-Star Game".
- **With `music`, every name is read as a song or an album,** also one that looks
  like an episode.
- **Folders help:** `Mara Quill/The Night Ferry/03.mp3`, `Harbor Talk/Season
  2/12 - Low Tide.mp3`. Other folders between a show and its episodes, such as
  `Week 12/`, are taken for the show.
- **A whole folder can have a type, too** (after v2.16.3): `hunch --batch Audiobooks
  --recursive --type audiobook`. It counts for every file. The files beside an
  episode still help with its title. `movie` doesn't work with `--batch` yet, and
  no type works with `--context`.

### If the names are anime

hunch reads anime without being told. Some ways to name it mean something else in other
names, though, so they only count if you say that the names are anime (after v2.16.3):

```bash
hunch --style anime "[Group] Night Ferry #05 [1080p].mkv"   # episode 5 of "Night Ferry"
hunch --batch Anime --recursive --style anime --json
```

| With `--style anime` | Is |
|---|---|
| `#05` | Episode 5. Without it, part of a title, as in `Harbor Bus #17` |
| `【灯笼字幕组】★10月新番★[夜航渡轮/Night Ferry][05][1080p][招募翻译]` | Episode 5 of "夜航渡轮", with "Night Ferry" as `alternative_title`. Full-width brackets count as brackets, and a `/` between two titles starts no folder if it is in brackets or has spaces around it |
| `[24END]`, `[01-12 合集]`, `第01-12话`, `★剧场版★`, `[1119]` | The episodes, and a film |
| `Creditless Opening`, `NCOP1a`, `ED2`, `Trailer 2`, `Teaser`, `Preview`, `PV 1`, `CM 02` | An `extra` of the show, with what it is in `episode_details` (`PV` for trailers, teasers and previews) |
| `[9Tides]`, `[灯笼]` and the like in front | The `release_group`, whatever it looks like, unless it says something else, such as `[BD 1080p]`, `[EP05]` or `[05]`. A show whose title is in brackets, `[Night Ferry] S01E05`, gets its title as group, too |

- **It is no type:** hunch still says whether a file is an episode, a film or an extra. If
  you know that, too, add `--type`. Don't use `--type episode` for a folder that also has films.
- **A clear mark counts more:** `S02E05 #17` and ` - 05 #17` are episode 5.
- **Only for anime.** Films called `… #2` or `The Last Trailer` are read wrong with it, and
  so are the few films of an anime that are numbered like that: `Night Ferry the Movie #2`.
  `--type movie` doesn't change that, because `#2` then counts as clearly as `S01E02`.
- **For films, shows and extras so far.** With `--type music`, `audiobook` and the other types
  that are read by themselves, a style changes nothing.

### Scripts and AI agents

With `--json`, each result is one JSON object per line. Besides the parsed
properties, it carries fields that start with an underscore:

| Field | Meaning |
|---|---|
| `_filename` | The input exactly as given. With `--batch`, the file's name; with `--batch --recursive`, its path from the folder |
| `_confidence` | `high`, `medium` or `low`: how sure hunch is of the title and the type ([what they mean](#confidence)). On `low`, give the path from the show's or film's folder (`Dark Harbor/Season 2/05.mkv`) or use `--batch --recursive` from there, or check the result before acting on it |
| `_error` | Only with `hunch --json -`: why this line has no result. There is no other field then |

With `--batch`, files whose names are not valid UTF-8 are skipped, with a
warning on stderr.

The exit code is 0 if the names were read, also when the confidence is `low`; 1 if no
name was given, or a folder is missing or has no media files; and 2 for a wrong option.

```bash
$ hunch --json "The Matrix (1999) {imdb-tt0133093}.mkv"
{"_confidence":"high","_filename":"The Matrix (1999) {imdb-tt0133093}.mkv","container":"mkv","imdb_id":"tt0133093","mimetype":"video/x-matroska","title":"The Matrix","type":"movie","year":1999}
```

Plex/Jellyfin-style database tags (`{tmdb-…}`, `{imdb-tt…}`,
`[tvdbid-…]`) come back as `tmdb_id`, `imdb_id` and `tvdb_id`, so a
renamed library can be matched to its database entries without a lookup.

#### From Python or another language

Keep one `hunch --json -` open for all names (hunch 2.11 or later). It reads them
from standard input, one name or path per line, and answers each at once with
one line of JSON. The rules are loaded only once that way, not for every name.
In Python:

```python
import json
import subprocess

hunch = subprocess.Popen(
    ["hunch", "--json", "-"],
    stdin=subprocess.PIPE,
    stdout=subprocess.PIPE,
    encoding="utf-8",
)

def parse(name):
    hunch.stdin.write(name.replace("\n", " ") + "\n")
    hunch.stdin.flush()
    return json.loads(hunch.stdout.readline())

print(parse("Night.Ferry.2017.1080p.mkv")["year"])     # 2017
print(parse("Dark Harbor/Season 2/205.mkv")["title"])  # Dark Harbor

hunch.communicate()  # closes its input, which ends it
```

For names in a file, the shell is enough: `hunch --json - < names.txt`.

- **Every line gets exactly one answer,** in the same order. An empty line is
  answered like `hunch --json ""`, and a line that is not valid UTF-8 with
  `{"_error":"not valid UTF-8"}`.
- **Each name is read by itself,** without the other lines as context. For the
  files of a folder, `--batch` is more accurate.
- **Read each answer before you write the next name,** or read them in a second
  thread. If nobody reads, hunch stops when the pipe is full, and both programs
  wait for each other.
- **A line break in a name** would make two names of it, so replace it, as the
  example does.
- **`-` only works as `hunch --json -`,** without other names, `--context` or
  `--batch`. A file that is really called `-` is `./-`.

### Logging

Hunch uses the [`log`](https://docs.rs/log) crate for diagnostic output.
This is invaluable for debugging misparses.

```bash
# Debug level via --verbose
hunch --verbose "Movie.2024.1080p.BluRay.x264-GROUP.mkv"

# Fine-grained control via RUST_LOG
RUST_LOG=hunch=trace hunch "Movie.2024.1080p.mkv"
```

| Level | What it shows |
|---|---|
| `debug` | Pipeline stage transitions, match counts, title decisions |
| `trace` | Every match span, conflict evictions, zone rule filtering |

---

## Library API

### Basic usage

```rust
use hunch::hunch;

fn main() {
    let result = hunch("The.Walking.Dead.S05E03.720p.BluRay.x264-DEMAND.mkv");
    assert_eq!(result.title(), Some("The Walking Dead"));
    assert_eq!(result.season(), Some(5));
    assert_eq!(result.episode(), Some(3));
    assert_eq!(result.source(), Some("Blu-ray"));
    assert_eq!(result.video_codec(), Some("H.264"));
    assert_eq!(result.release_group(), Some("DEMAND"));
    assert_eq!(result.container(), Some("mkv"));
}
```

### Cross-file context

```rust
use hunch::hunch_with_context;

fn main() {
    let result = hunch_with_context(
        "(BD)十二国記 第13話「月の影 影の海　終章」(1440x1080 x264-10bpp flac).mkv",
        &[
            "(BD)十二国記 第01話「月の影 影の海　一章」(1440x1080 x264-10bpp flac).mkv",
            "(BD)十二国記 第02話「月の影 影の海　二章」(1440x1080 x264-10bpp flac).mkv",
        ],
    );
    assert_eq!(result.title(), Some("十二国記"));
}
```

### If you know the type (added in v2.13.0)

```rust
use hunch::{MediaType, hunch_as};

let book = hunch_as("The Night Ferry by Mara Quill.m4b", MediaType::Audiobook);
assert_eq!(book.author(), Some("Mara Quill"));
assert_eq!(book.title(), Some("The Night Ferry"));
```

`Pipeline::run_as` does the same ([which types there are](#if-you-know-the-type)).
`MediaType::Extra` changes nothing. `Pipeline::run_batch_as` is for
[whole directories](#whole-directories) (after v2.16.3); with `MediaType::Movie` it still reads each
file by itself.

### Pipeline reuse

A `Pipeline` of your own does the same as `hunch()`. The rules are compiled
once per program, on the first call (about 20 ms), and every later call uses
them, so both are equally fast:

```rust
use hunch::Pipeline;

fn main() {
    let pipeline = Pipeline::new();
    let filenames = vec!["Movie.2024.mkv", "Show.S01E01.mkv"];

    for name in filenames {
        let result = pipeline.run(name);
        println!("{name}: {result}"); // as JSON
    }
}
```

### Whole directories

`run_batch` parses all files of one directory, each with the others as
context. The results are the same as calling `run_with_context` for every
file, but each file is matched only once, so large directories stay fast:

```rust
use hunch::Pipeline;

fn main() {
    let pipeline = Pipeline::new();
    let files = ["Show.S01E01.720p.mkv", "Show.S01E02.720p.mkv"];

    for (file, result) in files.iter().zip(pipeline.run_batch(&files, None)) {
        println!("{file}: {:?}", result.title());
    }
}
```

### Confidence

| | When | Of real names, right |
|---|---|---:|
| `high` | A film's year, a season and an episode, or a database id is in the name, or the files beside it agree on the title | 95% |
| `medium` | Only a season or tags such as `1080p` set the title off, the episode is a guess from a bare number, or the name has a second title, as in `Night Ferry aka Nachtfähre` | 73% |
| `low` | Nothing but a date sets the title off, it can be two titles in one (`暗い港 Dark Harbor`, `Night Ferry - The Return`), or it is only a word such as `Film` or `OVA` in a name with a date and no season, whatever the files beside it say | 65% |

A `low` title often isn't misread, but a film database may not find it as it is:
search for its parts, too. This is about films and shows; for songs see
[Music](#music). Up to version 2.14.0 the confidence counted tags, so `Dark Harbor -
S01E05.mkv` was `medium` and `Night.Ferry.1080p.BluRay.x264.mkv` was `high`.

```rust
use hunch::{hunch, Confidence};

fn main() {
    let result = hunch("ambiguous_file.mkv");
    match result.confidence() {
        Confidence::High   => println!("Confident parse"),
        Confidence::Medium => println!("Reasonable parse"),
        Confidence::Low    => println!("Check it, or give the path from the show's folder"),
        // `Confidence` is `#[non_exhaustive]` so future variants land
        // without forcing a major-version bump. Add a wildcard arm to
        // your `match`es:
        _                  => println!("Unknown confidence level"),
    }
}
```

### Media-type checks (added in v2.0.0)

Three convenience helpers route a result to the right downstream lookup
(e.g., TMDb for movies vs. TVDb for episodes) without an explicit
`MediaType` import:

```rust
use hunch::hunch;

fn main() {
    let r = hunch("Breaking.Bad.S05E16.720p.BluRay.x264-DEMAND.mkv");
    if r.is_episode() {
        // route to TVDb
    }
    if r.is_movie() {
        // route to TMDb
    }
    if r.is_extra() {
        // bonus content / specials / NCOP / NCED — may not have a DB entry
    }
}
```

`is_music()` (added in v2.12.0) does the same for songs. All of them return `false` when the media type is unknown (rather than
defaulting to a guess). Callers that need to distinguish "definitely
not X" from "unknown" should use
[`media_type()`](https://docs.rs/hunch/latest/hunch/struct.HunchResult.html#method.media_type)
directly.

### Bit rate and MIME type (added in v2.0.0)

Bit rates are split by their unit (`Kbps` → audio, `Mbps` → video). The MIME
type is derived from the container extension:

```rust
use hunch::hunch;

fn main() {
    let r = hunch("Movie.2024.DD5.1.448Kbps.x264.5.5Mbps.mp4");
    assert_eq!(r.audio_bit_rate(), Some("448Kbps"));
    assert_eq!(r.video_bit_rate(), Some("5.5Mbps"));
    assert_eq!(r.mimetype(),       Some("video/mp4"));
}
```

MIME type returns `None` when the container is unknown rather than
fabricating a value — callers that need a fallback should provide it
at the call site.

### Full API reference

See **[docs.rs/hunch](https://docs.rs/hunch)** for all
[`Property`](https://docs.rs/hunch/latest/hunch/enum.Property.html)
variants and
[`HunchResult`](https://docs.rs/hunch/latest/hunch/struct.HunchResult.html)
accessors.

---

## What stays stable

hunch follows [Semantic Versioning](https://semver.org/) for its Rust API,
which is everything that `src/lib.rs` exports. Within `2.x` it doesn't break: no
public item is removed or renamed, and no signature changes. No breaking release
is planned.

These can change in any minor or patch release. The changelog names the changes
that users notice, and [Upgrading](#upgrading) the ones that apps have to look at:

- **The result for a name.** Better rules give a different title, episode or
  type for some names. That is the point of an update.
- **The confidence of a name**, and which properties a name gives.
- **New values and fields:** new variants of `Property`, `MediaType` and
  `Confidence` (they are `#[non_exhaustive]`, so a `match` needs a `_` arm), and
  new JSON fields, which programs should ignore if they don't know them.
- **The wording and layout** of what the program prints for people.

JSON fields of `hunch --json` are not renamed or removed without a note in the
changelog under "CLI output".

---

## Upgrading

From 2.0 or 2.1, your code stays as it is: none of their functions was removed or
renamed. `cargo update --package hunch` is enough, with Rust 1.88 or later, unless your
`Cargo.toml` pins a version. What changes is how some names are read.

### Compare your own names

Before you switch, run both versions over your library and look at what differs. Put the
version you have in place of 2.1.0. This needs [`jq`](https://jqlang.org), which takes
out the confidence, because that differs for many names:

```bash
cargo install hunch --version 2.1.0 --root old
cargo install hunch --root new

for version in old new; do
  $version/bin/hunch --batch /path/to/library/ --recursive --json |
    jq --compact-output 'del(._confidence)' | sort > $version.jsonl
done
diff old.jsonl new.jsonl
```

If your app stores results, read the names again after the update.

### What an app may have to change

| Since | What is different | What to do |
|---|---|---|
| 2.3.0 | **A film's part belongs to its title, if a year follows.** `Night Ferry Part Two (2017).mkv` was "Night Ferry" with `part` 2. Now it is "Night Ferry Part Two", without `part` | Don't add `part` to a film's title, and don't rely on it to sort films |
| 2.3.0 | **A title keeps its dash.** `Night Ferry - The Return (2017).mkv` was "Night Ferry", with "The Return" as `alternative_title` | Don't put the two together yourself |
| 2.6.0 | **A cropped picture has the `screen_size` of its class:** `1920x804` is `1080p`, no longer `804p` | Check your own rounding. Sizes that aren't cropped keep their height: `1920x1200` is `1200p` |
| 2.8.0, 2.12.0 | **Most trailers, samples and videos in folders such as `Extras/` have the type `extra`,** no longer `movie` or `episode`. Their `title` is the film's or show's, if the path names it | Check the type before you add a film or an episode |
| 2.9.0 | **In a season's folder, 205 is episode 5:** `Dark Harbor/Season 2/205.mkv` was episode 205 | Drop your own correction, if you have one |
| 2.10.0 | **Only the film's or show's own folder gives the year:** `Added 2024/Night Ferry.mkv` has none, no longer 2024 | Nothing, unless you relied on it |
| 2.12.0 | **Songs have the type `music`,** and `--batch` lists them, too. Since 2.15.0 so do albums such as `Harbor Lights - Night Ferry (2017) [FLAC]`, which have no `title` | Leave out `music` if you only want videos |
| 2.14.0 | **A number of two digits behind the title is an episode:** `Night Ferry 13.mkv`. It stays a film if a year follows, as in `Night Ferry 13 (2017).mkv`, or in a folder such as `Movies/` | If you know what the library holds, [say so](#if-you-know-the-type) |
| 2.14.0 | **`year` is a list more often:** `Dark Harbor (2011-2017) S01E05.mkv` gives `[2011, 2017]`. In Rust, `year()` gives the first, 2011, where it gave 2017 | Accept a list in JSON |
| 2.15.0 | **`subtitle_language` is a name, no longer a code:** "German" instead of `deu`, "English" instead of `en`. Only `mul` and `und` stay | Compare it with [the names](#fixed-values) |
| 2.15.0 | **The confidence says how sure hunch is of the title and the type,** no longer how many tags it found. `Night Ferry (2017).mkv` went from `low` to `high`, `Night.Ferry.1080p.BluRay.x264.mkv` from `high` to `medium` | Look again at what your app does [at each level](#confidence) |

The [changelog](https://github.com/lijunzh/hunch/blob/main/CHANGELOG.md) has every
change. No option brings the old readings back: `--old-core` and `with_old_core()` were
only in 2.14.0. To stay on a version for now, pin it: `hunch = "=2.1.0"`.

From 1.x, a few names in the Rust API changed, too: see
[2.0.0 in the changelog](https://github.com/lijunzh/hunch/blob/main/CHANGELOG.md#200---2026-04-20).

---

## All properties

A property that a name gives more than once comes back as a JSON array:
`Show.S01E02E03.mkv` has `"episode": [2, 3]`.
Which values `source`, `other` and the like can have is in [Fixed
values](#fixed-values).

### Structural (always unambiguous)

| Property | Example value | Example input |
|---|---|---|
| `title` | The Walking Dead | `The.Walking.Dead.S05E03` |
| `season` | 5 | `S05E03` |
| `episode` | 3 | `S05E03` |
| `year` | 2024 | `Movie.2024.1080p` |
| `date` | 2024-03-15 | `Show.2024.03.15` |
| `container` | mkv | `movie.mkv` |
| `mimetype` | video/x-matroska | (from the container) |
| `type` | movie / episode / extra / music | (inferred). With [`--type`](#if-you-know-the-type) also music_video / audiobook / podcast / sport |

### Video

| Property | Example value | Example input |
|---|---|---|
| `video_codec` | H.264 | `x264` |
| `screen_size` | 1080p | `1080p` |
| `frame_rate` | 23.976fps | `23.976fps` |
| `color_depth` | 10-bit | `10bit` |
| `video_profile` | High 10 | `Hi10P` |
| `video_api` | DXVA | `DXVA` |
| `aspect_ratio` | 2.400 | `1920x800` |

### Audio

| Property | Example value | Example input |
|---|---|---|
| `audio_codec` | AAC | `AAC` |
| `audio_channels` | 5.1 | `5.1ch` |
| `audio_profile` | Master Audio | `DTS-HD.MA` |
| `audio_bit_rate` | 320Kbps | `320kbps` |
| `video_bit_rate` | 19.1Mbps | `19.1mbps` |

### Source & Edition

| Property | Example value | Example input |
|---|---|---|
| `source` | Blu-ray | `BluRay` |
| `streaming_service` | Netflix | `NF` |
| `edition` | Director's Cut | `Directors.Cut` |
| `other` | Proper, 3D, Remux, ... | `PROPER`, `3D`, `Remux` |

#### HDR

The dynamic range is reported in `other`, always with these values:

| Value | In the name |
|---|---|
| HDR10 | `HDR10`, `HDR` |
| HDR10+ | `HDR10+`, `HDR10Plus`, `HDR10P` |
| Dolby Vision | `DV`, `DoVi`, `Dolby.Vision` |
| HLG | `HLG`, `HDR.HLG` |
| Standard Dynamic Range | `SDR` |

A name with several tags gives several values: `DV.HDR10` is Dolby Vision and
HDR10. A name without one gives none, which doesn't mean that the video is SDR.

### Release metadata

| Property | Example value | Example input |
|---|---|---|
| `release_group` | DEMAND | `1080p-DEMAND` |
| `website` | www.example.com | `[www.example.com]` |
| `crc32` | ABCD1234 | `[ABCD1234]` |
| `uuid` | a1b2c3d4-e5f6-7890-abcd-ef1234567890 | `a1b2c3d4-e5f6-7890-abcd-ef1234567890` |
| `size` | 1.4GB | `1.4GB` |
| `proper_count` | 1 | `PROPER` |
| `version` | 2 | `v2` |

### Database ids and volume

| Property | Example value | Example input |
|---|---|---|
| `imdb_id` | tt0133093 | `{imdb-tt0133093}`, `tt0133093` |
| `tmdb_id` | 12345 | `{tmdb-12345}` |
| `tvdb_id` | 67890 | `{tvdb-67890}`, `[tvdbid-67890]` |
| `volume` | 3 | `vol.3` |

### Episode details

| Property | Example value | Example input |
|---|---|---|
| `episode_title` | Low Tide | `Show.S01E02.Low.Tide.720p` |
| `film_title` | James Bond | `James_Bond-f17-Goldeneye` |
| `alternative_title` | Nachtfähre | `Night Ferry (Nachtfähre) (2017)`, `Night Ferry aka Nachtfähre (2017)` |
| `bonus` | 1 | `x01` |
| `bonus_title` | On the Set | `Night Ferry (2017)/Featurettes/On the Set.mkv` |
| `episode_details` | Special | `Special` |
| `episode_format` | Minisode | `Minisode` |
| `episode_count` | 6 | `Show 1 of 6` |
| `season_count` | 5 | `Season.2of5` |
| `absolute_episode` | 17 | `Show - 17 (S02E05)` |
| `week` | 12 | `Week.12` |
| `film` | 17 | `James_Bond-f17-Goldeneye` |
| `disc` | 1 | `Disc.1` |
| `cd` | 2 | `CD2` |
| `cd_count` | 3 | `3CDs` |
| `part` | 1 | `Part.1` |

### Language

| Property | Example value | Example input |
|---|---|---|
| `language` | English | `English` |
| `subtitle_language` | French | `VOSTFR`, `sub.French` |
| `country` | US | `US` |

From version 2.16 on, the flags in a subtitle file's dotted suffixes are reported in `other`:
`forced` and `foreign` give **Forced Subtitles**; `sdh` and `cc` give **Hearing Impaired**,
as does `hi` beside another language. `Film.en.sdh.forced.srt` gives both.
Alone, `hi` still means Hindi. `default` is not reported. This applies to
subtitle files with a recognized extension, not to names without one.

### Music

hunch reads songs from version 2.12 on. A sound file has the type `music`, and
its folders say whose song it is:

```text
Harbor Lights/Night Ferry (2017)/03 - Low Tide.flac
  → artist=Harbor Lights, album=Night Ferry, year=2017, track=3, title=Low Tide
```

| Property | Example value | Example input |
|---|---|---|
| `artist` | Harbor Lights | `Harbor Lights/Night Ferry/03 - Low Tide.flac` |
| `album` | Night Ferry | the same |
| `album_artist` | Various Artists | `Various Artists/Harbor Hits/06 - Mara Quill - Low Tide.mp3` |
| `track` | 3 | `03 - Low Tide.flac` |
| `author` | Mara Quill | `The Night Ferry by Mara Quill.m4b` with [`--type audiobook`](#if-you-know-the-type) |
| `disc` | 2 | `CD2/03 - Low Tide.flac`, `203 - Low Tide.flac` |

- **`album_artist` is only there** if the song has an artist of its own.
- **The form is the one that Plex and Jellyfin use,** `Artist/Album/Song`, with
  or without a year behind the album and a folder for each disc.
- **A name without folders says less.** `Harbor Lights - Low Tide.mp3` is read,
  but hunch can't know when the artist stands behind the song.
- **A file can repeat what its folders say,** as Lidarr and Bandcamp write it:
  `Harbor Lights/Night Ferry/Harbor Lights - Night Ferry - 03 - Low Tide.flac`
  gives the same.
- **hunch guesses at a folder above `Artist - Album`.** In
  `Harbor Lights/Night Ferry - Fog/` it is the artist's, in
  `Backup/Harbor Lights - Night Ferry/` it isn't. Common names such as
  `Downloads` are known, and a year between the two, `[FLAC]` or the song's own
  name can tell. Otherwise the folder above counts as the artist, and the
  confidence is `medium` at most.
- **What only says what an upload is, is left out of the title** (from the version
  after 2.14.0 on), if it stands in brackets at the end: `(Official Video)`,
  `[Lyrics]`, `(HD)`. `(Remix)`, `(Live)` and `(feat. Mara Quill)` stay.
- **A site's address is left out of the title too** (from the version after 2.16.1 on),
  if it stands in brackets at the end: `[www.example.com]`, `{example.org}`. Only an
  address is: `[Marlow]` and `(Mr. Quill)` stay.
- **`edition` is what the album's folder says,** such as "2011 Remaster".
- **An album's name is enough if it says how the music is stored** (from the version
  after 2.14.0 on): `FLAC`, `MP3`, a bit rate such as `320 kbps`, `24Bit` or `96kHz`.
  `Harbor Lights - Night Ferry (2017) [FLAC]` has the type `music`, an `artist` and
  an `album`, but no `title`. It stays a film, an episode or an extra if hunch
  finds a sign of one, such as `1080p`, `x264`, `HDR`, `BluRay`, `WEB-DL`, a season,
  an episode's number, `Trailer`, a database id or a video's ending. A folder's name
  with a slash behind it is read as before.
- **Sound files are** `.aac`, `.aif`, `.aiff`, `.ape`, `.dff`, `.dsf`, `.flac`,
  `.m4a`, `.m4b`, `.mp3`, `.oga`, `.ogg`, `.opus`, `.wav`, `.wma` and `.wv`.
  Audiobooks are read as music, too.
- **Some are episodes or belong to a film:** those with an episode's mark
  (`S01E05`, or `Episode 12` without a track in front), with a database id, in a
  folder called `Season 1`, or in one called `Podcasts` if hunch finds an
  episode's number or a day in the name. So do most names of releases, which have
  dots for spaces and end with their codec: `Night.Ferry.2017.x264.AAC`.
- **`--batch` reads sound files, too,** each by itself. It leaves out those
  called `theme`, such as `theme.mp3`, which media servers play behind the menu
  of a film or show.
- **Videos of songs** are read as films, unless you [say what they
  are](#if-you-know-the-type). So are albums whose name has neither a sound file's
  ending nor a word such as `[FLAC]`.

### Fixed values

These properties only give values from this list, always written like this, so a
program can compare them as text.

| Property | Values |
|---|---|
| `type` | movie, episode, extra, music, music_video, audiobook, podcast, sport |
| `_confidence` | high, medium, low |
| `source` | Analog HDTV, Blu-ray, Camera, Digital Master, Digital TV, DVD, HD, HD Camera, HD Telecine, HD Telesync, HD-DVD, HDTV, Pay-per-view, Satellite, Screener, Telecine, Telesync, TV, Ultra HD Blu-ray, Ultra HDTV, VHS, Video on Demand, Web, Workprint |
| `streaming_service` | A&E, Amazon Prime, Apple TV+, Crave, Crunchyroll, DC Universe, Disney+, DramaFever, HBO Max, Hulu, iQIYI, iTunes, MBC, Netflix, Paramount+, Peacock, Viki, Vudu, WeTV, Youku |
| `edition` | Alternative Cut, Anniversary Edition, Assembly Cut, Collector, Criterion, Deluxe, Director's Cut, Director's Definitive Cut, Extended, Fan, Festival, Final Cut, IMAX, Limited, Redux, Remastered, Restored, Rogue Cut, Special, Theatrical, Ultimate, Uncensored, Uncut, Unrated |
| `other` | 2in1, 3D, Audio Fixed, Behind the Scenes, BT.2020, Clip, Colorized, Complete, Converted, Deleted Scene, Documentary, Dolby Vision, Dual Audio, Dubbed, East Coast Feed, Extras, Fan Subtitled, Fast Subtitled, Featurette, Fix, Forced Subtitles, Full HD, Half Over Under, Half Side By Side, Hardcoded Subtitles, HD, HDR10, HDR10+, Hearing Impaired, High Frame Rate, High Quality, High Resolution, HLG, Hybrid, Internal, Interview, Line Audio, Line Dubbed, Low Definition, Mic Dubbed, Micro HD, Multi Audio, Mux, NTSC, Obfuscated, Open Matte, Original Animation DVD, Original Aspect Ratio, Original Video, Over Under, PAL, Preair, Proof, Proper, Read NFO, Reencoded, Region 0, Region 1, Region 2, Region 3, Region 4, Region 5, Region 6, Region C, Remux, Repost, Revised, Rip, Sample, Scene, Screener, SECAM, Short, Side By Side, Standard Dynamic Range, Straight to Video, Sync Fixed, Trailer, Ultra HD, Upscaled, Virtual Reality, West Coast Feed, Widescreen, XXX |
| `video_codec` | AV1, DivX, H.263, H.264, H.265, MPEG-2, RealVideo, VC-1, VP7, VP8, VP9, Xvid |
| `video_profile` | Advanced Video Codec High Definition, High, High 10, High 4:2:2, High 4:4:4 Predictive, High Efficiency Video Coding, Scalable Video Coding |
| `color_depth` | 8-bit, 10-bit, 12-bit |
| `video_api` | DXVA |
| `audio_codec` | AAC, Dolby Atmos, Dolby Digital, Dolby Digital Plus, Dolby TrueHD, DTS, DTS-HD, DTS:X, FLAC, LPCM, MP2, MP3, Opus, PCM, Vorbis |
| `audio_profile` | Atmos, Dolby Digital Plus, DTS:X, EX, Extended Surround, High Efficiency, High Quality, High Resolution Audio, Low Complexity, Master Audio, TrueHD |
| `audio_channels` | 1.0, 2.0, 5.1, 7.1 |
| `episode_details` | CM, ED, Final, Interview, Menu, NCED, NCOP, OAD, ONA, OP, OVA, Pilot, Premiere, PV, Special, Tokuten, Unaired |
| `episode_format` | Minisode |
| `language` | Arabic, Bengali, Bulgarian, Catalan, Chinese, Croatian, Czech, Danish, Dutch, English, Finnish, Flemish, French, German, Greek, Hebrew, Hindi, Hungarian, Indonesian, Italian, Japanese, Kannada, Korean, Malayalam, Norwegian, Polish, Portuguese, Romanian, Russian, Serbian, Spanish, Swedish, Tamil, Telugu, Thai, Turkish, Ukrainian, Vietnamese, mul, und |
| `subtitle_language` | Arabic, Basque, Bengali, Bulgarian, Catalan, Chinese, Croatian, Czech, Danish, Dutch, English, Estonian, Finnish, French, Galician, German, Greek, Hebrew, Hindi, Hungarian, Indonesian, Italian, Japanese, Kannada, Korean, Latvian, Lithuanian, Malay, Malayalam, Norwegian, Polish, Portuguese, Portuguese (Brazil), Romanian, Russian, Serbian, Simplified Chinese, Slovak, Slovenian, Spanish, Swedish, Tamil, Telugu, Thai, Traditional Chinese, Turkish, Ukrainian, Vietnamese, mul, und |
| `country` | AU, CA, GB, NZ, US |

- **`mul` means several languages** that the name doesn't list (`MULTi`), **`und`**
  that the name doesn't say which (`SUBBED`, `Dual.Audio`).
- **`edition` of an album** is what its folder says, not a value from this list.
- **Not a list, but always one form:** `screen_size` is a height with `p` or `i`
  (`1080p`, `576i`), `frame_rate` a number with `fps`, and `container` a file's
  ending in small letters.
- **An update can add values.** One that is renamed is in the changelog under "CLI
  output". A program should have an answer for a value it doesn't know.

---

## FAQ

### Why is the title wrong?

The title ends where the first year, episode or tag such as `1080p` begins. In a
name without any of them, its end is a guess. Give hunch more to go by:

- **The path from the show's or film's folder,** `Dark Harbor/Season 2/05.mkv`
  instead of `05.mkv`.
- **The whole library,** with `--batch --recursive`. See
  [Cross-file context](#cross-file-context).
- **The type,** if you know it: [`--type`](#if-you-know-the-type), and for anime
  [`--style anime`](#if-the-names-are-anime).

If it is still wrong, please [report the name](https://github.com/lijunzh/hunch/issues/new?template=failed_parse.yml).

### Why is the year detected as title content?

Year-like numbers (e.g., "2001" in "2001.A.Space.Odyssey.1968") are
ambiguous. With `--context` or `--batch`, a year that opens the name and is
the same in every sibling is read as title. Anywhere else, as in
`Show (2008) - S01E01`, a shared year stays the year.

### How fast is it?

Loading the rules takes about 20 ms, once per program. After that a name takes
20 to 60 µs on an Apple M4 Max, so `--batch` spends most of its time listing
the folders when they are on a network drive. A program with many names should
[keep hunch open](#from-python-or-another-language) instead of starting it for
each. All regex is linear-time. No backtracking, ever.

At most 4,096 bytes of an input are read, the longest path Linux accepts, so
one name costs tens of milliseconds at worst. See
[Known Limitations](known-limitations.md#very-long-inputs).

### Does it work with non-Latin scripts?

Yes. CJK, Cyrillic, Arabic filenames all work. Cross-file context
(`--context` / `--batch`) significantly improves CJK title extraction.

### How do I debug a misparse?

```bash
hunch --verbose "problematic.filename.mkv"
# or for maximum detail:
RUST_LOG=hunch=trace hunch "problematic.filename.mkv"
```

The trace output shows every match, eviction, and decision. You don't need it to
[report a wrong name](https://github.com/lijunzh/hunch/issues/new?template=failed_parse.yml): the
name and what you expected are enough.
