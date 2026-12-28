//! Rules that settle what the tags mean together.
//!
//! [`drop_places`] runs before [`divide`](super::divide) tells the tags from the words of the
//! title, and [`apply`] behind it, in the order in which it has the rules.

use std::ops::Range;
use std::sync::LazyLock;

use crate::matcher::span::{MatchSpan, Property};
use crate::pipeline::clues::zone_rules::{
    after_groups, complete_seasons, filename_episode_beats_directory,
};
use crate::tokenizer::TokenStream;

/// Run the rules of Pass 1.
pub fn apply(input: &str, token_stream: &TokenStream, matches: &mut Vec<MatchSpan>) {
    use Property::*;
    let fn_start = crate::filename_start(input);

    complete_seasons(input, token_stream, matches);
    filename_episode_beats_directory(fn_start, token_stream, matches);

    // `VR.180` names a field of view, and not season 1, episode 80.
    let is_view = |m: &MatchSpan| m.property == Other && m.value == "Virtual Reality";
    drop_inside(matches, &[Season, Episode], is_view);

    // The "DL" in `WEB-DL` is not "dual language".
    let is_technical = |m: &MatchSpan| {
        matches!(
            m.property,
            Source | VideoCodec | AudioCodec | ScreenSize | StreamingService
        )
    };
    drop_inside(matches, &[Language], is_technical);

    // `tv/Show.WEB-DL.mkv`: the folder's source gives way to the file's (#212). One
    // that agrees stays, so that no part of it can become a release group.
    let sources = |matches: &[MatchSpan], from: usize| -> Vec<String> {
        let sources = matches.iter().filter(|m| m.property == Source);
        let own = sources.filter(|m| m.start >= from);
        own.map(|m| m.value.to_string()).collect()
    };
    let own = sources(matches, fn_start);
    matches.retain(|m| {
        let is_of_folder = m.property == Source && m.start < fn_start;
        !is_of_folder || own.is_empty() || own.contains(&m.value.to_string())
    });

    // A Blu-ray beside UHD, 4K or 2160p is an "Ultra HD Blu-ray", which says it all.
    let has_uhd = matches.iter().any(|m| {
        let is_uhd = (m.property == Other && m.value == "Ultra HD")
            || (m.property == ScreenSize && m.value == "2160p");
        is_uhd && m.start >= fn_start
    });
    for m in matches.iter_mut() {
        // In the folder too, which says the same as the file.
        if has_uhd && m.property == Source && m.value == "Blu-ray" {
            m.value = "Ultra HD Blu-ray".into();
        }
    }
    if sources(matches, 0).iter().any(|s| s.contains("Ultra HD")) {
        matches.retain(|m| m.property != Other || m.value != "Ultra HD");
    }

    // `tc` is Traditional Chinese and hardly ever telecine.
    let is_subtitle = |m: &MatchSpan| m.property == SubtitleLanguage;
    if matches.iter().any(is_subtitle) {
        matches.retain(|m| m.property != Source || m.value != "Telecine");
    }
    // The `fr` of `www.site.fr` is no language, and the `es` of `www.site.es` no `ES`.
    let is_address = |m: &&MatchSpan| {
        let start = input[m.start..m.end].get(..4);
        m.property == Website && start.is_some_and(|start| start.eq_ignore_ascii_case("www."))
    };
    let addresses = matches.iter().filter(is_address);
    let endings: Vec<usize> = addresses.map(|m| m.end).collect();
    matches.retain(|m| {
        let is_tag = matches!(m.property, Language | SubtitleLanguage | AudioProfile);
        let is_ending = endings.contains(&m.end) && m.end - m.start <= 3;
        !(is_tag && is_ending && input[..m.start].ends_with('.'))
    });

    // The "GB" in `5.1 GB` is no country, and its "5.1" no channels. In `2016 GB` they are
    // a year and a country.
    let is_year = |m: &&MatchSpan| m.property == Year;
    let years: Vec<usize> = matches.iter().filter(is_year).map(|m| m.start).collect();
    let is_size = |m: &MatchSpan| m.property == Size && !years.contains(&m.start);
    drop_inside(matches, &[Country, AudioChannels], is_size);

    // The "FR" in `FR Sub` is no audio language.
    drop_inside(matches, &[Language], is_subtitle);

    // `HDTV` says more than `TV`.
    let all = sources(matches, 0);
    let is_general = |value: &str| {
        let special: &[&str] = match value {
            "TV" => &["HDTV", "Ultra HDTV", "Digital TV"],
            "HD" => &["HD-DVD", "HD Camera"],
            _ => &[],
        };
        special.iter().any(|s| all.iter().any(|source| source == s))
    };
    matches.retain(|m| m.property != Source || !is_general(&m.value));

    // Now that `TC` is settled.
    drop_inside(matches, &[SubtitleLanguage], is_technical);
}

/// Drop the matches of some properties that lie inside another match.
fn drop_inside(
    matches: &mut Vec<MatchSpan>,
    properties: &[Property],
    is_outer: impl Fn(&MatchSpan) -> bool,
) {
    let outer = matches.iter().filter(|m| is_outer(m));
    let outer: Vec<_> = outer.map(|m| (m.start, m.end)).collect();
    matches.retain(|m| {
        let is_inside = |&(start, end): &(usize, usize)| start <= m.start && m.end <= end;
        !properties.contains(&m.property) || !outer.iter().any(is_inside)
    });
}

/// Drop what says where a file is kept or comes from, before the title is read.
pub fn drop_places(input: &str, matches: &mut Vec<MatchSpan>) {
    let fn_start = crate::filename_start(input);
    storage_folders(input, fn_start, matches);
    tv_is_not_a_source(input, fn_start, matches);
}

/// `tv/` and `complete/` say what is kept there and nothing about the file.
fn storage_folders(input: &str, fn_start: usize, matches: &mut Vec<MatchSpan>) {
    use Property::*;
    let is_of_release =
        |m: &&MatchSpan| matches!(m.property, Season | Episode | VideoCodec | AudioCodec);
    let releases: Vec<usize> = matches
        .iter()
        .filter(is_of_release)
        .map(|m| m.start)
        .collect();
    matches.retain(|m| {
        if m.end > fn_start {
            return true;
        }
        let start = input[..m.start].rfind(['/', '\\']).map_or(0, |at| at + 1);
        let end = input[m.end..]
            .find(['/', '\\'])
            .map_or(fn_start, |at| m.end + at);
        let is_whole = start == m.start && end == m.end;
        let is_tv = m.property == Source && input[m.start..m.end].eq_ignore_ascii_case("tv");
        // `Show.S01.TV.XviD-GRP/`, but not `4K TV Shows/`
        let is_release = releases.iter().any(|at| (start..end).contains(at));
        !(is_tv && !is_release || is_whole && m.value == "Complete")
    });
}

/// `[Group] Night Ferry (TV) - 05` says that this is the show and not the film, and
/// `site.tv` where it is from. How a file was recorded stands behind the title, among
/// other tags.
fn tv_is_not_a_source(input: &str, fn_start: usize, matches: &mut Vec<MatchSpan>) {
    use Property::*;
    let is_marker = |m: &&MatchSpan| matches!(m.property, Year | Season | Episode | Date);
    let own = matches.iter().filter(|m| m.start >= fn_start);
    let marker = own.filter(is_marker).map(|m| m.start).min();
    let is_show = |m: &MatchSpan| {
        input[..m.start].ends_with('(')
            && input[m.end..].starts_with(')')
            && (m.end <= fn_start || marker.is_some_and(|marker| m.start < marker))
    };
    let sites = matches.iter().filter(|m| m.property == Website);
    let site_ends: Vec<usize> = sites.map(|m| m.end).collect();
    let group = after_groups(input, fn_start);
    let is_site = |m: &MatchSpan| m.start < group || site_ends.contains(&m.end);
    matches.retain(|m| {
        let is_tv = m.property == Source && input[m.start..m.end].eq_ignore_ascii_case("tv");
        !is_tv || !(is_show(m) || (m.end > fn_start && is_site(m)))
    });
}

/// The dash that sets off words behind a year. Brackets may stand between them:
/// `Film (2017) {imdb-tt1234567} - Words`.
pub(super) fn dash_behind(input: &str, year_end: usize) -> Option<Range<usize>> {
    static DASH: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(
            r"^[)\]]?(?:[\s._]*[\[({][^\[\](){}/\\]*[\])}])*(?P<dash>[\s._][-–—][\s._])",
        )
        .expect("DASH regex is valid")
    });
    let dash = DASH.captures(input.get(year_end..)?)?.name("dash")?;
    Some(year_end + dash.start()..year_end + dash.end())
}
