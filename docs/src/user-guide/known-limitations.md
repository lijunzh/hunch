# Known Limitations

In one real-world library audit of 7,838 files, hunch achieved **99.8%
accuracy** across a mixed Anime / English / Japanese / Kids collection.
The remaining failures fall into a small number of edge-case categories
that are difficult to solve reliably with a deterministic, offline
filename parser.

These examples illustrate the main categories of remaining failures
rather than an exhaustive list of every individual filename.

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

Verification clips such as `Sample1.mkv` inside `Samples/` directories
may have their digits interpreted as episode numbers.

```text
movie/.../Samples/Sample1.mkv
  → type=episode, episode=1  (expected: not real media content)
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

## Malformed filenames

Genuinely malformed inputs such as `1.The.mkv.mkv` can still produce
poor results.

**Why this is not prioritized:** hunch assumes filenames contain at
least some recoverable structure. Severely malformed input is treated
as garbage-in, garbage-out.

## Very long inputs

Two limits keep the cost of one name bounded, whatever it contains. Real
files don't reach either.

- **Length:** at most 4,096 bytes are read. A longer path loses its outermost
  folders; a file name that is longer by itself loses its end.
- **Episode runs:** the episodes in one name expand to at most 2,000 numbers.
  A run that would go past that keeps only its first and last episode, so
  `Show.S01E01-E9999.mkv` gives `[1, 9999]`.
