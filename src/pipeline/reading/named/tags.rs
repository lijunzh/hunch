//! The words around the titles: which of them say something about the file.

use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use super::marks::is_glued;
use super::{CLOSED, Kind, OPEN, Sides, are_words, open_bracket, regex, trim};
use crate::matcher::span::{MatchSpan, Property};
use crate::pipeline::clues::clutter::video_id;
use crate::pipeline::reading::{music, names};
use crate::properties::episodes::letters;

/// The ending of a sound file. Audible's own ones are only books.
fn ending(path: &str) -> Option<&str> {
    let (_, last) = path[crate::filename_start(path)..].rsplit_once('.')?;
    let is_audible = ["aax", "aaxc"]
        .iter()
        .any(|own| last.eq_ignore_ascii_case(own));
    music::ending(path).or(is_audible.then_some(last))
}

/// Whether the ending is one that audiobooks in one file have.
pub(super) fn is_whole_book(path: &str) -> bool {
    let whole = ["m4b", "aax", "aaxc"];
    ending(path).is_some_and(|ending| whole.iter().any(|own| ending.eq_ignore_ascii_case(own)))
}

/// Whether a tag is one that no title has: `1080p`, `HDTV`, `5.1`, but not `Web`, `TV`, `2.0`.
fn is_sure(path: &str, tag: &MatchSpan) -> bool {
    static SOURCE: LazyLock<Regex> =
        LazyLock::new(|| regex(r"(?i)rip|hdtv|blu.?ray|web.?dl|remux|^[bd]d[59]?$|dvd.?[r59]"));
    let text = &path[tag.start..tag.end];
    match tag.property {
        Property::ScreenSize | Property::VideoCodec | Property::AudioBitRate => true,
        Property::AudioCodec => !text.eq_ignore_ascii_case("opus"),
        Property::AudioChannels => text.ends_with(".1"),
        Property::Source => SOURCE.is_match(text),
        _ => false,
    }
}

/// The tags that can be words of a title, but not right in front of a sure one.
const CLOSE: &[Property] = &[
    Property::Source,
    Property::StreamingService,
    Property::AudioCodec,
    Property::AudioChannels,
    Property::Language,
    Property::SubtitleLanguage,
    Property::Other,
    Property::ProperCount,
    Property::Edition,
    Property::FrameRate,
];

/// What the words around a title say about the file, for every type.
const ABOUT: &[Property] = &[
    Property::ScreenSize,
    Property::VideoCodec,
    Property::VideoProfile,
    Property::ColorDepth,
    Property::FrameRate,
    Property::AspectRatio,
    Property::AudioCodec,
    Property::AudioProfile,
    Property::AudioChannels,
    Property::AudioBitRate,
    Property::Source,
    Property::StreamingService,
    Property::Language,
    Property::SubtitleLanguage,
    Property::Other,
    Property::ProperCount,
    Property::Edition,
    Property::ReleaseGroup,
    Property::Container,
    Property::Website,
    Property::Crc,
];

/// The part of a name that can have titles in it. It ends at the file's ending, at the first tag
/// that no title has, or at whoever reads a book.
pub(super) fn title_part(
    path: &str,
    name: Range<usize>,
    tags: &[MatchSpan],
    sides: Sides,
) -> Range<usize> {
    static READER: LazyLock<Regex> =
        LazyLock::new(|| regex(r"(?i)[\s._(\[-]+(?:read|narrated|performed)[\s._]by[\s._]"));
    let ending = ending(path).map(|ending| path.len() - ending.len() - 1);
    let is_ending = |tag: &&MatchSpan| tag.property == Property::Container && tag.end == path.len();
    let ending = ending.or(tags.iter().find(is_ending).map(|tag| tag.start));
    let mut end = ending.unwrap_or(path.len()).min(name.end);
    let own = tags
        .iter()
        .filter(|tag| tag.start > name.start + 1 && tag.end <= end);
    let own: Vec<_> = own.collect();
    let sure = own.iter().filter(|tag| is_sure(path, tag));
    end = sure.map(|tag| tag.start).min().unwrap_or(end);
    // `Gulls.vs.Terns.GERMAN.PROPER.720p`: what stands right in front of a sure tag is one, too,
    // but neither all of a title nor a word of one: `Harbor Lights - Ultimate 320 kbps`,
    // `Learning French 1080p`, `Harbor Cat [FLAC]`.
    let is_in_front = |tag: &&&MatchSpan, end: usize| {
        let between = path.get(tag.end..end).filter(|_| tag.start < end);
        let before = path[name.start..tag.start].trim_end_matches([' ', '_', '.']);
        let is_all = before.ends_with('-') && before.matches('-').count() < 2;
        let is_word = path[tag.start..tag.end].contains(char::is_lowercase)
            && (!is_glued(&path[name.clone()]) || tag.end - tag.start < 4);
        CLOSE.contains(&tag.property)
            && between.is_some_and(|between| between.chars().all(|c| " ._-".contains(c)))
            && !is_all
            && !is_word
    };
    while end < name.end
        && ending != Some(end)
        && let Some(tag) = own.iter().find(|tag| is_in_front(tag, end))
    {
        end = tag.start;
    }
    let reader = READER.find(&path[name.clone()]);
    let reader = reader.filter(|_| sides == Sides::Author);
    let reader = reader.map(|reader| name.start + reader.start());
    let end = [Some(end), reader];
    let mut part = name.start..end.into_iter().flatten().min().unwrap_or(name.end);
    // Half a bracket belongs to the tag behind it: `Low Tide (Live) [`, `Low Tide (HD `
    let text = &path[part.clone()];
    for (open, close) in OPEN.into_iter().zip(CLOSED) {
        if let Some(half) = text.rfind(open)
            && !text[half..].contains(close)
        {
            part.end = part.end.min(part.start + half);
        }
    }
    trim(path, part)
}

/// Where an album's name ends, if it says how the album is stored. So it is read the same way alone
/// and as a song's folder: `Harbor Lights - Night Ferry (2017) MP3 320kbps [Mara]`.
pub(in crate::pipeline::reading) fn end_at_format(
    path: &str,
    name: &Range<usize>,
    tags: &[MatchSpan],
) -> Option<usize> {
    // `Night Ferry 2K` and `Harbor Atmos` are titles.
    let is_format = |tag: &MatchSpan| {
        let text = &path[tag.start..tag.end];
        let is_codec = ["flac", "mp3"]
            .iter()
            .any(|own| text.eq_ignore_ascii_case(own));
        is_codec || tag.property == Property::AudioBitRate
    };
    let is_own = |tag: &&MatchSpan| {
        let is_inside = name.start <= tag.start && tag.end <= name.end;
        is_inside && (is_format(tag) || !is_sure(path, tag))
    };
    let own: Vec<_> = tags.iter().filter(is_own).cloned().collect();
    let end = title_part(path, name.clone(), &own, Sides::ArtistFirst).end;
    let has_format = own.iter().any(|tag| tag.start >= end && is_format(tag));
    // `[MP3 Rip] Night Ferry` has its title behind the format.
    let has_title = path
        .get(name.start..end)
        .is_some_and(|title| !letters(title).is_empty());
    (has_format && has_title).then_some(end)
}

/// What the tags say about the file, besides what was `read`: those outside the titles, and the
/// container.
pub(super) fn tags_of(
    path: &str,
    kind: Kind,
    read: &[MatchSpan],
    tags: &[MatchSpan],
) -> Vec<MatchSpan> {
    let file = names(path).1;
    let has_id = video_id(&path[file.clone()]).is_some();
    let title = title_part(path, file, tags, kind.sides);
    let container = ending(path).map(|ending| {
        let start = path.len() - ending.len();
        let ending = ending.to_lowercase();
        MatchSpan::new(start, path.len(), Property::Container, ending).with_extension()
    });
    // `[Official Video]`, `[MP3 320]` and a number stand where a release group does, and beside a
    // video's id there is none.
    let is_known = |text: &str| {
        let text = text.trim_matches([' ', '[', '(']);
        !text.contains(char::is_alphabetic) || music::is_format(text) || are_words(kind.words, text)
    };
    let is_group = |tag: &MatchSpan| {
        let text = path.get(tag.start..tag.end).unwrap_or_default();
        let is_in_brackets = text.starts_with(OPEN) || open_bracket(&path[..tag.start]).is_some();
        let is_of_title = tag.start < title.end && is_in_brackets;
        !has_id && !is_of_title && !text.split(CLOSED).all(is_known)
    };
    let is_about = |tag: &&MatchSpan| {
        // The ending of an `.mp3` is its codec, too.
        let ending = container
            .as_ref()
            .filter(|_| tag.property != Property::AudioCodec);
        ABOUT.contains(&tag.property)
            && (tag.property != Property::ReleaseGroup || is_group(tag))
            && !read.iter().chain(ending).any(|found| found.overlaps(tag))
    };
    let about = tags.iter().filter(is_about).cloned();
    container.iter().cloned().chain(about).collect()
}
