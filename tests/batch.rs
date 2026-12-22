//! `Pipeline::run_batch` must give exactly what parsing each file with the
//! others as siblings gives; it only avoids the repeated work.

use hunch::Pipeline;

/// Directories that exercise every cross-file signal: shared titles, years
/// in titles, sequential and decomposed episode numbers, CJK names,
/// duplicates, paths and unrelated files.
const DIRECTORIES: &[&[&str]] = &[
    &[],
    &["Movie.2024.1080p.mkv"],
    &["Show.S01E01.720p.mkv", "Show.S01E02.720p.mkv"],
    &["Show.S01E01.mkv", "Show.S01E01.mkv", "Show.S01E02.mkv"],
    &[
        "Show.501.720p.mkv",
        "Show.502.720p.mkv",
        "Show.503.720p.mkv",
    ],
    &[
        "2001.A.Space.Odyssey.1080p.mkv",
        "2001.A.Space.Odyssey.720p.mkv",
    ],
    &["Movie.2023.1080p.mkv", "Movie.2024.1080p.mkv"],
    &[
        "Alien.1979.mkv",
        "Zulu.1964.mkv",
        "Heat.1995.BluRay.x264-GRP.mkv",
    ],
    &[
        "[Group] 十二国記 第01話 「月の影」.mkv",
        "[Group] 十二国記 第02話 「影の海」.mkv",
        "[Group] 十二国記 第03話.mkv",
    ],
    &[
        "tv/Paw Patrol/Season 1/S01E10 - Pups Save Ryder's Robot.mkv",
        "tv/Paw Patrol/Season 1/S01E11 - Pups and the Ghost Pirate.mkv",
        "tv/Paw Patrol/Season 1/Special.720p.mkv",
    ],
    &[
        "Show/SP/01.mkv",
        "Show/SP/02.mkv",
        "Show/SP/NCOP.mkv",
        "Show/SP/.mkv",
    ],
];

#[test]
fn run_batch_matches_parsing_each_file_with_its_siblings() {
    let pipeline = Pipeline::new();
    for files in DIRECTORIES {
        for fallback in [None, Some("Paw Patrol")] {
            let batch = pipeline.run_batch(files, fallback);
            assert_eq!(batch.len(), files.len());
            for (i, (file, result)) in files.iter().zip(&batch).enumerate() {
                let siblings: Vec<&str> = files
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| *j != i)
                    .map(|(_, f)| *f)
                    .collect();
                let single = pipeline.run_with_context_and_fallback(file, &siblings, fallback);
                assert_eq!(result.to_flat_map(), single.to_flat_map(), "{file}");
                assert_eq!(result.confidence(), single.confidence(), "{file}");
            }
        }
    }
}
