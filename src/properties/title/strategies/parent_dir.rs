//! Last-resort fallback: walk up the parent directory tree.
//!
//! Tries each non-generic parent directory deepest-first. The title is
//! the bytes from the start of the directory name up to the first match
//! that lives inside that directory, or the whole directory if no matches
//! land there.

use crate::matcher::span::{MatchSpan, Property};

use super::super::clean::{
    clean_title, is_generic_dir, is_numbered, is_part_name, is_season_name, strip_extension,
};
use super::super::{is_bracketed_tag, is_bracketed_year};
use super::{StrategyContext, TitleConfidence, TitleStrategy};

pub(crate) struct ParentDir;

impl TitleStrategy for ParentDir {
    fn name(&self) -> &'static str {
        "parent_dir"
    }

    /// Walking up the directory tree to grab a path component is a
    /// last-resort heuristic, not a self-description. The filename
    /// itself contained no usable signal. Ancestor fallback (an
    /// explicit hint from the caller) should beat this.
    fn confidence(&self) -> TitleConfidence {
        TitleConfidence::Weak
    }

    fn try_extract(&self, ctx: &StrategyContext<'_>) -> Option<MatchSpan> {
        let StrategyContext { input, matches, .. } = *ctx;
        let parts: Vec<&str> = input.split(['/', '\\']).collect();
        if parts.len() < 2 {
            // No path separators: treat the bare input as the title only when
            // no matches exist (otherwise the main extractor handles it).
            if matches.is_empty() {
                let stripped = strip_extension(input);
                let cleaned = clean_title(stripped);
                if !cleaned.is_empty() {
                    return Some(MatchSpan::new(0, stripped.len(), Property::Title, cleaned));
                }
            }
            return None;
        }

        // Build (start, end, name) spans for each parent directory.
        let mut offset = 0;
        let mut dir_spans: Vec<(usize, usize, &str)> = Vec::new();
        #[allow(clippy::needless_range_loop)]
        for i in 0..parts.len() - 1 {
            let dir_name = parts[i];
            let dir_start = offset;
            let dir_end = dir_start + dir_name.len();
            offset = dir_end + 1;
            dir_spans.push((dir_start, dir_end, dir_name));
        }

        // A show can be called "Episodes" or "11", if there is no other folder.
        let mut only_if_no_other = None;

        // Iterate deepest-first.
        for &(dir_start, dir_end, dir_name) in dir_spans.iter().rev() {
            if dir_name.is_empty() || is_generic_dir(dir_name) {
                continue;
            }

            let first_match_in_dir = matches
                .iter()
                .filter(|m| m.start >= dir_start && m.start < dir_end)
                .filter(|m| !m.is_extension && !m.is_path_based)
                .min_by_key(|m| m.start);

            let title_end = first_match_in_dir.map(|m| m.start).unwrap_or(dir_end);
            let after_year =
                first_match_in_dir.is_some_and(|m| is_bracketed_year(input, dir_start, m));
            let after_tag =
                first_match_in_dir.is_some_and(|m| is_bracketed_tag(input, dir_start, m));
            if title_end <= dir_start || after_year || after_tag {
                // Directory starts with a match (e.g., "S02 Some Series",
                // "(2019) Some Series").
                // Try extracting title from content AFTER the first match.
                if let Some(first_m) = first_match_in_dir {
                    let after = first_m.end;
                    let next_match = matches
                        .iter()
                        .filter(|m| m.start > after && m.start < dir_end && !m.is_extension)
                        .min_by_key(|m| m.start);
                    let after_end = next_match.map(|m| m.start).unwrap_or(dir_end);
                    if after_end > after {
                        let raw = &input[after..after_end];
                        let cleaned = clean_title(raw);
                        let is_season = is_season_name(&cleaned) || is_numbered(&cleaned);
                        // `(2019) Extras`, `(2019) Book 1`
                        let is_part =
                            after_year && (is_generic_dir(&cleaned) || is_part_name(&cleaned));
                        if !cleaned.is_empty() && !is_season && !is_part {
                            return Some(MatchSpan::new(
                                after,
                                after_end,
                                Property::Title,
                                cleaned,
                            ));
                        }
                    }
                }
                continue;
            }

            let raw_title = &input[dir_start..title_end];
            let cleaned = clean_title(raw_title);
            // `Series 7 (2001)` is a film.
            let has_year = first_match_in_dir.is_some_and(|m| m.property == Property::Year);
            if cleaned.is_empty() || (is_season_name(&cleaned) && !has_year) {
                continue;
            }
            let title = MatchSpan::new(dir_start, title_end, Property::Title, &cleaned);
            if is_part_name(&cleaned) && !has_year {
                only_if_no_other = only_if_no_other.or(Some(title));
                continue;
            }
            return Some(title);
        }

        only_if_no_other
    }
}
