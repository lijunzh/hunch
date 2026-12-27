//! Token-level TOML rule matching within pipeline segments.
//!
//! Uses a sliding window of 1–3 tokens (longest first) to handle compound
//! patterns like "WEB-DL" or "HD-DVD". Emits primary matches and any
//! side-effect spans declared in the TOML pattern.

use crate::matcher::rule_loader::RuleSet;
use crate::matcher::span::{MatchSpan, Property};
use crate::tokenizer;

/// Context for matching tokens in a single segment against a TOML rule set.
///
/// Bundles the segment data and rule set that `match_tokens_in_segment`
/// needs, replacing 7 positional arguments with a single struct.
pub(crate) struct MatchContext<'a> {
    /// The full input string (for extracting compound token text).
    pub input: &'a str,
    /// Tokens within this segment.
    pub tokens: &'a [tokenizer::Token<'a>],
    /// The TOML rule set to match against.
    pub rule_set: &'a RuleSet,
    /// Which property this rule set targets.
    pub property: Property,
    /// Priority for emitted matches (directory segments get a penalty).
    pub priority: i32,
}

/// Match tokens within a single segment against a TOML rule set.
///
/// Uses a sliding window of 1–3 tokens (longest first) to handle compound
/// patterns like "WEB-DL" or "HD-DVD". Emits primary matches and any
/// side-effect spans declared in the TOML pattern.
pub(crate) fn match_tokens_in_segment(ctx: &MatchContext, matches: &mut Vec<MatchSpan>) {
    let mut matched_ranges: Vec<(usize, usize)> = Vec::new();

    for window_size in (1..=3).rev() {
        for i in 0..ctx.tokens.len() {
            if i + window_size > ctx.tokens.len() {
                break;
            }

            let win_start = ctx.tokens[i].start;
            let win_end = ctx.tokens[i + window_size - 1].end;

            if matched_ranges
                .iter()
                .any(|(s, e)| win_start < *e && win_end > *s)
            {
                continue;
            }

            let compound = if window_size == 1 {
                ctx.tokens[i].text
            } else {
                &ctx.input[win_start..win_end]
            };

            // The rules spell compounds with a dot, a hyphen or a space. An
            // underscore stands for a space: `Final_Cut`, `H_264`.
            let token_match = ctx.rule_set.match_token(compound).or_else(|| {
                let spaced = compound.contains('_').then(|| compound.replace('_', " "));
                ctx.rule_set.match_token(&spaced?)
            });
            if let Some(token_match) = token_match {
                // ── Neighbor constraint checks ──────────────────
                let last_idx = i + window_size - 1;
                if let Some(ref blocked) = token_match.not_before
                    && last_idx + 1 < ctx.tokens.len()
                    && blocked.iter().any(|b| {
                        b.as_str()
                            .eq_ignore_ascii_case(ctx.tokens[last_idx + 1].text)
                    })
                {
                    continue;
                }
                if let Some(ref blocked) = token_match.not_after
                    && i > 0
                    && blocked
                        .iter()
                        .any(|b| b.as_str().eq_ignore_ascii_case(ctx.tokens[i - 1].text))
                {
                    continue;
                }
                if let Some(ref required) = token_match.requires_after {
                    let ok = last_idx + 1 < ctx.tokens.len()
                        && required.iter().any(|r| {
                            r.as_str()
                                .eq_ignore_ascii_case(ctx.tokens[last_idx + 1].text)
                        });
                    if !ok {
                        continue;
                    }
                }
                if token_match.requires_brackets && !ctx.tokens[i].in_brackets {
                    continue;
                }
                if let Some(ref required) = token_match.requires_before {
                    let ok = i > 0
                        && required
                            .iter()
                            .any(|r| r.as_str().eq_ignore_ascii_case(ctx.tokens[i - 1].text));
                    if !ok {
                        continue;
                    }
                }

                // ── Primary match ─────────────────────────────
                matches.push(
                    MatchSpan::new(win_start, win_end, ctx.property, token_match.value)
                        .with_priority(ctx.priority),
                );
                matched_ranges.push((win_start, win_end));

                // ── Side effects ──────────────────────────────
                for se in &token_match.side_effects {
                    if let Some(se_prop) = Property::from_name(&se.property) {
                        matches.push(
                            MatchSpan::new(win_start, win_end, se_prop, &se.value)
                                .with_priority(ctx.priority),
                        );
                    }
                }
            }
        }
    }
}

// ── Pass 1 match_all helpers (#146 mutant kills) ─────────────────────
//
// A tiny pure helper extracted from `Finder::match_all` so the
// arithmetic can be unit-tested.

/// Compute the effective priority for a rule firing within a segment.
/// Directory segments get a [`crate::priority::DIR_PENALTY`] adjustment
/// so filename matches win in conflicts.
///
/// Extracted from match_all to pin two surviving mutants on the inline
/// `rule.priority + priority::DIR_PENALTY` arithmetic (#146):
///   - `+ -> -` would flip the sign of the penalty
///   - `+ -> *` would multiply instead of add
pub(super) fn effective_priority_for_segment(rule_priority: i32, is_dir: bool) -> i32 {
    if is_dir {
        rule_priority + crate::priority::DIR_PENALTY
    } else {
        rule_priority
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::priority;

    // ── effective_priority_for_segment ───────────────────────────────

    #[test]
    fn effective_priority_filename_unchanged() {
        // Pin: filename segments do NOT receive the penalty. With the
        // original `if is_dir { ... }` guard inverted (e.g., the if-arm
        // taken for !is_dir), the filename would get a penalty applied.
        assert_eq!(effective_priority_for_segment(10, false), 10);
        assert_eq!(effective_priority_for_segment(0, false), 0);
        assert_eq!(effective_priority_for_segment(-3, false), -3);
    }

    #[test]
    fn effective_priority_directory_adds_dir_penalty() {
        // Pin `+ -> -` and `+ -> *` mutants on the directory branch.
        //
        // DIR_PENALTY is currently -5 (see src/priority.rs).
        //
        // For rule_priority=10, is_dir=true:
        //   - With `+`: 10 + (-5) = 5  (correct)
        //   - With `-`: 10 - (-5) = 15 (mutant: penalty becomes a bonus!)
        //   - With `*`: 10 * (-5) = -50 (mutant: clearly wrong magnitude)
        // Asserting the result is exactly 5 kills both mutants.
        assert_eq!(
            effective_priority_for_segment(10, true),
            10 + priority::DIR_PENALTY
        );
        // Concrete value sanity check (depends on DIR_PENALTY=-5):
        assert_eq!(effective_priority_for_segment(10, true), 5);
    }

    #[test]
    fn effective_priority_dir_with_negative_rule_priority() {
        // Belt: ensure the addition handles negative rule priorities
        // (HEURISTIC=-1, POSITIONAL=-2). With the mutation `+ -> *`,
        // a negative rule priority * negative DIR_PENALTY would give a
        // POSITIVE result — opposite of intent.
        assert_eq!(
            effective_priority_for_segment(priority::HEURISTIC, true),
            priority::HEURISTIC + priority::DIR_PENALTY
        );
        // Concrete value: -1 + (-5) = -6
        assert_eq!(
            effective_priority_for_segment(priority::HEURISTIC, true),
            -6
        );
    }
}
