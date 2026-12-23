# Hunch vs guessit — Compatibility

Hunch started as a Rust port inspired by Python's
[guessit](https://github.com/guessit-io/guessit), and we still run hunch
against guessit's test suite as a **secondary benchmark**.

But guessit compatibility is not what hunch is tuned for. Its own set of
labelled names decides what is right, and guessit is a reference point.

> **Last updated:** 2026-12-23, for hunch after v2.9.0 and guessit v4.5.5

---

## Current snapshot

Latest compatibility rerun:

```bash
cargo test compatibility_report --release -- --ignored --nocapture
```

Results against guessit **v4.5.5**'s suites (1,629 cases):

- **1,303 / 1,629** cases passed
- **80.0%** overall compatibility
- **2 intentional divergences** (below)

A few examples of strong property areas:

- `video_codec`: **98.4%**
- `source`: **97.0%**
- `type`: **96.0%**
- `season`: **95.6%**
- `episode`: **94.2%**
- `release_group`: **91.0%**
- `title`: **90.6%**

Areas with the most room left: `subtitle_language` (76.9%), `episode_title`
(77.6%), and the anime credits markers (`NCOP`, `NCED`, `OP2`) that
guessit 4.5 reads as `other` plus `credits_number`.

---

## Keeping up with guessit

guessit is maintained again and releases often (4.5.3 to 4.5.5 shipped in
one week of November 2026). The **guessit Drift** workflow checks on the
1st of each month whether a newer release exists. If it does, it scores
hunch against the new suites and opens a `guessit-drift` issue with the
pass rate on the new cases and the first failures. To refresh:

```bash
git clone --depth 1 --branch <tag> https://github.com/guessit-io/guessit.git /tmp/guessit
python3 .github/scripts/refresh-guessit-fixtures.py /tmp/guessit <tag>
HUNCH_RESULTS=/tmp/after.tsv cargo test compatibility_report --release -- --ignored --nocapture
HUNCH_UPDATE_WRONG=1 cargo test --test guessit_regression
```

`HUNCH_RESULTS` writes one line per case (`PASS`/`FAIL`, file, filename,
failures), so two runs can be diffed case by case. `HUNCH_UPDATE_WRONG`
rewrites `tests/fixtures/guessit-wrong.tsv`, the list of cases hunch gets
wrong. CI fails when a case gets better or worse without a change there.

---

## How to interpret this

guessit compatibility is useful for:

- spotting regressions against a large public fixture set
- finding parser blind spots we may have missed
- measuring broad behavior drift over time

It is **not** the final definition of correctness.

Some guessit fixtures encode parser-specific conventions rather than universal
truth. When compatibility and real-world behavior disagree, hunch prefers the
behavior that is more accurate and maintainable for actual media libraries.

---

## Intentional divergences

Hunch intentionally does not mirror guessit in a few places. Each one is
listed in `DIVERGENCES` in `tests/guessit_regression.rs`, which skips
that property for that case, and here with its reason.

| Case | Property | guessit | hunch | Why |
|---|---|---|---|---|
| `mpeg4-AVC` | `video_profile` | Advanced Video Codec High Definition | (none) | AVC is the H.264 codec name, not the AVCHD camcorder format (#237) |
| `Star Wars: Episode IV - A New Hope (2004)`, `Show Name - Other Name - 02`, `Justin Timberlake - MTV Video Music Awards 2013` | `title`, `alternative_title` | Title ends at the dash; the rest is an alternative title | The whole name is the title | Before an episode, date or year, the text after a dash is nearly always part of the name (`Demon Slayer - Kimetsu no Yaiba - S01E01`), and the short title finds the wrong work in a lookup. A single dash before a tag is kept for the same reason, which guessit's suite counts as wrong in a few more cases |

If you find another, please file an issue: divergences should be
deliberate and documented, not accidental.

---

## What decides what is right

The main signal is hunch's own set, `tests/fixtures/hunch.yml`: several hundred
invented names in the forms that people's libraries have, labelled by hand. Any
that hunch gets wrong is work to do, and every fixed bug adds a name.

Two other sets warn when something changes: guessit's cases above, and 4,404
generated names from [Kinolune](https://github.com/DenisHumen/kinolune). CI
fails when any name in them gets better or worse without a change to the list
of known mistakes. See
[Contributing](../about/contributing.md#when-a-name-gets-better-or-worse).

---

## Reproducing the report

```bash
# Full compatibility snapshot
cargo test compatibility_report --release -- --ignored --nocapture

# Every case with what was expected and what hunch gave
HUNCH_RESULTS=/tmp/results.tsv cargo test compatibility_report --release -- --ignored
```
