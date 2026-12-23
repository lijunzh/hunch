# Code Coverage

Hunch tracks line, function, and region coverage via [`cargo-llvm-cov`](https://github.com/taiki-e/cargo-llvm-cov).
Run locally during release prep or when working on test-quality
improvements.

There is no coverage job in CI.

## Current baseline

Measured on **2026-12-23** on `main` after v2.8.3:

| Dimension      | Coverage   | Total  | Missed |
|----------------|------------|--------|--------|
| **Lines**      | **94.95%** | 11,136 | 562    |
| **Functions**  | **97.38%** | 1,717  | 45     |
| **Regions**    | **94.94%** | 13,878 | 702    |

Re-measure with:

```bash
cargo llvm-cov --workspace --summary-only
```

## Lowest-covered files (line %)

Useful targets for the next round of test work:

| File                                      | Line %  | Missed |
|-------------------------------------------|---------|--------|
| `src/properties/language.rs`              | 59.46%  | 30     |
| `src/matcher/engine.rs`                   | 82.76%  | 15     |
| `src/hunch_result.rs`                     | 82.98%  | 48     |
| `src/matcher/regex_utils.rs`              | 84.26%  | 31     |
| `src/properties/subtitle_language.rs`     | 85.24%  | 40     |
| `src/properties/part.rs`                  | 90.28%  | 21     |

## Running locally

Install once:

```bash
cargo install cargo-llvm-cov --locked
rustup component add llvm-tools-preview
```

Generate a quick summary:

```bash
cargo llvm-cov --workspace --summary-only
```

Generate a full HTML report (open in browser):

```bash
cargo llvm-cov --workspace --html --open
```

Generate an LCOV file (for IDE coverage gutters or external tools):

```bash
cargo llvm-cov --workspace --lcov --output-path lcov.info
```

## Notes

- **Why not 100%**: parser code intentionally has permissive fallback branches
  (e.g., "we couldn't decide, return the empty result") that aren't worth
  contorting tests to hit. About 95% is realistic for this codebase.
