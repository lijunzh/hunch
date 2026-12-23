# Contributing to Hunch

Thanks for helping improve hunch! 🔍

## Reporting Failed Parses

The easiest way to contribute is reporting filenames that hunch gets wrong.

### Option 1: Open an Issue

1. Go to [Issues → New Issue](https://github.com/lijunzh/hunch/issues/new/choose)
2. Select **🎬 Failed Parse Report**
3. Fill in the filename, expected properties, and (optionally) actual output

We'll add your case to hunch's own names and fix the parser.

### Option 2: Submit a PR

Add your test case directly to `tests/fixtures/hunch.yml`, the names that
decide what hunch should do:

```yaml
? Your.Movie.Title.2024.1080p.BluRay.x264-GROUP.mkv
: type: movie
  title: Your Movie Title
  year: 2024
  screen_size: 1080p
  source: Blu-ray
  video_codec: H.264
  release_group: GROUP
  container: mkv
```

**Format rules:**
- `?` line: the filename (or full path)
- `:` block: expected properties, one per line
- List every title, year, date, season, episode, episode title, part and
  release group in the name. Reporting one you didn't list counts as wrong.
- Other properties are only checked when you list them
- Use the same values as `hunch` output (run `hunch "filename"` to see)
- List properties are comma-separated: `language: english, french`

**Quick check before submitting:**

```bash
# See what hunch currently produces
hunch "Your.Movie.Title.2024.1080p.BluRay.x264-GROUP.mkv"

# Run hunch's own names
cargo test own_names
```

## Development

```bash
# Run all tests
cargo test

# Run guessit compatibility report
cargo test compatibility_report -- --ignored --nocapture

# Accept changes in the lists of names hunch gets wrong (see below)
HUNCH_UPDATE_WRONG=1 cargo test --test guessit_regression --test labelled_names

# Run clippy
cargo clippy --all-targets -- -D warnings
```

## When a name gets better or worse

Three sets of names run on every change:

- `hunch.yml`, hunch's own names. They decide what is right, so every wrong
  one is work to do.
- guessit's test cases and Kinolune's labelled names. hunch doesn't try to
  get them all right, because some follow other rules.

The names hunch gets wrong are listed in `tests/fixtures/*-wrong*.tsv`, with
the fields that are wrong, and the tests fail when a list changes:

- **A name got worse:** fix it, or say in the PR why the new answer is better.
- **A name got better:** update the list, so that it can't get worse again
  unnoticed.

The command above rewrites the lists. Check the diff before you commit it.

`.github/scripts/exam.py` scores a hunch binary on Sonarr's and Radarr's own
test names, which hunch isn't tuned on. Read its docstring before you use it.

## Code Style

- `cargo fmt` before committing
- `cargo clippy` with zero warnings
- Follow the design principles in [DESIGN.md](https://github.com/lijunzh/hunch/blob/main/DESIGN.md)
- Prefer context over heuristics (D6)

## CI

Pull requests are tested on Linux. macOS and Windows follow on `main` after the
merge. If your change touches paths, files or line endings, a maintainer can test
the branch on all three first: `gh workflow run ci.yml --ref <branch>`.

## Releases

Maintainer-only. A release starts only when CI is green on `main`. The standard
release flow takes its notes from the matching `## [X.Y.Z]` section of
`CHANGELOG.md`.

### Optional: per-release notes override

For a one-off release (e.g., a hotfix that needs an executive summary or
an upgrade-guide blurb that shouldn't bloat the CHANGELOG), drop a
`RELEASE_NOTES.md` file at the repo root **before tagging**. The release
workflow will use it verbatim instead of the CHANGELOG extract.

**Important:** delete `RELEASE_NOTES.md` after the release ships,
otherwise every subsequent release will reuse the same stale notes.
`RELEASE_NOTES.md` is intentionally **not** in `.gitignore` because the
release workflow needs to read it from a clean checkout.

## API Stability Policy

`hunch` follows [Semantic Versioning](https://semver.org/) on its
**Rust public API** — anything reachable from `pub use` in `src/lib.rs`.
Within the `2.x` line, that surface doesn't break: a breaking change needs a
new major version.

What counts as a breaking change to the **Rust API**:

- Removing or renaming a `pub` item (function, type, variant, field)
- Changing the signature of a `pub` function (parameter / return types)
- Tightening a trait bound on a `pub` item
- Changing a public re-export's source path in a way that breaks
  downstream `use` statements

What does **not** count ("soft API" — free to change in a minor):

- New variants of `Property`, `MediaType` and `Confidence`. They are
  `#[non_exhaustive]`, so a `match` on them already needs a `_` arm.
- The exact **parsed output** for a given filename. Property extractors
  (title cleaner, type voter, edition detector, etc.) improve over
  time. We may produce a different `title` / `episode_title` / `type`
  for the same input across minor versions — that's a feature, not a
  contract.
- The confidence of a given filename. What counts as `High`, `Medium` or
  `Low` is heuristic and may be re-tuned.
- The set of properties returned for a given filename (we may newly
  detect a property we previously missed).
- Internal module structure (`src/properties/`, `src/pipeline/`, etc.).
  Anything not re-exported from `src/lib.rs` is implementation detail.
- CLI human-readable output formatting (column widths, wording of
  hints, color choices).
- The contents of `tests/fixtures/*.yml` and the
  `docs/src/user-guide/compatibility.md` numbers — these are diagnostic, not API.

What is **soft-but-still-careful**:

- The **JSON output schema** of `hunch -j` is a documented integration
  point. Field renames or removals will be called out in the changelog
  under a "CLI output" heading and rolled with care, but they do not
  by themselves trigger a major-version bump.
- New JSON fields may appear in any minor release; consumers should
  ignore unknown fields.

When in doubt, file an issue describing your use case before relying
on a behavior that isn't on the Rust API surface — we'll either
promote it to a stable contract or document it as soft.

## Reporting Security Issues

See [SECURITY.md](https://github.com/lijunzh/hunch/blob/main/SECURITY.md) for the private reporting channel and
response timeline. Please **do not** file security vulnerabilities as
public GitHub issues.

## License

By contributing, you agree that your contributions will be licensed under
the [MIT License](https://github.com/lijunzh/hunch/blob/main/LICENSE).
