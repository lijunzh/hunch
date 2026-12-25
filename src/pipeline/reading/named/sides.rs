//! The parts of a name between its marks, and which of them is whose.

use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use super::super::numbers;
use super::folders::Folders;
use super::marks::{Joint, Marks, Segment, is_glued, segments};
use super::{Kind, Sides, is_name, regex, trim};
use crate::properties::episodes::letters;

/// A name between dashes, pipes and marks.
#[derive(Clone, Debug)]
pub(super) struct Part {
    pub(super) text: Range<usize>,
    joint: Joint,
}

/// A name taken apart.
pub(super) struct Parts {
    pub(super) names: Vec<Part>,
    pub(super) marks: Marks,
    /// The number of a song or of a part of a book: `03 - Low Tide`, `Night Ferry - 03`
    pub(super) track: Option<Range<usize>>,
    /// The disc in front of it: `1-03 - Low Tide`
    pub(super) disc: Disc,
}

impl Parts {
    pub(super) fn new(path: &str, mut name: Range<usize>, kind: Kind, has_folder: bool) -> Self {
        // `05`, `Part 3`, `Chapter 12`, `Kapitel 4`
        static PIECE: LazyLock<Regex> = LazyLock::new(|| {
            regex(
                r"^[\s._-]*(?i:part|pt|chapter|chap|ch|track|kapitel|teil|chapitre|cap[ií]tulo)?[\s._-]*(?P<number>\d{1,3})[\s._-]*$",
            )
        });
        let (mut track, mut disc) = (None, None);
        if kind.sides != Sides::AroundNumber {
            (disc, track) = track_in_front(path, &mut name).unzip();
        }
        let segments = segments(path, &name, kind.sides);
        let marks = Marks::new(path, &name, &segments, kind, has_folder);
        let is_named = |segment: &Segment| is_name(path, segment.text.clone(), kind.words);
        let last_name = segments.iter().rposition(is_named);
        let mut names: Vec<Part> = Vec::new();
        for (at, segment) in segments.iter().enumerate() {
            let Range { start, end } = segment.text;
            // `Harbor Lights - Night Ferry - 03 - Low Tide`, but `Harbor Lights - 24`
            let is_inside = at > 0 && last_name.is_some_and(|last| last > at);
            let is_song = kind.sides == Sides::ArtistFirst && is_inside;
            if (kind.sides == Sides::Author || is_song)
                && let Some(piece) = PIECE.captures(&path[start..end])
                && let Some(number) = piece.name("number")
            {
                let number = start + number.start()..start + number.end();
                track = track.or(Some(number));
                if is_song {
                    names.truncate(1);
                }
                continue;
            }
            let (mut at, mut joint) = (start, segment.joint);
            let inside = marks.texts.iter();
            let inside = inside.filter(|mark| start <= mark.start && mark.end <= end);
            let ends = inside.map(|mark| (mark.start, mark.end));
            for (until, next) in ends.chain([(end, end)]) {
                let text = trim(path, at..until.max(at));
                if is_name(path, text.clone(), kind.words) {
                    names.push(Part { text, joint });
                }
                (at, joint) = (next, Joint::Mark);
            }
        }
        Self {
            names,
            marks,
            track,
            disc: disc.flatten(),
        }
    }

    /// A part with those that only a dash divides from it: `Low Tide - Live`.
    fn joined(&self, at: usize) -> Option<Range<usize>> {
        let first = self.names.get(at)?;
        let mut last = first;
        for part in &self.names[at + 1..] {
            if part.joint != Joint::Dash {
                break;
            }
            last = part;
        }
        Some(first.text.start..last.text.end)
    }

    pub(super) fn artist_and_song(&self, path: &str, folders: &Folders) -> Sided {
        // `Harbor Lights "Low Tide"`, `Harbor Lights 'Low Tide'`
        static QUOTED: LazyLock<Regex> = LazyLock::new(|| {
            regex(concat!(
                r#"^(?P<artist>[^"“”＂]+?)\s*["“＂](?P<song>[^"“”＂]+)["”＂]"#,
                r"|^(?P<by>(?:[^'‘’]|\p{L}['’]\p{L})+?)\s['‘](?P<own>(?:[^'‘’]|['’]\p{L}){2,}?)['’](?:\s|$)",
            ))
        });
        // `Music Videos/Harbor Lights/Night Ferry (2017)/03 - Low Tide.mkv`
        let folder = folders.names.first();
        match self.names.as_slice() {
            [] => (folder.cloned(), None),
            [song] => {
                let Range { start, end } = song.text;
                let quoted = QUOTED.captures(&path[start..end]);
                let quoted = quoted.and_then(|found| {
                    let artist = found.name("artist").or(found.name("by"));
                    // `Low Tide (From "Night Ferry")`
                    let artist = artist.filter(|artist| {
                        let count = |sign| artist.as_str().matches(sign).count();
                        count('(') == count(')')
                    });
                    artist.zip(found.name("song").or(found.name("own")))
                });
                match quoted {
                    Some((artist, song)) => (
                        Some(start..start + artist.end()),
                        Some(start + song.start()..start + song.end()),
                    ),
                    None => (folder.cloned(), Some(song.text.clone())),
                }
            }
            // `Low Tide | Night Ferry | Mara Quill`: the film and who is in it
            [song, next, ..] if next.joint == Joint::Pipe => {
                (folder.cloned(), Some(song.text.clone()))
            }
            [artist, ..] => (Some(artist.text.clone()), self.joined(1)),
        }
    }

    pub(super) fn author_and_book(
        &self,
        path: &str,
        folders: &Folders,
        text_of: &impl Fn(&Range<usize>) -> String,
    ) -> Sided {
        static BY: LazyLock<Regex> = LazyLock::new(|| regex(r"(?i)[\s_.]+by[\s_.]+"));
        let person = |part: &Range<usize>| looks_like_a_person(&text_of(part));
        let same =
            |a: &Range<usize>, b: &Range<usize>| letters(&text_of(a)) == letters(&text_of(b));
        for Part { text, .. } in &self.names {
            let by = BY.find_iter(&path[text.clone()]).last();
            if let Some(by) = by.filter(|by| by.start() > 0) {
                let author = text.start + by.end()..text.end;
                return (Some(author), Some(text.start..text.start + by.start()));
            }
        }
        // `Fiction/Mara Quill/`, `Mara Quill/Harbor/`: the author is more likely a person.
        let folder = folders.names.iter().rev();
        let folder = folder.fold(None::<&Range<usize>>, |best, folder| match best {
            Some(best) if person(best) > person(folder) => Some(best),
            _ => Some(folder),
        });
        // The parts that no folder says already, `Mara Quill/Harbor/Harbor - Night Ferry.m4b`, or else
        // those that the author's doesn't: `Mara Quill/Night Ferry/Mara Quill - Night Ferry.m4b`
        let is_title = |part: &&Part| !folder.is_some_and(|folder| same(folder, &part.text));
        let is_new = |part: &&Part| !folders.names.iter().any(|name| same(name, &part.text));
        let mut own: Vec<_> = self.names.iter().filter(is_new).collect();
        if own.is_empty() {
            own = self.names.iter().filter(is_title).collect();
        }
        let best = own.iter().fold(None::<&Part>, |best, part| match best {
            Some(best) if person(&best.text) >= person(&part.text) => Some(best),
            _ => Some(part),
        });
        match (folder, best) {
            // `Mara Quill/Night Ferry - A Memoir/`, but `Fiction/Mara Quill - Night Ferry/`
            (Some(folder), Some(best)) if own.len() < 2 || person(folder) >= person(&best.text) => {
                let first = own[0].text.start;
                let is_next = |part: &&&Part| part.joint == Joint::Dash;
                let rest = own[1..].iter().take_while(is_next).last();
                let end = rest.map_or(own[0].text.end, |part| part.text.end);
                (Some(folder.clone()), Some(first..end))
            }
            (_, Some(best)) if own.len() > 1 => {
                let title = own.iter().find(|part| part.text != best.text);
                (
                    Some(best.text.clone()),
                    title.map(|title| title.text.clone()),
                )
            }
            (folder, best) => (folder.cloned(), best.map(|best| best.text.clone())),
        }
    }

    pub(super) fn show_and_episode(
        &self,
        folders: &Folders,
        text_of: &impl Fn(&Range<usize>) -> String,
    ) -> Sided {
        let folder = folders.names.last();
        let folder_name = folder.map(|folder| letters(&text_of(folder)));
        // `Harbor Talk/Harbor Talk - Low Tide`, but `Harbor Talk/Low Tide - The Return`
        let is_show = |part: &Part| {
            let own = letters(&text_of(&part.text));
            let folder = folder_name.as_ref();
            folder.is_none_or(|folder| folder.contains(&own) || own.contains(folder))
        };
        // `12 - Low Tide`, but `2017-05-12 Harbor Talk 12` has its show between two marks, and
        // `2017 Harbor Open` starts with it.
        let is_behind_marks = |part: &Part| {
            let marks = self.marks.texts.iter();
            let mut marks = marks.filter(|mark| Some(*mark) != self.marks.year.as_ref());
            let last = marks.next_back();
            last.is_some_and(|mark| mark.end <= part.text.start)
        };
        // `Harbor Talk S01E05 720p/Harbor Talk S01E05 720p.mkv`
        let is_of_folder = |part: &Part| {
            let folder = folder_name.as_ref();
            folder.is_some_and(|folder| folder.contains(&letters(&text_of(&part.text))))
        };
        match self.names.as_slice() {
            [] => (folder.cloned(), None),
            [show] if is_of_folder(show) => (Some(show.text.clone()), None),
            [one] if folder.is_some() || is_behind_marks(one) => {
                (folder.cloned(), Some(one.text.clone()))
            }
            [show] => (Some(show.text.clone()), None),
            [first, ..] if !is_show(first) => (folder.cloned(), self.joined(0)),
            [show, ..] => (Some(show.text.clone()), self.joined(1)),
        }
    }
}

/// Whose it is, and what it is called.
type Sided = (Option<Range<usize>>, Option<Range<usize>>);

/// Where a disc's number is, and the number
type Disc = Option<(Range<usize>, String)>;

/// Take the number in front of a name, `03 - Low Tide`, unless it can be the title: `24 Hours`.
fn track_in_front(path: &str, name: &mut Range<usize>) -> Option<(Disc, Range<usize>)> {
    let number = numbers::in_front(&path[name.clone()])?;
    // `03 Low Tide`, `7 - Low Tide`, but not `070 Harbor - Low Tide`, `666 - Low Tide` and
    // `30.Harbors.-.Low.Tide`
    let is_space = is_glued(&path[name.clone()]) && !number.mark.contains(['-', ')', ']']);
    // `3-Day Harbor`, but `12-Low Tide`
    let is_word = number.mark == "-" && number.digits.len() == 1;
    let is_track = number.is_padded() || number.is_set_off() && !is_space && !is_word;
    if !is_track || number.digits.len() > 2 {
        return None;
    }
    let digits = path[name.clone()].find(number.digits)?;
    let track = name.start + digits..name.start + digits + number.digits.len();
    let disc = number
        .set
        .map(|disc| (name.start..track.start, disc.to_string()));
    name.start += number.text.end;
    Some((disc, track))
}

/// The number at the end of a book's part: `Night Ferry 03` in the folder `Night Ferry/`, or
/// `Night Ferry (3 of 12)` anywhere.
pub(super) fn track_at_end(name: &str, book: Option<&str>) -> Option<Range<usize>> {
    static TRACK: LazyLock<Regex> = LazyLock::new(|| {
        regex(concat!(
            r"(?i)[\s._(\[-](?:part|pt|chapter|ch|track|teil|kapitel)?(?P<track>\d{1,3})",
            r"(?P<count>[\s._]*(?:of|von)[\s._]*\d{1,3})?[)\]]?$",
        ))
    });
    let found = TRACK.captures(name)?;
    let track = found.name("track")?;
    // `Night Ferry 47/Night Ferry 47.mp3`
    let is_of_book = |book: &str| !book.contains(track.as_str());
    let is_track = found.name("count").is_some() || book.is_some_and(is_of_book);
    is_track.then(|| track.range())
}

/// How much a name looks like a person's: two or three words with capitals, and no small word.
fn looks_like_a_person(name: &str) -> i32 {
    const SMALL: &[&str] = &[
        "a", "an", "and", "der", "die", "for", "il", "in", "is", "la", "of", "on", "the", "to",
    ];
    let words: Vec<_> = name.split_whitespace().collect();
    let is_small = |word: &&str| SMALL.contains(&&*word.to_lowercase());
    let has_capitals = words
        .iter()
        .all(|word| word.starts_with(char::is_uppercase));
    let has_other = name.contains(|c: char| c.is_ascii_digit() || c == ':');
    2 * i32::from((2..=3).contains(&words.len())) + i32::from(has_capitals)
        - 2 * i32::from(words.iter().any(is_small))
        - 2 * i32::from(has_other)
}
