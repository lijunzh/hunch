## What does this PR do?
<!-- One paragraph, with the issue it fixes: Fixes #123 -->


## Which similar name must stay as it is?
<!-- A name that looks like the one in the issue but means something else, so that the new rule
     isn't too wide. Is it in the tests? Leave this out if no name is read differently. -->


## Checklist
- [ ] `cargo test`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass
- [ ] A new test fails without the change
- [ ] No name got worse in `tests/fixtures/*-wrong*.tsv`, or the PR says why
- [ ] No `unwrap()` in non-test code (use `?` or `.unwrap_or`)
