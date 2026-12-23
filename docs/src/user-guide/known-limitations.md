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

## Seasons with more than a hundred episodes

In a season folder, a number that starts with the season is read as season and
episode: `Season 1/101.mkv` is episode 1. If the show counts its episodes
through and this is episode 101, only the files beside it can tell. `--batch`
and `--context` read it as 101 when one of them has a number such as 99, which
can't be split that way. A name on its own is always split.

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
