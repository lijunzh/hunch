# Accuracy and Limitations

## How accurate hunch is

On 226 names that it isn't tuned on, hunch gets **90.7%** completely right: the
title, and the season, episode, date or year (December 2026, hunch after
v2.10.1). The names come from the parser tests of
[Sonarr](https://github.com/Sonarr/Sonarr) and
[Radarr](https://github.com/Radarr/Radarr), so many are hard cases. They are only
counted, never read to fix something.

`python3 .github/scripts/exam.py <hunch program>` repeats the test.

## How hunch is checked

- **hunch's own set decides what is right:** several hundred invented names in
  the forms that people's libraries have, labelled by hand
  ([`hunch.yml`](https://github.com/lijunzh/hunch/blob/main/tests/fixtures/hunch.yml)). hunch reads all of them
  correctly, and every fixed bug adds names.
- **Two other sets warn when something changes:** guessit's test cases, and
  4,404 generated names from [Kinolune](https://github.com/DenisHumen/kinolune).
  A change fails the tests when any name gets better or worse without a note of
  it.

## Compared with guessit

hunch is inspired by [guessit](https://github.com/guessit-io/guessit), but
matching it is not the goal. Where the two disagree, hunch prefers what is more
useful for real media libraries.

On the 226 names above:

| | hunch | guessit 4.5.5 | guessit-js 5.5.1 |
|---|---|---|---|
| Names completely right | **90.7%** | 85.0% | 85.0% |
| Time per name | 0.04 ms | 2.4 ms | 0.9 ms |
| Made for | Rust, command line | Python, command line | JavaScript, WASM, command line |
| Reads the files of a folder together | yes | no | no |
| Says how sure it is | yes | no | no |
| Can be told whether a name is a film or an episode | no | yes | yes |
| License | MIT | LGPL-3.0 | LGPL-3.0 |

hunch alone is right on 22 of these names, guessit alone on 9. Both miss 12.
[guessit-js](https://github.com/opensubtitles/guessit-js) is OpenSubtitles' port
of guessit. The times are processor time on an M4 Max, without the start of the
program. `python3 .github/scripts/exam.py <hunch program> <guessit program>`
repeats the first row.

hunch passes **1,311 of the 1,629 cases (80.5%)** in the test suite of guessit
v4.5.5 (December 2026, hunch after v2.10.1). By property:

| Property | Right |
|---|---|
| `video_codec` | 98.4% |
| `source` | 97.0% |
| `season` | 96.3% |
| `type` | 96.2% |
| `episode` | 94.6% |
| `release_group` | 91.3% |
| `title` | 90.9% |
| `episode_title` | 77.6% |
| `subtitle_language` | 76.9% |

`cargo test compatibility_report --release -- --ignored --nocapture` prints the
whole table.

These differences are on purpose, so they don't count as wrong above:

| Case | Property | guessit | hunch | Why |
|---|---|---|---|---|
| `mpeg4-AVC` | `video_profile` | Advanced Video Codec High Definition | (none) | AVC is the H.264 codec name, not the AVCHD camcorder format (#237) |
| `Star Wars: Episode IV - A New Hope (2004)`, `Show Name - Other Name - 02`, `Justin Timberlake - MTV Video Music Awards 2013` | `title`, `alternative_title` | Title ends at the dash; the rest is an alternative title | The whole name is the title | Before an episode, date or year, the text after a dash is nearly always part of the name (`Demon Slayer - Kimetsu no Yaiba - S01E01`), and the short title finds the wrong work in a lookup. A single dash before a tag is kept for the same reason, which guessit's suite counts as wrong in a few more cases |

## What hunch can't read

Some names can't be read reliably by a deterministic, offline parser that sees
only the name. The rest of this page shows the main kinds; it is not a complete
list.

### Extras in folders with other names

Trailers, featurettes and other extras have the type `extra` when they are
in a folder that media servers use for them (`Trailers/`, `Featurettes/`,
`Behind The Scenes/`, `Deleted Scenes/`, `Extras/`, `Bonus/`, `特典映像/`), or
end in `-trailer`, `-featurette` and so on. The title is the film's or show's,
and the file's own name is the `bonus_title`:

```text
Night Ferry (2017)/Featurettes/On the Set.mkv
  → title=Night Ferry, bonus_title=On the Set, other=Featurette, type=extra
```

The list is closed, so a folder with another name (`Making Of/`) is not
recognized. Some names are also names of collections: `Interviews/`,
`Scenes/`, `Shorts/`, `Clips/` and `Other/` only count when the folder above
has a year, a season or tags in its name.

### Sample / preview clips

A clip in a `Sample/` or `Samples/` folder is not told apart from real media: it
has the type `movie` or `episode`, never `extra`.

```text
Night Ferry (2017)/Samples/Sample1.mkv
  → title=Sample1, type=movie, year=2017
```

**Why this is low priority:** sample files are typically release
artifacts rather than meaningful library entries. Reliable detection
would require special-casing many filename and directory conventions
that vary across release groups.

### Ambiguous special / episode cross-references

Some filenames contain both special markers (`SP`) and episode markers
(`EP`), where the episode number refers to a related TV episode rather
than the file itself.

```text
movie/.../[Detective Conan][Tokuten BD][SP02][TV Series EP1080][BDRIP][1080P][H264_FLAC].mkv
  → type=episode, episode=1080  (EP1080 is a cross-reference, not this file's episode)
```

**Why this remains difficult:** distinguishing "this file is episode
1080" from "this file references episode 1080" requires semantic
understanding beyond hunch's current deterministic filename heuristics.

### Numbers such as 101 in season folders

`Season 2/205.mkv` can be episode 5 of season 2 or episode 205 of a show that
counts its episodes through. hunch reads it as episode 5, except in season 1:
many shows, anime above all, count on in one season for years, so
`Season 1/101.mkv` is episode 101. The same goes for a number behind the show's
name, if a folder has that name: `Dark Harbor/Season 2/Dark Harbor 205.mkv`.

The other files in the folder can tell, so use `--batch` or `--context`:

- Beside `Season 2/199.mkv`, `Season 2/205.mkv` is episode 205.
- In season 1, `101.mkv` is episode 1 if the numbers in the folder begin at 101.

Numbers with four digits are episodes, too (`Season 1/1005.mkv`), except from
1920 to 2039, because those look like years. Two to four episodes in one file,
such as `205-206.mkv`, follow the same rules; a longer run needs a marker like
`S02E05-E10`.

### Names with nothing but a number

`1936.mkv` can be a show or a film called "1936", or something from that year.
hunch reads a year and no title, with `low` confidence. The number is the title
if something says that it's a show: a season or an episode (`1936.S02E05.mkv`), a
season's folder (`1936/Season 2/05.mkv`), "Complete Series", or a folder of the
same name among shows (`TV Shows/1936/1936 - Low Tide.mkv`).

### Numbered films without a year

`Harbor Collection/01 - Night Ferry (2017).mkv` is a film, because episodes
rarely have a year in brackets. Without it, `Harbor Collection/01 - Night Ferry.mkv`
looks just like an episode of a show, and is read as one.

### Malformed filenames

hunch assumes that a name has some structure to recover. From a name without
any, such as `asdf_final2(1).mkv`, it takes what is left as the title and
reports `low` confidence.

### Very long inputs

Two limits keep the cost of one name bounded, whatever it contains. Real
files don't reach either.

- **Length:** at most 4,096 bytes are read. A longer path loses its outermost
  folders; a file name that is longer by itself loses its end.
- **Episode runs:** the episodes in one name expand to at most 2,000 numbers.
  A run that would go past that keeps only its first and last episode, so
  `Show.S01E01-E9999.mkv` gives `[1, 9999]`.
