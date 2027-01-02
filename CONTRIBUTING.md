# Contributing to Hunch

Thanks for helping improve hunch! 🔍

## Where to Start

The best start is a name that hunch gets wrong for you: report it, or fix it.

Have a question or an idea? [Open an issue](https://github.com/lijunzh/hunch/issues/new/choose),
too. Questions are welcome there.

Looking for something to work on? Issues marked
[`good first issue`](https://github.com/lijunzh/hunch/labels/good%20first%20issue)
or [`help wanted`](https://github.com/lijunzh/hunch/labels/help%20wanted) are
open to anyone. For anything larger than a small fix, discuss it on the issue
first. hunch has one maintainer, so an answer can take a week or two.

## What Happens to Your Pull Request

Keep it to one fix, and say on the issue that you're taking it. If two pull
requests fix the same thing, the first complete one is reviewed first.

Besides the tests here, we compare your version with the last release on several
hundred thousand real names that we can't publish.

- **Merged:** the checks pass, a new test fails without your change, and no real
  name reads worse.
- **Sent back:** a name got worse. You get a name of the same form and the right
  answer, and finding the fix is up to you. Ask if you get stuck.
- **Closed:** another fix was merged first, there was no answer for two weeks, or
  the second version still makes names worse. You're welcome to open a new one.

Most pull requests that come back have a rule that is too wide. So before you
open yours, think of a name that looks like the one in the issue but means
something else, and add it to the tests.

Leave `CHANGELOG.md` alone. We write it at the release.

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

- `hunch.yml` and `anime.yml`, hunch's own names. They decide what is right, so
  every wrong one is work to do.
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
- The library does no I/O: names in, properties out. Only the program reads
  folders.
- Prefer what the folders and the files beside it say over a guess from the
  name. If hunch has to guess, the confidence should say so.
- No `unsafe`, and only the `regex` crate, which runs in linear time.

## Adding a Word

Most words that hunch doesn't know need no Rust. They are one line in a file in `src/rules/`:

```toml
[exact]
youku = "Youku"
```

| The word counts | Where |
|---|---|
| wherever it stands, in capitals or not (but a letter such as `í` only if it is small in the name) | `[exact]` |
| only in these capitals: `CR`, but not `cr` | `[exact_sensitive]` |
| only beside or not beside certain words, or only in brackets | `[[patterns]]` with `requires_before`, `not_after`, `requires_brackets` and the like |
| as the name or code of a language, where something else says that one is meant: `Film.en.srt` | `[names]` in `src/words/languages.toml` |

Then add a name with it to `tests/fixtures/hunch.yml` (`anime.yml` for anime), and one in which the word means
something else. `cargo test` finds a misspelled key.

If titles use the word, too, such as `Deluxe`, add it to `words` in `src/words/titles.toml`
as well. The other files in `src/words/` have lists for single steps, such as words that are
no release group. Each list says what it is for.

## Adding a Pattern

Some ways to write a name only mean something in one kind of media: `#05` is an episode of
an anime, and part of a film's title elsewhere. Such a pattern goes into a style in
[`src/styles.toml`](src/styles.toml), which counts only with `--style`, and needs no Rust. The top
of the file explains the keys. Each pattern brings an example, and the tests read it.

So before you change how a name is read in Rust, ask whether a word or a pattern can do it.

## Adding a Property

Fixed words, such as `x264` for H.264, go into a rule file in `src/rules/`.
Anything that needs a calculation, a range check or a look at other matches
is Rust code in `src/properties/`.

1. Create `src/rules/<name>.toml`, like the files there. The comments in
   `src/matcher/rule_loader.rs` explain every key.
2. Add a `LazyLock<RuleSet>` static in `src/pipeline/clues/rule_registry.rs`, and
   register it in `build_toml_rules` there with its property, priority and
   segment scope.
3. Add the property to the list in `src/matcher/span.rs`, and an example to the
   user manual.
4. Add names to `tests/fixtures/hunch.yml`.

## CI

Pull requests are tested on Linux. macOS and Windows follow on `main` after the
merge. If your change touches paths, files or line endings, a maintainer can test
the branch there first:
`gh workflow run test-macos-windows.yml --ref <branch>`.

## Breaking Changes

Within `2.x` the Rust API doesn't break; `cargo-semver-checks` runs on every pull
request. What counts as a break is in the
[User Manual](https://lijunzh.github.io/hunch/user-guide/user-manual.html#what-stays-stable).

## Reporting Security Issues

See [SECURITY.md](https://github.com/lijunzh/hunch/blob/main/SECURITY.md) for the private reporting channel and
response timeline. Please **do not** file security vulnerabilities as
public GitHub issues.

## License

By contributing, you agree that your contributions will be licensed under
the [MIT License](https://github.com/lijunzh/hunch/blob/main/LICENSE).
