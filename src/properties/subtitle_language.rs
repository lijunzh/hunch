//! Subtitle language detection — algorithmic patterns only.
//!
//! Simple vocabulary-based markers are handled by `src/rules/subtitle_language.toml`.
//! This module handles patterns that require algorithmic/positional logic:
//! - File extensions: movie.eng.srt
//! - SUBFORCED with optional language prefix
//! - LANG SUBS: "English Subs", "German.Subbed" (full language names)
//! - Sub.French / ST(Fr-Eng) (multi-language bracket parsing)
//! - Legendado/Subtitulado (regional conventions)

use regex::Regex;

use crate::matcher::regex_utils::{BoundarySpec, CharClass, check_boundary};
use crate::matcher::span::{MatchSpan, Property};
use crate::matcher::word_lists::{self, Words};
use serde::Deserialize;
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::LazyLock;

static ALPHA_BOUNDARY: BoundarySpec = BoundarySpec {
    left: Some(CharClass::Alpha),
    right: Some(CharClass::Alpha),
};

/// Subtitle file with language code: movie.eng.srt, movie.fr.sub, movie.scjp.ass.
/// A region may follow the language: `pt-BR`, `zh-Hans`, `es-419`. Flags such as
/// `forced` are gone by now, see [`without_flags`].
static SUB_LANG_EXT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\.(?P<all>(?P<lang>[a-z]{2,4})(?P<region>-(?:[a-z]{2}|hans|hant|latn|cyrl|419))?)\.(srt|sub|ass|ssa|idx|smi|vtt|sup)$").unwrap()
});

/// SubForced / SUBFORCED
static SUB_FORCED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:(?P<lang>FRENCH|ENGLISH|SPANISH|GERMAN|ITALIAN)\s+)?SUBFORCED").unwrap()
});

/// LANG SubForced pattern (reversed order)
static LANG_SUBFORCED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)SUBFORCED\s+(?P<lang>FRENCH|ENGLISH|SPANISH|GERMAN|ITALIAN)").unwrap()
});

/// Explicit: Sub.French, sub FR, ST(Fr-Eng), Sub_ITA, Sub (Rus Eng)
static SUB_LANG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"(?i)(?:(?:sub(?:s|bed|titled|titles)?|Soft[-. ]?sub)[-. _]?[({\[]?|ST[-. _({\[])(?P<langs>[a-z]{2,}(?:[-. _+,]+[a-z]{2,})*)"
    ).unwrap()
});

/// LANG SUBS: ENG SUBS, SPANISH SUBBED, German.Subbed, FR Sub
static LANG_SUBS: LazyLock<Regex> = LazyLock::new(|| {
    let words = LANGUAGES.names.keys();
    let words = words.filter(|word| !LANGUAGES.not_before_subs.has(word));
    let words: Vec<String> = words.map(|word| regex::escape(word)).collect();
    Regex::new(&format!(
        r"(?i)(?P<lang>{})[-. ]+(?:(?:Soft|Custom|Hard|Forced)[-. ])*(?:sub(?:s|bed|titled|titles)?)",
        words.join("|")
    ))
    .expect("LANG_SUBS regex is valid")
});

/// Paired Chinese subtitle tags, including bilingual tracks such as `[CHS_JPN&CHT_JPN]`.
static PAIRED_SUBS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i-u)\[(CH[ST])(?:_JPN)?[&+_](CH[ST])(?:_JPN)?\]")
        .expect("valid paired subtitle pattern")
});

/// Legendado/Legendas
static LEGENDADO: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:Legenda(?:do|s|))(?:\.(?P<lang>PT(?:-BR)?|EN|ES|FR))?").unwrap()
});

/// Subtitulado
static SUBTITULADO: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)Subtitulado(?:\s+(?P<lang>Espa[\u{f1}n]ol|Spanish|PT|EN|FR))?").unwrap()
});

/// The lists in `src/words/languages.toml`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Languages {
    names: BTreeMap<String, String>,
    only_in_brackets: BTreeMap<String, String>,
    not_in_brackets: Words,
    not_before_subs: Words,
}

static LANGUAGES: LazyLock<Languages> =
    LazyLock::new(|| word_lists::load(include_str!("../words/languages.toml")));

/// The English name of a language, as in `language`, from its ISO 639 code or
/// a word for it.
pub(crate) fn language_name(code: &str) -> Option<&'static str> {
    LANGUAGES
        .names
        .get(&code.to_lowercase())
        .map(String::as_str)
}

/// The same for a code in brackets: `[ENG+RU]`.
pub(crate) fn language_in_brackets(code: &str) -> Option<&'static str> {
    let code = code.to_lowercase();
    if LANGUAGES.not_in_brackets.has(&code) {
        return None;
    }
    let only = LANGUAGES.only_in_brackets.get(&code);
    only.or_else(|| LANGUAGES.names.get(&code))
        .map(String::as_str)
}

/// Split multi-language strings like "Fr-Eng" or "ita.eng" into parts.
fn split_languages(s: &str) -> Vec<&str> {
    s.split(|c: char| "-.,+_)(&] ".contains(c))
        .filter(|s| !s.is_empty())
        .collect()
}

/// What media servers read next to the language of a subtitle file.
const FLAGS: &[&str] = &["forced", "foreign", "default", "sdh", "cc"];

/// The name of a subtitle file without its flags, and what those flags say:
/// `Film.en.forced.srt` → `Film.en.srt`, `Forced Subtitles`.
///
/// They describe the subtitles and would only be mistaken for something else:
/// a release group, an episode's title, or for `cc` the Criterion edition.
/// `hi` is a flag next to a language (hearing impaired), else it is Hindi.
pub(crate) fn without_flags(input: &str) -> (Cow<'_, str>, Vec<&'static str>) {
    let is_subtitle = |ext: &str| {
        let ext = ext.to_lowercase();
        matches!(
            ext.as_str(),
            "srt" | "sub" | "ass" | "ssa" | "idx" | "smi" | "vtt" | "sup"
        )
    };
    let Some((stem, ext)) = input.rsplit_once('.').filter(|(_, ext)| is_subtitle(ext)) else {
        return (Cow::Borrowed(input), Vec::new());
    };
    let is_flag = |tag: &str| FLAGS.contains(&tag.to_lowercase().as_str());
    let is_language = |tag: &str| {
        let code = tag.split('-').next().unwrap_or(tag);
        (2..=3).contains(&code.len()) && language_name(code).is_some()
    };

    let filename_start = crate::filename_start(stem);
    let mut rest = stem;
    let mut tags = Vec::new();
    while let Some((before, tag)) = rest.rsplit_once('.')
        && !before.is_empty()
        && !before.ends_with(['/', '\\'])
        && (is_flag(tag) || is_language(tag))
    {
        tags.push((tag, before.len() + 1 >= filename_start));
        rest = before;
    }
    let is_hearing_impaired = |tag: &str| {
        tag.eq_ignore_ascii_case("hi") && tags.iter().any(|(t, _)| *t != tag && is_language(t))
    };
    let mut flags = Vec::new();
    let kept: Vec<&str> = tags
        .iter()
        .rev()
        .filter_map(|&(tag, in_filename)| {
            let removed = is_flag(tag) || is_hearing_impaired(tag);
            // A language-like tag can reach into a folder's name. Keep the existing
            // stripping, but only report flags that belong to the subtitle file.
            if removed && in_filename {
                match tag.to_ascii_lowercase().as_str() {
                    "forced" | "foreign" => flags.push("Forced Subtitles"),
                    "sdh" | "cc" => flags.push("Hearing Impaired"),
                    "hi" if tags
                        .iter()
                        .any(|(t, in_filename)| *in_filename && *t != tag && is_language(t)) =>
                    {
                        flags.push("Hearing Impaired")
                    }
                    _ => {} // `default` is not reported.
                }
            }
            (!removed).then_some(tag)
        })
        .collect();
    if kept.len() == tags.len() {
        return (Cow::Borrowed(input), flags);
    }
    let parts = std::iter::once(rest)
        .chain(kept)
        .chain(std::iter::once(ext));
    (Cow::Owned(parts.collect::<Vec<_>>().join(".")), flags)
}

/// Where a name ends in a language and flags, as a subtitle does without its
/// extension: `Film (2017).en.forced`. In small letters, so not `YTS.LT`.
pub(crate) fn language_ending(name: &str) -> Option<usize> {
    let mut rest = name;
    while let Some((before, tag)) = rest.rsplit_once('.') {
        rest = before;
        if FLAGS.contains(&tag) {
            continue;
        }
        let (code, region) = tag.split_once('-').unwrap_or((tag, "US"));
        // Not `en-GRP`.
        let is_region = region.len() == 2 || matches!(region, "Hans" | "Hant" | "419");
        let is_language = is_region
            && (2..=3).contains(&code.len())
            && code.bytes().all(|b| b.is_ascii_lowercase())
            && language_name(code).is_some();
        return is_language.then_some(before.len());
    }
    None
}

/// Whether a lowercase `cc` span is closed captions rather than the Criterion
/// Collection edition: behind a dot and followed only by subtitle flags or
/// lowercase language codes (e.g. `.cc.en`, `.HI.cc.en`, `-GRP.cc`), or alone
/// in brackets at the end of the stem (`[cc].mkv`).
pub(crate) fn is_closed_captions(input: &str, start: usize, end: usize) -> bool {
    if input.get(start..end) != Some("cc") {
        return false;
    }
    let fn_start = crate::filename_start(input);
    if start < fn_start {
        return false;
    }
    let (stem, _) = crate::tokenizer::split_extension(&input[fn_start..]);
    let rel_start = start - fn_start;
    let rel_end = end - fn_start;
    if rel_end > stem.len() {
        return false;
    }
    let before = &stem[..rel_start];
    let after = &stem[rel_end..];
    if before.ends_with('[') && after == "]" {
        return true;
    }
    if before.ends_with('.') {
        let Some(rest) = after.strip_prefix('.') else {
            return after.is_empty();
        };
        if rest.is_empty() {
            return false;
        }
        return rest.split('.').all(|tag| {
            FLAGS.contains(&tag) || {
                let (code, region) = tag.split_once('-').unwrap_or((tag, "US"));
                (region.len() == 2 || matches!(region, "Hans" | "Hant" | "419"))
                    && (2..=3).contains(&code.len())
                    && code.bytes().all(|b| b.is_ascii_lowercase())
                    && language_name(code).is_some()
            }
        });
    }
    false
}

/// Scan for subtitle language markers (e.g., `SRT`, `VOSTFR`, `EngSub`) and return matches.
pub fn find_matches(input: &str) -> Vec<MatchSpan> {
    let bytes = input.as_bytes();
    let b = &ALPHA_BOUNDARY;
    let mut matches = Vec::new();

    // 1. Subtitle file extension: movie.eng.srt
    if let Some(cap) = SUB_LANG_EXT.captures(input)
        && let (Some(lang), Some(all)) = (cap.name("lang"), cap.name("all"))
        && let Some(normalized) = cap
            .name("region")
            .and_then(|region| language_name(&input[lang.start()..region.end()]))
            .or_else(|| language_name(lang.as_str()))
    {
        matches.push(
            MatchSpan::new(
                all.start(),
                all.end(),
                Property::SubtitleLanguage,
                normalized,
            )
            .with_priority(crate::priority::KEYWORD),
        );
    }

    // 2. SUBFORCED with language
    if let Some(cap) = SUB_FORCED.captures(input) {
        let full = cap.get(0).unwrap();
        if check_boundary(bytes, full.start(), full.end(), b)
            && let Some(lang) = cap.name("lang").and_then(|l| language_name(l.as_str()))
        {
            matches.push(
                MatchSpan::new(full.start(), full.end(), Property::SubtitleLanguage, lang)
                    .with_priority(crate::priority::KEYWORD),
            );
        }
    }
    if let Some(cap) = LANG_SUBFORCED.captures(input) {
        let full = cap.get(0).unwrap();
        if check_boundary(bytes, full.start(), full.end(), b)
            && let Some(lang) = cap.name("lang").and_then(|l| language_name(l.as_str()))
            && !matches.iter().any(|m| {
                m.overlaps(&MatchSpan::new(
                    full.start(),
                    full.end(),
                    Property::SubtitleLanguage,
                    "",
                ))
            })
        {
            matches.push(
                MatchSpan::new(full.start(), full.end(), Property::SubtitleLanguage, lang)
                    .with_priority(crate::priority::KEYWORD),
            );
        }
    }

    // 3. LANG SUBS: English Subs, German.Subbed, SPANISH SUBBED
    if let Some(cap) = LANG_SUBS.captures(input)
        && let Some(lang) = cap.name("lang").and_then(|l| language_name(l.as_str()))
    {
        let full = cap.get(0).unwrap();
        if check_boundary(bytes, full.start(), full.end(), b) {
            matches.push(
                MatchSpan::new(full.start(), full.end(), Property::SubtitleLanguage, lang)
                    .with_priority(crate::priority::KEYWORD),
            );
        }
    }

    // 4. Sub.French, Sub_ITA, ST(Fr-Eng)
    if let Some(cap) = SUB_LANG.captures(input)
        && let Some(langs) = cap.name("langs")
    {
        let full = cap.get(0).unwrap();
        // `E-Subs [Hindi]` are English subtitles, and the bracket has the audio.
        let is_english = input[..full.start()]
            .strip_suffix(['-'])
            .and_then(|before| before.strip_suffix(['e', 'E']))
            .is_some_and(|before| !before.ends_with(char::is_alphanumeric));
        if !is_english
            && check_boundary(bytes, full.start(), full.end(), b)
            && !matches.iter().any(|m| {
                m.overlaps(&MatchSpan::new(
                    full.start(),
                    full.end(),
                    Property::SubtitleLanguage,
                    "",
                ))
            })
        {
            // The languages follow at once: not the "Hi" in `SUBBED.BluRay.Hi10P`.
            for normalized in split_languages(langs.as_str())
                .into_iter()
                .map_while(language_name)
            {
                matches.push(
                    MatchSpan::new(
                        full.start(),
                        full.end(),
                        Property::SubtitleLanguage,
                        normalized,
                    )
                    .with_priority(crate::priority::VOCABULARY),
                );
            }
        }
    }

    // 5. Legendado/Legendas with optional language
    if matches.is_empty()
        && let Some(cap) = LEGENDADO.captures(input)
    {
        let full = cap.get(0).unwrap();
        if check_boundary(bytes, full.start(), full.end(), b) {
            let lang = cap
                .name("lang")
                .and_then(|l| language_name(l.as_str()))
                .unwrap_or("und");
            matches.push(
                MatchSpan::new(full.start(), full.end(), Property::SubtitleLanguage, lang)
                    .with_priority(crate::priority::DEFAULT),
            );
        }
    }

    // 6. Subtitulado with optional language
    if matches.is_empty()
        && let Some(cap) = SUBTITULADO.captures(input)
    {
        let full = cap.get(0).unwrap();
        if check_boundary(bytes, full.start(), full.end(), b) {
            let lang = cap
                .name("lang")
                .and_then(|l| language_name(l.as_str()))
                .unwrap_or("und");
            matches.push(
                MatchSpan::new(full.start(), full.end(), Property::SubtitleLanguage, lang)
                    .with_priority(crate::priority::DEFAULT),
            );
        }
    }

    let base = crate::filename_start(input);
    for pair in PAIRED_SUBS.captures_iter(&input[base..]) {
        for code in pair.iter().skip(1).flatten() {
            if let Some(lang) = language_name(code.as_str()) {
                matches.push(
                    MatchSpan::new(
                        base + code.start(),
                        base + code.end(),
                        Property::SubtitleLanguage,
                        lang,
                    )
                    .with_priority(crate::priority::PATTERN),
                );
            }
        }
    }

    matches
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One language has one name, whichever rule finds it.
    #[test]
    fn every_value_is_a_name() {
        let rules: toml::Table =
            toml::from_str(include_str!("../rules/subtitle_language.toml")).unwrap();
        let exact = rules["exact"].as_table().unwrap().values();
        let patterns = rules["patterns"].as_array().unwrap().iter();
        for value in exact.chain(patterns.map(|p| &p["value"])) {
            let value = value.as_str().unwrap();
            if value != "{1}" {
                assert_eq!(language_name(value), Some(value));
            }
        }
    }

    /// Words are looked up in small letters, and the exceptions are words of the list.
    #[test]
    fn every_word_for_a_language_can_count() {
        let names = LANGUAGES
            .names
            .keys()
            .chain(LANGUAGES.only_in_brackets.keys());
        for word in names {
            assert_eq!(*word, word.to_lowercase());
        }
        let exceptions = [&LANGUAGES.not_in_brackets, &LANGUAGES.not_before_subs];
        for word in exceptions.into_iter().flat_map(Words::iter) {
            assert!(LANGUAGES.names.contains_key(word), "{word}");
        }
        for word in LANGUAGES.only_in_brackets.keys() {
            assert!(!LANGUAGES.names.contains_key(word), "{word}");
        }
    }

    #[test]
    fn brackets_have_exceptions() {
        assert_eq!(language_in_brackets("JP"), Some("Japanese"));
        assert_eq!(language_name("JP"), None);
        // `[ID-anon]` is a release group.
        assert_eq!(language_in_brackets("ID"), None);
        assert_eq!(language_name("ID"), Some("Indonesian"));
    }

    #[test]
    fn test_srt_extension() {
        let m = find_matches("movie.eng.srt");
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].value, "English");
    }

    #[test]
    fn test_vostfr() {
        // VOSTFR handled by TOML now; test through pipeline
        use crate::hunch;
        let r = hunch("One.Piece.E576.VOSTFR.720p.mkv");
        assert!(
            r.all(Property::SubtitleLanguage)
                .iter()
                .any(|v| v == &"French")
        );
    }

    #[test]
    fn test_eng_subs() {
        let m = find_matches("Movie [ENG SUBS].mkv");
        assert!(m.iter().any(|x| x.value == "English"));
    }

    #[test]
    fn test_hebsubs() {
        // HebSubs handled by TOML now; test through pipeline
        use crate::hunch;
        let r = hunch("Show.S01E01.HDTV.HebSubs.mkv");
        assert!(
            r.all(Property::SubtitleLanguage)
                .iter()
                .any(|v| v.to_lowercase().contains("he"))
        );
    }

    #[test]
    fn test_swesub() {
        // SWESUB handled by TOML now; test through pipeline
        use crate::hunch;
        let r = hunch("Show.S06E16.HC.SWESUB.HDTV.x264");
        assert!(
            r.all(Property::SubtitleLanguage)
                .iter()
                .any(|v| v.to_lowercase().contains("sw"))
        );
    }
}
