//! Exact lists of the names hunch gets wrong.
//!
//! A pass rate can stay the same while one name breaks and another is fixed.
//! These lists can't: a test fails when any name gets worse, and also when
//! one gets better, so that the gain is written down and can't be lost.

use std::collections::BTreeMap;
use std::fs;

/// Compare `wrong` with the list at `path`, one name per line.
///
/// With `HUNCH_UPDATE_WRONG=1` the list is rewritten instead.
pub fn check(path: &str, wrong: &[String]) {
    if std::env::var_os("HUNCH_UPDATE_WRONG").is_some() {
        let lines: String = wrong.iter().map(|line| format!("{line}\n")).collect();
        fs::write(path, lines).unwrap_or_else(|e| panic!("{path}: {e}"));
        return;
    }
    let known = fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));

    // A suite can hold the same name twice, so count the lines.
    let mut balance: BTreeMap<&str, i32> = BTreeMap::new();
    for line in wrong {
        *balance.entry(line).or_default() += 1;
    }
    for line in known.lines() {
        *balance.entry(line).or_default() -= 1;
    }
    // nextest drops tabs from what a test prints.
    let list = |sign: i32| -> Vec<String> {
        let changed = balance.iter().filter(|(_, n)| n.signum() == sign);
        changed.map(|(line, _)| line.replace('\t', "  ")).collect()
    };
    let (worse, better) = (list(1), list(-1));
    assert!(
        worse.is_empty() && better.is_empty(),
        "\n{} now wrong, or wrong in other fields:\n  {}\n\n{} no longer wrong that way:\n  {}\n\n\
         If this is what you want, update the list and check its diff:\n  \
         HUNCH_UPDATE_WRONG=1 cargo test --test guessit_regression --test labelled_names\n",
        worse.len(),
        worse.join("\n  "),
        better.len(),
        better.join("\n  "),
    );
}

/// Compare what the new core gets wrong with what the old one does, for the names of the list at
/// `path`. What differs is in `new-core/` beside it: `worse` is wrong only on the new core.
pub fn check_new_core(path: &str, old: &[String], new: &[String]) {
    let without = |lines: &[String], others: &[String], mark: &str| -> Vec<String> {
        let others: std::collections::HashSet<&String> = others.iter().collect();
        let own = lines.iter().filter(|line| !others.contains(line));
        own.map(|line| format!("{mark}\t{line}")).collect()
    };
    let mut differ = without(new, old, "worse");
    differ.extend(without(old, new, "better"));
    check(&path.replace("fixtures/", "fixtures/new-core/"), &differ);
}

/// `items.map(f)` on all cores, in order.
pub fn parallel<'a, T: Sync, R: Send>(items: &'a [T], f: impl Fn(&'a T) -> R + Sync) -> Vec<R> {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let size = items.len().div_ceil(threads).max(1);
    let f = &f;
    std::thread::scope(|scope| {
        let workers: Vec<_> = items
            .chunks(size)
            .map(|chunk| scope.spawn(move || chunk.iter().map(f).collect::<Vec<R>>()))
            .collect();
        let results = workers.into_iter();
        results
            .flat_map(|w| w.join().expect("worker panicked"))
            .collect()
    })
}
