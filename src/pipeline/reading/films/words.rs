//! Which words that could be tags are words of a title.
//!
//! Many words are both: `Web`, `French` and `Extended`. Each one is judged by
//! itself, with the questions in [`Region::judge`], and the title ends at the
//! first tag.

use std::ops::Range;

use super::{has_season_below, is_marker, log};
use crate::matcher::span::{MatchSpan, Property};
use crate::pipeline::clues::folder_years::{folders, has_film_with_year};
use crate::pipeline::clues::zone_rules::is_in_capitals;
use crate::properties::episodes::words as lower_words;
use crate::properties::title::{DASHES, is_generic_dir, title_of_folders, words_follow_bracket};

/// Tags that are more often words where a title can have them.
#[rustfmt::skip]
const WORDS: &[&str] = &[
    "alternative", "amazon", "anniversary", "cat", "chinese", "collector", "collectors", "dan",
    "deluxe", "dutch", "english", "es", "extra", "fin", "final", "francais", "francaise",
    "français", "française", "greek", "hin", "hou", "italian", "italiano",
    "japanese", "lame", "md", "menu", "nor", "opus", "pal", "pilot", "polish", "por", "premiere",
    "proof", "rev", "rom", "spa", "special", "sup", "tha", "tv", "ultimate", "ultra", "und", "vie", "web",
];

/// Tags that are words if more of the title follows: `Night 3D Harbor`.
const IN_THE_MIDDLE: &[&str] = &[
    "3d", "cam", "complete", "custom", "hulu", "jap", "mono", "stereo", "viki", "xxx",
];

/// Sources and codecs that are ordinary words, or short for one. They can be a
/// whole title: `Cam (2017)`.
const SOFT: &[&str] = &["cam", "sd", "ts", "vhs"];

/// Words that titles write in capitals, too: `Harbor DC Heroes`.
const CAPITALS: &[&str] = &["DC", "MD", "OP", "TV", "XXX"];

/// Words that need another: what follows `The` or `my` is title.
const ARTICLES: &[&str] = &["a", "an", "la", "le", "my", "the"];

/// Words that need another if a year or an episode ends the title behind it:
/// `Lost in the Amazon (2017)`, `Harbor in HD S01E05`.
const LEAD_ON: &[&str] = &["&", "and", "in"];

/// Words that belong to the tag before them: `GERMAN Dubbed`, `French Version`,
/// `FRENCH.AD` with an audio description.
#[rustfmt::skip]
const FILLERS: &[&str] = &[
    "ad", "audio", "audios", "cut", "dub", "dubbed", "edition", "ml", "real", "release", "retail", "sub", "subbed",
    "season", "subs", "synced", "version",
];

/// What a pack can be: `Complete Night Ferry Collection`.
const PACKS: &[&str] = &[
    "box",
    "boxset",
    "collection",
    "miniseries",
    "pack",
    "saga",
    "season",
    "seasons",
    "series",
    "trilogy",
];

/// How sure a match says that the title is over.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Strength {
    /// Never part of a title.
    Clear,
    /// More often a tag than a word.
    Tag,
    /// More often a word than a tag.
    Word,
    /// Says nothing about the title.
    None,
}

pub(super) fn strength(input: &str, m: &MatchSpan) -> Strength {
    use Property::*;
    let text = input.get(m.start..m.end).unwrap_or_default().to_lowercase();
    let is_word = WORDS.contains(&text.as_str());
    match m.property {
        Other if ["remux", "repack", "rerip"].contains(&text.as_str()) => Strength::Clear,
        Season | Episode | Date | EpisodeCount => Strength::Clear,
        SubtitleLanguage if is_subtitle_mark(&text) => Strength::Clear,
        // `HE-AAC`, `Atmos`, but not the `+` of `Low Tide + Fog`
        AudioProfile if text.len() > 3 => Strength::Clear,
        VideoCodec | AudioCodec | ScreenSize | Source | FrameRate | ColorDepth | Crc | Uuid
        | ImdbId | TmdbId | TvdbId | Size | Cd | CdCount
            if !is_word && !SOFT.contains(&text.as_str()) =>
        {
            Strength::Clear
        }
        // Parts of a file are written in one word: `Part1`.
        Part if text.ends_with(|c: char| c.is_ascii_digit())
            && text.chars().all(char::is_alphanumeric) =>
        {
            Strength::Tag
        }
        AudioCodec | Source | Language | SubtitleLanguage | Edition | Other | Country
        | StreamingService | EpisodeDetails | EpisodeFormat | AudioProfile | VideoProfile
        | VideoApi | Container
            if !is_word =>
        {
            Strength::Tag
        }
        AudioCodec | Source | Language | SubtitleLanguage | Edition | Other | Country
        | StreamingService | EpisodeDetails | Container | Part | AudioChannels => Strength::Word,
        _ => Strength::None,
    }
}

/// `engsub`, `Sub.ita`, `vostfr` and `chs` are no words, but `Subtitle` can be one.
fn is_subtitle_mark(text: &str) -> bool {
    text.starts_with("vost")
        || ["chs", "cht"].contains(&text)
        || (text.len() > 4 && text.contains("sub") && !text.starts_with("subtitle"))
}

/// `Night Ferry - Special 01`, `Extras`: what a file is beside a film or show.
fn is_kind_of_file(m: &MatchSpan) -> bool {
    m.property == Property::EpisodeDetails || m.value == "Extras"
}

/// What ends the part of a name that can hold a title.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum End {
    /// A year, a season, an episode or a date.
    Marker,
    /// A clear tag.
    Tag,
    /// Nothing but the end of the name.
    Name,
}

/// Whether there is more than separators and words that belong to a tag.
pub(super) fn has_words(text: &str) -> bool {
    // `Extended.v2`
    let is_version = |word: &str| {
        let number = word.strip_prefix(['v', 'V']).unwrap_or_default();
        number.len() == 1 && number.starts_with(|c: char| c.is_ascii_digit())
    };
    let is_filler =
        |word: &str| is_version(word) || FILLERS.iter().any(|f| word.eq_ignore_ascii_case(f));
    let mut words = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty());
    words.any(|word| !is_filler(word))
}

/// Where a bracket ends a title that begins at `start`. One with words behind it
/// is part of the title: `The (Not) So Old Harbor`.
pub(super) fn bracket_that_ends(input: &str, start: usize, end: usize) -> Option<usize> {
    let text = &input[start..end];
    let is_end = |&at: &usize| {
        let before = &text[..at];
        let separator = before.chars().next_back().map_or(0, char::len_utf8);
        has_words(before) && !words_follow_bracket(&text[at - separator..])
    };
    let mut brackets = text.match_indices(['(', '[', '{']).map(|(at, _)| at);
    brackets.find(is_end).map(|at| start + at)
}

/// The folder that says what kind of files it holds for a film or show: the
/// `Extras` in `Dark Harbor/Extras/`, but not in `TV/Extras/`, which is a show.
fn folder_of_kind(input: &str) -> Option<&str> {
    let path = &input[..crate::filename_start(input)];
    let mut folders = path.rsplit(['/', '\\']).filter(|folder| !folder.is_empty());
    let (folder, above) = (folders.next()?, folders.next()?);
    (is_generic_dir(folder) && !is_generic_dir(above)).then_some(folder)
}

/// Whether the file's folders name another film or show than `words`:
/// `Night Ferry (2017)/Uncut.2017.mkv`, `Dark Harbor/Specials/Special 26.mkv`, but not
/// `Films/Horror/The Extra.mkv`.
pub(super) fn folder_has_other_title(input: &str, words: &str, matches: &[MatchSpan]) -> bool {
    let path = &input[..crate::filename_start(input)];
    let own = lower_words(words);
    let has_title = |folder: &str| lower_words(folder).starts_with(&own);
    let of_kind = folder_of_kind(input);
    if of_kind.is_some_and(has_title) {
        return true;
    }
    let mut seasons = matches.iter().filter(|m| m.property == Property::Season);
    let names_film = of_kind.is_some()
        || seasons.any(|m| m.end <= path.len())
        || folders(input)
            .into_iter()
            .any(|f| has_film_with_year(input, f, matches));
    names_film
        && !path.split(['/', '\\']).any(has_title)
        && title_of_folders(path, matches).is_some_and(|title| lower_words(&title) != own)
}

pub(super) fn is_article(word: &str) -> bool {
    ["a", "an", "the"]
        .iter()
        .any(|a| word.eq_ignore_ascii_case(a))
}

/// Where in a name a title can be.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Place {
    /// The film's or show's own title.
    Front,
    /// Behind an episode's number or date, where there need be no title.
    BehindEpisode,
    /// Behind a film's year and a dash.
    BehindYear,
    /// In brackets in front of the year or the episode, beside another title.
    InBrackets,
}

/// A part of a name that can hold a title, and the matches in it.
pub(super) struct Region<'a> {
    pub(super) input: &'a str,
    pub(super) matches: &'a [MatchSpan],
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) ended_by: End,
    pub(super) place: Place,
    pub(super) is_file: bool,
    /// The whole name of the file or folder.
    pub(super) name: Range<usize>,
    /// Where a title ends that the folder has with its year.
    pub(super) known: Option<usize>,
}

const TAG: bool = true;
const WORD: bool = false;

impl Region<'_> {
    fn text(&self, m: &MatchSpan) -> &str {
        self.input.get(m.start..m.end).unwrap_or_default()
    }

    fn before(&self, m: &MatchSpan) -> &str {
        &self.input[self.start..m.start]
    }

    fn after(&self, m: &MatchSpan) -> &str {
        &self.input[m.end..self.end.max(m.end)]
    }

    /// Whether a match is a tag, and why. `tags_from` is where the tags behind it
    /// start, or the end of the region.
    ///
    /// The first question that applies decides. The order and the answers follow
    /// what such words are in real names.
    fn judge(&self, m: &MatchSpan, tags_from: usize) -> (bool, &'static str) {
        let is_first = !self.before(m).contains(char::is_alphanumeric);
        let behind = &self.input[m.end..tags_from.max(m.end)];
        let touches_end = !has_words(behind) || self.is_unknown_tag(behind);
        // `Night Ferry (2017)/Night Ferry Deluxe.mkv`
        if self.known.is_some_and(|end| end <= m.start) {
            return (TAG, "the title of its folder ends in front of it");
        }
        // `Dark Harbor HFR.mkv`, `HFR (2017).mkv`
        if m.value == "High Frame Rate" && !self.has_other_tag(m) {
            return (WORD, "no other tag is in the name");
        }
        // `Dark Harbor/Season 1/Part 1 - Low Tide.mkv`, `Dark Harbor/05 Special.mkv`
        if !self.before(m).contains(char::is_alphabetic) && self.counts_file(m) {
            return (TAG, "it says which part of the folder's title this is");
        }
        if is_kind_of_file(m) && self.is_numbered(m, behind, is_first) {
            return (TAG, "a number or a dash is behind it");
        }
        // `Night Ferry Deluxe Version`, `Night Ferry French Version`
        let is_kind = m.property == Property::EpisodeDetails;
        if !has_words(behind) && !is_first && !is_kind && behind.contains(char::is_alphanumeric) {
            return (TAG, "it says which version this is");
        }
        // `Free.Sample.2012`, `[Group] Free Sample - 05`, but not `Night Ferry-sample`
        if m.value == "Sample" && (touches_end || is_first && self.after(m).starts_with('-')) {
            let is_title = self.is_marked() || self.is_before_number() || self.is_dashed();
            let is_title = is_title && !is_first;
            return (
                !is_title,
                "it says what the file is, unless a year or number follows",
            );
        }
        self.judge_by_look(m, is_first, touches_end)
            .unwrap_or_else(|| self.judge_by_place(m, is_first, touches_end))
    }

    /// Whether the name has another tag than `m`. A year, an episode and the file's
    /// extension are none.
    fn has_other_tag(&self, m: &MatchSpan) -> bool {
        self.matches.iter().any(|o| {
            self.name.start <= o.start
                && o.end <= self.name.end
                && (o.end <= m.start || m.end <= o.start)
                && !is_marker(o.property)
                && o.property != Property::Container
                && matches!(strength(self.input, o), Strength::Clear | Strength::Tag)
        })
    }

    /// `Part 1 - Low Tide.mkv`, `Special 01.mkv`, in a folder that has the title.
    fn counts_file(&self, m: &MatchSpan) -> bool {
        let behind = self.after(m).trim_start_matches([' ', '.', '_']);
        let is_digit = |c: char| c.is_ascii_digit();
        let has_number = behind.starts_with(is_digit) || self.before(m).contains(is_digit);
        self.is_file
            && self.place == Place::Front
            && (m.property == Property::Part || (is_kind_of_file(m) && has_number))
            && self.has_title_in_folder()
    }

    /// Whether a tag stands right in front of a word, as in `German.MD.TS` or
    /// `Final.Cut.Greek.2017`, but not in `The Dutch English`.
    fn follows_tag(&self, m: &MatchSpan) -> bool {
        self.matches.iter().any(|o| {
            let between = self.input.get(o.end..m.start).unwrap_or_default();
            let is_next = !between.is_empty() && !between.contains(char::is_alphanumeric);
            is_next
                && self.start < o.start
                && strength(self.input, o) == Strength::Tag
                && !self.follows_lead_on(o, false, false)
        })
    }

    /// Whether capitals tell words from tags, unlike in `dark.harbor.s01e05.german.ac3ld`.
    fn has_capitals(&self) -> bool {
        let title = &self.input[self.name.start..self.start];
        title.contains(char::is_uppercase) && title.contains(char::is_lowercase)
    }

    /// How is it written?
    fn judge_by_look(
        &self,
        m: &MatchSpan,
        is_first: bool,
        touches_end: bool,
    ) -> Option<(bool, &'static str)> {
        let is_word = strength(self.input, m) == Strength::Word;
        let is_marked = self.is_marked();
        let is_dashed = !is_first && DASHES.iter().any(|dash| self.before(m).ends_with(dash));
        // `Night Ferry - Special Delivery S01E05`, `Night Ferry - Part 1 (2017)`, but
        // not `Night Ferry - Fin - 25fps`
        let is_alone = touches_end || self.after(m).trim_start().starts_with(['-', '(', '[']);
        let is_subtitle =
            (!is_alone && (is_word || is_marked)) || (is_marked && m.property == Property::Part);
        if is_dashed && !is_subtitle {
            return Some((TAG, "a dash sets it off"));
        }
        if self.is_set_off(m, touches_end && !is_word) {
            return Some((TAG, "another separator sets it off"));
        }
        if touches_end && !is_first && self.is_end_of_title(m) {
            return Some((
                WORD,
                "written like this, it is more often the end of a title",
            ));
        }
        // `Complete Night Ferry Collection`, `Night Ferry The Complete Series`,
        // `Night Ferry Complete Second Season`, `Night.Ferry.The.Complete.Season.1`
        let is_pack = |word: &String| PACKS.contains(&word.as_str());
        let behind = lower_words(self.after(m));
        let next = lower_words(&self.input[m.end..self.name.end.max(m.end)]);
        let is_of_pack = next.first().is_some_and(is_pack)
            || behind
                .iter()
                .take(if is_first { usize::MAX } else { 2 })
                .any(is_pack);
        if m.value == "Complete" && is_of_pack {
            return Some((TAG, "it says how much the name holds"));
        }
        let stands_out = self.stands_out(m, is_first);
        if self.follows_lead_on(m, stands_out, touches_end) {
            return Some((WORD, "the word before it needs another"));
        }
        if stands_out {
            return Some((TAG, "it is in capitals, unlike the title"));
        }
        // `Dark Harbor/Specials/Winter Special.mkv`
        let one = |text: &str| text.trim().to_lowercase().trim_end_matches('s').to_string();
        let has_name = |folder: &str| one(folder) == one(self.text(m));
        if self.is_file && is_kind_of_file(m) && folder_of_kind(self.input).is_some_and(has_name) {
            return Some((TAG, "its folder is called that, too"));
        }
        // `Night Ferry French (2017)`, but not `Night Ferry Hybrid (2017)`
        let is_word_of_library = m.value == "3D" || m.property == Property::Source;
        let is_name =
            m.property == Property::Language || (is_word_of_library && !self.is_release());
        if self.is_tidy() && (is_name || !is_marked) && !self.follows_tag(m) {
            return Some((WORD, "the title is set off, as media servers do"));
        }
        None
    }

    /// Where does it stand?
    fn judge_by_place(
        &self,
        m: &MatchSpan,
        is_first: bool,
        touches_end: bool,
    ) -> (bool, &'static str) {
        use Property::*;
        let is_word = strength(self.input, m) == Strength::Word;
        let is_real_word = is_word && self.is_real_word(m);
        let is_marked = self.is_marked();
        if !touches_end {
            let text = self.text(m).to_lowercase();
            let is_in_the_middle = IN_THE_MIDDLE.contains(&text.as_str());
            let is_usual = match m.property {
                // `Night French Ferry`, but not `Night Ferry Ita by GRP`
                Language => is_word || is_in_the_middle || text.len() > 3,
                // `Night Ferry Part Two Low Tide`, but not `Part 2`
                Part => is_real_word,
                _ => (is_word && text != "tv") || is_in_the_middle,
            };
            // `S01E05.Dogs.and.Proper.Pigs`, but not `S01E05.Low.Tide.ita.by.GRP`
            let is_usual_in_episode = match m.property {
                Language => self.ended_by == End::Tag,
                SubtitleLanguage | StreamingService | Container => false,
                _ => true,
            };
            return match () {
                // `(Uncut ver.)`, `(Korean Version of 2016)`
                _ if is_first && self.place == Place::InBrackets && !is_real_word => {
                    (TAG, "it opens the brackets")
                }
                _ if is_first
                    && m.property == Language
                    && text.len() > 3
                    && self.place == Place::BehindEpisode
                    && self.ended_by == End::Tag
                    && !self.has_capitals() =>
                {
                    (TAG, "no capitals show that it is a word")
                }
                _ if is_first => (WORD, "it opens the title"),
                _ if is_marked || is_usual => (WORD, "more of the title follows"),
                _ if self.place == Place::BehindEpisode && is_usual_in_episode => {
                    (WORD, "more of the title follows")
                }
                _ => (TAG, "no year or episode ends the title behind it"),
            };
        }
        if is_marked {
            let has_group = self.input[..self.name.start].trim_end().ends_with(']');
            return match m.property {
                _ if is_word && self.is_only_one_of_its_kind(m) => {
                    (TAG, "a name with tags has one of its kind")
                }
                _ if self.follows_tag(m) => (TAG, "it stands among tags"),
                // `Dark Harbor Part 1 - S01E05`, but not `[Group] Dark Harbor Part 2 - 05`
                Part if self.is_before_episode() && !has_group => {
                    (TAG, "it ends the title of a show")
                }
                _ if is_word => (WORD, "a year or an episode follows"),
                _ => (TAG, "it ends the title"),
            };
        }
        let is_front = self.place == Place::Front;
        match self.ended_by {
            End::Tag if !is_front && m.property == EpisodeDetails => {
                (TAG, "it describes the episode")
            }
            End::Name if is_front && m.property == Part => (TAG, "it ends the name"),
            _ if is_real_word && !self.follows_tag(m) => (WORD, "it is more often a word"),
            End::Name => (TAG, "it ends the name"),
            _ => (TAG, "it stands among tags"),
        }
    }

    /// Whether a year or an episode ends the title of the film or show.
    fn is_marked(&self) -> bool {
        self.ended_by == End::Marker && matches!(self.place, Place::Front | Place::InBrackets)
    }

    /// Whether a season or an episode ends the title, and no year.
    fn is_before_episode(&self) -> bool {
        let is_end = |m: &&MatchSpan| m.property == Property::Year || is_marker(m.property);
        let behind = self.matches.iter().filter(|m| m.start >= self.end);
        let next = behind.filter(is_end).min_by_key(|m| m.start);
        self.is_marked() && next.is_some_and(|m| m.property != Property::Year)
    }

    /// Whether a number without a marker ends the title: `Night Ferry - 05`.
    fn is_before_number(&self) -> bool {
        let behind = self.input[self.end..].trim_start_matches([' ', '.', '_', '-']);
        let rest = behind.trim_start_matches(|c: char| c.is_ascii_digit());
        (1..=3).contains(&(behind.len() - rest.len())) && !rest.starts_with(char::is_alphabetic)
    }

    /// Whether a word is one even where tags stand: `Final`, `Collector` and `Cat`,
    /// but not `English`, `Web` or `Part 2`.
    fn is_real_word(&self, m: &MatchSpan) -> bool {
        use Property::*;
        match m.property {
            Edition | EpisodeDetails => true,
            // `Her Night Pal 2017`, but `Night Ferry Pal DVD`
            Other => !self.text(m).eq_ignore_ascii_case("pal"),
            Language => ["cat", "dan", "vie"].contains(&&*self.text(m).to_lowercase()),
            Part => !self.text(m).contains(|c: char| c.is_ascii_digit()),
            _ => false,
        }
    }

    /// Whether the title is set off as media servers do: `Night Ferry (2017)`,
    /// `Night Ferry - S01E05 - Low Tide`, `Night Ferry/Season 1/`.
    fn is_tidy(&self) -> bool {
        let text = &self.input[self.start..self.end];
        match self.place {
            Place::Front => {
                self.ended_by == End::Marker
                    && (self.input[self.end..].starts_with('(')
                        || DASHES.iter().any(|dash| text.ends_with(dash)))
            }
            _ => self.ended_by == End::Name && self.is_dashed() && !self.is_release(),
        }
    }

    /// `Night Ferry.German`, `Night Ferry-gre`, but not `Night Alley-Cat`: the title
    /// is written with spaces, so anything else sets off what is behind it.
    fn is_set_off(&self, m: &MatchSpan, by_hyphen: bool) -> bool {
        const OTHERS: &[char] = &['.', '_', '-'];
        let before = self.before(m);
        (before.ends_with(['.', '_']) || (by_hyphen && before.ends_with('-')))
            && before.trim_matches(OTHERS).contains(' ')
    }

    /// Tags that end a title more often, counted in real films: `Night Ferry 3D` without another
    /// mark for the picture (60 titles, 18 tags), `Night VHS 2017`, and `The Glass Web`.
    fn is_end_of_title(&self, m: &MatchSpan) -> bool {
        // The last one as in `3D.COMPLETE.BLURAY`
        const PICTURES: &[&str] = &["sbs", "hsbs", "ou", "hou", "half", "complete"];
        let text = self.text(m).to_lowercase();
        let behind = &self.input[m.end..self.name.end.max(m.end)];
        let year = behind.trim_start_matches([' ', '.', '_', '(', '[']);
        let has_year = self.is_marked() && year.starts_with(|c: char| c.is_ascii_digit());
        match m.value.as_str() {
            "3D" => !lower_words(behind)
                .iter()
                .any(|w| PICTURES.contains(&w.as_str())),
            _ if m.property != Property::Source => false,
            _ if text == "web" => {
                let is_last = lower_words(behind).is_empty() && self.before(m).ends_with(' ');
                is_last && self.text(m) == "Web"
            }
            _ => has_year && text == "vhs",
        }
    }

    /// `Lost in the Amazon`, `Harbor in HD S01E05`
    fn follows_lead_on(&self, m: &MatchSpan, stands_out: bool, touches_end: bool) -> bool {
        // `The Final Cut` is a cut all the same, `The Complete Third Season` a pack.
        let is_phrase = m.property != Property::Part && self.text(m).contains([' ', '.', '_']);
        let before = self.before(m).trim_end_matches([' ', '.', '_', ',']);
        if is_phrase || before.len() == self.before(m).len() {
            return false;
        }
        let word = before
            .rsplit([' ', '.', '_', '-', ','])
            .next()
            .unwrap_or_default();
        let lower = word.to_lowercase();
        let is_article =
            ARTICLES.contains(&lower.as_str()) || lower.ends_with("'s") || lower.ends_with("’s");
        // `Plan.A.German.DL`, `Let.Them.In.EXTENDED.2017`
        let is_letter = touches_end && self.ended_by == End::Tag && ["a", "an"].contains(&&*lower);
        match self.ended_by {
            End::Marker => is_article || LEAD_ON.contains(&&*lower),
            _ => is_article && !is_letter && !stands_out,
        }
    }

    /// `Special 01 - Low Tide`, `NCOP2`, `Night Ferry Special - Low Tide`, but not
    /// `Movies/Special 01` or `Special 26 Harbor Tales`.
    fn is_numbered(&self, m: &MatchSpan, behind: &str, is_first: bool) -> bool {
        let is_dashed = |text: &str| DASHES.iter().any(|dash| text.starts_with(dash));
        let number = behind.trim_start_matches([' ', '.', '_', '-']);
        let rest = number.trim_start_matches(|c: char| c.is_ascii_digit());
        let has_number = rest.len() < number.len()
            && (is_dashed(rest) || !rest.contains(char::is_alphabetic))
            && (!is_first || is_in_capitals(self.text(m)) || self.has_title_in_folder());
        // `Night Ferry Special - 01`, `Night Ferry The Final Season - 05`, but not
        // `Night Ferry Special S01E01` or `Night Ferry The Final - 05`
        let is_counted = self.is_before_number()
            && match m.value.as_str() {
                "Special" => !is_first && !has_words(behind),
                "Final" => lower_words(behind) == ["season"],
                _ => false,
            };
        has_number || is_counted || (is_dashed(behind) && self.ended_by == End::Name)
    }

    /// The `ORG` in `Dark.Harbor.S01E05.Hindi.ORG.1080p`, the `iT` in `German.iT.WEB-DL`:
    /// words behind an episode with capitals where no word has them.
    fn is_unknown_tag(&self, words: &str) -> bool {
        let is_tag = |word: &str| {
            !word.contains(char::is_alphabetic)
                || !word.contains(char::is_lowercase)
                || word.chars().skip(1).any(char::is_uppercase)
        };
        self.place == Place::BehindEpisode
            && words.split(|c: char| !c.is_alphanumeric()).all(is_tag)
            && self.input[self.name.start..self.start].contains(char::is_lowercase)
    }

    /// `Dark Harbor/Specials/Special 01.mkv`, but not `Movies/Special 01.mkv`
    fn has_title_in_folder(&self) -> bool {
        let path = &self.input[..crate::filename_start(self.input)];
        self.is_file && title_of_folders(path, self.matches).is_some()
    }

    /// The part that is title.
    pub(super) fn title(&self) -> Range<usize> {
        let mut doubtful: Vec<&MatchSpan> = self
            .matches
            .iter()
            .filter(|m| self.start <= m.start && m.end <= self.end && m.start < m.end)
            .filter(|m| !matches!(strength(self.input, m), Strength::None | Strength::Clear))
            // An episode's title keeps its part: `Low Tide Pt 2 - Night Ferry`.
            .filter(|m| m.property != Property::Part || self.place == Place::Front)
            .collect();
        doubtful.sort_by_key(|m| (m.start, usize::MAX - m.end));
        if self.is_only_tags(&doubtful) {
            let is_title = self.is_title_of_tags(doubtful[0]);
            let (read_as, why) = match is_title {
                true => ("a title", "the name has no other"),
                false => ("a tag", "only tags are beside it"),
            };
            // `The.Collector.FRENCH.DVDRip`: what follows the first word is judged,
            // but not in `Extended Extended (2017)`.
            let is_whole = doubtful
                .iter()
                .all(|m| self.text(m) == self.text(doubtful[0]));
            let first = if is_whole { self.end } else { doubtful[0].end };
            let alone = doubtful.iter().filter(|m| !is_title || m.start < first);
            alone.for_each(|m| log(self.input, m.start..m.end, read_as, why));
            if !is_title {
                return self.start..self.start;
            }
            doubtful.retain(|m| m.start >= first);
        }
        // Last to first, because a word that touches a tag is more likely one.
        let mut tags_from = self.end;
        let mut tags = Vec::new();
        for m in doubtful.into_iter().rev() {
            let (is_tag, why) = self.judge(m, tags_from);
            let read_as = if is_tag { "a tag" } else { "part of the title" };
            log(self.input, m.start..m.end, read_as, why);
            if is_tag {
                tags_from = tags_from.min(m.start);
                tags.push(m);
            }
        }
        // Behind the tags in front, and up to the next one.
        let mut start = self.start;
        for m in tags.into_iter().rev() {
            let words = &self.input[start..m.start.max(start)];
            if has_words(words) {
                // `Night Ferry The Final Cut`: the article belongs to the cut.
                let takes_article =
                    m.property == Property::Edition || ["Complete", "Final"].contains(&&*m.value);
                let words = words.trim_end_matches([' ', '.', '_', '-', '(', '[']);
                let name = match words.rsplit_once([' ', '.', '_']) {
                    Some((name, last)) if takes_article && last.eq_ignore_ascii_case("the") => name,
                    _ => return start..m.start,
                };
                return start..start + name.len();
            }
            start = start.max(m.end);
        }
        start..self.end.max(start)
    }

    /// Whether a dash stands in front: `S01E05 - Low Tide`.
    fn is_dashed(&self) -> bool {
        DASHES
            .iter()
            .any(|dash| self.input[self.start..self.end].starts_with(dash))
    }

    /// Whether a match is in capitals, unlike the words around it.
    fn stands_out(&self, m: &MatchSpan, is_first: bool) -> bool {
        let text = self.text(m);
        // `Night.Ferry.XXX.2017`, but not `Site.24.03.15.Low.Tide.XXX.Group`
        let is_usual = CAPITALS.contains(&text) && (text != "XXX" || self.place == Place::Front);
        if !is_in_capitals(text) || m.property == Property::Part || is_usual {
            return false;
        }
        let has_lowercase = |text: &str| text.contains(char::is_lowercase);
        if is_first && self.place == Place::Front {
            // `PROPER.Night.Ferry`, but not `ReMastered`, or `VHS.Harbor.WEBRip`.
            let next = self
                .after(m)
                .split([' ', '.', '_'])
                .find(|w| !w.is_empty())
                .unwrap_or_default();
            let is_likely = match m.property {
                Property::Source => self.is_only_one_of_its_kind(m),
                _ => text.len() > 2,
            };
            return is_likely && !has_lowercase(text) && has_lowercase(next);
        }
        // In `Night.Ferry.S01E05.WEB.GRP`, the title tells how words are written.
        let start = match self.place {
            Place::Front => self.start,
            _ => self.name.start,
        };
        has_lowercase(&self.input[start..m.start]) || has_lowercase(self.after(m))
    }

    /// Whether the name has technical tags, as the name of a release does.
    fn is_release(&self) -> bool {
        use Property::*;
        let is_technical = |p| matches!(p, ScreenSize | VideoCodec | AudioCodec | Source);
        let is_clear = |m: &MatchSpan| strength(self.input, m) == Strength::Clear;
        let is_own = |m: &&MatchSpan| self.name.start <= m.start && m.end <= self.name.end;
        let mut own = self.matches.iter().filter(is_own);
        own.any(|m| is_technical(m.property) && is_clear(m))
    }

    /// In a name with tags, the only source or service is one, too:
    /// `Night.Ferry.Web.2017.1080p.x264`, but not `Ferryman's.Web.2006.BluRay`.
    fn is_only_one_of_its_kind(&self, m: &MatchSpan) -> bool {
        let others = || {
            self.matches
                .iter()
                .filter(|o| o.start != m.start && !o.is_extension)
        };
        matches!(m.property, Property::Source | Property::StreamingService)
            && !self.text(m).eq_ignore_ascii_case("tv")
            && others().any(|o| matches!(o.property, Property::ScreenSize | Property::VideoCodec))
            && !others().any(|o| o.property == m.property)
    }

    /// Whether doubtful words are all there is, apart from an article.
    fn is_only_tags(&self, doubtful: &[&MatchSpan]) -> bool {
        let mut at = self.start;
        for m in doubtful.iter().filter(|m| m.property != Property::Part) {
            let gap = self.input.get(at..m.start).unwrap_or_default();
            if m.end > at && (is_article(gap.trim_matches([' ', '.', '_', '-'])) || !has_words(gap))
            {
                at = m.end;
            }
        }
        at > self.start && !has_words(&self.input[at..self.end])
    }

    /// Whether a name that is only tags has a title all the same: `Extended.2019`,
    /// `Proof.1080p`, `Show - S01E05 - Final Cut`, but not `Extended.1080p`.
    fn is_title_of_tags(&self, first: &MatchSpan) -> bool {
        let text = &self.input[self.start..self.end];
        let words = text.trim_matches(|c: char| !c.is_alphanumeric());
        let article = words.split([' ', '.', '_']).next().unwrap_or_default();
        let has_article = is_article(article) && article.len() < words.len();
        let is_word = strength(self.input, first) == Strength::Word;
        match self.ended_by {
            _ if matches!(self.place, Place::BehindYear | Place::InBrackets) => false,
            _ if self.place == Place::BehindEpisode => {
                // `[Group] Night Ferry - 05 - Special [1080p]`
                let is_alone = self.ended_by == End::Name
                    || self.input[self.end..].trim_start().starts_with('[');
                let is_title = self.is_dashed() && is_alone && !self.stands_out(first, true);
                // `Pilot` describes the episode and is its title.
                let is_kind = first.property == Property::EpisodeDetails;
                (is_title || has_article) && !is_kind && !text.contains(['[', '('])
            }
            // `HFR.mkv`, but not `Dark Harbor/HFR.mkv`
            End::Name if first.value == "High Frame Rate" && !self.has_other_tag(first) => {
                !self.has_title_in_folder()
            }
            // `Extended.2019`, `Polish/Season 1/`, but not `EXTENDED.2019.1080p` or
            // `3D.2019`.
            End::Marker => {
                let has_lowercase = |text: &str| text.contains(char::is_lowercase);
                let is_tag = !has_article
                    && !has_lowercase(words)
                    && match first.property {
                        Property::Edition => has_lowercase(&self.input[self.name.clone()]),
                        _ => first.value == "3D",
                    };
                let is_bracketed = self.input[self.end..].starts_with('(');
                // `Night Ferry (2017)/Uncut.2017.mkv`, `Dark Harbor/Dubbed/Season 1/`
                let is_elsewhere = || match self.is_file {
                    true => folder_has_other_title(self.input, words, self.matches),
                    false => {
                        title_of_folders(&self.input[..self.name.start], self.matches).is_some()
                    }
                };
                // `Extras (2005)/Season 1/`
                let is_show =
                    is_bracketed && !self.is_file && has_season_below(self.input, self.name.end);
                let is_named = has_article || is_show;
                is_named || ((!is_tag || is_bracketed) && !is_elsewhere())
            }
            End::Tag => has_article || (is_word && first.property != Property::Language),
            // `The Dutch/`, but not `tv/` or `English/Dark Harbor/`.
            End::Name => has_article,
        }
    }
}
