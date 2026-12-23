# Known Limitations

Some names can't be read reliably by a deterministic, offline parser that sees
only the name. These examples show the main kinds; they are not a complete
list.

## Extras in folders with other names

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

## Sample / preview clips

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

## Ambiguous special / episode cross-references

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

## Numbers such as 101 in season folders

`Season 2/205.mkv` can be episode 5 of season 2 or episode 205 of a show that
counts its episodes through. hunch reads it as episode 5, except in season 1:
many shows, anime above all, count on in one season for years, so
`Season 1/101.mkv` is episode 101. The same goes for a number behind the show's
name, if a folder has that name: `Dark Harbor/Season 2/Dark Harbor 205.mkv`.

The other files in the folder can tell, so use `--batch` or `--context`:

- Beside `Season 2/199.mkv`, `Season 2/205.mkv` is episode 205.
- In season 1, `101.mkv` is episode 1 if the numbers in the folder begin at 101.

Numbers with four digits are episodes, too (`Season 1/1005.mkv`), except from
1920 to 2039, because those look like years. Two episodes in one file, such as
`205-206.mkv`, aren't read without a marker like `S02E05-E06`.

## Numbered films without a year

`Harbor Collection/01 - Night Ferry (2017).mkv` is a film, because episodes
rarely have a year in brackets. Without it, `Harbor Collection/01 - Night Ferry.mkv`
looks just like an episode of a show, and is read as one.

## Malformed filenames

hunch assumes that a name has some structure to recover. From a name without
any, such as `asdf_final2(1).mkv`, it takes what is left as the title and
reports `low` confidence.

## Very long inputs

Two limits keep the cost of one name bounded, whatever it contains. Real
files don't reach either.

- **Length:** at most 4,096 bytes are read. A longer path loses its outermost
  folders; a file name that is longer by itself loses its end.
- **Episode runs:** the episodes in one name expand to at most 2,000 numbers.
  A run that would go past that keeps only its first and last episode, so
  `Show.S01E01-E9999.mkv` gives `[1, 9999]`.
