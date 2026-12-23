# Mutation Testing

Hunch uses [`cargo-mutants`](https://mutants.rs/) to measure **assertion
quality**, not just code coverage. Mutation testing mutates the source
(flips `==` to `!=`, replaces `+` with `-`, etc.) and runs the test suite
against each mutated build. A mutation that **survives** all tests means
no test would actually catch that bug — the line might be 100% covered
yet still fail to detect a real regression.

This complements [code coverage](./coverage.md): coverage tells us
which lines run; mutation testing tells us which lines have **strong
assertions**.

## How it runs

Run `cargo mutants` locally when you work on tests or add names around a tricky
function. There is no CI job for it: a run over the whole crate takes hours.

## Last full round (April 2026)

The first run covered the two files that matter most, `src/pipeline/mod.rs` and
`src/properties/title/clean.rs`. It caught 115 of 156 mutants and missed 30 (11
didn't compile). The missed ones were worked through in #180 to #185, before
v2.0.0. Both files have changed a lot since, so run it again before you rely on
that result.

## Local usage

Install once:

```bash
cargo install cargo-mutants --locked
```

Run against one file (~5 min for a small file):

```bash
cargo mutants --file src/properties/year.rs --no-shuffle
```

Run against the two files of the first round:

```bash
cargo mutants --no-shuffle --jobs 4 \
  --file src/pipeline/mod.rs \
  --file src/properties/title/clean.rs
```

Outputs land in `./mutants.out/`:

| File | Contents |
|---|---|
| `outcomes.json` | Machine-readable per-mutant results + counts |
| `missed.txt`    | Surviving mutants (the interesting ones) |
| `caught.txt`    | Killed mutants (good — your tests work) |
| `timeout.txt`   | Tests that hung — usually infinite-loop mutations |
| `unviable.txt`  | Mutants that didn't compile (rare, ignorable) |

`mutants.out/` is gitignored.

## Example of an equivalent mutation

```text
src/properties/year.rs: replace < with <= in find_matches
```

```rust
let mut pos = 0;
while pos < input.len() {       // mutation: pos <= input.len()
    let Some(m) = YEAR_RE.find_at(input, pos) else {
        break;
    };
```

When `pos == input.len()`, `Regex::find_at` returns `None` and the loop
exits via the `else` branch on the next line — so `<` and `<=` produce
identical observable behaviour. No test can catch it, so it is accepted.

## Triage protocol

When a local `cargo mutants` run produces surviving mutants:

1. **Equivalent mutation?** (the mutation produces identical observable
   behaviour) → add a one-line entry to the "Accepted equivalents" table
   below with the mutation string + a one-sentence rationale.
2. **Real test gap?** → file a `tech-debt` issue with the mutation string
   in the title, or fix it directly in the same PR if scope allows.
3. **Tool bug / unviable mis-classification?** → file upstream at
   <https://github.com/sourcefrog/cargo-mutants>.

## Accepted equivalents

| Mutation | Why it's equivalent | Accepted on |
|---|---|---|
| `src/properties/year.rs`: replace `<` with `<=` in `find_matches` | `find_at(input, input.len())` returns `None`; `<` and `<=` produce identical loop behaviour. | 2026-04-18 (smoke run) |

(Future entries get appended as they're triaged.)

## References

- [`cargo-mutants` book](https://mutants.rs/)
- Epic [#146](https://github.com/lijunzh/hunch/issues/146)
- Sibling: [code coverage](./coverage.md)
- Industry benchmark: 80% kill rate is the rough north star for parser
  code (mature mutation-tested Rust crates land 75–90%).
