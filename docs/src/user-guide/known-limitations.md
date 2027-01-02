# Accuracy and Limitations

## How accurate hunch is

On 226 names that it isn't tuned on, hunch gets **88.9%** completely right: the
title, and the season, episode, date or year (December 2026, hunch
v2.15.0). The names come from the parser tests of
[Sonarr](https://github.com/Sonarr/Sonarr) and
[Radarr](https://github.com/Radarr/Radarr), so many are hard cases. They are only
counted, never read to fix something.

`python3 .github/scripts/exam.py <hunch program>` repeats the test.

A larger test has 278,580 names of releases and files from OpenSubtitles' list,
which were only counted, too. Right means title, type and year for a film, and
show, type, season and episode for an episode. The names aren't published.

| Names completely right | Names | hunch 2.15.0 | hunch 2.14.0 | guessit 4.5.5 |
|---|---:|---:|---:|---:|
| Films | 197,838 | **89.9%** | 89.3% | 88.2% |
| Episodes | 80,742 | **89.7%** | 89.4% | 89.1% |
| Films, with the [type](user-manual.md#if-you-know-the-type) given | 197,838 | **90.0%** | 89.6% | 88.8% |
| Episodes, with the type given | 80,742 | **90.9%** | 90.5% | 89.4% |

## How hunch is checked

- **hunch's own set decides what is right:** several hundred invented names in
  the forms that people's libraries have, labelled by hand
  ([`hunch.yml`](https://github.com/lijunzh/hunch/blob/main/tests/fixtures/hunch.yml)). hunch reads all of them
  correctly, and every fixed bug adds names. Those for anime are in
  [`anime.yml`](https://github.com/lijunzh/hunch/blob/main/tests/fixtures/anime.yml), and the ones
  it still gets wrong in a list beside it.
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
| Names completely right | **88.9%** | 85.0% | 85.0% |
| Time per name | 0.04 ms | 2.4 ms | 0.9 ms |
| Made for | Rust, command line | Python, command line | JavaScript, WASM, command line |
| Reads the files of a folder together | yes | no | no |
| Says how sure it is | yes | no | no |
| Can be told whether a name is a film or an episode | yes | yes | yes |
| License | MIT | LGPL-3.0 | LGPL-3.0 |

hunch alone is right on 19 of these names, guessit alone on 10. Both miss 15.
[guessit-js](https://github.com/opensubtitles/guessit-js) is OpenSubtitles' port
of guessit. The times are processor time on an M4 Max, without the start of the
program. `python3 .github/scripts/exam.py <hunch program> <guessit program>`
repeats the first row.

hunch passes **1,329 of the 1,629 cases (81.6%)** in the test suite of guessit
v4.5.5 (December 2026, hunch v2.15.0). By property:

| Property | Right |
|---|---|
| `video_codec` | 98.4% |
| `source` | 97.0% |
| `type` | 96.4% |
| `season` | 95.6% |
| `episode` | 95.6% |
| `release_group` | 91.3% |
| `title` | 91.6% |
| `episode_title` | 81.5% |
| `subtitle_language` | 76.9% |

`cargo test compatibility_report --release -- --ignored --nocapture` prints the
whole table. Eight of the wrong types are samples (`….sample.mkv`), which hunch
calls extras.

These differences are on purpose, so they don't count as wrong above:

| Case | Property | guessit | hunch | Why |
|---|---|---|---|---|
| `mpeg4-AVC` | `video_profile` | Advanced Video Codec High Definition | (none) | AVC is the H.264 codec name, not the AVCHD camcorder format (#237) |
| `Star Wars: Episode IV - A New Hope (2004)`, `Show Name - Other Name - 02`, `Justin Timberlake - MTV Video Music Awards 2013` | `title`, `alternative_title` | Title ends at the dash; the rest is an alternative title | The whole name is the title | Before an episode, date or year, the text after a dash is nearly always part of the name (`Demon Slayer - Kimetsu no Yaiba - S01E01`), and the short title finds the wrong work in a lookup. A single dash before a tag is kept for the same reason, which guessit's suite counts as wrong in a few more cases |

## Trade-offs

A change that repairs many names can make a few others worse. These are the main forms that
real names have and that read worse now than in an earlier version. If one of them matters
to you, please [tell us](https://github.com/lijunzh/hunch/issues/new?template=failed_parse.yml).

| Since | Name | Before | Now | Real names | What helps |
|---|---|---|---|---:|---|
| 2.14.0 | `Terminal 12.mkv`, `[Group] The 12 Lanterns [1080p].mkv` | The films "Terminal 12" and "The 12 Lanterns" | Episode 12 of "Terminal" and "The" | 93 | `--type movie`, a year |
| 2.14.0 | `Harbor.Cam.2017.1080p.WEB-DL.mkv`, `Harbor Pal.mkv` | "Harbor Cam", "Harbor Pal" | "Harbor" | 17 | |
| 2.14.0 | `Night.Harbor.13.Low.Tide.mkv`, `Night.Harbor.(2011).Part.02.HDTV.mkv` | Episodes 13 and 2 | Films | 16 | `--type episode` |
| 2.14.0 | `Night.Harbor.3D.2017.1080p.BluRay.mkv` | "Night Harbor", 3D | "Night Harbor 3D" | 13 | |
| 2.14.0 | A language in front of other words: `Night Harbor (English) BR.mkv` | "Night Harbor", in English | "Night Harbor (English) BR" | 12 | |
| 2.14.0 | `Night Harbor Final.mkv`, `… Special.mkv` | "Night Harbor", an extra | The film "Night Harbor Final" | 9 | |
| 2.14.0 | `The.Old.German.2017.1080p.mkv` | "The Old German" | "The Old", in German | 7 | |
| 2.14.0 | `netflix-Night Harbor_S01E02_Low Tide.mkv` | "Night Harbor", from Netflix | "netflix-Night Harbor" | 4 | |
| 2.14.0 | `Night Harbor (Complete).mkv` | A film | An episode | 3 | `--type movie` |
| 2.14.0 | `ARA.Night.Harbor.S01E01.1080p.mkv` | "ARA Night Harbor" | "Night Harbor", in Arabic | 3 | |
| 2.14.0 | `Night Harbor FINAL 2021.mkv`, `Harbor Final 2 (2013).mkv` | Films | Extras, without "Final" in the title | 2 | `--type movie` |
| 2.15.0 | `Harbor aka Night Ferry (1976).mkv` | "Harbor aka Night Ferry" | "Harbor", with "Night Ferry" as `alternative_title` | 4 | |
| 2.16.3 | `Dark.Harbor.1986-Quill.528p.mkv` | The release group "Quill" | `528p`, no group | 1 | |

The number says how many of 276,633 real names of films and shows lost their title, type, year,
season or episode that way, and in the last row the release group. Losses in other properties
weren't counted. About 15 more in 2.14.0 and 3 in 2.12.0 are single cases. For comparison, 2.14.0
repaired 3,973 of these names. They may be looked at while hunch is improved; on names
that are only counted, 2.14.0 repaired 13 for each one it made worse.

Songs, albums and files read together were counted on other names:

| Since | Name | Before | Now | Seen in | What helps |
|---|---|---|---|---|---|
| 2.15.0 | `Harbor Lights - 1917 (Original Motion Picture Soundtrack)/01 - Low Tide.flac` | The artist and the whole album | The album "Harbor Lights" from 1917, no artist | 4 of about 244,000 albums | |
| 2.16.0 | `Mara Quill Night Ferry [FLAC] 2017/Mara Quill - Night Ferry - 01 - Low Tide.flac` | The artist, but a wrong title and no track | The title and track, but no artist | 1 of 10,027 folders | |
| 2.16.0 | `Harbor Lights/Live at Pier 2017 - 2018/01 - Low Tide.flac` | "Live at Pier 2017" from 2018 | "Live at Pier 2017 - 2018", no year | Real albums' names in folders made for the test; no real folder | |
| 2.16.1 | `3 (Tamil) - Night Ferry.mp4` | "Night Ferry" as `alternative_title` | Only "3", in Tamil | 9 of 563,809 videos and songs | `--type music` |
| 2.16.3 | `01-mara_quill_(feat_joe_marlow)-tide.mp3` | "mara quill (feat joe marlow)-tide" | "mara quill (feat joe marlow)" | 1 of 168,498 songs | |
| 2.16.3 | `Mara Quill - Low Tide (Harbor Mashup)-Dirty.mp3` | "Low Tide (Harbor Mashup)-Dirty" | "Low Tide (Harbor Mashup)" | 1 of 168,498 songs | |
| 2.16.3 | `Night Ferry (2017)/Subs/17_Indonesian.srt` with `--batch`, behind 15 and 16 | "Night Ferry", as episode 17 | The film "17 Indonesian" | 30 files in 15 film folders | |

An empty last column means that we know of no option that helps. Losses that we have seen
only in made-up names are in the [changelog](https://github.com/lijunzh/hunch/blob/main/CHANGELOG.md),
under "Trade-offs" of each version.

## What hunch can't read

Some names can't be read reliably by a deterministic, offline parser that sees
only the name. The rest of this page shows the main kinds; it is not a complete
list. If hunch gets a name wrong that isn't of these kinds, please
[report it](https://github.com/lijunzh/hunch/issues/new?template=failed_parse.yml).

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

A sample is an extra, too, if its own name says so: `sample.mkv`, a release's
name that begins or ends with the word, and `Sample/nf-sample.mkv`. It has
`other=Sample` and keeps its season, episode and tags. `Sample (2019).mkv` is a
film, and a word hunch can't tell from a title stays in it (`Night Ferry
sample.mkv`). A folder called `Sample/` alone isn't enough, because some
releases have the film itself in it.

### Titles of videos

What people add to a title on YouTube is left out from hunch 2.12 on, if the
name has the video's id, as yt-dlp writes it (most are recognized), or words such as `Official
Trailer` and `Full Movie`. Trailers and clips have the type `extra`:

```text
Night Ferry ｜ Official Trailer HD ｜ Harbor Films [dQw4w9WgXcQ].mp4
  → title=Night Ferry, other=[Trailer, HD], type=extra
```

- **Many videos don't name their show.** Save each playlist into a folder of
  its own and use `--batch`: hunch takes the title that the names share, if
  they have an episode's number or `Full Episode`.
- **Without the video's id, names from a library stay as they are:** those with
  an episode, a codec, a source, a release group or a database id
  (`Night Ferry - S01E05 - The Short Film.mkv`).
- **The first part counts as the title.** `Mara Quill ｜ Night Ferry ｜ Full
  Movie` gives "Mara Quill".
- **Videos of songs** are read as films, unless you [say what they
  are](user-manual.md#if-you-know-the-type). Sound files are read as
  [music](user-manual.md#music).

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

### Numbers without a marker

`Night Ferry 13.mkv` can be episode 13 of a show or the 13th film of a series.
Read alone, hunch goes by what such names mostly are:

| Name | Read as |
|---|---|
| `Night Ferry 05.mkv`, `Night Ferry 13.mkv` | Episode 5, episode 13 |
| `Night Ferry 5.mkv` | The film "Night Ferry 5" |
| `Night Ferry 13 (2017).mkv` | The film "Night Ferry 13" |
| `Movies/Night Ferry 13.mkv`, `Night Ferry 13/Night Ferry 13.mkv` | The film "Night Ferry 13" |
| `Night Ferry 205.mkv` | Season 2, episode 5 |

With `--batch`, files that are numbered one after another are episodes.

So a film like `Terminal 12.mkv` is read as an episode, unless its year, its
folder or [`--type movie`](user-manual.md#if-you-know-the-type) says that it is a
film.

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

### Numbered films without a year

`Harbor Collection/01 - Night Ferry (2017).mkv` is a film, because episodes
rarely have a year in brackets. Without it, `Harbor Collection/01 - Night Ferry.mkv`
looks just like an episode of a show, and is read as one, unless you say
`--type movie`.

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
