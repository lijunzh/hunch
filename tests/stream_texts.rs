//! Texts that streaming add-ons show for a stream. An app that gets no file
//! name reads them line by line. The layouts are real, the titles are made up.
//!
//! Each test lists every resolution, source, codec and audio language that hunch
//! may give on any line, so an extra one fails, too. Other properties aren't
//! checked. Lines with flags are left out: hunch reads no language from them,
//! and these tests don't say whether it should.

use hunch::{Property, hunch};

/// What all lines together say, in the order it is read and each value once.
fn read(text: &str, property: Property) -> Vec<String> {
    let mut values = Vec::new();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        for value in hunch(line).all(property) {
            if !values.iter().any(|v| v == value) {
                values.push(value.to_string());
            }
        }
    }
    values
}

#[track_caller]
fn check(text: &str, size: &[&str], source: &[&str], codec: &[&str], languages: &[&str]) {
    assert_eq!(read(text, Property::ScreenSize), size, "size of {text}");
    assert_eq!(read(text, Property::Source), source, "source of {text}");
    assert_eq!(read(text, Property::VideoCodec), codec, "codec of {text}");
    let found = read(text, Property::Language);
    assert_eq!(found, languages, "languages of {text}");
}

fn is_remux(text: &str) -> bool {
    read(text, Property::Other).iter().any(|v| v == "Remux")
}

#[test]
fn torrentio() {
    let text = "Torrentio\n4k DV\n\
        Night.Ferry.2016.UHD.BluRay.2160p.TrueHD.Atmos.7.1.DV.HEVC.HYBRiD.REMUX-GRP\n\
        👤 47 💾 40.33 GB ⚙️ TorrentGalaxy";
    check(text, &["2160p"], &["Ultra HD Blu-ray"], &["H.265"], &[]);
    assert!(is_remux(text));

    let text = "[RD+] Torrentio\n1080p\nNight Ferry 2024 1080p WEBRip\n👤 100 💾 1.55 GB ⚙️ YTS";
    check(text, &["1080p"], &["Web"], &[], &[]);
    assert!(!is_remux(text));

    let text = "Torrentio\nDVDRip\nNight Ferry 2018 DVDRip x264 ESub [MW]\n\
        👤 5 💾 864.57 MB ⚙️ ThePirateBay";
    check(text, &[], &["DVD"], &["H.264"], &[]);
}

#[test]
fn torrentio_with_a_pack_and_its_file() {
    let text = "Torrentio\n4k HDR\n\
        Harbor Lights S01 MULTi VFI 2160p 10bit 4KLight HDR BluRay DDP 7.1 x265-GRP\n\
        Harbor Lights S01E01 MULTi VFI 2160p 10bit 4KLight HDR BluRay DDP 7.1 x265-GRP.mkv\n\
        👤 14 💾 4.78 GB ⚙️ Torrent9\nMulti Audio";
    let source = ["Ultra HD Blu-ray"];
    check(text, &["2160p"], &source, &["H.265"], &["mul", "French"]);
}

#[test]
fn torrentio_with_a_russian_title() {
    let text = "Torrentio\n1080p\n\
        Ночной паром: Часть вторая / Night Ferry: Part Two (2024) BDRip 1080p | 60 fps | D\n\
        👤 7 💾 14.17 GB ⚙️ Rutor";
    check(text, &["1080p"], &["Blu-ray"], &[], &[]);
}

#[test]
fn comet() {
    let text = "[TORRENT🧲] Comet 2160p\n\
        📄 Night.Ferry.2024.2160p.UHD.Bluray.REMUX.DV.HDR10.HEVC.TrueHD.Atmos.7.1-GRP.mkv\n\
        📹 hevc • DV • HDR • 10bit | 🔊 Atmos • TrueHD • 7.1\n\
        ⭐ BluRay REMUX | 🏷️ GRP\n💾 63.8 GB 🔎 StremThru";
    let sources = ["Ultra HD Blu-ray", "Blu-ray"];
    check(text, &["2160p"], &sources, &["H.265"], &[]);
    assert!(is_remux(text));

    let text = "🕵️ [TB⚡] Comet 1080p\n📁 Night Ferry (2026)\n🎥 WEB-DL 🎞️ HEVC \n🔊 5.1\n\
        📦 4.37 GB 🔍 DMM";
    check(text, &["1080p"], &["Web"], &["H.265"], &[]);
}

#[test]
fn mediafusion() {
    let text = "MediaFusion 🧲  ⏳ 2160p\n🎨 DV|HDR 📺 BluRay REMUX 🎞️ hevc 🎵 Atmos \n\
        📦 85.37 GB 👤 11\n🌐 Czech + English + Japanese\n🔗 dmm_hashlist";
    let languages = ["Czech", "English", "Japanese"];
    check(text, &["2160p"], &["Blu-ray"], &["H.265"], &languages);
    assert!(is_remux(text));

    let text = "MediaFusion | ElfHosted 🧲 RD ⚡️ 720P\n📺 WEB-DL 🎞️ avc \n📦 983.4 MB\n\
        🌐 English + Hindi\n🔗 TheRARBG";
    check(text, &["720p"], &["Web"], &["H.264"], &["English", "Hindi"]);
}

#[test]
fn peerflix() {
    let text = "Peerflix 🇪🇸 4K\n\
        Paso nocturno [4K UHD 2160p HEVC X265][DTS 5.1 Castellano DTS 5.1-Ingles+Subs][ES-EN]\n  \
        👤 1 💾 20.38 GB 🌐 Peerflix";
    check(text, &["2160p"], &[], &["H.265"], &["Spanish", "English"]);
}

#[test]
fn a_layout_set_by_the_user() {
    let text = "1080p 🎥 WEB-DL📊 10.5 Mbps[TB] ⚡⚙️ StremThru|Knaben";
    check(text, &["1080p"], &["Web"], &[], &[]);

    let text = "4K HDR 🎥 WEB-DL📊 25.8 Mbps[TB] ⚡⚙️ Torrentio|Cinecalidad";
    check(text, &["2160p"], &["Web"], &[], &[]);
}

#[test]
fn a_message_instead_of_a_stream() {
    let text = "Jackettio | ElfHosted\nℹ Kindly configure this addon to access streams.";
    check(text, &[], &[], &[], &[]);
}
