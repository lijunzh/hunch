//! The title of a film or show. [`divide`](super::divide) says where it is in the file's name;
//! what is left to do here is to clean it, or to take a folder's.

use super::{Division, Given};
use crate::matcher::span::{MatchSpan, Property};
use crate::properties::title::{
    TitleConfidence, TitleExtraction, clean_title, clean_title_before_year,
    clean_title_preserve_dashes, clean_title_with_part, dashed_title_end, ends_title,
    find_first_structural_separator, folder_with_title, in_folder_of_show, is_abbreviated,
    is_above_library, is_bracketed_year, is_dvd_file, is_in_show, is_tech_property, number_of_show,
    pick_better_casing, single_dash_title_end, strip_marker_before_number,
};

/// Extract the title: the one in the file's name, or else a folder's.
///
/// A number that turned out to be an episode ends it earlier than the division says.
pub(crate) fn title(
    input: &str,
    matches: &[MatchSpan],
    division: &Division,
) -> Option<TitleExtraction> {
    let place = &division.title;
    let fn_start = crate::filename_start(input);
    let folder = folder_with_title(input, matches);
    let first = matches
        .iter()
        .filter(|m| m.start >= fn_start && !m.is_extension)
        .min_by_key(|m| m.start);
    let has_group = input[fn_start..].starts_with('[');
    // `Dark Harbor/GERMAN Forced.mkv`, `Dark Harbor/Menu/Menu Loop.mkv`
    let is_beside = folder.is_some()
        && !has_group
        && first.is_some_and(|m| {
            m.end <= place.start && !is_tech_property(m.property) && m.property != Property::Year
        });
    let own = title_in_file(input, matches, division)
        .filter(|_| !is_beside && !is_dvd_file(&input[fn_start..]));
    let Some(mut own) = own else {
        let number = first.and_then(|m| number_of_show(input, m, matches));
        let title = folder.filter(|title| number.is_none() || !is_above_library(input, title));
        let title = title.or(number).or_else(|| last_resort(input, matches))?;
        return Some(TitleExtraction::new(title, TitleConfidence::Weak));
    };
    let Some(folder) = folder else {
        return Some(own);
    };
    // `(2019) Low Tide.mkv` in a show's folder is one of its episodes. With `--batch`,
    // other files can know the title behind a folder `dh`. A number is a whole title,
    // like `24`.
    if first.is_some_and(|m| is_bracketed_year(input, fn_start, m))
        && is_in_show(input, fn_start, matches)
    {
        let is_short = is_abbreviated(&folder.value) && folder.value.contains(char::is_alphabetic);
        let confidence = match is_short {
            true => TitleConfidence::Weak,
            false => TitleConfidence::Strong,
        };
        return Some(TitleExtraction::new(folder, confidence));
    }
    if folder.value.to_lowercase() == own.span.value.to_lowercase() {
        own.span.value = pick_better_casing(&own.span.value, &folder.value).to_string();
    } else if !has_group && !is_above_library(input, &folder) {
        // Check the original name first: in `qll-dh`, the show's initials
        // alone would not match the start of `Dark Harbor`.
        if is_abbreviated(&own.span.value) {
            return Some(TitleExtraction::new(folder, TitleConfidence::Weak));
        }
        if let Some(rest) = without_group(&input[fn_start..], &own.span.value, matches) {
            if names_same_film(rest, &folder.value, matches, fn_start) {
                return Some(TitleExtraction::new(folder, TitleConfidence::Weak));
            }
            // In a collection only the prefix goes, not the film's own title.
            own.span.start = fn_start + own.span.value.len() - rest.len();
            own.span.value = rest.to_string();
        }
    }
    Some(own)
}

/// A group inherited from the parent folder has no span in the filename.
/// Its optional bracketed tag is not part of the prefix in `group-title`.
fn without_group<'a>(file: &str, title: &'a str, matches: &[MatchSpan]) -> Option<&'a str> {
    let group = matches
        .iter()
        .find(|m| m.property == Property::ReleaseGroup && m.end == 0)?;
    let name = group.value.split('[').next()?;
    let (prefix, rest) = title.split_at_checked(name.len() + 1)?;
    let group_name = prefix.strip_suffix('-')?;
    (!rest.is_empty() && file.starts_with(prefix) && group_name.eq_ignore_ascii_case(name))
        .then_some(rest)
}

/// The shorter name can run words together, omit the end or append the year.
fn names_same_film(short: &str, full: &str, matches: &[MatchSpan], file_start: usize) -> bool {
    let compact = |s: &str| {
        s.chars()
            .filter(|c| c.is_alphanumeric())
            .collect::<String>()
            .to_lowercase()
    };
    let full = compact(full);
    let short = compact(short);
    if short.is_empty() || full.is_empty() {
        return false;
    }
    full.starts_with(&short)
        || short.strip_prefix(&full).is_some_and(|suffix| {
            matches
                .iter()
                .any(|m| m.property == Property::Year && m.start < file_start && m.value == suffix)
        })
}

/// The title in a name that is all in brackets, `[Night Ferry 1080p]`, unless they have
/// the group, or in one that is a single tag: `Festival`, but not `05`.
fn last_resort(input: &str, matches: &[MatchSpan]) -> Option<MatchSpan> {
    let word = clean_title(input);
    let is_episode = matches.iter().any(|m| m.property == Property::Episode);
    if !is_episode && (1..=10).contains(&word.len()) && !input.contains(['/', '\\', '.', '[']) {
        return Some(MatchSpan::new(0, input.len(), Property::Title, word));
    }
    let start = crate::filename_start(input);
    let inner = input[start..].strip_prefix('[')?;
    let is_inside = |m: &&MatchSpan| start < m.start && !m.is_extension;
    let first = matches.iter().filter(is_inside).min_by_key(|m| m.start);
    let is_group =
        first.is_some_and(|m| m.property == Property::ReleaseGroup && m.start == start + 1);
    let end = first
        .map_or(input.len(), |m| m.start)
        .min(start + 1 + inner.find(']')?);
    let title = clean_title(&input[start + 1..end]);
    let span = MatchSpan::new(start + 1, end, Property::Title, title);
    Some(span).filter(|title| !is_group && title.value.contains(char::is_alphabetic))
}

/// The title in the file's own name.
fn title_in_file(
    input: &str,
    matches: &[MatchSpan],
    division: &Division,
) -> Option<TitleExtraction> {
    let place = &division.title;
    let fn_start = crate::filename_start(input);
    // The title of `[Group][Harbor][05]` can look like a group, too, and so can the
    // brackets in `[Group](Subs)Harbor - 05`.
    let has_group = input[fn_start..].starts_with('[');
    let is_title = |m: &MatchSpan| m.property == Property::ReleaseGroup && m.start <= place.start;
    let next = matches
        .iter()
        .filter(|m| m.end > place.start && !m.is_extension && !is_title(m))
        .min_by_key(|m| m.start);
    let end = next.map_or(place.end, |m| m.start.clamp(place.start, place.end));
    let raw = &input[place.start..end];
    let is_next = |is: fn(Property) -> bool| next.is_some_and(|m| is(m.property));

    // A dash in front of an episode, a date or a year is part of the title, and so is a
    // single dash in front of anything else, but not in a show's folder, where the
    // episode's name is behind it.
    let dashed_end = if is_next(ends_title) {
        dashed_title_end(raw)
    } else if in_folder_of_show(input, matches, fn_start, raw) {
        None
    } else {
        single_dash_title_end(raw)
    };
    let set_off = dashed_end.or_else(|| find_first_structural_separator(raw));
    let raw = &raw[..set_off.unwrap_or(raw.len())];
    let cleaned = match is_next(ends_title) || dashed_end.is_some() {
        // The film `Open Harbor Season 2`
        _ if division.given == Some(Given::Film) => clean_title_preserve_dashes(raw),
        true => clean_title_before_year(raw),
        false => clean_title_with_part(raw),
    };
    let is_before_number = next.is_some_and(|m| {
        matches!(m.property, Property::Episode | Property::AbsoluteEpisode)
            && input[m.start..].starts_with(|c: char| c.is_ascii_digit())
            && !has_group
    });
    let cleaned = match is_before_number {
        true => strip_marker_before_number(&cleaned),
        false => cleaned,
    };
    if cleaned.is_empty() {
        return None;
    }
    let in_front = matches.iter().filter(|m| m.end <= place.start);
    let has_year = in_front
        .filter(|m| m.start >= fn_start)
        .any(|m| m.property == Property::Year);
    let is_strong = set_off.is_some() || has_year || is_next(|p| !is_tech_property(p));
    let confidence = match is_strong {
        true => TitleConfidence::Strong,
        false => TitleConfidence::Weak,
    };
    let span = MatchSpan::new(
        place.start,
        place.start + raw.len(),
        Property::Title,
        cleaned,
    );
    Some(TitleExtraction::new(span, confidence))
}

/// The number that a show is named after is no year.
pub(crate) fn drop_year_of_title(title: &MatchSpan, matches: &mut Vec<MatchSpan>) {
    // The number in `1936.S02E05` is the show's name now, so it's no year, and
    // neither is the same number in its folders.
    let is_show = matches
        .iter()
        .any(|m| matches!(m.property, Property::Season | Property::Episode));
    let is_year = |m: &MatchSpan| m.property == Property::Year;
    let is_title = |m: &MatchSpan| is_year(m) && (m.start, m.end) == (title.start, title.end);
    if is_show && matches.iter().any(is_title) {
        matches.retain(|m| !is_year(m) || m.value != title.value);
    }
}
