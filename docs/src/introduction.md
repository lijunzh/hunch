# hunch

> A fast, offline media-filename parser for Rust. Extracts more than 50
> properties from movie, TV and anime release names.

This site is the canonical home for hunch's user documentation, accuracy
report and contributor guides. The source lives in
[`docs/src/`](https://github.com/lijunzh/hunch/tree/main/docs/src) — every
page has an "edit this page" link in the top right.

## Where to start

| You are… | Start here |
|---|---|
| A user (CLI or library) | [User Manual](./user-guide/user-manual.md) |
| Evaluating accuracy vs guessit | [guessit Compatibility](./user-guide/compatibility.md) |
| Auditing the public API surface | [Public API Surface](./reference/public-api.md) |
| Contributing tests | [Mutation Testing](./contributor-guide/mutation-baseline.md), [Coverage](./contributor-guide/coverage.md) |

## How the quality stack fits together

| Layer | Catches | Where |
|---|---|---|
| **Labelled names** | Names that hunch reads differently than before | [CONTRIBUTING.md](./about/contributing.md#when-a-name-gets-better-or-worse) |
| **Coverage** ([#168](https://github.com/lijunzh/hunch/issues/168)) | Which lines are exercised at all | [coverage.md](./contributor-guide/coverage.md) |
| **Mutation testing** ([#146](https://github.com/lijunzh/hunch/issues/146)) | Whether tests actually catch bugs | [mutation-baseline.md](./contributor-guide/mutation-baseline.md) |
| **Public API surface** ([#144](https://github.com/lijunzh/hunch/issues/144)) | SemVer-relevant public-surface drift | [public-api.md](./reference/public-api.md) |

The labelled names run on every change, and so does a SemVer check of the
public API; the other tools are run by hand.
Each layer is independently honest: coverage tells you what code runs,
but a 100%-covered codebase can still have zero meaningful assertions —
that's what mutation testing exists for.

## Project links

- 🐙 **Repository**: <https://github.com/lijunzh/hunch>
- 📦 **crates.io**: <https://crates.io/crates/hunch>
- 📚 **Rust API docs**: <https://docs.rs/hunch>
- 📝 **Changelog**: [CHANGELOG.md](https://github.com/lijunzh/hunch/blob/main/CHANGELOG.md)
- 🏗️ **Design notes**: [DESIGN.md](https://github.com/lijunzh/hunch/blob/main/DESIGN.md)
- 🔒 **Security policy**: [SECURITY.md](https://github.com/lijunzh/hunch/blob/main/SECURITY.md)
