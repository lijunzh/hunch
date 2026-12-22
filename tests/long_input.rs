//! Inputs longer than any real path are cut before parsing, so the cost of
//! one call is bounded.

use hunch::Pipeline;

const NAME: &str = "Paw.Patrol.S01E02.1080p.WEB-DL.x264-GRP.mkv";

#[test]
fn a_long_path_keeps_the_file_name_and_its_closest_folders() {
    let deep = format!("{}Paw Patrol/Season 1/02.mkv", "folder/".repeat(2000));
    let r = hunch::hunch(&deep);
    assert_eq!(r.title(), Some("Paw Patrol"));
    assert_eq!((r.season(), r.episode()), (Some(1), Some(2)));

    // Folders beyond the limit are not read.
    let far = format!("Season 7/{}clip.mkv", "folder/".repeat(2000));
    assert_eq!(hunch::hunch(&far).season(), None);
}

#[test]
fn a_file_name_beyond_the_limit_keeps_its_beginning() {
    for filler in [" a", " é", " 話"] {
        let name = format!("tv/Paw.Patrol.S01E02{}.S09E09.mkv", filler.repeat(5000));
        let r = hunch::hunch(&name);
        assert_eq!(r.title(), Some("Paw Patrol"), "{filler}");
        assert_eq!((r.season(), r.episode()), (Some(1), Some(2)), "{filler}");
        assert_eq!(r.all(hunch::Property::Season), ["1"], "{filler}");
    }
}

#[test]
fn the_limit_applies_to_siblings_and_batches() {
    let long = format!("{}{NAME}", "folder/".repeat(2000));
    let short = NAME.replace("E02", "E03");
    let pipeline = Pipeline::new();
    let alone = pipeline.run_with_context(&short, &[NAME]);
    let with_long = pipeline.run_with_context(&short, &[&long]);
    assert_eq!(alone.to_flat_map(), with_long.to_flat_map());

    let batch = pipeline.run_batch(&[long.as_str(), short.as_str()], None);
    assert_eq!(batch[0].episode(), Some(2));
    assert_eq!(batch[1].to_flat_map(), alone.to_flat_map());
}

#[test]
fn ordinary_long_names_are_read_in_full() {
    // 255 bytes is the longest name most file systems accept.
    let name = format!("{}.S01E02.mkv", "a".repeat(244));
    assert_eq!(name.len(), 255);
    assert_eq!(hunch::hunch(&name).episode(), Some(2));
}

/// A stray `}` once stopped the tokenizer from moving on.
#[test]
fn stray_brackets_do_not_hang() {
    let brackets = ["[", "]", "(", ")", "{", "}"];
    for first in brackets {
        for second in brackets {
            for name in [
                format!("Night Ferry (2017) {first}{second}.mkv"),
                format!("{first}Night{second} Ferry 2017.mkv"),
            ] {
                assert_eq!(hunch::hunch(&name).year(), Some(2017), "{name}");
            }
        }
    }
}
