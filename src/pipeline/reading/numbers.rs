//! The number in front of a name: `03 - Low Tide`.
//!
//! It is the same thing in every type of media, and only its name differs: a track, an
//! episode, or a film's place in a collection.

use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

/// `03 - Low Tide`, `03. Low Tide`, `03 Low Tide`, `(03) Low Tide`, `1-03 Low Tide`, `03`
static IN_FRONT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^[(\[]?(?:(?P<set>\d{1,2})(?P<cut>[-.])(?P<in_set>\d{2})|(?P<digits>\d+))(?P<mark>[\s)\].,_–-]*)(?P<rest>[^\s)\].,_–-])?",
    )
    .expect("IN_FRONT regex is valid")
});

/// A number in front of a name, and what stands between the two.
#[derive(Debug, PartialEq)]
pub(crate) struct InFront<'a> {
    pub(crate) digits: &'a str,
    /// The number in front of the number, as the 1 in `1-03`: a disc, a season, or the first
    /// episode of two.
    pub(crate) set: Option<u32>,
    pub(crate) mark: &'a str,
    /// Where the number and the mark are, and so where the name goes on.
    pub(crate) text: Range<usize>,
    /// Whether the name goes on at all.
    pub(crate) has_name: bool,
}

impl InFront<'_> {
    pub(crate) fn value(&self) -> u32 {
        self.digits.parse().unwrap_or(0)
    }

    /// `05`, but not `0` and `105`.
    pub(crate) fn is_padded(&self) -> bool {
        self.digits.len() > 1 && self.digits.starts_with('0')
    }

    /// Whether more than a space is behind it. `24 Hours` is a title, `24 - Hours` isn't.
    pub(crate) fn is_set_off(&self) -> bool {
        self.mark.contains(|c: char| !c.is_whitespace())
    }
}

/// The number in front of a name, if nothing says that it is part of a word or of another
/// number: `24K Harbor`, `4.48 Low Tide`, `2017-06-13`.
pub(crate) fn in_front(name: &str) -> Option<InFront<'_>> {
    let found = IN_FRONT.captures(name)?;
    let digits = found.name("in_set").or(found.name("digits"))?.as_str();
    let mark = found.name("mark")?.as_str();
    let rest = found.name("rest");
    // `1.03 - Low Tide`, but not `4.48 Low Tide`
    let has_point = found.name("cut").is_some_and(|cut| cut.as_str() == ".");
    if has_point && !mark.contains(|c: char| !c.is_whitespace()) {
        return None;
    }
    let ends_openly = mark.ends_with(|c: char| c.is_whitespace() || matches!(c, ')' | ']'));
    if let Some(rest) = rest
        && (mark.is_empty()
            || rest.as_str().starts_with(|c: char| c.is_ascii_digit()) && !ends_openly)
    {
        return None;
    }
    let end = rest.map_or(name.len(), |rest| rest.start());
    Some(InFront {
        digits,
        set: found.name("set").and_then(|set| set.as_str().parse().ok()),
        mark,
        text: 0..end,
        has_name: rest.is_some(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_is_in_front_of_a_name() {
        for name in [
            "03 - Low Tide",
            "03. Low Tide",
            "03 Low Tide",
            "03.-Low Tide",
            "03_low_tide",
            "(03) Low Tide",
        ] {
            let number = in_front(name).unwrap();
            assert_eq!((number.value(), number.set), (3, None), "{name}");
            assert!(
                name[number.text.end..].to_lowercase().starts_with("low"),
                "{name}"
            );
        }
        let number = in_front("1-03 Low Tide").unwrap();
        assert_eq!((number.value(), number.set), (3, Some(1)));
        assert_eq!(in_front("302 - Low Tide").unwrap().value(), 302);
        assert!(!in_front("05").unwrap().has_name);
    }

    #[test]
    fn a_number_can_belong_to_the_name() {
        for name in [
            "Low Tide",
            "24K Harbor",
            "4.48 Low Tide",
            "2017-06-13",
            "10th Harbor",
        ] {
            assert_eq!(in_front(name), None, "{name}");
        }
        assert!(!in_front("24 Hours").unwrap().is_set_off());
        assert!(in_front("05. 24 Hours").unwrap().is_set_off());
    }
}
