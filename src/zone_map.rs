//! Where the title and the year are in a file's name, for the steps that come after telling the
//! title from the tags. And the tags that are never a word of a title.

use std::ops::Range;
use std::sync::LazyLock;

use serde::Deserialize;

use crate::matcher::word_lists::{self, Words};

/// Where the title of a file's name is. Byte ranges are offsets into the whole path.
#[derive(Debug, Clone)]
pub struct ZoneMap {
    /// The title, up to the first tag.
    pub title_zone: Range<usize>,

    /// Whether the name has anything that can't be title.
    pub has_anchors: bool,

    /// The year of the film or show.
    pub year: Option<YearInfo>,
}

/// Where the year is, with its brackets.
#[derive(Debug, Clone)]
pub struct YearInfo {
    /// Byte offset start of the year in the input.
    pub start: usize,
    /// Byte offset end (exclusive) of the year in the input.
    pub end: usize,
}

/// The list in `src/words/tags.toml`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tags {
    never_in_title: Words,
}

static TAGS: LazyLock<Tags> = LazyLock::new(|| word_lists::load(include_str!("words/tags.toml")));

/// Whether a word is a tag that is never a word of a title: `x264`, `BluRay`.
pub fn is_tier2_token(text: &str) -> bool {
    TAGS.never_in_title.has(&text.to_lowercase())
}
