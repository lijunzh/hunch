# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/),
and this project adheres to [Semantic Versioning](https://semver.org/).

<!--
Releasing (patch or minor):
  1. Actions → "Release PR" → Run workflow. It bumps Cargo.toml/Cargo.lock,
     dates the "[Unreleased]" entries below (or lists commits since the last
     tag when it's empty) and opens a release/vX.Y.Z PR.
  2. Contributors don't write changelog lines: add theirs on that branch.
     Names that read worse than in the last release go under "### Trade-offs".
  3. Merge the PR. "Tag Release" tags it and publishes crates.io, the GitHub
     binaries and Homebrew.
By hand (majors, or a GPG-signed tag): bump Cargo.toml, move "[Unreleased]"
into "[X.Y.Z] - YYYY-MM-DD", merge, then
`git tag -s vX.Y.Z -m vX.Y.Z && git push origin vX.Y.Z`.
-->

## [Unreleased]

## [2.16.3] - 2027-01-02

Each file in a pack keeps its own episode, and with `--batch` a film's numbered subtitles and the parts of a DVD are no longer episodes. Numbered films keep their number, and heights such as `450p` are read. Of 276,633 real names 461 read differently, most of them because they now have their height.

### Changed

- The confidence is `low` if the title is only a word such as `Film`, `OVA` or `Bonus` and the name
  has a date and no season, as in `Film 1994-03-12 Low Tide.mkv`, also if the files beside it begin
  the same way.

### Fixed

- In batch mode, numbered subtitles like `Subs/2_English.srt` in a film or episode folder
  no longer add an episode number (#585).
- With a tag in brackets in front, as in `[1080P][ABC-Raws][Dark Harbor][01].mkv`, a release
  group with a hyphen is no longer the title. Nor does a tag right behind the group hide the
  title, as in `[ABC-Raws][1080P][Dark Harbor][01].mkv`.
- An unusual picture height such as `450p` is now read as the screen size
  instead of becoming the episode title.
- In bracketed names like `[Group][Harbor][Interview][1080p].mkv`, a one-word title followed by
  another bracket before tags no longer merges into `release_group`.
- Numbered films like `Night Ferry 2 (2012)` and `Night Ferry 3 (2014)` stay films in a batch,
  even when a film has a matching subtitle file.
- A single word joined by a dash right behind a closing bracket, as in `Low Tide (Live)-MARLOW.mp3`,
  is no longer part of a song's title. Words that name a recording, such as `Remix`, stay.
- A date in a folder name no longer overrides a file's own date, year or season and episode.
  An episode's title gets its capitals from the folder if only that has them.
- A semicolon behind an episode number, as in `Dark Harbor 013; 720p.mkv`, no longer
  hides the episode.
- In batch parsing, a show counting its episodes with three digits no longer splits
  them into seasons and episodes because one is missing or the pack includes 128.
- Read together, `Room 18.mkv` and `Room 45.mkv` keep their numbers in the title
  (`Room 18`, `Room 45`) instead of both becoming `Room`.
- In a folder that names a range, such as `[Group] Dark Harbor - 01-12 [1080p]`, each file has its
  own episode and the show's title. Before, every file had the whole range.
- An underscore between the word and the number is read as a space is: `Dark_Harbor_Season_2_-_05.mkv`
  is season 2, and `Dark_Harbor_Episode_6.mkv` episode 6.
- DVD segments such as `VTS_01_2.VOB` now keep the film or episode identified by their folder in batch parsing (#588).

### Trade-offs

Names that 2.16.2 read better. The main losses that real names show, in this and earlier versions,
are in tables under [Trade-offs](https://lijunzh.github.io/hunch/user-guide/known-limitations.html#trade-offs)
in the manual.

- A song whose own name is one word behind a bracket and a dash loses it:
  `01-mara_quill_(feat_joe_marlow)-tide.mp3` was "mara quill (feat joe marlow)-tide" and is
  "mara quill (feat joe marlow)". `Low Tide (Harbor Mashup)-Dirty.mp3` loses "-Dirty".
- A release group between the year and an unusual height is lost: `Dark.Harbor.1986-Quill.528p.mkv`
  has `screen_size` "528p" and no `release_group`, as names with `720p` there already did.
- With `--batch`, a film's numbered subtitles are no longer episodes, but if hunch doesn't
  recognize the language's name there, the title is the file's own: `Subs/17_Indonesian.srt`, behind
  15 and 16, was episode 17 of "Night Ferry" and is the film "17 Indonesian".
- Seen only in made-up names:
  - `[1080P][Spider-Man][Uncut][01].mkv` has the group "Spider-Man" and the title "Uncut".
  - `Dark_Harbor_Episode_4_The_Boat_1977.mkv` was a film and is episode 4.
  - With `--batch`, `Dark Harbor 05 (2017).mkv` and `Dark Harbor 06 (2018).mkv` in one folder were
    episodes 5 and 6 and are films. Written `- 05`, they stay episodes.
  - A date that only the folder has is lost if the file has a year or an episode of its own.

## [2.16.2] - 2026-12-29

A site's address is left out of song titles, iQIYI, WeTV and Youku are read as streaming services, and `25.fps` and `HFR` as frame rates. Also better at names of albums.

### Fixed

- A site's address behind a song is also left out of its title with an unusual ending behind
  `www.`, such as `[www.example.club]`, and with capitals, such as `[Example.Com]`.
- iQIYI, WeTV and Youku are read as streaming services. The short names IQ and
  YK must be in capitals before WEB, WEB-DL or WEBRip.
- Standalone album names with a genre behind the year in brackets, such as
  `Harbor Lights - Night Ferry (2017 Rock) [FLAC]` or `Night Ferry (2017 Rock) [FLAC]`, now keep
  the year without turning the genre into the album name.
- A site's address in brackets behind a song is no longer part of its title:
  `03 - Low Tide [www.example.com].mp3` is "Low Tide".
- In a name with dots, such as `Dark.Harbor-E01.Fog.mkv`, the last word of the title no longer goes to
  the release group.
- A frame rate with a dot in front of `fps`, such as `25.fps`, is now read. It stayed in the title,
  or `fps` became the release group.
- `HFR` beside other tags is now read as `other: High Frame Rate`, as in guessit.

### Trade-offs

- Seen only in made-up names: an episode's number right in front of `.90.fps` or `.00.fps` is taken
  for a part of the frame rate. `Night.Ferry.01.90.fps.mkv` was episode 1 and is a film.

## [2.16.1] - 2026-12-28

More languages are read, such as Telugu and Tamil, `BDRemux` in one word is a remux, the size of a file is no longer taken for a country, and openings and endings of a season are extras. Also better at names of albums.

### Fixed

- Album folders with a genre behind the year in brackets, such as
  `Harbor Lights - Night Ferry (2017 Rock) [FLAC]/03 - Low Tide.flac`, keep the year and drop
  the trailing bracket from the album name (while keeping edition brackets like `(2017 Remaster)`
  and preserving the genre-bracket year when another edition/remix bracket precedes it).
- Telugu, Tamil, Malayalam, Kannada and Bengali are now read as languages, and so is `JAP` for
  Japanese. They were skipped, or read as the release group at the end of a name.
  `jap` with more of a title behind it stays a word of the title: `Night Jap Ferry.mkv`.
- The `GB` of a file size with a space, such as `6.9 GB`, is no longer read as the country, and the
  `5.1` of `5.1 GB` no longer as sound channels.
- A language with the number of its audio tracks, such as `2xUkr` or `6xRus`, is now read. It was
  skipped.
- A song whose title is a row of numbers, such as `1, 2, 3`, is no longer read as track 1.
- Openings, endings, previews and menus of a season are extras, no longer episodes:
  `[ABC][Dark Harbor S4][NCOP].mkv`. A number behind them, as in `[PV][01]`, is no longer
  the episode.
- `BDRemux`, `BRRemux` and `UHDRemux` in one word now say `Remux` in `other`, and `UHDRemux` also has
  the source `Ultra HD Blu-ray`. They were read as a plain Blu-ray, or not at all.
- The languages in `Sub (Rus Eng)`, with a space in front of the bracket, are now those of the
  subtitles. They were read as audio languages.

### Trade-offs

- A video of a song loses its `alternative_title` if a language that is new in this version stands in
  brackets in front of the dash: `3 (Tamil) - Night Ferry.mp4` has the title "3" and the language
  Tamil, and no longer "Night Ferry" as second title. With `--type music` the title is "Night Ferry".
- Seen only in made-up names:
  - `Jap` behind a dash, or in capitals, cuts the title: `Night Ferry - Jap Harbor.mkv` is "Night Ferry".
  - `01, 99 Red Boats.flac` was track 1 and has no track.
  - `[OP][15].mkv`, a name without a title, was episode 15 and is an extra without a number.

## [2.16.0] - 2026-12-28

A site's address no longer sets the language, `cc` in a subtitle's name is no longer the Criterion edition, and subtitle files say if they are forced or for the hard of hearing. Also better at names of albums and songs.

### Added

- Subtitle files with suffixes such as `.en.forced.srt`, `.en.sdh.srt` or `.cc.srt` now say
  `Forced Subtitles` or `Hearing Impaired` in `other`. The title and language are read as before.

### Fixed

- Lowercase `cc` behind a dot and subtitle language/flags (such as `.cc.en` or `.HI.cc.en`) or
  alone in trailing brackets (`[cc].mkv`) is no longer read as the "Criterion" edition; uppercase
  `CC` and `Criterion` still match Criterion.
- Album folders called `24K`, `100k` or `12_22` keep their names and artist, while folders
  such as `320k` and `24_96` are still read as audio formats.
- What stands behind an album's format is no longer part of its name:
  `Harbor Lights - Night Ferry [FLAC] [Marlow]` is the album "Night Ferry".
- More ways to say how a song is stored are left out of titles and albums: `(MP3_160K)`,
  `[MP3@320kbps]` and `(Upsampled FLAC 24_96)`.
- `Slowed`, `Sped Up`, `slowed + reverb` and `TikTok Version` behind a dash say which
  version of a song it is, as `Acoustic` does: `Low Tide - Slowed.flac` is called "Low Tide -
  Slowed", no longer "Slowed" by "Low Tide".
- An album called `÷` or `+` keeps its artist in names such as `Harbor Lights - ÷ (2017)`,
  both as a song's folder and on its own with a format like `[FLAC]`.
- A range of years at the end of an album's name stays in its title, both alone and as a folder:
  `Best 1991 - 2004` now gives that album, without a release year, as `Best 1991-2004` did.
- A tag that begins with a number doesn't end a range of episodes: `Episode 4 - 720p` and
  `Episode 4 - 5.1` are episode 4, no longer a film and episodes 4 and 5. A size behind
  the episode, as in `S01E04 - 1.4GB`, is no longer its title.
- An extra in a multi-season pack now takes the season from its own name or
  the nearest season folder. Without either, it still belongs to the whole pack.
- The sample of a whole season, such as `Dark.Harbor.S03.Sample.mkv`, is an extra, no
  longer an episode.
- The ending of a site's address is no tag: `www.Harbor.fr - Night Ferry (2017) 1080p.mkv` is
  no longer French, and `.es`, `.lc` and `.tc` give no audio profile or subtitles. Wrong
  for `.fr` since 2.14.0.

### Trade-offs

- `Mara Quill Night Ferry [FLAC] 2017/Mara Quill - Night Ferry - 01 - Low Tide.flac` has the right title
  and track now, and an album without the format, but no artist any more. It happens if the folder's
  name has no dash and the file's name has artist, album, track and title.
- An album whose name ends in a year, with its year of release behind it, looks like a range of years:
  `Harbor Lights/Live at Pier 2017 - 2018/` was "Live at Pier 2017" from 2018, and is the album
  "Live at Pier 2017 - 2018" without a year.
- Seen only in made-up names: an album that is called like a usual bit rate or depth and rate (`96k`,
  `24_48`) is skipped, and a literal `(...)` in an album's folder cuts what stands behind it:
  `Night Ferry (...) Paper Boat/` is "Night Ferry".

## [2.15.0] - 2026-12-27

Reads albums by name as music, and titles of songs from YouTube, extras of anime discs and packs of seasons better. The confidence says how sure hunch is of a title. Apps that compare `subtitle_language` with codes such as `en` have to compare it with names. `--old-core` is gone.

### Changed

- **CLI output: `subtitle_language` is always an English name,** as in `language`.
  Before, the same language came as a name or as a code, depending on how the file name
  wrote it: `DESUB` gave "German", `.de.srt` "deu", `VOSTFR` "fr". Now they give
  "German", "German" and "French". **An app that compares this value with codes such as
  `en`, `fr`, `deu` or `pt-BR` has to compare it with names.** Brazilian Portuguese is
  "Portuguese (Brazil)", also for `BRSUB`, which gave "Portuguese". "Simplified Chinese",
  "Traditional Chinese", `mul` (several languages) and `und` (not said which) stay as they
  were. The same goes for `subtitle_language()` and `subtitle_languages()` in Rust. In a
  few names with a tag such as `FR.SUB` right behind the release group, the group reads
  differently.
- **CLI output: Flemish and Indonesian audio are names in `language`,** as all other
  languages: `Flemish` gave "nl-be" and `[ENG+IND]` "id". Now they give "Flemish" and
  "Indonesian". `mul` and `und` stay as they were. The same goes for `language()` and
  `languages()` in Rust.
- **The hint for a low confidence says what helps:** a path that starts at the show's
  or film's folder, or the whole library. Before, it proposed `--context .`, which
  often gives `205.mkv` in `Dark Harbor/Season 2/` no title. It now comes once, behind all
  results, and also with `--batch` and `--context`. `hunch --help` links to the manual
  and to the form for a wrong name.
- **An album's name that says how it is stored is music,** also without `--type music`
  and a sound file's ending: `Harbor Lights - Night Ferry (2017) [FLAC]` has the type
  `music`, the artist "Harbor Lights" and the album "Night Ferry". Before, it was a film
  called "Harbor Lights - Night Ferry". `FLAC`, `MP3`, `320 kbps`, `24Bit` and `96kHz`
  count, unless hunch also finds a sign of a film, an episode or an extra (`1080p`,
  `BluRay`, `S01`, `Trailer`).
  **Such a result has no `title`.** Files with a video's ending and `--batch` don't
  change. To read such a name as a film, use `--type movie`.
- **A song's title ends before a bracket that only says what the upload is:**
  `Harbor Lights - Low Tide (Official Video).m4a` is called "Low Tide". So with
  `Official Audio`, `Music Video`, `Lyrics`, `Visualizer`, `HD` and the like. `Remix`,
  `Live` and `feat.` stay, because they say which recording it is. Of 6,000 real titles
  of songs on YouTube, 56% instead of 40% are read right.
- **A number from 1900 to 1919 behind a title is a film's year,** also without round
  brackets: `Dark.Harbor.1910.mkv` is a film from 1910 and no longer season 19,
  episode 10. In a folder `Season 19/` it stays an episode, and in front of a season
  (`Dark.Harbor.1917.S01`) a part of the title. **What reads worse:** an album called
  like such a year, with a bracket behind it, loses its artist, as those called `1984`
  already did: songs in `Harbor Lights - 1917 (Original Motion Picture Soundtrack)/` are
  on the album "Harbor Lights" from 1917. That is rare, 4 of about 244,000 real albums.
- **`_confidence` and `confidence()` say how sure hunch is of the title and the type,**
  instead of counting tags. No other field changes. An app that acts on it sees:
  - **More `high`** (78% instead of 47% of 276,633 real names, 95.5% of them right):
    a film's year, or a season and an episode, is enough.
    `Night Ferry (2017).mkv` was `low`, `Dark Harbor - S01E05.mkv` `medium`.
  - **`medium` is rarer** (10% instead of 31%): a film without a year
    (`Night.Ferry.1080p.BluRay.x264.mkv` was `high`), an episode without a season, a
    season without an episode, or a name with a second title.
  - **`low` also means that a title can be two in one:** `Night Ferry - The Return
    (2017).mkv`, `暗い港 Dark Harbor S01E05.mkv`. Search for its parts, too. 11%
    instead of 21%; 65% are right.

### Fixed

- Extras in a folder with dots, underscores or brackets around its name, such as
  `...Extras`, `_Extras` or `[Extras]`, are extras of the film or show above it, as in
  `Extras`. Before, they were films or episodes.
- A bracket with only `剧场版` or `劇場版` ("theatrical film") is no longer the title or part
  of the release group: `[MoonSubs][剧场版][Paper Boat][BDrip][1080p].mkv` has the group
  "MoonSubs".
- A picture size written with spaces or `×` gives its `screen_size`: `1920 x 1080`
  and `1920×800` (cropped, so 1080p) now give 1080p, as `1920x1080` does. A year and
  a codec, as in `2017 x 264`, are still not a size.
- A picture size with an `i` or a `p` behind it gives its `screen_size`:
  `1920x1080i` and `1920 x 1080i` give 1080i, `1920x1080p` 1080p. Without spaces they
  gave none.
- `Ma10p`, the 10-bit profile of H.265 in some anime releases, gives the `color_depth`
  "10-bit", as `Hi10p` does.
- `.JPSC.ass` and `.JPTC.ass` now give Simplified and Traditional Chinese, respectively,
  just like `.SCJP.ass` and `.TCJP.ass`. The marker no longer becomes the episode title
  in names such as `Dark Harbor S01E01.JPSC.ass`.
- Episode ids and compact locale tags at the end of streaming subtitle names,
  such as `[GPWUK4XQ9].en-US` and `[645493].deDE`, no longer count as release groups.
  Eight-character groups such as `[SUBS4ALL]` still count.
- **Numbered extras of anime discs are extras, not films:** `[Menu01]`, `[Menu01_1]`,
  `[PV01]` and `[CM01]` give the same `episode_details` as without the number, and
  `[IV01]` gives the new value "Interview". `IV01` counts only in brackets, so `Dark Harbor IV`
  keeps its title, and the release group `CM8` stays one.
- **`CR` is recognized as Crunchyroll** when it appears as a streaming-service tag (case-sensitive, so titles such as `The CR Story` and `CR (2017)` stay unchanged).
- A release group in square brackets at the end keeps its dot: `AAC-[YTS.MX].mkv` and `[1080p] [YTS.MX].mkv` give "YTS.MX", no longer nothing.
- A four-digit episode number in `Ep 2012` or `Season 40/E 2012` no longer doubles as the release year.
- `episode_details` has the same letters however the name writes it: `op1` and `ncop4` give
  "OP" and "NCOP", no longer "op" and "NCop".
- An episode inside a multi-season pack takes the season in its filename or nearest
  season folder: `Dark Harbor Seasons 1-3/Season 2/05.mkv` is season 2, episode 5.
  Numbered `Specials/` under a pack with no single season keep season 0.
- **Two titles joined by "aka" are split,** also as `AKA` and `a.k.a.`:
  `Night.Ferry.AKA.Nachtfähre.2017.1080p.mkv` has the title "Night Ferry" and the
  `alternative_title` "Nachtfähre". Before, all of it was the title. In
  `Night Ferry (aka Nachtfähre) (2017).mkv` the "aka" no longer stays in the
  `alternative_title`. "Aka" with one capital stays, because it is also a word:
  `Yoru no Aka Fune`.
- A size, a frame rate or `5.1` behind a dash is no episode:
  `Night Ferry (2017) 720p - HDRip - x264 - 1.4GB.mkv` is a film.
- A sample with only a group in brackets, such as `Night Ferry (2017)/sample[ABC].mkv`,
  gets the title of its folder and no longer the group.
- `S01E04B`, `SE01E04`, the German `S1F4`, `Episodul 4` and `EPS 4` are episodes.
- A song keeps the last dot in `S.O.S.` and `Low Tide Jr.` before a space or underscore
  followed by a year, format or upload label (#448).
- A song's album no longer takes in what stands behind its folder's year, if a tag such
  as `FLAC` or `320kbps` is there: `Harbor Lights - Night Ferry (2017) MP3 320kbps [Mara]/03 -
  Low Tide.mp3` is on "Night Ferry", no longer on "Night Ferry (2017) MP3 320kbps
  [Mara]".
- In `Harbor Lights/22 (Official Video).mp3`, "22" stays the title instead of
  becoming the track number. `22 (Live).mp3` keeps "(Live)" in the title (#449).
  In front of another bracket the number is still the track: `12 (Intro).mp3` is
  track 12, "(Intro)".

- `cd1.02.Low.Tide.mp3` is track 2 of disc 1, no longer a film called "02 Low Tide". Songs that
  end in `.opus` have the `audio_codec` "Opus".

### Removed

- **`hunch --old-core` and `Pipeline::with_old_core()`,** the hidden way back to how 2.13.0
  read films and shows. They were announced for 2.14.0 only. Nothing changes for films and
  shows without them.

### Trade-offs

Besides the albums called like a year, above:

- A title that has "aka" in it by its official name is split: `Harbor aka Night Ferry (1976).mkv` has
  the title "Harbor" and "Night Ferry" as `alternative_title`.
- Seen only in made-up names: a song in an album's folder that is called a number and a version, such as
  `12 (Reprise).mp3`, has no track, because `22 (Live).mp3` is a song called "22";
  `Dark Harbor 1917 Staffel 1.mkv` loses "1917" from its title.

## [2.14.0] - 2026-12-25

Tells titles from tags in a new way, which reads more real films and shows right. `--type` now takes `movie` and `episode`, too.

### Added

- **`--type movie` and `--type episode`** settle what a name leaves open, for apps
  that know which library a file is in. `Night Ferry 13.mkv` is the film "Night
  Ferry 13", or episode 13 of "Night Ferry". A clear mark such as `S01E05` still
  makes it an episode, and a trailer stays an extra. In Rust, `hunch_as` and
  `Pipeline::run_as` take `MediaType::Movie` and `MediaType::Episode`; before,
  these two changed nothing. See [If you know the
  type](https://lijunzh.github.io/hunch/user-guide/user-manual.html#if-you-know-the-type).

### Changed

- **hunch tells titles from tags in a new way.** On 278,580 real names
  that it wasn't tuned on, films go from 88.2% to 89.3% right and shows from
  87.3% to 89.4%. 13 names read better for each one that reads worse.
  - **Numbers count episodes more often.** `Night Ferry 05.mkv`,
    `Night Ferry 13.mkv`, `Dark Harbor 13 - Low Tide.mkv` and
    `Night Ferry (2017) 05.mkv` are episodes now.
  - **Words of a title stay in it** when they are also tags:
    `The.Harbor.Collector.2017.1080p.mkv` has the title "The Harbor Collector",
    and `Lost.in.the.Amazon.2017.1080p.mkv` "Lost in the Amazon".
  - **Both years of a span** are given: `Dark Harbor (2011-2017) S01E05.mkv` has
    `"year": [2011, 2017]`. 2.13.0 gave only the last one. In Rust, `year()` is
    the first.
  - **What reads worse:** a film that ends in a number of two digits, if neither
    a year nor a folder says that it is a film, such as `Terminal 12.mkv`. With
    `--type movie` it is one; `Terminal 12 (2017).mkv` and `Movies/Terminal
    12.mkv` are films as before. Also a title that ends in a language
    (`The.Old.German.2017.mkv`), one with a number behind "Final" or "Special"
    (`Harbor Final 2 (2013).mkv`), and a number inside the title of a fansub name
    (`[Group] The 12 Lanterns [1080p].mkv`). See [Numbers without a
    marker](https://lijunzh.github.io/hunch/user-guide/known-limitations.html#numbers-without-a-marker).
  - **The way back:** `hunch --old-core`, or `Pipeline::new().with_old_core()` in
    Rust, reads films and shows as 2.13.0 did. It stays for this release only, so
    please [report](https://github.com/lijunzh/hunch/issues) names that need it.
- **With `--batch -r`, more extras get the title of their film or show.** hunch
  now decides once what each folder is: a film or show, a part of one, or only
  a place where files are kept. In `Night Ferry (2017) 1080p BluRay/`, the file
  `Promos/Promotional Film.mkv` has the title "Night Ferry".

### Fixed

- Paired subtitle tags such as `[CHS&CHT]` now report both Chinese variants.
- `--type` no longer crashes on film numbers followed by a non-ASCII title,
  such as `Harbor Talk-f12-Été.mp4`.
- **Film titles that end in "E"** keep the letter and the release year, as in
  `Quiet E 2008 1080p.mkv` and `La Porte Fermée 2019 1080p.mkv`. Joined episode
  markers, `Ep`, ranges, versions and season context still identify episodes.
- `x264` and `x265` no longer give a false aspect ratio after a number,
  as in `Dark Harbor 205 x264-GRP.mkv`.

### Trade-offs

Besides what the new way of reading makes worse, above. How often real names show each is in the
[manual](https://lijunzh.github.io/hunch/user-guide/known-limitations.html#trade-offs).

- A title's last word is cut in more places if it can also be a tag: `Harbor.Cam.2017.1080p.WEB-DL.mkv`,
  `Harbor Uncut S01E02.mkv` and `Harbor Pal.mkv` are "Harbor".
- More words stay in the title: `3D`; a language in front of other words, as in `Night Harbor (English) BR.mkv`;
  `netflix-` in front of a name, which also loses its `streaming_service`; and `Final` and `Special` at
  the end of a name without a year, which is a film now and no extra.
- An episode's bare number with more words right behind it, without a dash, no longer makes an
  episode, nor does `Part.02`:
  `Night.Harbor.13.Low.Tide.mkv` and `Night.Harbor.(2011).Part.02.HDTV.mkv` are films. With
  `--type episode` both are episodes.
- `Night Harbor FINAL 2021.mkv` was a film and is an extra, and `Night Harbor (Complete).mkv` is an
  episode. With `--type movie` both are films.
- Seen only in made-up names: a bare `1080` or `2160` in front of the codec stays in the title of a film
  without a year, as in `Night Ferry 1080 x265.mkv`.

## [2.13.0] - 2026-12-25

Reads audiobooks, podcasts, music videos and sport if you say what they are, with `--type` or `hunch_as`. Without a type, only a few titles change.

### Added

- **`--type` says what a name is,** where the name itself doesn't: a music video,
  an audiobook, a podcast or a sport event. `hunch --type audiobook "The Night
  Ferry by Mara Quill.m4b"` has the title "The Night Ferry" and the new property
  `author`. These are first versions, which read 70 to 80 of 100 real names right.
  `music` helps names without a sound file's ending. The type stays optional:
  without it, hunch reads every name as before.
  In Rust there are `hunch_as`, `Pipeline::run_as`, `author()` and four more
  variants of `MediaType`. See [If you know the
  type](https://lijunzh.github.io/hunch/user-guide/user-manual.html#if-you-know-the-type)
  in the manual.

### Fixed

- **Titles without other tags** no longer include the MTS, 3G2, ASF, MK3D,
  RM, RMVB or SMI file extensions.
- **Film titles that end in "Episode"** keep their year: `The Quiet Episode
  2012 1080p.mkv` was episode 2012 of "The Quiet". A number from 1920 to 2039
  behind "Episode" is a year, unless a season or an episode range is given.

### Trade-offs

- Seen only in made-up names: without a season, an episode whose number looks like a year is a film, as in
  `Dark Harbor - Episode 2012.mkv`.

## [2.12.0] - 2026-12-25

Reads songs in folders as music, finds the titles of YouTube videos, and marks trailers, clips and samples as extras. Apps that take every result for a film or an episode should check the type.

### Added

- **Titles of videos from YouTube** lose what people add to them: `Night Ferry ｜
  Full Movie HD ｜ Drama [dQw4w9WgXcQ].mp4` is "Night Ferry". That goes for names
  with a video's id, as yt-dlp writes it (most are recognized), and for words
  such as `Official Trailer` and `Full Movie`. Without an id, names with an
  episode, a release group or a database id stay as they are. What they say
  about picture, sound and languages is still reported.
- **Songs are read as music.** `Harbor Lights/Night Ferry (2017)/03 - Low
  Tide.flac` has the type `music` and the new properties `artist`, `album` and
  `track`; a song on somebody else's album has an `album_artist`, too. The
  folders say whose song it is, in the form that Plex and Jellyfin use. In Rust
  there are `MediaType::Music`, `is_music()` and a function for each new
  property. See [Music](https://lijunzh.github.io/hunch/user-guide/user-manual.html#music)
  in the manual.

### Changed

- **Trailers, clips and samples have the type `extra`,** where they had `movie`
  or `episode`. Apps that take every result for a film or an episode should
  check the type. It concerns videos such as `Night Ferry Official Trailer.mp4`
  and `Night Ferry - Movie Clip.mp4`, and samples whose own name says so:
  `sample.mkv`, `Night.Ferry.2017.1080p-GRP.sample.mkv`, `Sample/nf-sample.mkv`.
  Season, episode and tags of a sample are kept, and `other` says `Sample`.
- **Sound files have the type `music`,** where they had `episode` or `movie`: the
  3 in `03 - Low Tide.flac` was an episode. They have a `container` now, and
  `--batch` reads them, except those called `theme`. Files with an episode's
  mark, those in a folder called `Podcasts` whose name has an episode's number or
  a day, and most names of releases that end with their codec
  (`Night.Ferry.2017.x264.AAC`) are read as before.

### Fixed

- **Leading episode numbers** from `01` to `09` are recognized without a dash
  or a season folder, as in `05.srt` and `05.Low.Tide.srt`. Numbered films
  with a year behind their title keep their movie type.
- **Batch and context scans** now include OGM, MTS, VOB, DivX, 3GP, 3G2, ASF
  and MK3D files, which were already recognized when parsed by name.
- **Subtitle languages** are read from `FRENCHSUB` and `NLSUBBED`: these
  markers were mistaken for episode titles.
- **Titles with `--batch -r`:** the title of a loose file no longer goes down to
  other shows and films in a folder such as `Downloads/` or `TV/`. Seasons,
  extras and other named folders of the same show or film still get it. In a
  folder with a year in its name, such as `Movies 2019/`, it can still go down
  too far ([#415](https://github.com/lijunzh/hunch/issues/415)).
- **A word `He` in a title** is no longer read as the High Efficiency audio
  profile unless `AAC` is right beside it: `The.Last.Lamp.He.Lit...` keeps its
  full title, while `HE-AAC`, `AAC-HE`, `HE.AAC` and `HEAAC` still report the
  profile.
- **A year in round brackets in front of the title** no longer hides it:
  `(2019) Dark Harbor.mkv` and `(2019) Dark Harbor/Season 1/05.mkv` had no
  title.
- **An episode number before a tag** is read in a season folder:
  `Dark Harbor/Season 02/05 [1080p].mkv` had no episode.
- **Shows with a number or a short name as title** keep it below a downloads
  folder: `/home/sam/Downloads/47.S02E05.mkv` had the title "sam".
- **Films with a number in the title** keep it when their folder has the
  title and the year, also beside a trailer: `Room 237 (2012)/Room 237.mkv` was
  season 2, episode 37. `Films/Night.Ferry.10.mkv` keeps its 10, too, because
  hunch now decides between film and episode before it reads the title.
- **Episodes beside a trailer** or another extra stay episodes with `--batch`
  and `--context`: next to `Dark Harbor-trailer.mkv`, `Dark Harbor 05.mkv` and
  `Dark Harbor 06.mkv` were films without their numbers. The numbers have to
  follow each other, and one has to start with a zero, because `Room 18.mkv`
  and `Room 19.mkv` can be films.

### Trade-offs

- A film whose name begins with a number from `01` to `09` can become an episode: `03 Night Ferry.mkv` is
  episode 3. `--type movie`, since 2.14.0, makes it a film again.

## [2.11.0] - 2026-12-24

Reads names from standard input, so a program in any language can keep hunch open. Fixes packs of seasons, false episodes beside a season, shows named after a year, and film years from 1900 to 1919.

### Added

- **hunch from Python or any other language:** `hunch -j -` reads one name or
  path per line from standard input and answers each at once with one line of
  JSON, so a program can keep it open. 10,000 names take half a second that way
  on an Apple M4 Max, and over three minutes with a start of hunch for each. The
  [User Manual](https://lijunzh.github.io/hunch/user-guide/user-manual.html#from-python-or-another-language)
  has an example in Python.

### Changed

- **`-` is no longer a file name.** `hunch -j -` gave a result without a title
  for it before. A file that is really called `-` is `./-`.

### Fixed

- **Packs of seasons** such as `S01-09` give all seasons from 1 to 9. They were
  seasons 1 and 9, and `S01-03.1080p` was only season 1.
- **False episodes beside a season:** `Season.02.DVDRip` had episode 2,
  `S02.x264` had episode 264, and `Station.19.S02.1080p` was episode 19 of
  "Station".
- **Shows named after a year** have a title: `1936.S02E05.mkv` had only the year
  1936. The number is still the year if a folder gives another title, or if no
  season or episode is right behind it.
- **Films from 1900 to 1919** have their year if it is in round brackets
  behind the title: `Night Ferry (1917).mkv` had none, and 1917 was an
  alternative title. Without brackets, `Dark.Harbor.1910.mkv` is still season
  19, episode 10.

### Dependencies

- hunch no longer depends on `aho-corasick` directly. Results and speed are the
  same.

## [2.10.1] - 2026-12-23

Keeps the whole title of names without a file extension, and fixes a dozen small mistakes in titles, episodes, release groups and bonus titles.

### Fixed

- **Names without a file extension that end in a year or a tag** keep their
  whole title: `Night.Ferry.2017` was "Night" by the group "Ferry", and
  `Night.Ferry.1080p` too. Apps that cut the extension off before they ask
  hunch are affected most.
- **Release groups in small letters** at the end of such names are found:
  `night.ferry.2017.1080p.x264.grp`.
- **Release groups with tags behind them** are found:
  `Dark.Harbor.S01E05.WEB-DL.AV1-GRP.IMAX.mkv`.
- **Two or more episodes in one file** in a season folder:
  `Season 02/205-206.mkv`, `Season 02/05-06 - Low Tide.mkv` and
  `Season 02/Dark Harbor 05-06.mkv` have episodes 5 and 6. Up to four count, so
  `12-25.mkv` still has none.
- **Titles with a number from 2040 to 2099**: `Night.Ferry.2049` was season 20,
  episode 49.
- **`Movie.15`** keeps its number in the title: `Night.Ferry.Movie.15.Low.Tide`.
- **`F1` and `X2` as titles or folders** aren't film 1 and bonus 2:
  `F1/Season 1/F1.S01E05.mkv` had a `film`, and `X2 (2003).mkv` had no title.
- **DVD files** get the title from their folder: `VIDEO_TS/VTS_01_1.VOB` was
  "01 1".
- **Bonus titles**: every `1x05` name had one, such as "mkv". Others end before
  the tags and the extension now.
- **Languages and title words aren't release groups**: `Night Ferry (2017).en`
  had the group "en", and `Night Ferry (2017)-x01-Low Tide.mkv` "Tide".
- **Sizes behind a year**: `Night.Ferry.2024.700MB` had the size "2024.700MB".

## [2.10.0] - 2026-12-23

Reads titles, years and episodes better from folders: season folders are no longer taken for the show, and only the film's or show's own folder gives the year. Apps that pass whole paths will notice.

### Changed

- **A folder's year only counts if the folder is named after the film or show.**
  `1980s/Night Ferry.mkv` and `Added 2024/Night Ferry.mkv` have no year now, and
  `Harbor Collection (2001)/Night Ferry (2017)/movie.mkv` has one, 2017, where
  it had both. Folders that are only a year still count: `2017/Night Ferry.mkv`.

### Fixed

- **Season folders aren't taken for the show**, however they are called:
  `Dark Harbor/S01/S01E07 - Low Tide.mkv` had the title "S01". The same goes for
  `1st Season`, `Series 1`, `Book 1`, `Vol. 1`, `1`, `Episodes` and `Complete`.
  `Series 1` also gives the season.
- **Episode numbers behind the show's name** in season folders:
  `Dark Harbor/Season 02/Dark Harbor 205.mkv` and `Dark Harbor 05.mkv` had no
  episode, and the number was in the title. They follow the same rules as
  `205.mkv` now, so `Dark Harbor - 205.mkv` is episode 5 there, not 205. The
  name has to be the folder's: `Room 205.mkv` still is a title.
- **Numbered films of a collection** are films:
  `Harbor Collection/01 - Night Ferry (2017).mkv` was episode 1 of "Harbor
  Collection". Without the year in brackets it still is an episode.
- **Titles that are or start with a year**, in a folder with the real one:
  `1923 (2022)/Season 1/S01E07.mkv` had no title, and `2012 (2009)/2012.mkv` the
  year 2012.
- **Blu-ray folders**: `Night Ferry (2017)/BDMV/STREAM/00001.m2ts` had the title
  "STREAM".
- **`HDR10Plus` and `HDR10P`** give HDR10+, like `HDR10+`. They gave nothing,
  and could end up in the title of an episode:
  `Dark.Harbor.S01E05.Low.Tide.HDR10P.2160p` was called "Low Tide HDR10P".

## [2.9.0] - 2026-12-23

Reads HLG, and episode numbers such as 205 in season folders. Large libraries parse in about a third less time. HDR beside HLG no longer counts as HDR10, which apps that show the HDR type will notice.

### Added

- **`HLG`** is reported in `other`, like `HDR10` and `Dolby Vision`. `HDR` right
  beside it no longer counts as HDR10, because HLG says which kind it is.

### Fixed

- **Numbers in season folders** that start with the season: `Season 2/205.mkv`
  is episode 5, not 205, and `Season 10/1005 - Low Tide.mkv` has an episode.
  `Season 2/112.mkv` stays episode 112. `Season 1/101.mkv` stays 101, because
  many shows count on in one season for years. `--batch` and `--context` go by
  the other files: 101 is episode 1 if the folder's numbers begin there, and
  205 stays whole beside 199.
- **Episode numbers with four digits** in season folders: `Season 1/1005.mkv`
  had no episode. Numbers from 1920 to 2039 still don't count, because they look
  like years.

### Changed

- **Parsing many names is faster**, with the same results: a TV library of
  14,000 files on a local disk takes about a third less time in `--batch`, and
  10,000 short, uniform episode names about half. Most words of a name match no
  rule, and hunch now finds that out with one search per rule set instead of
  one per pattern. Loading the rules, once per program, takes about 3 ms
  longer, so `hunch <name>` for a single file takes 20 ms instead of 17.

## [2.8.3] - 2026-12-23

Titles such as Open Season and The Four Seasons are whole. Two-letter abbreviations keep their dots in names written with spaces (L.A. Confidential), which apps that compare titles as text will notice.

### Fixed

- **Titles that end in "Season", "Seasons", "Episode" or "Part"** keep the word:
  `Open Season (2006)` was "Open", `The Four Seasons (2025)` "The Four". It is
  only a marker with a number: `Show Name Season 1`.
- **`Show.Name.Season.1-3.1080p`** has three seasons, and `Seasons.1-3` is no
  longer part of the title.

### Changed

- **Abbreviations of two letters keep their dots** in names written with spaces,
  as longer ones already did: `L.A. Confidential (1997)` was "L A Confidential".
  In `L.A.Confidential.1997` the dots are separators.

## [2.8.2] - 2026-12-23

Titles that contain a word that is also a tag, such as Charlotte's Web and The Menu, are no longer cut or lost.

### Fixed

- **Titles that contain a word that is also a tag** were cut or lost:
  `Charlotte's Web (2006)` gave "Charlotte's", `A Complete Unknown (2024)` "A",
  `The Menu (2022)` "The", `Internal Affairs (1990)` "Affairs", and
  `Extras - S01E01` and `Hybrid (2010)` no title. Most were as old as the
  tags; `Redux Redux (2025)` broke in 2.7.0. A word still is a tag in capitals,
  in brackets, or where only a tag makes sense: `Show.Name.PROPER.S01E05`,
  `Film.INTERNAL.2019`, `Film.Name.Web.2019.1080p.x264`.
- **`Show.Name.The.Complete.Series.S01-S05`** has the title "Show Name", without
  "The".
- **`GERMAN Film Name 1080p`**, a name that starts with a language, has a title.
- **Folders such as `Season of the Witch (2011)/` and `Disclosure (1994)/`** are
  no longer taken for `Season 1/` and `Disc 1/`.

### Changed

- **A single word before the year is the title**, even if it is also a tag, when
  no folder names the film: `Extended.2019.1080p.mkv`. guessit gives no title
  there.

## [2.8.1] - 2026-12-22

Fixes tags that were lost or misread beside other tags: MULTi in WEB-DL releases, codec and channels in DTS-HD.MA.5.1.H.264, and H 264 with a space.

### Fixed

- **`MULTi` in `WEB-DL` releases**: `Film.2020.MULTi.FRENCH.1080p.WEB-DL…`
  gave only French, and in `Show.S01E05.MULTi.1080p.WEB-DL…` the tag was the
  episode's title. The "DL" of `WEB-DL` was taken for a second "dual
  language", and both were dropped as duplicates. The same goes for
  `German.DL`.
- **A language that is named twice** among the tags is reported once, and no
  longer dropped. That hit every release whose folder and file both name it:
  `Film.2017.FRENCH.1080p-GRP/Film.2017.FRENCH.1080p-GRP.mkv`.
- **`MULTiAUDIO`** as one word sets the language `mul`, like `MULTi`.
- **Codec and channels in `DTS-HD.MA.5.1.H.264`**, `TrueHD.Atmos.7.1.H.265`
  and every other name with a dot before the channels: "5.1.H" was taken for
  an abbreviation like `S.H.I.E.L.D`, and both were lost.
- **`H 264` and `H 265`** with a space are read, as in names whose dots have
  become spaces. Tags of two words are also read with underscores:
  `Final_Cut`, `DTS-HD_MA`.
- **`PROPER` and `NORDiC`** before other tags are no longer the title of an
  episode: `Show.S01E05.PROPER.FRENCH.1080p…`. `NORDiC` stands for subtitles.
- **`DDP5.1.60fps`** runs at 60 and not at 1.60 fps, and `Hi10P` after
  `SUBBED` doesn't mean Hindi subtitles.
- **A 2160p Blu-ray whose folder has the same name** has one source.

## [2.8.0] - 2026-12-22

Recognizes trailers, featurettes and other extras (type extra), and keeps titles such as Spider-Man whole. Files in folders for extras change their type and title.

### Added

- **Trailers and other extras** have the type `extra`, by their folder
  (`Film (2017)/Featurettes/On the Set.mkv`) or the end of their name
  (`Film (2017)-trailer.mkv`), with the names that Jellyfin uses. `other` says
  which kind, the title is the film's or show's, and the file's own name is
  the `bonus_title`. Before, most of them were films or episodes, and
  `-trailer` was a release group.

### Fixed

- **Hyphens in titles**: `Spider-Man.mkv` was titled "Spider" with the release
  group "Man". The word after a hyphen is a group only behind a year, an
  episode or a tag, or when it stands out in capitals: `Film-GRP.mkv`.
- **The extension** is no longer part of the title in
  `2012 - The Long Night.mkv`.

- **Files in a show's season folder** that have no number:
  `Show/Season 1/Show - Low Tide.mkv` has the episode title "Low Tide", which
  was an alternative title. Without the dash it was part of the show's title.
- **A year at the end of an episode's title** stays there:
  `Show - S01E05 - Night Boat to 1984.mkv`. In brackets, or beside tags, it
  still is the year.
- **A show's year before an air date**: `Late Desk 2015 - 2024-03-15.mkv` is a
  show from 2015.
- **"Complete" after a season** is a tag also when it is the only one, and not
  an episode's title: `Show Seasons 1 & 2 - Complete`.
- **Two titles in brackets**: `[Group][紙燈籠][Paper Lantern][05].mkv` takes
  the Latin one, and the other is no longer added to the release group.
- **`Film.-.10.Years.Later.2017.mkv`** is a film, like the same name with
  spaces, and not episode 10.
- **Words after a film's year**: `Film (2017) - The Long Night.mkv` had the
  release group "Night". The words are an alternative title now, or the
  episode's title in the season folder of a show. One word in capitals
  (`Film (2017) - GRP.mkv`) still is a group.
- **The part of a film's file**: `Film Part II (1974) - part1.mkv` has part 1,
  not the release group "part1".
- **`BT2020`** is no longer taken for the year 2020 when it comes after it.

## [2.7.0] - 2026-12-22

Recognizes more film cuts (Final Cut, Redux, Rogue Cut, Assembly Cut), and stops reading words in titles, subtitle flags and tv/ folders as tags. Files below a tv/ folder no longer report the source TV.

### Added

- **More cuts**: `Final Cut`, `Redux`, `Rogue Cut` and `Assembly Cut`.

### Fixed

- **Title words that look like a cut**: `Uncut Gems (2019).mkv` was titled
  "Gems" with the edition "Uncut". A cut now has to come last, before the year
  or at the end of an episode's title, so `The Ultimate Rescue` and
  `Bigger, Longer & Uncut (1999)` stay whole. In folder names, too.
- **"The" before a cut** no longer stays in the title:
  `Film The Final Cut (1982).mkv`.
- **"TV" in folders and titles** is no longer a source. `tv/` and `TV Shows/`
  say where files are kept, and `Reality TV - S01E05.mkv` was titled
  "Reality". It still is one among the tags: `Show.S01E05.TV.XviD`.
- **Words in an episode's title**: in names without tags, such as
  `Show - S02E04 - Ferry Cat.mkv`, "Cat" was read as Catalan, "Pal" as PAL,
  and `Away From Home.mkv` as a website.
- **Subtitle flags** (`forced`, `sdh`, `cc`, `default`, `foreign`) are ignored
  wherever they stand. `Film.forced.srt` had the release group "forced", and
  `Film.cc.srt` was the Criterion edition.
- **`Pt 2` and `Part Two`** are taken off an episode's title like `Part 2`, and
  "Part" without a number stays.

## [2.6.0] - 2026-12-22

Names cropped pictures by their resolution, keeps the year before a size, and reads more subtitle file names

### Changed

- **Cropped pictures are named by their class**: `1920x804` is `1080p` and
  `3840x1600` is `2160p`, not `804p` and `1600p`. Sizes that aren't a cut
  picture keep their height (`1920x1200` is `1200p`), and upright video is
  named by its short side (`1080x1920` is `1080p`).

### Fixed

- **A size after the year**: `Film.2017.1920x1080.mkv` was titled "Film 2017"
  and had no year, because 1920 was taken for a later one.
- **`1of4` and `1 of 4`** give episode 1, not only the count of 4.
- **Subtitle files with a region or flags**: `Film.pt-BR.srt`,
  `Film.en.forced.srt`, `Film.en.sdh.srt`. `zh-Hans` and `zh-Hant` are
  Simplified and Traditional Chinese. The release group before them is found
  too: `Film.x265-GRP.eng.forced.srt`.
- **Plex's `{edition-Extended}`** is read as the edition.

## [2.5.0] - 2026-12-22

Keeps whole titles, and reads many more episode, season and date forms, such as S01E05-1080p

### Changed

- **A title keeps a single dash before a tag, too**: `Film - Subtitle
  [1080p].mkv` was titled "Film", with "Subtitle" as an alternative title.
  With two or more dashes the title still ends at the first, and so it does in
  the folder of a show with that name.
- **`2nd Season` is season 2** and no longer part of the title, like `Season 2`
  and `S2`.

### Fixed

- **Brackets and dots inside a title**: `You Are (Not) Alone`, `(300) Nights`
  and, in names with spaces, `Film 2.0`.
- **Numbers after a dash that belong to the title**: `Film - 10 Years Later
  (2017)` and `Film - 2049 (2017)` had an episode.
- **`S01E05-1080` and `1x05x264`** are one episode, not a run up to the number.
- **`Season 1 - 3`** gives all three seasons.
- **`2017.12.10bit`** is not a date.

- **A resolution right after the episode**: `Show.S01E05-1080p.mkv` was a film
  called "Show S01E05". It's season 1, episode 5 now. `1x05-720p` and
  `S01E05-E06-1080p` work too.
- **Seasons named by year and long episode numbers**: `S2018E09`, `2017x118`,
  `S38E11204`.
- **`Season 2 - 22`** gave seasons 2 and 22. It's season 2, episode 22. A
  single digit, `Season 1 - 4`, is still a run of seasons.
- **More dates**: `2024 03 15`, `2024_03_15`, `03.15.2024` and `2024.15.03`. A
  number in the title of a dated show is no longer an episode.
- **More anime episodes**: `[Group] Show 05 [1080p]`, `[Group] Show (01-12)`,
  `[Group] Show 01 - 12 [1080p]`, `.-.05.` and `- 05(DVD)`. In
  `Show - 100 Nights Walk - 05`, only the 5 is an episode.
- **`Show - 17 (S02E05)`** is titled "Show", with 17 as the absolute episode.
- **"Ass" in a title** is no longer read as a subtitle format.

## [2.4.0] - 2026-12-22

Splits names that give two titles, and reads six episode forms that apps had to correct themselves

### Changed

- **A `Specials` folder is season 0**, as in Plex and Jellyfin, for files with
  an episode number and no season: `Show/Specials/02.mkv`.
- **Names with two titles**: `Гавань | Harbor (2013).mkv` was titled
  "Гавань | Harbor". The first is the title now, and the others are
  alternative titles. Works for `|` and for the characters that replace `/` in
  file names (`∕`, `⧸`, `／`, `⁄`, `｜`), with a space on each side.

### Fixed

- **Versions after an episode**: `Show.S02E05v2.mkv` was titled "Show S02E" and
  had no season. `2x05v2` and `E05v2` work too.
- **Daily shows**: the day in `Show.2024.03.15.Guest.Name.mkv` was also
  reported as episode 15.
- **Numbered files in a season folder**: `Show/Season 2/03.Title.mkv` is
  episode 3. It had no episode and was titled "03 Title".
- **Listed episodes**: `S01E29,E35` gives both episodes, not only the first.
- **Audio channels**: `(x264 2.0x2)` is no longer season 0, episode 2.
- **The same number twice**: `2049 ∕ Harbor 2049 (2017).mkv` keeps the second
  2049, which was taken for an absolute episode.

## [2.3.1] - 2026-12-22

Reports one resolution for names like UHD BluRay 1080p

### Fixed

- **One resolution for `UHD BluRay 1080p`**: `UHD` or `4K` beside a written
  resolution gave two (`["2160p", "1080p"]`). The word names the disc there,
  so only the written one, `1080p`, is reported. The source stays
  "Ultra HD Blu-ray". A word on its own still means 2160p.

## [2.3.0] - 2026-12-22

Reads titles in full, with their dashes, numbers and parts, and finds anime episode ranges

### Changed

- **Titles keep a dash that is part of the name** when an episode, date or
  year follows: `Demon Slayer - Kimetsu no Yaiba - S01E01.mkv` is titled
  "Demon Slayer - Kimetsu no Yaiba", and `The Lord of the Rings - The Two
  Towers (2002).mkv` is no longer "The Lord of the Rings". The text after the
  dash used to come back as `alternative_title`. Names in brackets,
  `[Group] Show - Subtitle - 01`, already worked this way. Without an episode,
  date or year, the title still ends at the dash.
- **Words before a film's year are its title**, however technical they look:
  `Blade.Runner.2049.2017` is no longer season 20, episode 49 of "Blade
  Runner", `Dune Part Two (2024)` keeps "Part Two" and has no `part`, and
  `T-34 [2018]` has no release group "34". `AAC2.0` before the year is still
  audio.
- **Words before an episode are the series' title, not an edition**:
  `Hellsing Ultimate - 06`.

### Fixed

- **Episode ranges after a dash**: `[Group] Show - 01-02 [720p].mkv` had no
  episode, and `Show - 88-89` could be read as episode 8. Both numbers, and
  those between them, are episodes now. `- 01 ~ 12` works too.
- **Episode numbers in brackets of their own**: `[Group] Show [02] [1080p].mkv`
  was a film called "Show 02". Ranges, `[01-12]`, work as well.

## [2.2.0] - 2026-12-22

Parses large folders in seconds instead of minutes, keeps a show's year in batch mode, and bounds the work one name can cause

### Added

- **`Pipeline::run_batch`** parses all files of one directory, each with the
  others as context. Results are the same as calling
  `run_with_context_and_fallback` for every file, but each file is matched
  only once.

### Changed

- **`--batch` no longer slows down with the square of the folder size.** A
  folder of 800 files went from 25 seconds to 0.1. Results are unchanged; each
  folder's results are now printed together.
- Release archives carry a signed build provenance attestation. See
  [SECURITY.md](https://github.com/lijunzh/hunch/blob/main/SECURITY.md) for how to verify one.
- The published crate no longer includes `tests/`, whose fixtures are copied
  from guessit (LGPL-3.0). They stay in the repository.
- `--batch` without `-j` includes `_filename` in each result, so you can tell
  which file it belongs to.

### Fixed

- **`--batch` could print results under the wrong file names** when it skipped
  a file whose name is not valid UTF-8. Skipped files are now reported on
  stderr.
- `hunch … | head` no longer panics when the reader closes the pipe.
- `--batch .` and `--batch ..` use the folder's real name as context, like
  naming the folder does.
- `--context` no longer counts a file given by path as its own sibling, which
  raised its confidence.
- Suggested commands quote file and folder names, so they are safe to paste.
- **Names that expand to many episodes no longer take seconds.** `E1-9999`
  repeated in a 255-byte name took about 4 seconds. One name now expands to at
  most 2,000 episodes; a longer run keeps its first and last.
- **Long inputs no longer take seconds.** At most 4,096 bytes are read, and the
  slowest step, checking repeated language names, no longer grows with the cube
  of the length. The documentation promised linear time, which wasn't true.
- **`--batch` and `--context` no longer drop a show's year.** In
  `Show (2008) - S01E01.mkv`, a year that every file shares was taken for part
  of the title and came back as `alternative_title: "2008"`. Only a year that
  opens the name (`2001.A.Space.Odyssey`) is now read that way.

### Dependencies

- chore(deps): bump the rust-minor-patch group with 2 updates (#326)

## [2.1.2] - 2026-12-22

Fixes memory exhaustion and crashes on some file names, and stops reporting inherited titles as high confidence

### Fixed

- **Memory exhaustion from a disc range**: a number after a disc, as in
  `Movie Disc 1-20241222.mkv`, was expanded into millions of discs. A range of
  more than 100 discs is now ignored.
- **Crash on `ſ` in a list of seasons**, as in `Show.S01ſ02.mkv`.
- **Crash on a doubled separator before an accented or non-Latin title**, as
  in `Show -  - Les Années.mkv`.
- **Overflow when sibling files are numbered 0 and 4294967295**, which
  panicked in debug builds.
- **Inherited titles no longer count as high confidence.** A title taken from
  a parent folder is a guess, so `_confidence` and `confidence()` now reflect
  the file name itself.
- **`--batch -r` passes a folder's title to its subfolders only when most of
  the folder's files share it.** A stray clip in a folder of unrelated films
  used to get one of their titles.

## [2.1.1] - 2026-12-19

Fixes crashes on Unicode lookalikes in a file name and parses about 20% faster

### Changed

- Exact-token matching now uses a single case-insensitive Aho-Corasick
  automaton, and tokens no longer cache a lowercase copy.
- Tokens and token streams now borrow the input (`Token<'a>`,
  `TokenStream<'a>`) instead of owning a `String` per token. The extension is
  a `Cow` and is only allocated when it needs case folding, and known
  extensions are checked on a stack buffer. Path segments index into the one
  flat token vector instead of duplicating it. Public entry points are
  unchanged.

A 10-filename corpus drops from 1277 to 373 allocations per parse (-71%)
and from 26.6 to 17.2 KB per parse.

### Fixed

- **Crash on Unicode lookalikes in a bit rate**: a name with a Kelvin sign
  for the K in `448Kbps`, or a full-width digit as in `a３20Kbps`, no longer
  panics.

### Dependencies

- chore(deps): bump serde_json to 1.0.157 for RustSec advisories (#317)
- chore(deps): bump the rust-minor-patch group with 2 updates (#314)

## [2.1.0] - 2026-11-23

Catches up with guessit v4.5.5 and adds Plex/Jellyfin database ids; hunch is now in maintenance mode.

### Added

- **New properties `imdb_id`, `tmdb_id`, `tvdb_id`, `volume`**, with
  accessors on `HunchResult`. Plex/Jellyfin tags (`{tmdb-12345}`,
  `{imdb-tt0133093}`, `[tvdbid-67890]`) and bare `tt1234567` are read and
  no longer leak into the title. A name with a database id is High
  confidence.
- **Season/episode words in other languages and scripts**: `Staffel`,
  `Seizoen`, `Sezon`, `Säsong`, `Сезон`, `Folge`, `Episodio`, `Capitulo`,
  `Серия`, `Bölüm` and more, number-first forms (`2. Staffel`,
  `5-й сезон`, `24 серия`), totals (`Capitulo 5 de 12`), and CJK
  `第二季` / `第二十三集` / `シーズン2` with Chinese numerals.
- **CLI `_confidence`** in `-j` output (`high`/`medium`/`low`), next to
  `_filename`, for scripts and AI agents.
- **Containers** `.strm`, `.torrent`, `.tar`, `.gz`, `.tgz`, `.bz2`,
  `.xz`, `.ace`, `.r00`-`.r99`; **Other** `DoVi` (Dolby Vision),
  `Micro-HD`, VR (`VR180`, `EAC360`), and named 3D layouts (Side By Side,
  Over Under and their Half forms).
- **guessit Drift** workflow: a monthly check that opens an issue when a
  newer guessit release adds test cases.

### Fixed

- **Titles that are also vocabulary words**: `The.Collector.2009` (was
  "The"), `F1.2024`, `xXx.2002`, `Opus.2025` and `F1.The.Movie.2025` keep
  their title.
- **Folder vs file episode numbers**: `Show.S01E01-E10.Pack/Show.S01E05.mkv`
  is episode 5 (was 1-10), `Show.S02E03/Show.S01E09.mkv` is S01E09, and a
  sample in a single-episode release folder takes the folder's numbers.
  A folder's `WEB-DL` no longer yields release group "DL".
- **Complete runs** (`COMPLETE`, French `INTEGRALE`) are typed as series
  unless a year marks a film; `COMPLETE.SERIES`/`MINISERIES` outweigh it.
- **Castellano is Spanish**, not Catalan.
- A bare `01.mp4` inside a season folder is episode 1.
- `Over.Under.2021` is a title, not a 3D layout.

### Changed

- **Maintenance mode** (README). hunch is feature-complete: security
  fixes, dependency updates and bug fixes continue, new features are
  unlikely. A weekly scheduled `cargo audit` opens an issue when an
  advisory applies, and patch releases are prepared by a one-click
  "Release PR" workflow.
- **Test fixtures refreshed to guessit v4.5.5** (about 300 new cases):
  78.2% pass, from 71.6% before these fixes. The regression harness
  applied `-prop: value` lines in HashMap order, so results changed
  between runs; negations are now deterministic assertions. See the
  compatibility page for the numbers and the one intentional divergence.

### Dependencies

- chore(deps): bump regex (#309)
- chore(deps): bump toml (#303)
- chore(deps): bump log (#301)

## [2.0.4] - 2026-10-27

### Fixed

- **`SUB` release tag no longer breaks `video_codec`** (#287). A mid-name
  `SUB` token (hardcoded subs) was emitted as a subtitle container, which
  made the pipeline strip `video_codec` and other tech properties. Only the
  real file extension now counts as a subtitle container.

### Changed

- **Docs deploy no longer uses `peaceiris/actions-gh-pages`** (#193). The
  `Deploy Docs` workflow pushes to `gh-pages` with plain `git`, removing
  the Node 20 action dependency.

### Documentation

- **DESIGN.md D11: title precedence** (#248). Documents the
  strong extraction → hint → weak extraction ordering used by
  `pick_final_title`.

## [2.0.3] - 2026-10-27

### Fixed

- `rust-version` now says 1.88. The crate uses let chains, which Rust
  stabilised in 1.88, so it never built on the 1.85 it declared. CI gains
  an MSRV job that builds on the declared version.
- Anime episode numbers written with underscores around the dash, as in
  `[Group]_Show_-_12_(1080p).mkv`, now parse as episode 12. The pattern
  accepted only whitespace there, so these names came out as films with
  no episode. Two more of guessit's episode fixtures pass as a result.

## [2.0.2] - 2026-05-11

### Fixed

- **Title bracket containing inline season marker.** Bracket-style titles
  with an inline season suffix (e.g. `[Show Title S2]`, `[Show Title 第2期]`)
  no longer drop the title field. Three root causes converged: (1) Season
  / Episode matches inside a title bracket counted as "claimed" and
  shadowed the title; (2) the trailing-season cleanup regex
  (`RE_TRAILING_SEASON`) didn't recognize the short `S\d+` form;
  (3) the CJK bracket strategy bypassed `clean_title`. Fixed by
  excluding Season/Episode from `is_claimed`, extending the cleanup
  regex with the short form, and routing the CJK bracket through
  `clean_title`. (#244 bug 1, #246)
- **Anime-extras directory names leaking as title.** Structural
  directory names like `PV/`, `menu/`, `NCOP&NCED/`, `OVA/`, `OAD/`,
  `tokuten/` were treated as legitimate parent-dir titles in
  `--batch -r`. Extended `is_generic_dir`'s allow-list to cover the
  anime-extras structural set so these dirs no longer claim a title.
  (#244 bug 2, #246)
- **External subtitle files dropped by `--batch -r`.** `MEDIA_EXTENSIONS`
  was video-only; `.srt`, `.ass`, `.ssa`, `.sub`, `.idx`, `.vtt`,
  `.sup`, `.smi` files were silently skipped. Extended the recognized
  set so external subtitles flow through batch parsing. (#244 bug 3,
  #246)
- **`[menu]` bracket not matching the Menu rule.** The rule lived in
  `[exact_sensitive]` (case-sensitive); `[menu]`, `[Menu]`, and
  `[MENU]` now all match the same Menu property by moving the entry
  to `[exact]` (case-insensitive). (#244 bug 5, #246)

### Refactored

- **Title precedence model is now confidence-based, not heuristic.**
  The post-#246-merge follow-up replaced two ad-hoc heuristics
  (`filename_has_bracket`, `is_path_dir_name`) with three structural
  fixes: (a) `find_unclaimed_gaps` now scopes the gap cursor to
  `filename_start`, structurally excluding path-prefix text from
  invariance candidates; (b) per-strategy `TitleConfidence { Strong,
  Weak }` declared on the `TitleStrategy` trait, with `extract_title`
  returning `TitleExtraction { span, confidence }` and the new
  `pick_final_title` decider applying one declarative precedence rule
  (`Strong → Hint → Weak → None`); (c) `analyze_invariance` filters
  gap candidates to those preceding the first content anchor
  (Season / Episode / Year), so post-anchor episode-title commonality
  no longer masquerades as a show title. Net: −120 LOC of ad-hoc
  heuristics, +60 LOC of declarative orchestration. The
  `last_resort_title` post-pass2 patching block and the 18-case
  `is_path_dir_name` test were deleted entirely. Internal-only — no
  public API impact. (#246)

### Changed

- **`Cargo.toml` `homepage` field** now points at the curated mdBook
  site (`https://lijunzh.github.io/hunch/`) rather than duplicating
  `repository`. crates.io already auto-links to docs.rs via its
  Documentation button. The GH Pages site covers user manual, design,
  migration, and contributor guides — strictly broader than the
  rustdoc API reference. (#240, #241)

### Removed

- **`Cargo.toml` `authors` field.** Cargo 1.73+ no longer surfaces
  this on crates.io; the field is inert manifest noise. (#240, #241)

### Tests

- **2 new regression tests** in
  `tests/issue_244_self_describing_filenames.rs` lock in the
  post-anchor invariance fix:
  - `episode_title_commonality_does_not_become_show_title` — the
    Paw Patrol scenario where sibling episode titles shared a common
    prefix that previously clobbered the show title
  - `pre_anchor_invariance_still_wins` — anti-regression for the
    canonical `Show.S01E01.mkv` invariance case (#246)

### Docs

- **`hunch()` rustdoc gains an `# Input` section** clarifying the
  expected input class (single filename, typically <255 bytes) per
  security-auditor recommendation. Behavior unchanged. (#240, #241)

### Dependencies

- **`toml` dep bound relaxed** from `"1.1"` to `"1"`. Aligns with
  the major-only bound used by every other dep and unblocks
  downstreams that pin `toml` to 1.0.x. (#240, #241)
- Bumped `taiki-e/install-action` 2.75.20 → 2.77.1 (#242, #243)

### Notes on issue #244 scope

Bugs #1, #2, #3, #5 from issue #244 are fixed in this release. Bugs #4
(`NCED1`/`NCED2`/`NCED3`/`NCED4` collapse trailing index) and #6 are
deliberately deferred as design choices — see the resolution comment
on issue #244 for the rationale.

## [2.0.1] - 2026-04-26

### Fixed

- **False `AVCHD` video profile for bare `AVC` token.** `AVC` is the codec
  name for H.264 and carries no profile information on its own. `AVCHD`
  (Advanced Video Codec High Definition) is a specific consumer camcorder
  delivery format and should only fire on the literal `avchd` token.
  The incorrect mapping caused filenames containing bare `AVC` (e.g.
  multi-audio CJK releases) to gain a spurious
  `video_profile: "Advanced Video Codec High Definition"` field. Fixed
  by removing the `avc` entry from `video_profile.toml`'s `[exact]`
  table while keeping `avchd`. Regression fixture added to
  `tests/fixtures/community.yml`. (#237, #238)

### Docs

- **Documented the D2 boundary (vocabulary in TOML, logic in Rust)**
  with a decision table in DESIGN.md and per-module "Why this lives in
  Rust" header docstrings on the 14 inline-regex property modules
  (`date`, `episodes`, `release_group`, `title`, `part`, `website`,
  `episode_count`, `bonus`, `uuid`, `year`, `version`, `crc32`,
  `aspect_ratio`, `size`, `bit_rate`). Closes the audit thread from
  the now-resolved #143 epic. Pure docs — no behavior change.
  Net diff: +153 lines across 16 files.

- **README polish.** Replaced the stale `Coverage` badge (the underlying
  CI job was deleted in #216 — the 94.34% number is frozen forever) with
  the standard four-badge row: CI status, crates.io version, docs.rs,
  and license. Scaled back the "Real-world accuracy" section to point at
  the live compatibility report only — the prior personal-library
  anecdote ("99.8% across 7,838 files") was a single ad-hoc data point,
  not a reproducible measurement, and the section header now matches
  what's actually claimed ("Accuracy"). Dropped the inline Contributing
  and License sections — the new license badge links to `LICENSE`, and
  `CONTRIBUTING.md` stays in the repo root next to the README. Net diff:
  −13 lines.

### CI

- **`cargo semver-checks` is now a required CI gate** (previously
  advisory). Any PR that introduces a SemVer-incompatible public API
  change will now hard-fail CI rather than emit a warning. Enforced
  via `obi1kenobi/cargo-semver-checks-action`. (#229)

### Dependencies

- Bumped `dependabot/fetch-metadata` 2.5.0 → 3.1.0
- Bumped `taiki-e/install-action` 2.75.17 → 2.75.20
- Bumped `obi1kenobi/cargo-semver-checks-action` 2.8 → 2.9
- Bumped Rust minor/patch toolchain group (Dependabot auto-merge)

## [2.0.0] - 2026-04-20

### Removed

- **`benches/` directory and the `cargo bench` harness.** The Criterion
  setup (5 micro-benches) was over-engineered for a hobby-scale
  filename parser — the benchmark workflow it served was deleted in
  #217. Dropping the harness now (along with the `criterion`
  dev-dependency, the `[[bench]]` Cargo entry, and the dependent
  mdbook pages: `benchmarks.md`, `benchmark-dashboard.md`,
  `release-trajectory.md`) eliminates ~100 LOC of dev infra plus four
  doc pages whose content was stale the moment the workflow stopped
  publishing snapshots. (#218 follow-up)
- **`fuzz/` directory and the `cargo-fuzz` infrastructure.** Two fuzz
  targets (`parse_filename`, `parse_with_context`) plus corpus seeds
  plus the `contributor-guide/fuzzing.md` mdbook page. The fuzzing
  workflow was deleted in #217; manual contributor fuzzing isn't being
  done in practice. The library is small and deterministic enough that
  the existing 612-test integration suite is the right testing layer
  for our scale. (#218 follow-up, #222)
- **CI workflow over-engineering.** The `coverage` (cargo-llvm-cov),
  `api-surface` (cargo-public-api drift gate), and `mutants` (nightly
  cargo-mutants) jobs were all dropped in #216 alongside the entire
  `mutants.yml` workflow. The `benchmark.yml` and `fuzz.yml` workflows
  were dropped in #217. Rationale: a single-author hobby crate does not
  need 7 quality-gate workflows running on every PR. The four jobs that
  matter — `fmt`, `clippy`, `test` (Linux/macOS/Windows), `audit` —
  remain. The `semver` advisory job also survives. The mutation-test
  work that landed in #180–#185 left permanent regression coverage in
  `tests/`, so that quality investment outlives the workflow.

### Changed

- **`#[must_use]` on `HunchResult` and `Pipeline`.** Catches the easy
  mistake of dropping a parsed result or constructing a Pipeline without
  ever calling `.run()`. Also added explicit `#[must_use]` on the four
  `HunchResult` accessors that return non-must-use types
  (`confidence()`, `is_movie()`, `is_episode()`, `is_extra()`). The
  remaining accessors return `Option<T>` / `Vec<T>` which are already
  `#[must_use]` in std — no need to repeat. (#205, bundled in #218)

### Refactored

- **Moved `rules/` to `src/rules/` for compile-time co-location.** The
  21 TOML data files are embedded into the binary at compile time via
  `include_str!` from `pipeline/rule_registry.rs` — they're not
  external configuration, not user-tunable at runtime, and have no
  purpose outside this crate. Top-level `rules/` was misleading
  (reading as nginx-style runtime config when it's actually frozen
  Rust data). The `../../rules/X.toml` paths in `rule_registry.rs`
  were the universal "this should be local" code smell pointing here.
  Pure restructure: zero behavior change, all 21 `include_str!` paths
  + 17 doc-comment refs updated, file history preserved via `git mv`.
  (#223)

### Docs

- **Slimmed `README.md` from 178 → 89 lines (-50%).** Now that we
  have a proper mdbook at <https://lijunzh.github.io/hunch>, the
  README can stop trying to be canonical for everything. The verbose
  `--batch -r` tip and the four "Known Limitations" subsections
  (~60 lines of edge-case essays) moved to the new
  `docs/src/user-guide/known-limitations.md` mdbook page; the README
  links to it. Documentation table tightened: dropped dead bench
  dashboard row (page deleted), added Migration Guide + Known
  Limitations rows. (#224)

- **New `docs/src/about/migration-v2.md` page** consolidating the v2.0.0
  breaking changes (`Property::BitRate` removal + deep-import deprecation)
  in one mdbook destination, so callers don't have to scrape the
  changelog. Linked from `SUMMARY.md`. (#201, bundled in #218)
- **`DESIGN.md` pipeline module map updated** from the stale 5-file list
  to the actual 9 files (`mod`, `matching`, `context`, `token_context`,
  `zone_rules`, `invariance`, `pass2_helpers`, `proper_count`,
  `rule_registry`). (#200, bundled in #218)
- **`DESIGN.md` D9** now documents the third class of property matchers:
  derived properties (computed at result-build time from another
  property's value). Currently the only one is `Property::Mimetype`,
  derived from `Container`. (#203, bundled in #218)
- **`README.md` no longer duplicates the guessit pass-rate stats** that
  live in the live compatibility report. The README now links and the
  per-property numbers stay in their single source of truth
  (regenerated from `cargo test -- --ignored guessit_compat`). The
  hard-coded `# 295 tests` comment in the contribution snippet is
  also gone — it had drifted to ~612 and the count was never load-bearing.
  (#202, #204, bundled in #218)

### Fixed

- **`Show/Extras/Bonus.mkv` no longer inherits unrelated sibling titles
  via the ancestor cache.** The CLI's inheritance-blocking predicate
  (previously `is_sample_dir`, now `is_inheritance_blocking_dir`) covered
  `sample/samples/subs/subtitles/featurettes` but missed the equally
  common `extras/extra/specials/bonus`. In `--batch -r` mode, that gap
  let an unrelated movie title at the batch root leak into Extras
  subtrees of an adjacent show. (#208)
- **CJK fansub patterns `[Nth - NN]` and `[总第NN]` are now parsed as
  episode markers** instead of being absorbed into the title. Catches
  real-world filenames from the Re:Zero / 12 Kingdoms / similar fansub
  release groups. (#212, #213)
- **Ancestor-path `Source` matches are dropped when the filename itself
  carries a Source token.** Prevents directory-level source hints (e.g.
  `BluRay/Show.S01E01.WEB-DL.mkv` resolving to `BluRay`) from
  overriding the more specific filename-level signal in `--batch -r`
  mode. (#212, #215)

### Security

- **`list_media_files` now skips symlinks**, mirroring the hardening
  already applied to `walk_dir_inner` for `--batch -r`. The function
  backs both `--context` mode and `--batch <dir>` (without `-r`); the
  previous use of `Path::is_file()` followed symlinks, allowing an
  attacker who controls files inside the user-chosen directory to inject
  crafted basenames from outside the directory into the parser. Hunch
  only reads basenames (not file contents), so the impact was low — but
  matching `walk_dir`'s defense story keeps both CLI entry points
  consistent. (#209)

### Added

- **`HunchResult::is_movie()`, `is_episode()`, `is_extra()` convenience
  methods.** Pure derived getters over the existing `media_type()` typed
  accessor. All three return `false` when media type is unknown rather
  than defaulting to a guess — callers needing to distinguish "definitely
  not X" from "unknown" should still use `media_type()` directly. (#156)
- **`Property::AudioBitRate`, `Property::VideoBitRate`, `Property::Mimetype`
  variants** with matching `HunchResult::audio_bit_rate()`,
  `video_bit_rate()`, `mimetype()` accessors. The bit-rate split is
  classified by unit (`Kbps` → audio, `Mbps` → video); mimetype is a
  pure derivation from container extension (mp4 → video/mp4, mkv →
  video/x-matroska, etc.; unknown → `None`, never fabricated). All three
  properties moved from 0% to 100% accuracy on the compatibility corpus.
  (#158, #165)
- **DVD region codes R0–R6** in the property exact-match table.
  Previously only R5 was recognized. R7–R9 are intentionally omitted to
  limit false positives on niche release-group tokens. (#156)

### Changed

- **⚠️ BREAKING: removed `Property::BitRate` variant.** Deprecated in
  this same release wave (#165) and unreachable from any parser path
  since the bit-rate split landed: the regex captures `[KkMm]` and both
  branches map to `Property::AudioBitRate` (Kbps) or
  `Property::VideoBitRate` (Mbps). The previous "defensive fallback"
  was dead code. Removing it now (under the v2.0.0 major bump) avoids
  forcing a v3.0.0 just to delete one variant later.

  **Migration:** if your code matches on `Property::BitRate`, switch to
  the unit-typed variants. The `#[non_exhaustive]` annotation already
  requires a wildcard arm, so the diff is usually a one-liner:

  ```rust
  match prop {
      // Before:
      Property::BitRate       => handle_either(value),
      // After:
      Property::AudioBitRate  => handle_audio(value),
      Property::VideoBitRate  => handle_video(value),
      _ => {}
  }
  ```

  The matching `bit_rate` JSON output key is also gone; downstream JSON
  consumers should read `audio_bit_rate` / `video_bit_rate`. (#144, #165)

- **⚠️ BREAKING: public module surface dramatically reduced.** Four
  sub-modules were demoted from `pub mod` to `pub(crate) mod`:
  `matcher`, `properties`, `tokenizer`, `zone_map`. The intended public
  API — `hunch()`, `hunch_with_context()`, `Pipeline`, `HunchResult`,
  `Confidence`, `MediaType`, `Property` — is unchanged and remains
  reachable at the crate root via the existing `pub use` re-exports in
  `src/lib.rs`.

  **What this breaks:** any downstream code using deep import paths like
  `use hunch::matcher::span::Property;` or `use hunch::tokenizer::Token;`.

  **Migration:** switch deep imports to the crate-root re-exports:

  ```rust
  // Before (v1.x):
  use hunch::matcher::span::Property;
  use hunch::matcher::span::MatchSpan;  // no longer reachable

  // After (v2.0.0):
  use hunch::Property;                  // re-exported at crate root
  // MatchSpan is now internal — use HunchResult accessors instead
  ```

  **Public surface impact:** 853 lines → 202 lines (76% reduction).
  Internal helpers like `matcher::engine::resolve_conflicts`,
  `regex_utils::{CharClass, BoundarySpec, BoundedRegex}`,
  `tokenizer::{Token, Segment, BracketGroup}`, and `zone_map::ZoneMap`
  are no longer part of the SemVer contract.

  Why: the `pub mod` declarations were leaking ~188 internal items into
  the public API by accident. Locking these in as v2.0.0 commitments
  would have made every internal refactor a SemVer hazard. The audit
  also surfaced legitimate dead code (4 unused methods, 2 unused
  re-exports, 6 unused fields) which is removed or marked
  `#[allow(dead_code)]` with an explanatory note. (#144)

- **⚠️ BREAKING: `MatchSpan` builder methods renamed `as_*` → `with_*`.**
  `as_extension` → `with_extension`, `as_path_based` → `with_path_based`,
  `as_reclaimable` → `with_reclaimable`. These were never user-facing
  (now `pub(crate)`) so the rename only affects internal callers; no
  migration needed for downstream code. The rename brings them in line
  with the existing `with_priority` / `with_source` builders and
  resolves the `clippy::wrong_self_convention` lint (consuming builders
  conventionally use `with_*`). (#144)

- **⚠️ BREAKING: public enums now carry `#[non_exhaustive]`.** Affected
  enums: `Property`, `MediaType`, `Confidence`, `SegmentKind`, `Source`,
  `ZoneScope`, `Separator`, `BracketKind`, `CharClass` (every public
  enum reachable from the crate). Downstream code that matches
  exhaustively on these enums **must** add a wildcard arm:

  ```rust
  match prop {
      Property::Title => ...,
      // ... existing arms ...
      _ => ...,  // ← now required
  }
  ```

  Why: this lets future minor releases add new variants (the bit-rate
  split in #165 was the immediate trigger) without re-breaking the API
  every time. `Confidence` and `SegmentKind` were caught by the v2.0.0
  prerelease audit (#196) — every `pub enum` in the crate is now
  consistently `#[non_exhaustive]`. (#172, #196)

### Fixed

- **Website false-positives on country-code TLDs inside language
  abbreviations.** Filenames like `Community.s02e20.rus.eng.720p.mkv`
  no longer extract `s02e20.ru` as a website. The TLD alternation now
  requires a trailing word boundary, so `.ru` cannot match inside
  `.rus`, `.com` inside `.community`, etc. (#163, #167)
- **Anime-release bit-rate notation** (`kbit`, `mbits`) now parsed
  correctly via suffix alternation. (#165)
- **`DD5.1.448kbps`-style filenames** no longer mis-parse the leading
  digits as part of the bit-rate (regex bound tightened to `\d{1,2}`).
  (#165)

### Internal / Infrastructure

This release lands a substantial documentation investment motivated by
the project moving from "experimental, no users" to "users filing real
bug reports." None of the items below change parser behavior, but they
meaningfully improve the project's ability to catch regressions before
they ship.

**What survived to v2.0.0:**

- **Documentation portal** at <https://lijunzh.github.io/hunch/>
  built with mdbook. (#188, #190)
- **Release pipeline hardening** — PR-time CI now also runs on release
  branches; release workflow is more defensive. (#150, #151, #152, #159)
- **Misc test additions** pinning behaviors against future regressions:
  `TitleStrategy` fallback ordering (#154, #161), `cli_walk_dir`
  safety boundaries (#153, #162), parse-torrent-name corpus pins
  (#157, #164).
- **Mutation-killing test additions** from the cargo-mutants triage
  pass survive as permanent regression coverage in `tests/` even though
  the nightly `mutants.yml` workflow itself was dropped: 29 mutants
  killed across #175, #180, #181, #182, #183, #184, #185.

**What was added during the cycle and then rolled back (see Removed):**

The CI infrastructure burst between v1.1.x and v2.0.0 — cargo-llvm-cov
coverage tracking (#145, #168), nightly cargo-mutants (#146, #169, #170,
#173), cargo-fuzz (#147, #174), continuous benchmarking via criterion +
github-action-benchmark (#148, #176, #177, #178, #179, #186, #189, #191,
#192, #194), and the cargo-public-api surface tripwire (#144, #171) —
all got built and then trimmed in #216, #217, #222 once we acknowledged
this is a single-developer hobby crate. The investment paid for itself
in permanent test additions (above) and in the public API audit it
drove (#197), but the workflows themselves were over-engineered for the
project's actual scale.

## [1.1.8] - 2026-04-17

### Changed

- **`--batch -r` now bounds recursion depth and skips symlinks.** Recursive
  directory walks (`hunch --batch <dir> -r`) cap at 32 levels deep and
  silently skip symbolic links — both regular files and directories.
  Defends against denial-of-service via deeply nested trees (stack
  overflow) and symlink loops (infinite recursion). Users with curated
  libraries that rely on symlinks (e.g., a `Movies/` directory built from
  NAS symlinks) will see fewer or zero results in v1.1.8 — either follow
  the symlinks before invoking hunch, or run hunch on the original
  directory tree. (#137)

### Fixed

- **Anime titles containing `" - "` and `"Part N"`** — in `[Group] Show - Sub
  Part 2 - 13 [tags]` style filenames, the title is now extracted as the full
  `Show - Sub Part 2`. Previously the parser truncated at the first `" - "`
  and incorrectly extracted `Part 2` as a standalone `part` property.
  (#124, #127)

### Refactored

- **Pipeline `rule_registry` extracted** from `pipeline/mod.rs` into its own
  module. Centralizes the legacy / TOML rule registration so the pipeline
  orchestration stays at the orchestration layer of abstraction. (#134)
- **Title `find_title_boundary` renamed** for clarity, with documented
  semantics and a pinned caveat preventing accidental re-introduction of the
  pre-rename behavior. (#128 Debt #4, #133)
- **Title fallback extractors unified** behind a new `TitleStrategy` trait.
  The 5–6 ad-hoc extractor functions are now first-class strategy types in
  `properties/title/strategies/`, registered in a single ordered fallback
  list. (#128 Debt #1, #132)
- **Part reclaimable when Episode present.** `Part N` matches in the same
  set as an `Episode` match are now marked reclaimable so the existing
  title-absorption step can fold them into the title uniformly. Replaces
  the bespoke `absorb_part_into_title` post-hoc corrector (in line with the
  D10 "no post-hoc correctors" tripwire). (#128 Debt #3, #131)
- **`clean_title` decomposed** into composable transforms (`strip_*`,
  `normalize_separators`, `trim_trailing_punct`, `strip_trailing_keywords`,
  `clean_title_preserve_dashes`, `DashPolicy`). Each transform is
  individually testable and composable; `clean_title` becomes a thin
  orchestrator. (#128 Debt #2, #130)
- **`mark_reclaimable_when_episode_present` visibility tightened** from
  `pub` to `pub(crate)`. Internal-only helper; never intended as part of
  the public API surface. (release-prep)

### Tests

- **Three regression scenarios pinned** as named tests in dedicated files:
  flat-batch warning hint, parent-context propagation, and wrong-type path
  inference. Prevents silent regression of behaviors that previously had
  only ad-hoc coverage. (#138)
- **`tests/cli_walk_dir_safety.rs`** added alongside #137 with four
  scenarios: deep-tree depth bound (40 levels, control file at depth 1);
  realistic-depth happy path (depth 6); `cfg(unix)` symlink-loop containment
  (counts occurrences to prove non-following); outside-root symlink-escape
  rejection. (#137)

### Docs

- **`SECURITY.md` added** at repo root with threat model, vulnerability
  reporting procedure (private GitHub Security Advisories), and explicit
  in-scope / out-of-scope categorization. (#139)
- **API Stability Policy** added to `CONTRIBUTING.md` documenting the hard
  vs. soft public-API contract: `hunch::Pipeline`, `HunchResult`, `MediaType`,
  `Confidence`, `Property`, and the top-level `hunch()` / `hunch_with_context()`
  functions are SemVer-stable; `properties::*` submodules are explicitly
  unstable. (#139)
- **`DESIGN.md` promoted** to a root-level document (was `docs/design.md`).
  Adds D10 "Refactor before accreting" with three concrete tripwire rules:
  no post-hoc correctors, no parallel matchers, no growing dispatchers.
  (#129, #135)
- **`docs/user_manual.md`** updated to document `-r` recursion behavior:
  symlinks are skipped (loop-safe), traversal stops at 32 levels deep.
  (release-prep, paired with #137)
- **Doc drift cleanup** — README, CONTRIBUTING, user_manual, and
  compatibility cross-references audited and refreshed against current
  source state. (#136)
- **Compatibility report** refreshed: 1072 / 1311 fixtures pass (81.8%),
  up from 1071 / 1309 in v1.1.7 (two fixtures added, one new pass).
  (release-prep)

### CI

- **`cargo-semver-checks` PR-time gate** added. Detects accidental
  SemVer-incompatible changes to the public Rust API by comparing PR head
  against the latest crates.io release. Blocks breaking changes within a
  major version line. (#142)
- **Cross-OS PR matrix** — `Check` and `Test` jobs now run on
  ubuntu-latest, macos-latest, and windows-latest. Catches
  platform-conditional compile errors and path-handling differences before
  release time. (#141)
- **Security hardening of CI workflows.** All third-party actions SHA-pinned
  with version comments (defends against tag-republishing supply-chain
  attacks). `cargo audit` now hard-fails on RUSTSEC vulnerabilities (was
  silenced by `|| true`). Dependabot auto-merge metadata-gated to
  patches-only and dev/CI-tooling minor bumps; major bumps and runtime-dep
  minor bumps now require manual review. Two yanked transitive dev-deps
  refreshed (`js-sys 0.3.88` → `0.3.95`, `wasm-bindgen 0.2.111` →
  `0.2.118`). Default `permissions: contents: read` on `ci.yml`. (#140)

### Repository governance

- **`.gitignore` hardened** with broad patterns for accidental secret /
  credential commits (`.env*`, `*.pem`, `*.key`, `id_rsa*`, `secrets*`,
  `credentials.json`, `service-account*.json`). (#139)

## [1.1.7] - 2026-03-23

### Fixed

- **Bracket metadata leakage** — bracketed metadata in CJK/anime filenames no
  longer leaks into `episode_title`, and release-group extraction now prefers
  the actual first bracket group instead of bracket fragments. (#92)
- **Generic category directories** — library/category directories like
  `English/`, `Japanese/`, `Anime/`, and CJK bonus folders are filtered more
  aggressively so they do not become titles. (#95)
- **Parent-context fallback in batch mode** — files in sparse extras/specials
  subdirectories now fall back to parent-directory context more reliably during
  recursive batch parsing. (#96)
- **Empty intermediate directory propagation** — recursive batch parsing now
  preserves useful parent context through empty/intermediate directory layers
  instead of dropping title hints. (#98)
- **Explicit movie signals override `tv/` path hints** — filenames and parent
  directories containing strong movie cues such as `The Movie`, `... Movie`,
  and `劇場版` now classify as `type=movie` even inside TV-oriented directory
  trees. (#99)
- **Natural-language first brackets** — filenames like
  `[Kimetsu no Yaiba Mugen Ressha Hen][JPN+ENG]...` now treat the first bracket
  as `title` when it looks like natural language instead of a release group.
  (#100)

### Docs

- Added a README **Known Limitations** section documenting the main remaining
  edge-case categories and their tradeoffs. (#103)

## [1.1.6] - 2026-03-22

### Added

- **`MediaType::Extra`** — new media type variant for supplementary content
  (NCED, NCOP, OP, ED, SP, PV, CM, OVA, OAD, ONA, Menu, Tokuten). Files
  with `episode_details` but no episode/season/date markers now return
  `type=extra` instead of `type=episode`. The specific marker remains
  accessible via `episode_details()`. (#89)
- **Recursive `--batch -r`** — new `-r`/`--recursive` flag walks the full
  directory tree and groups siblings per-directory. Enables cross-file title
  extraction for deeply nested libraries (`tv/Show/Season 1/01.mkv` →
  `title: "Show"`). (#66)
- **Library ergonomics** — `Property` re-exported at crate root
  (`use hunch::Property`); 10 new typed accessors on `HunchResult`
  (`episode_details()`, `language()`, `languages()`, `subtitle_language()`,
  `subtitle_languages()`, `bonus()`, `date()`, `film()`, `disc()`,
  `media_type()`); `MatchSpan::value` implements `AsRef<str>`. (#73)
- **Flat `--batch` warning** — when `--batch <dir>` is used without `-r`
  and subdirectories contain media files being skipped, hunch prints a hint
  to stderr suggesting `--batch -r`. (#74)

### Fixed

- **"Movie N" parsed as episode** — `Detective.Conan.Movie.10...` in a
  `movie/` directory now returns `type=movie`. Bare number matches at
  HEURISTIC priority lose to movie-directory path context; strong S/E
  markers still win. (#88)
- **Missing anime bonus markers** — SP, OVA, OAD, ONA, OP, ED, and MENU
  tokens now emit `episode_details`, fixing classification of common anime
  BD bonus content. (#68)
- **Batch mode parent dir fallback** — `--batch` now passes
  `parent_dir/filename` to the pipeline so `extract_title_from_parent()`
  has directory context. Fixes ~860 files that previously parsed without a
  title. (#62)
- **Batch siblings invariance** — siblings passed to the invariance engine
  now include the parent directory path so the invariant title text (e.g.,
  "Paw Patrol") is correctly identified and suppressed from episode titles.
  (#63)

### Changed

- **Named priority constants** — new `src/priority.rs` module exposes
  `STRUCTURAL`, `KEYWORD`, `VOCABULARY`, `DEFAULT`, `HEURISTIC`,
  `POSITIONAL` tiers (and others) as named constants. Replaces magic
  integers throughout the codebase. (#85)
- **Named zone rules** — zone rules are now referred to by descriptive
  names (e.g., `language_in_title_zone`) instead of numbers (Rule 1,
  Rule 2, …). (#86)

### Docs

- Added `--batch -r` flag to CLI help, README, and user manual. (#69)
- Added P5 principle (surface ambiguity) and updated D6 in design.md. (#76)
- Restructured design.md: separated principles, decisions, and boundaries
  into distinct sections. (#77, #78)
- Added Mission section to design.md — hunch is not a guessit port. (#79)
- Scoped D7 to reflect reality; acknowledged D9 matcher classes. (#84)

### Tests

- Added CLI integration tests for the flat-batch subdirectory warning. (#75)

## [1.1.5] - 2026-03-20

### Added

- **CJK episode markers** (`第N話`, `第N集`, `第N回`, `第N话`) — structural
  pattern recognition for Japanese and Chinese episode numbering. Full-width
  digit normalization (０-９ → 0-9) included. (#46)
- **Anime bonus vocabulary** — NCOP, NCED, PV, CM tokens emit
  `EpisodeDetails`, correctly classifying bonus content as episodes. (#46)
- **Path-based type inference** — directory names (`tv/`, `anime/`,
  `donghua/`, `Season N/`, `sN/`) force `MediaType::Episode` even when
  the filename alone lacks episode markers. (#46)
- **InvarianceReport** with year/episode signal detection — cross-file
  sequential analysis identifies bare numbers as episodes and suppresses
  invariant years from metadata. (#47, #48)
- **Source tagging** (`Structural`, `Context`, `Heuristic`) on all
  `MatchSpan`s — heuristic-only results cap confidence at Medium. (#47, #48)
- 28 new integration tests (370 → 386 total) covering CJK markers,
  path inference, invariance signals, cross-feature interactions, and
  panic safety edge cases.

### Changed

- **`find_invariant_text`** now returns `(usize, String)` — pre-computed
  byte offset eliminates fragile `input.find()` re-search that could match
  the wrong occurrence for short/repeated title strings.
- **`find_invariant_text`** accepts `&[&[UnclaimedGap]]` instead of
  cloning all gap Vecs (zero-copy).
- **Year signal expansion** sorts signals by `.start` before the loop,
  preventing non-adjacent text from being glued into titles.
- **Heuristic eviction guard** — `apply_invariance_signals` now checks
  for non-heuristic overlaps *before* evicting heuristic matches,
  preventing data loss when a codec or screen-size match occupies the
  same span.
- **Trailing Part regex** hoisted to `LazyLock<Regex>` (was compiled
  per-call in episode title extraction).
- **`is_episode_directory`** uses `strip_prefix('s')` instead of
  `component[1..]` byte indexing for safe UTF-8 handling.

### Fixed

- **`CODEC_NUMBERS` shared constant** (264, 265, 128) — extracted from
  duplicated checks in `invariance.rs` and `episodes/mod.rs`. (DRY)
- Stale SP comment orphan removed from `anime_bonus.toml`.
- Unused `_input` parameter removed from `apply_invariance_signals`.
- `.unwrap()` → `.expect()` on CJK regex capture groups.

## [1.1.4] - 2026-03-20

### Added

- **Cross-file context for title extraction** (`run_with_context`, `hunch_with_context`) —
  when sibling filenames are provided, hunch identifies the invariant text across
  files as the title. Dramatically improves CJK and non-standard filename parsing. (#47)
- **CLI `--context <dir>`** flag — use sibling files from a directory for
  improved title detection.
- **CLI `--batch <dir>`** flag — parse all media files in a directory with
  mutual cross-file context.
- **`Confidence` enum** on `HunchResult` — `High | Medium | Low` based on
  structural signals (tech anchors, title quality, cross-file context).
- Low-confidence CLI warning suggesting `--context` when results are uncertain.
- Architecture documentation for cross-file context design decisions. (#48)
- 10 matching constraint tests covering `not_before`, `not_after`,
  `requires_context`, `requires_nearby`, side effects, compound windows,
  zone scoping, and reclaimable matches.

### Changed

- **Pipeline refactored** into `pass1()` / `pass2()` for reuse by cross-file
  context. No behavior change for existing `run()` callers.
- **`Token::lower()` now cached** — lowercased text computed once at
  tokenization, eliminating 6+ redundant allocations per token in matching.
- **`trim_title_suffix` zero-alloc** — uses `&str` slices instead of cloning
  in a loop.
- **CLI deps feature-gated** — `clap` and `env_logger` now behind the `cli`
  feature (enabled by default). Library consumers no longer pull in CLI
  dependencies.
- `--batch` now properly conflicts with positional filename args.
- `list_media_files` signature: `&PathBuf` → `&Path` (idiomatic Rust).

### Fixed

- Stale doc-links pointing to `hunch` instead of `hunch_with_context`.
- `Pipeline` doc comment merged with `SegmentScope` doc (missing blank line).
- ARCHITECTURE.md pass rate updated to 81.8%.
- README.md: removed deleted `options.rs`, updated test count to 333.

## [1.1.3] - 2026-03-19

### Changed

- **Overall pass rate: 81.7% → 82.2%** (1,069 → 1,076 / 1,309).
- **Structure-aware neighbor-context disambiguation** — replaced fragile
  positional heuristics ("first half of title zone", "before the anchor",
  "unmatched bytes ratio") with principled structural reasoning based on
  what actually surrounds each token. New `token_context` module provides:
  - **Neighbor roles**: Score adjacent tokens as title words vs tech tokens.
  - **Peer reinforcement**: Adjacent tokens of the same property type
    (e.g., FRENCH next to ENGLISH) signal a metadata cluster.
  - **Structural separators**: Tokens after " - " or in brackets are
    metadata, not title content.
  - **Structural fallback**: Edge-of-segment tokens use position relative
    to first tech anchor as tiebreaker.
  - **Duplicate detection**: Same value in firm tech context elsewhere
    drops the title-zone instance.
- **Structure-aware episode title extraction** — episode title is now
  extracted from whichever path segment contains the episode anchor,
  not hardcoded to the leaf filename.
- **TOML-driven disambiguation** — new `requires_nearby` and
  `reclaimable` fields in TOML rules reduce Rust-side special-casing.

### Improved

- **language: 80.3% → 81.0%** — neighbor context + peer reinforcement.
- **title: 91.8% → 92.0%** — better language filtering.
- **episode_title: 73.6% → 76.1%** — parent-dir extraction, boundary fixes.
- **other: 88.8% → 89.1%** — TOML-driven `requires_nearby` for "Proper".

### Fixed

- Episode title extraction from parent directories when the leaf filename
  contains only a numeric code (e.g., `Bones.S12E02.The.Brain.In.The.Bot
  .1080p.WEB-DL/161219_06.mkv` → episode_title: "The Brain In The Bot").
- Language "FR" after " - " separator no longer dropped
  (`Love Gourou (Mike Myers) - FR` → language: French).
- Adjacent language tokens now reinforce each other as metadata
  (`QC.FRENCH.ENGLISH.NTSC` → both languages detected).
- JSON numeric coercion limited to semantically numeric properties.
- Added BDMux/BRMux/BDRipMux/BRRipMux source patterns.
- Multi-segment alternative_title with earliest-boundary fix.

### Refactored

- `Property` enum uses `define_properties!` macro (DRY).
- 8 positional args replaced with `MatchContext` struct.
- `known_tokens.rs` renamed to `validation.rs`.

### Removed

- `Options` struct, `hunch_with()`, `--type`/`--name-only` CLI flags.
  These were dead code from v1.0.0 (never wired into the pipeline).
- `src/options.rs` module deleted.

## [1.1.2] - 2026-02-28

### Fixed

- **docs.rs build** — added `rust-version = "1.85"` and
  `[package.metadata.docs.rs]` to `Cargo.toml`. Edition 2024 requires
  Rust 1.85+; docs.rs needs this hint to select a compatible toolchain.
  Versions 1.0.0–1.1.1 failed to build on docs.rs for this reason.

## [1.1.1] - 2026-02-28

### Fixed

- **`cargo fmt`** — applied rustfmt to all files modified in v1.1.0.
  No logic changes; line wrapping only.

## [1.1.0] - 2026-02-28

### Added

- **Structured logging** — integrated the `log` crate with `debug!` and
  `trace!` instrumentation across the full pipeline. Each stage (tokenize,
  zone map, matching, conflict resolution, zone disambiguation, title
  extraction) emits diagnostic messages. Zero runtime cost when no
  subscriber is attached.
- **`--verbose` / `-v` CLI flag** — enables `hunch=debug` logging via
  `env_logger`. Users can also set `RUST_LOG=hunch=trace` for per-match
  detail.
- **`env_logger` dependency** — powers CLI log output.
- **`#![warn(missing_docs)]`** — compiler lint prevents future doc
  regressions.
- **15 new doc-tests** — all rustdoc examples are compiled and run as
  part of `cargo test` (total: 295 tests).

### Changed

- **Comprehensive Rustdoc coverage** — 81 missing-doc warnings → 0:
  - All 49 `Property` enum variants documented with example values.
  - `HunchResult`, `Options`, `Pipeline`, `MatchSpan`, `MediaType`
    enriched with usage examples and cross-links.
  - `hunch_with()` fully documented with two worked examples.
  - Crate-level docs (`lib.rs`) expanded: Quick Start, Options,
    Property access, Multi-valued, JSON output, Logging, Architecture.
  - All 15 `find_matches()` functions documented.
  - `SideEffect`, `BoundedRegex`, `TitleYear` fields documented.
  - Internal modules (`matcher`, `properties`) marked with stability notes.
- **README.md** — added Logging section, `--verbose` flag, `Options`
  example, API Documentation section with docs.rs links, updated test
  count (295).
- **CLI error handling** — JSON serialization errors now print to stderr
  and exit(1) instead of silently producing empty output.

### Fixed

- **~30 bare `.unwrap()` calls** replaced with descriptive `.expect()`
  messages across `zone_map.rs`, `bit_rate.rs`, `size.rs`, `uuid.rs`,
  `crc32.rs`, `year.rs`, `version.rs`, `proper_count.rs`,
  `release_group/mod.rs`, `episodes/mod.rs`, `episodes/patterns.rs`.
- **O(n²) comment** added to `resolve_conflicts()` documenting
  algorithmic complexity and future optimization path.
- **`#[allow(dead_code)]` on `Options`** annotated with TODO explaining
  planned `media_type` / `expected_title` wiring.

## [1.0.1] - 2026-02-28

### Fixed

- **Documentation patch** — v1.0.0 shipped with incorrect compatibility
  numbers in README. This release corrects all documentation to match
  actual test results (81.7%, 1,069 / 1,309).
- Updated COMPATIBILITY.md version reference to v1.0.1.
- Added missing CHANGELOG entries for v1.0.0 and v1.0.1.

## [1.0.0] - 2026-02-28

### Changed

- **Stable release** — first non-pre-release version.
- Removed "in progress" / "developing" warnings from all documentation.
- Updated all compatibility numbers to match current test results.
- CLI description updated.

### Summary

- **81.7% compatibility** with guessit's 1,309-case YAML test suite.
- **22 properties at 95%+ accuracy**, 16 at 100%.
- **All 49 properties implemented** (3 intentionally diverged).
- Zero-dependency on network, databases, or ML.
- Single binary, TOML rules embedded at compile time.

## [0.3.1] - 2026-02-27

### Fixed

- **Language/subtitle_language disambiguation** — Add zone Rule 8 to
  suppress Language matches contained within SubtitleLanguage spans.
  Fixes cases like `ENG.-.FR Sub` where `FR` was incorrectly detected
  as both language and subtitle_language.
- **Subtitle language 2-letter codes** — Add ISO 639-1 codes (FR, SV,
  DE, etc.) to the `LANG SUBS` regex. Patterns like `FR Sub` and
  `SV Sub` now correctly produce subtitle_language matches.
- **Bracket subtitle over-matching** — Tighten the `SUB_LANG` regex
  separator class to exclude `)}]`, preventing greedy matches that
  consumed content past closing brackets (e.g., `St{Fr-Eng}.Chaps]`).
  Multi-language bracket patterns like `St{Fr-Eng}` now correctly
  extract both languages.
- **Remove unused `is_episode_property`** — Dead code cleanup.

### Changed

- **language.yml pass rate** — 66.7% → 100% (ratcheted to 98%).
- **Enable Language rules in directory segments** — Language TOML
  matching now applies to directory components with per-directory
  zone filtering.
- **LC-AAC audio profile** — Added Low Complexity pattern.
- **Space-separated episode numbers** — Zero-padded episode numbers
  with spaces are now detected.
- **Spanish season keyword** — `Temp` recognized as Temporada.
- **Bonus without film/year** — Implies episode media type.
- **Portuguese 'pt' code** — Added ISO 639-1 code for language matching.
- **Multi-dot release groups** — Names like `YTS.LT` are merged.
- **Mid-filename bracket release groups** — Detection improved.
- **Bracket trailing strip** — Metadata cleanup for release groups.
- **Episode title paren fix** — Don't truncate at parens with digits.
- **Bracket '/' skip** — Skip bracket groups with slashes in RG detection.
- **Episode title separator** — Strip leading separators.
- **Per-directory Other rules** — Other property matching with zone filtering.
- **Compound bracket groups** — Tokenizer model improvements.

## [0.3.0] - 2026-02-26

### Added

- **Two-pass pipeline** — Release group extraction runs after conflict
  resolution (Pass 2), using resolved match positions instead of a
  130-token exclusion list.
- **Position-based release group validation** — `is_position_claimed()`
  checks candidate spans against resolved tech matches. Replaces the
  DRY-violating `is_known_token()` function.
- **Bracket group model** — `BracketGroup` struct in tokenizer tracks
  matched bracket pairs (Square, Round, Curly) with positions and content.
- **Per-directory zone maps** — `SegmentZone` provides title/tech zone
  boundaries for directory segments. TOML zone-scope filtering now works
  for directory tokens.
- **TokenStream in Pass 2** — All positional extractors (release_group,
  title, episode_title, film_title, alternative_title) receive the full
  TokenStream for bracket-aware and path-aware parsing.
- **Suspicious Other detection** — `Other:Proper` in episode titles is
  treated as title content when the original token text is not a release
  tag and the next word is not a tech token.
- **Episode title separator splitting** — show title repetition after
  ` - ` is correctly split from the actual episode title.
- **Trailing Part stripping** — "Part N" at the end of episode titles
  is stripped (Part is extracted as a separate property).
- **EpisodeCount/SeasonCount boundary** — episode title extraction
  starts after episode_count matches, not just episode matches.
- **Title: leading tech skip** — when filename starts with codec tokens,
  title extraction skips to the first non-tech gap.
- **Zone Rule 1 duplicate language detection** — drops language in
  title zone when the same language appears in the tech zone.

### Changed

- **Overall pass rate: 79.0% → 80.0%** (1,034 → 1,047 / 1,309).
- **title: 90.1% → 91.6%** — leading codec, language dedup, asterisks.
- **release_group: 89.1% → 90.2%** — post-resolution, SC/SDH context.
- **episode_title: 70.1% → 74.1%** — boundaries, Part strip, suspicious Other.
- **other: 83.7% → 84.8%** — Zone Rule 5 post-RG, HQ adjacency.
- **`release_group::find_matches()`** signature changed to accept
  `(input, resolved_matches, zone_map, token_stream)`.
- **All Pass 2 extractors** now accept `token_stream` parameter.
- **Zone Rule 5** moved to `apply_post_release_group_rules()` so it
  can see release group positions.

### Fixed

- **video_codec.toml**: HEVC suffix regex `hevc.+` → `hevc[a-zA-Z0-9_]+`
  to prevent multi-token window over-matching (e.g., HEVC.Atmos-GROUP).
- **video_profile.toml**: SC/SCH/SDH require preceding codec token
  (`requires_before`). Prevents false positives where SC is a release
  group name or SDH means subtitle tag.
- **Title asterisk stripping**: `*` treated as separator character.
- **Episode title REPACK/REAL**: checks original input text, not just
  the Other match value, to distinguish metadata from title content.

### Removed

- **`is_known_token()`** — 130-token exclusion list replaced by
  position-based overlap detection + 20-token curated non-group list.

## [0.2.2] - 2026-02-26

### Added

- **`requires_before` constraint** in TOML rule engine — symmetric with
  `requires_after`. A match is rejected unless the previous token
  (lowercased) is in the list.
- **Zone Rule 8: Source subsumption dedup** — when both a generic
  source (TV) and a specific source (HDTV) exist, the generic is dropped.
- **AmazonHD side_effect** — `AmazonHD` now emits both
  `streaming_service:Amazon Prime` and `other:HD`.
- **Tier 2 anchor expansion** — `dvd`, `dvdr`, `bd`, `pal`, `ntsc`,
  `secam` added as unambiguous tech vocabulary for zone boundary detection.
- **Year-as-anchor for zone filtering** — when title content before a
  year is ≥6 bytes, the year enables zone filtering even without Tier 1/2
  anchors. Fixes titles like `A.Common.Title.Special.2014`.

### Changed

- **Overall pass rate: 76.6% → 79.1%** (1,003 → 1,036 / 1,309).
- **edition: 97.6% → 100%** on per-property accuracy.
- **source: 95.4% → 97.5%** — BD standalone, source dedup.
- **title: 89.1% → 90.8%** — bracket group boundary detection,
  year-as-anchor zone filtering, Edition Collector pattern,
  parent dir after-match extraction.
- **other: 81.7% → 84.5%** — HQ/LD unrestricted, Complete context,
  SCR screener, FanSub pruning, Dubbed not_after.
- **language: 77.5% → 84.5%** — FLEMISH nl-be, Tier 2 anchor improvements.
- **episode_title: 70.1% → 72.1%** — Date-based anchoring, Part exclusion.
- **year: 96.1% → 96.5%** — first-paren disambiguation.
- **release_group module** split into `mod.rs` + `known_tokens.rs`
  (626 lines → 312 + 190).

### Fixed

- **HQ standalone** → Other:High Quality (was audio_profile:High Quality).
  AudioProfile HQ now requires AAC prefix.
- **LD/HQ** moved from tech_only to unrestricted zone scope
  (fixes detection when appearing before the first Tier 2 tech token).
- **Dubbed** no longer emits Other:Dubbed after language names
  (GERMAN.DUBBED → just language, not Other).
- **Complete** now requires contextual preceding token (season, language,
  number, source) to avoid false-positive matching on title words.
- **Fix** requires tech tokens on both sides (`requires_before` +
  `requires_after`) per guessit semantics.
- **Edition Collector** 2-token pattern added (French reversed form).
- **Bracket group titles** now apply find_title_boundary
  (`[Ayako] Infinite Stratos - IS` → `Infinite Stratos`).
- **Episode titles** no longer stop at Part matches
  (`Elements.Part.1.Skyhooks` → full episode title).
- **Zone Rule 5** extended with adjacency gap and Fan Subtitled value.

## [0.2.1] - 2026-02-26

### Added

- **`bit_rate` property** — detects audio/video bit rates from filename
  patterns (`320Kbps`, `19.1Mbps`, `1.5Mbps`). Emitted as a single
  `bit_rate` (not split into audio/video — see COMPATIBILITY.md).
- **`episode_format` property** — detects "Minisode" / "Minisodes".
- **`week` property** — detects "Week 45" in episode context.
- **Zone map (ZoneMap)** — two-phase anchor detection for structural
  filename analysis. Tier 1+2 anchors establish tech_zone_start;
  Tier 3 year disambiguation uses that boundary.
- **`zone_scope` in TOML rules** — `tech_only` and `after_anchor`
  scopes suppress ambiguous tokens in the title zone at match time.
- **Source side-effects in TOML** — `source.toml` now emits Other:Rip,
  Other:Screener, Other:Reencoded via declarative side_effects.
- **Zone Rule 7** — promotes Blu-ray → Ultra HD Blu-ray when UHD/4K/2160p
  signals exist elsewhere in the filename.

### Changed

- **Overall pass rate: 78.2% → 76.6%** (1,023 → 1,003 / 1,309).
  Slight regression from eliminating dual-pipeline overlap; source-specific
  accuracy improved (91% → 100%). See architecture notes below.
- **Source: 91.3% → 100%** on rules/source.yml fixture.
- **Year: 95.2% → 96.1%** — improved boundary handling.

### Architecture

- **Phase A + A.1 complete** — ZoneMap, zone_scope filtering, year
  disambiguation all integrated into pipeline.
- **Dual-pipeline eliminated** — source.rs retired to TOML-only;
  subtitle_language.rs trimmed to algorithmic-only (no TOML overlap);
  language.rs already cooperative (bracket codes only).
- **ValuePattern retired** — year.rs uses plain Regex; ValuePattern
  struct and related code deleted from regex_utils.rs.
- **Dead legacy code removed** — other.rs gutted (282→75 lines);
  source.rs gutted (288→80 lines).
- **File splits for clarity** —
  - `pipeline.rs` (808 lines) → `pipeline/` module: mod.rs (600),
    zone_rules.rs (165), proper_count.rs (68)
  - `title.rs` (1043 lines) → `title/` module: mod.rs (365),
    clean.rs (266), secondary.rs (253)
  - `episodes/mod.rs` find_matches (640-line function) → 25-line
    orchestrator + 6 named category functions
- **Renamed** `other_weak.toml` → `other_positional.toml` for clarity.
- **`episode_details.toml`** tagged with `zone_scope = "tech_only"`,
  retiring zone Rule 4.
- **Zone Rule 1** (language in title zone) now uses ZoneMap boundaries
  directly instead of re-deriving from match positions.
- **cargo clippy** clean — zero warnings.

### Fixed

- **Title: "The 100" pattern** — absolute episode candidates before the
  first S/E span are now skipped.
- **Title: trailing keywords** — strip trailing `Episode`/`Ep` words
  and `-xNN` bonus markers.
- **Title: trailing punctuation** — strip trailing colons, hyphens,
  commas, semicolons.
- **Title: year-as-title** — uses ZoneMap year disambiguation for
  structural handling (e.g., "2001.A.Space.Odyssey.1968").
- **Release group: language prefixes** — `HUN-nIk` → `nIk`,
  `TrueFrench-Scarface45` → `Scarface45`.
- **Episode title: Part boundary** — `Property::Part` stops extraction.

### Intentional divergences (documented)

- **`audio_bit_rate` / `video_bit_rate`**: single `bit_rate` property.
- **`mimetype`**: trivially derived from `container`; redundant.

## [0.2.0] - 2026-02-25

### Added

- **TOML side effects** — one pattern match can emit multiple properties
  (e.g., `DVDRip` → Source:DVD + Other:Rip). Declarative, no callbacks.
- **Neighbor constraints** — `not_before`, `not_after`, `requires_after`
  for context-aware TOML matching.
- **Path-segment tokenizer** — tokenizes all path segments with
  `SegmentKind` (Directory vs Filename).
- **Property-scoped `SegmentScope`** — each TOML rule set declares
  whether it matches directory tokens (`AllSegments` for unambiguous
  tech properties, `FilenameOnly` for ambiguous ones).
- **`absolute_episode`** property — detects absolute episode numbers
  (anime-style) when both S/E markers and standalone ranges coexist.
  0% → 90%.
- **`film_title`** property — extracts franchise title from `-fNN-`
  patterns (e.g., James Bond). 0% → 87.5%.
- **`alternative_title`** property — extracts content after title
  boundary separators (` - `, `--`, `(`). 0% → 43.8%.
- **Title boundary detection** — structural separators (` - `, `--`,
  `()`) stop title extraction at subtitle/director content.
- **Single-word input handling** — bare words without path/extension
  are treated as title.
- **Italian `Stagione`** season keyword support.
- **`audio_channels.toml`** — standalone channel count detection
  (5.1, 7.1, 2ch, mono, stereo).
- **Subtitle language capture groups** — `SUB.FR` / `FR-SUB` patterns
  extract the language code via `{1}` template.

### Changed

- **Overall pass rate: 75.1% → 77.3%** (983 → 1,012 / 1,309 test cases).
- **`fancy_regex` removed entirely** — all regex is now standard `regex`
  crate only (linear-time, ReDoS-immune). 🎉
- **4 legacy matchers fully retired** to TOML-only: frame_rate,
  container, screen_size, audio_codec.
- **`language.rs` gutted** — TOML handles tokens, Rust handles only
  bracket/brace multi-language codes (`[ENG+RU+PT]`, `{Fr-Eng}`).
- **8 dead modules cleaned** — removed vestigial `ValuePattern` code
  from video_codec, audio_profile, color_depth, country, edition,
  episode_details, streaming_service, video_profile.
- **Directory selection** — title extraction now walks directories
  deepest-first (closest to filename preferred).
- **Language zone rule** improved — fixes "The Italian Job" case where
  "Italian" was matched as language instead of title word.
- **Case-insensitive dedup** for language/subtitle_language values.
- All clippy warnings resolved.

### Property improvements

| Property | v0.1.2 | v0.2.0 |
|----------|:------:|:------:|
| video_codec | 94.0% | 98.6% |
| screen_size | 93.7% | 98.4% |
| audio_codec | 91.2% | 97.8% |
| title | 84.6% | 87.9% |
| subtitle_language | 49.4% | 77.8% |
| language | 77.5% | 84.5% |
| episode_title | 69.7% | 70.6% |
| absolute_episode | 0% | 90.0% |
| film_title | 0% | 87.5% |
| alternative_title | 0% | 43.8% |

### Dependencies

- Removed: `fancy-regex` (was fallback for lookaround patterns)
- All regex matching is now guaranteed linear-time via `regex` crate

## [0.1.2] - 2026-02-24

### Added

- **ARCHITECTURE.md** — layered architecture design document with decision
  log (D001–D005) covering TOML rules, regex-only, tokenizer, and
  offline-only constraints.
- **VideoApi property** — DXVA (DirectX Video Acceleration) detection.
- **Proof detection** — standalone `PROOF` tag in Other flags.
- **DOKU support** — German `DOKU` now maps to "Documentary" (like `DOCU`).
- **Español Castellano** — combined pattern maps to Catalan correctly.
- **DTS.HD-MA** — dot-separated `DTS.HD-MA` now matches as DTS-HD.

### Changed

- **Overall pass rate: 61.6% → 75.1%** (806 → 983 / 1,309 test cases).
- **proper_count** — `REAL` keyword scanned case-insensitively but only
  in the technical zone (prevents false positives on titles like
  "Real Time With Bill Maher").
- All clippy warnings resolved (regex-in-loop, collapsible-if, char arrays).
- Updated ARCHITECTURE.md with architecture decisions and v0.2 roadmap.
- Updated README.md with current compatibility stats.

## [0.1.1] - 2026-02-22

### Added

- Pre-built binaries for 5 platforms in GitHub Releases.
- `cargo-binstall` support — install without compiling.

### Fixed

- All clippy warnings resolved.
- `cargo fmt` applied consistently.
- CI workflow now callable as reusable workflow.

## [0.1.0] - 2026-02-22

### Added

- Initial release — Rust port of Python's guessit.
- 27 property matchers covering all 49 guessit properties.
- Span-based conflict resolution engine.
- CLI binary (`hunch "filename.mkv"`) with JSON output.
- Library API: `hunch()` and `hunch_with()` entry points.
- 140 unit tests + doc-tests.
- Validation against guessit's 1,309-case test suite (53.6% pass rate).
- 191 Rust tests (140 unit + 22 regression + 27 integration + 2 doc-tests).
- Benchmark suite (`benches/parse.rs`).

#### Properties at 95%+ accuracy

video_codec, container, aspect_ratio, year, edition, crc32, website,
source, audio_codec, screen_size, audio_channels, date.

#### Properties at 100% accuracy

color_depth, streaming_service, bonus, episode_details, film.

[2.16.3]: https://github.com/lijunzh/hunch/releases/tag/v2.16.3
[2.16.2]: https://github.com/lijunzh/hunch/releases/tag/v2.16.2
[2.16.1]: https://github.com/lijunzh/hunch/releases/tag/v2.16.1
[2.16.0]: https://github.com/lijunzh/hunch/releases/tag/v2.16.0
[2.15.0]: https://github.com/lijunzh/hunch/releases/tag/v2.15.0
[2.14.0]: https://github.com/lijunzh/hunch/releases/tag/v2.14.0
[2.13.0]: https://github.com/lijunzh/hunch/releases/tag/v2.13.0
[2.12.0]: https://github.com/lijunzh/hunch/releases/tag/v2.12.0
[2.11.0]: https://github.com/lijunzh/hunch/releases/tag/v2.11.0
[2.10.1]: https://github.com/lijunzh/hunch/releases/tag/v2.10.1
[2.10.0]: https://github.com/lijunzh/hunch/releases/tag/v2.10.0
[2.9.0]: https://github.com/lijunzh/hunch/releases/tag/v2.9.0
[2.8.3]: https://github.com/lijunzh/hunch/releases/tag/v2.8.3
[2.8.2]: https://github.com/lijunzh/hunch/releases/tag/v2.8.2
[2.8.1]: https://github.com/lijunzh/hunch/releases/tag/v2.8.1
[2.8.0]: https://github.com/lijunzh/hunch/releases/tag/v2.8.0
[2.7.0]: https://github.com/lijunzh/hunch/releases/tag/v2.7.0
[2.6.0]: https://github.com/lijunzh/hunch/releases/tag/v2.6.0
[2.5.0]: https://github.com/lijunzh/hunch/releases/tag/v2.5.0
[2.4.0]: https://github.com/lijunzh/hunch/releases/tag/v2.4.0
[2.3.1]: https://github.com/lijunzh/hunch/releases/tag/v2.3.1
[2.3.0]: https://github.com/lijunzh/hunch/releases/tag/v2.3.0
[2.2.0]: https://github.com/lijunzh/hunch/releases/tag/v2.2.0
[2.1.2]: https://github.com/lijunzh/hunch/releases/tag/v2.1.2
[2.1.1]: https://github.com/lijunzh/hunch/releases/tag/v2.1.1
[2.1.0]: https://github.com/lijunzh/hunch/releases/tag/v2.1.0
[2.0.4]: https://github.com/lijunzh/hunch/releases/tag/v2.0.4
[2.0.3]: https://github.com/lijunzh/hunch/releases/tag/v2.0.3
[2.0.2]: https://github.com/lijunzh/hunch/releases/tag/v2.0.2
[2.0.1]: https://github.com/lijunzh/hunch/releases/tag/v2.0.1
[2.0.0]: https://github.com/lijunzh/hunch/releases/tag/v2.0.0
[1.1.8]: https://github.com/lijunzh/hunch/releases/tag/v1.1.8
[1.1.7]: https://github.com/lijunzh/hunch/releases/tag/v1.1.7
[1.1.6]: https://github.com/lijunzh/hunch/releases/tag/v1.1.6
[1.1.5]: https://github.com/lijunzh/hunch/releases/tag/v1.1.5
[1.1.4]: https://github.com/lijunzh/hunch/releases/tag/v1.1.4
[1.1.3]: https://github.com/lijunzh/hunch/releases/tag/v1.1.3
[1.1.2]: https://github.com/lijunzh/hunch/releases/tag/v1.1.2
[1.1.1]: https://github.com/lijunzh/hunch/releases/tag/v1.1.1
[1.1.0]: https://github.com/lijunzh/hunch/releases/tag/v1.1.0
[1.0.1]: https://github.com/lijunzh/hunch/releases/tag/v1.0.1
[1.0.0]: https://github.com/lijunzh/hunch/releases/tag/v1.0.0
[0.3.1]: https://github.com/lijunzh/hunch/releases/tag/v0.3.1
[0.3.0]: https://github.com/lijunzh/hunch/releases/tag/v0.3.0
[0.2.2]: https://github.com/lijunzh/hunch/releases/tag/v0.2.2
[0.2.1]: https://github.com/lijunzh/hunch/releases/tag/v0.2.1
[0.2.0]: https://github.com/lijunzh/hunch/releases/tag/v0.2.0
[0.1.2]: https://github.com/lijunzh/hunch/releases/tag/v0.1.2
[0.1.1]: https://github.com/lijunzh/hunch/releases/tag/v0.1.1
[0.1.0]: https://github.com/lijunzh/hunch/releases/tag/v0.1.0
