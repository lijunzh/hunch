//! Hunch CLI — parse media filenames from the command line.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

use clap::error::ErrorKind;
use clap::{CommandFactory, Parser};
use hunch::{Confidence, HunchResult, MediaType, Pipeline};

/// Media file extensions recognized for batch/context scanning.
///
/// Includes both video containers and external-subtitle formats. The pipeline
/// classifies each container correctly via `rules/container.toml`, so subtitle
/// files share the same code path as videos — they just yield different
/// `container` / `mimetype` properties. (#244)
const MEDIA_EXTENSIONS: &[&str] = &[
    // Video containers
    "mkv", "mp4", "avi", "wmv", "flv", "ts", "m4v", "webm", "ogv", "mov", "mpg", "mpeg", "m2ts",
    "iso", "img", "rmvb", "rm", "ogm", "mts", "vob", "divx", "3gp", "3g2", "asf", "mk3d",
    // External subtitle formats (most common in anime workflows)
    "srt", "ass", "ssa", "sub", "idx", "vtt", "sup", "smi",
];

/// Extensions of sound files.
///
/// The ending of a file on disk is real, unlike the one of a release's name such
/// as `Night.Ferry.2017.x264.AAC`. So a sound file is read by itself here: it says
/// nothing about the videos beside it.
const SOUND_EXTENSIONS: &[&str] = &[
    "aac", "aif", "aiff", "ape", "dff", "dsf", "flac", "m4a", "m4b", "mp3", "oga", "ogg", "opus",
    "wav", "wma", "wv",
];

#[derive(Parser)]
#[command(
    name = "hunch",
    about = "Reads the file name of a movie, TV episode or anime and returns what it says as data: title, year, season, episode, codec and more than 50 properties in all",
    after_help = "EXAMPLES:
  Parse a single file:
    hunch 'Show.S01E03.720p.BluRay.x264-GROUP.mkv'

  Parse with sibling context (improves title detection):
    hunch 'S01E03.mkv' --context /path/to/show/

  Parse many names, one per line, from a file or another program:
    hunch -j - < names.txt

  Parse a playlist from YouTube, one folder for each show:
    hunch --batch /path/to/playlist/ -j

  Batch-parse a single directory:
    hunch --batch /path/to/show/ -j

  Batch-parse an entire media library (RECOMMENDED):
    hunch --batch /path/to/tv/ -r -j

    The -r flag recurses into subdirectories and preserves the full
    relative path (e.g. tv/Anime/Show/Extra/file.mkv). This gives
    the parser critical context from directory names like 'tv/',
    'Anime/', 'Season 1/' for accurate type detection.

    Without -r, files in deep subdirectories lose their path context
    and bonus content may be misclassified as movies.

  Read songs by their folders (Artist/Album/03 - Song.flac):
    hunch --batch /path/to/music/ -r -j"
)]
#[command(version)]
struct Cli {
    /// Filename or release name to parse; with -j, `-` reads them from
    /// standard input, one per line.
    #[arg(conflicts_with = "batch_dir")]
    filename: Vec<String>,

    /// Directory of sibling files to use as context for title detection.
    #[arg(long = "context", value_name = "DIR", conflicts_with = "batch_dir")]
    context_dir: Option<PathBuf>,

    /// Parse all media files in a directory (siblings used as mutual context).
    ///
    /// For media libraries, use with -r to preserve full path context:
    ///   hunch --batch /path/to/tv/ -r -j
    #[arg(long = "batch", value_name = "DIR", conflicts_with_all = ["context_dir", "filename"])]
    batch_dir: Option<PathBuf>,

    /// Recurse into subdirectories (only with --batch).
    ///
    /// Preserves relative paths so directory names (tv/, Anime/, Season 1/)
    /// provide context for type inference. Recommended for media libraries.
    #[arg(short = 'r', long = "recursive", requires = "batch_dir")]
    recursive: bool,

    /// What you know the names to be, for types that look like others.
    #[arg(long = "type", value_name = "TYPE", conflicts_with_all = ["batch_dir", "context_dir"],
        value_parser = ["music", "music_video", "audiobook", "podcast", "sport"])]
    media_type: Option<String>,

    /// Output raw JSON (default is pretty-printed).
    #[arg(short = 'j', long = "json")]
    json: bool,

    /// Enable verbose/debug logging (set RUST_LOG for finer control).
    #[arg(short = 'v', long = "verbose")]
    verbose: bool,
}

fn main() {
    let cli = Cli::parse();

    let names_from_stdin = cli.filename.iter().any(|name| name == "-");
    if names_from_stdin && (cli.filename.len() > 1 || cli.context_dir.is_some() || !cli.json) {
        let message = "'-' reads names from standard input and only works as 'hunch -j -'. \
                       For a file called '-', write './-'";
        Cli::command()
            .error(ErrorKind::ArgumentConflict, message)
            .exit();
    }

    // Initialise logging: --verbose enables debug level for the hunch crate.
    if cli.verbose {
        env_logger::Builder::new()
            .filter_module("hunch", log::LevelFilter::Debug)
            .init();
    } else {
        env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("off")).init();
    }

    let pipeline = Pipeline::new();

    // ── Batch mode ──────────────────────────────────────────────────────
    if let Some(ref batch_dir) = cli.batch_dir {
        run_batch(&pipeline, batch_dir, cli.recursive, cli.json);
        return;
    }

    let media_type = cli.media_type.as_deref().map(|name| match name {
        "music" => MediaType::Music,
        "music_video" => MediaType::MusicVideo,
        "audiobook" => MediaType::Audiobook,
        "podcast" => MediaType::Podcast,
        _ => MediaType::Sport,
    });
    if names_from_stdin {
        run_stdin(&pipeline, media_type);
        return;
    }

    // ── Normal / context mode ──────────────────────────────────────────
    if cli.filename.is_empty() {
        eprintln!("Usage: hunch <filename>");
        eprintln!("       hunch --batch <dir>");
        eprintln!("       hunch -j -   (reads names from standard input)");
        std::process::exit(1);
    }

    // Load sibling filenames from --context directory if provided.
    let siblings: Vec<String> = if let Some(ref ctx_dir) = cli.context_dir {
        list_media_files(ctx_dir)
            .iter()
            .filter(|path| !has_extension(path, SOUND_EXTENSIONS))
            .filter_map(|p| p.file_name()?.to_str().map(String::from))
            .collect()
    } else {
        Vec::new()
    };

    for filename in &cli.filename {
        // Siblings are bare names, but the target may be given as a path.
        let own_name = filename.rsplit(['/', '\\']).next().unwrap_or(filename);
        let result = if siblings.is_empty() {
            run(&pipeline, filename, media_type)
        } else {
            // Exclude the target from its own siblings.
            let sibs: Vec<&str> = siblings
                .iter()
                .filter(|s| s.as_str() != own_name)
                .map(|s| s.as_str())
                .collect();
            pipeline.run_with_context(filename, &sibs)
        };

        print_result(filename, &result, cli.json, false);

        // Low-confidence hint (only in non-JSON mode). Songs are read without
        // the files beside them.
        if !cli.json
            && !result.is_music()
            && media_type.is_none()
            && result.confidence() == Confidence::Low
            && cli.context_dir.is_none()
            && cli.batch_dir.is_none()
        {
            let file = shell_arg(filename, "<filename>");
            eprintln!("\u{26a0} Low confidence result. Try: hunch --context . {file}");
            eprintln!("  (sibling files can improve title detection)");
        }
    }
}

// ── Names from standard input ───────────────────────────────────────────

/// Read one name by itself, as the type that the user gave or as what it looks like.
fn run(pipeline: &Pipeline, name: &str, media_type: Option<MediaType>) -> HunchResult {
    match media_type {
        Some(media_type) => pipeline.run_as(name, media_type),
        None => pipeline.run(name),
    }
}

/// Parse one name per line from stdin and answer each with one line of JSON.
///
/// The caller can only match the two by their order, so every line needs
/// exactly one answer, whatever is in it. It may also wait for that answer
/// before it writes the next name.
fn run_stdin(pipeline: &Pipeline, media_type: Option<MediaType>) {
    for line in std::io::stdin().lock().split(b'\n') {
        let line = line.unwrap_or_else(|e| {
            eprintln!("Error: cannot read standard input: {e}");
            std::process::exit(1);
        });
        // Programs on Windows end their lines with "\r\n".
        let name = line.strip_suffix(b"\r").unwrap_or(&line);
        match std::str::from_utf8(name) {
            Ok(name) => print_result(name, &run(pipeline, name, media_type), true, false),
            Err(_) => print_line(r#"{"_error":"not valid UTF-8"}"#),
        }
    }
}

// ── Batch processing ────────────────────────────────────────────────────

/// Run batch mode: collect media files, group by directory, parse with
/// sibling context.
///
/// Files in the same directory are siblings of each other. Each file's input
/// string is its relative path from the batch root, so
/// `extract_title_from_parent` can walk the full directory chain.
fn run_batch(pipeline: &Pipeline, batch_dir: &Path, recursive: bool, json: bool) {
    // Collect files: flat or recursive.
    let files = if recursive {
        list_media_files_recursive(batch_dir)
    } else {
        list_media_files(batch_dir)
    };

    // In flat mode, warn if subdirectories contain media files being skipped.
    if !recursive {
        warn_if_subdirs_have_media(batch_dir);
    }

    if files.is_empty() {
        eprintln!("No media files found in {}", batch_dir.display());
        std::process::exit(1);
    }

    let (files, skipped) = name_batch_files(batch_dir, &files, recursive);
    if let Some(first) = skipped.first() {
        eprintln!(
            "warning: skipped {} file{} with a name that is not valid UTF-8, such as {first:?}",
            skipped.len(),
            if skipped.len() == 1 { "" } else { "s" },
        );
    }
    if files.is_empty() {
        std::process::exit(1);
    }

    // Group files by their parent directory (siblings = same parent dir).
    // Key: parent dir relative path (e.g., "Show/Season 1")
    // Value: indices into files
    let groups = group_by_parent(&files);

    // In recursive mode, process groups top-down and cache titles so child
    // directories can inherit parent context. BTreeMap iteration is already
    // sorted lexically, which means parents come before children. (#94)
    let mut dir_titles: BTreeMap<String, SharedTitle> = BTreeMap::new();

    for (parent_key, indices) in &groups {
        let is_sound = |i: &usize| has_extension(Path::new(&files[*i].input), SOUND_EXTENSIONS);
        let videos: Vec<usize> = indices.iter().copied().filter(|i| !is_sound(i)).collect();
        let group_paths: Vec<&str> = videos.iter().map(|&i| files[i].input.as_str()).collect();

        // Look up the nearest ancestor's cached title as a fallback hint.
        // This propagates invariance results from parent directories to
        // child directories like SP/, 特典映像/. (#94)
        //
        // Suppress the fallback for child directories whose names signal
        // "this is auxiliary content, not show episodes" — Sample/,
        // Subs/, Extras/, Specials/, Bonus/, Featurettes/. These should
        // not inherit the parent's title because the parent's invariance
        // was computed over a different content type. (#97, #208)
        let fallback_title: Option<Cow<'_, str>> = if recursive {
            let dir_name = Path::new(parent_key)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("");
            if is_inheritance_blocking_dir(dir_name) {
                None
            } else {
                find_ancestor_title(pipeline, parent_key, &dir_titles)
            }
        } else {
            None
        };

        let mut group_titles: Vec<String> = Vec::new();

        let mut results = pipeline
            .run_batch(&group_paths, fallback_title.as_deref())
            .into_iter();
        for &idx in indices {
            let file = &files[idx];
            let result = if is_sound(&idx) {
                pipeline.run(&file.input)
            } else {
                let Some(result) = results.next() else {
                    break;
                };
                // Collect titles for parent context caching.
                if let Some(title) = result.title() {
                    group_titles.push(title.to_string());
                }
                result
            };
            print_result(&file.name, &result, json, true);
        }

        // Cache the title most of this directory group shares so child
        // directories can inherit it as fallback context. (#94)
        if recursive && let Some(title) = majority_title(&group_titles) {
            let says_it = |i: &usize| {
                let name = Path::new(&files[*i].input)
                    .file_name()
                    .and_then(|n| n.to_str());
                let own = pipeline.run(name.unwrap_or_default());
                own.title().is_some_and(|own| plain(own) == plain(&title))
            };
            let is_in_names = videos.iter().any(says_it);
            dir_titles.insert(parent_key.clone(), SharedTitle { title, is_in_names });
        }
    }
}

/// The title that most loose files of a folder have.
struct SharedTitle {
    title: String,
    /// Whether a file's own name says it. A file without a title has its folder's name:
    /// `trailer.mkv` in `Filme/` is called "Filme".
    is_in_names: bool,
}

/// A title without its signs, spaces and case.
fn plain(title: &str) -> String {
    let title = title.to_lowercase().replace('&', "and");
    title.chars().filter(|c| c.is_alphanumeric()).collect()
}

/// One file to parse in batch mode.
struct BatchFile {
    /// What the parser sees: the path from the batch folder, starting with
    /// that folder's own name, so `extract_title_from_parent` can walk the
    /// full directory chain.
    input: String,
    /// What the output calls it: the bare name in flat mode, and in recursive
    /// mode the path starting at the folder as the user named it.
    name: String,
}

/// Work out the parser input and output name of each file in `paths`.
///
/// ```text
/// flat:      batch_dir="Paw Patrol/" → input "Paw Patrol/S01E10.mkv"
/// recursive: batch_dir="tv/"         → input "tv/Paw Patrol/Season 1/01.mkv"
/// ```
///
/// Also returns the paths that are not valid UTF-8, which can't be parsed.
fn name_batch_files<'a>(
    batch_dir: &Path,
    paths: &'a [PathBuf],
    recursive: bool,
) -> (Vec<BatchFile>, Vec<&'a Path>) {
    let given_name = batch_dir.file_name().and_then(|n| n.to_str());
    // `.` and `..` carry no name, but the folder they point to does.
    let resolved = match given_name {
        Some(_) => None,
        None => batch_dir.canonicalize().ok(),
    };
    let folder = given_name.or_else(|| resolved.as_deref()?.file_name()?.to_str());

    let mut files = Vec::new();
    let mut skipped = Vec::new();
    for path in paths {
        let relative = path.strip_prefix(batch_dir).unwrap_or(path);
        let Some(relative) = relative.to_str() else {
            skipped.push(path.as_path());
            continue;
        };
        let under = |folder: Option<&str>| match folder {
            Some(folder) => format!("{folder}/{relative}"),
            None => relative.to_string(),
        };
        files.push(BatchFile {
            input: under(folder),
            name: if recursive {
                under(given_name)
            } else {
                relative.to_string()
            },
        });
    }
    (files, skipped)
}

/// Group files by their parent directory.
///
/// Returns a sorted map of parent dir → indices, so sibling detection
/// is scoped per-directory.
fn group_by_parent(files: &[BatchFile]) -> BTreeMap<String, Vec<usize>> {
    let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, file) in files.iter().enumerate() {
        let parent = Path::new(&file.input)
            .parent()
            .and_then(|p| p.to_str())
            .unwrap_or("")
            .to_string();
        groups.entry(parent).or_default().push(i);
    }
    groups
}

/// Find the title of the nearest folder above whose loose files share one, if the files in
/// `child_key` belong to it.
///
/// - In a bare season (`Season 2/`) they always do.
/// - In the title's own folder (`Night Ferry (2017)/`, `Dark.Harbor.S02/`) they do, too, also in
///   folders with a name, such as `Special Features/`. Only a name with a season or year of its
///   own is something else: `Other Show/Season 1/`. In a season, a year alone says nothing.
/// - In any other folder (`Downloads/`) each folder with a title of its own is something else.
fn find_ancestor_title<'a>(
    pipeline: &Pipeline,
    child_key: &str,
    dir_titles: &'a BTreeMap<String, SharedTitle>,
) -> Option<Cow<'a, str>> {
    // The slash marks a name as a folder's.
    let read = |name: &str| pipeline.run(&format!("{name}/"));
    let above = Path::new(child_key).ancestors().skip(1);
    let (parent, SharedTitle { title, is_in_names }) = above
        .filter_map(|dir| Some((dir, dir_titles.get(dir.to_str()?)?)))
        .next()?;
    // `Harbor - Glass (2015)/` alone reads "Harbor Glass", the film in it "Harbor - Glass".
    let is_title = |own: &str| plain(own) == plain(title);

    let name = parent.file_name().and_then(|name| name.to_str());
    let folder = read(name.unwrap_or_default());
    let is_season = folder.season().is_some();
    if is_season && folder.title().is_none() {
        return Some(Cow::Borrowed(title));
    }
    // `Station.19.S04/` alone reads "Station", and `Night Ferry Part II (1995)/` "Night Ferry".
    let is_start = |own: &str| plain(title).starts_with(&plain(own));
    let is_works = is_season || folder.year().is_some();
    let is_own = folder
        .title()
        .is_some_and(|own| is_works && is_start(own) || *is_in_names && is_title(own));

    let mut spelling = Cow::Borrowed(title.as_str());
    let mut has_name = false;
    for component in Path::new(child_key).strip_prefix(parent).ok()?.components() {
        let folder = read(component.as_os_str().to_str()?);
        let has_season = folder.season().is_some();
        // The 1999 of `05 - Summer of 1999/` in a season says nothing.
        let has_year = !is_season && folder.year().is_some();
        // The title in `S02E05 - Low Tide/` is the episode's.
        let is_part = is_own && folder.episode_title() == folder.title();
        has_name |= !is_part && folder.title().is_some_and(|own| !is_title(own));
        if has_name && (!is_own || has_season || has_year) {
            return None;
        }
        // `Mara's Harbor/` below a loose `maras.harbor.s02e05.mkv` keeps its spelling.
        if let Some(own) = folder
            .title()
            .filter(|own| !has_name && !is_own && is_title(own))
        {
            spelling = Cow::Owned(own.to_string());
        }
        if has_season {
            break;
        }
    }
    Some(spelling)
}

/// Find the title that most of a group's results share.
///
/// Returns `None` when no title has a majority: a folder of unrelated films
/// says nothing about its subfolders. Used to cache a representative title
/// for parent context propagation.
fn majority_title(titles: &[String]) -> Option<String> {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for title in titles {
        *counts.entry(title.as_str()).or_default() += 1;
    }
    counts
        .into_iter()
        .find(|(_, count)| count * 2 > titles.len())
        .map(|(title, _)| title.to_string())
}

// ── Output ──────────────────────────────────────────────────────────────

/// Print a parse result as pretty JSON or compact JSON.
///
/// `named` adds `_filename` to pretty output, which batch mode needs to tell
/// the results apart. Compact output always has it.
fn print_result(filename: &str, result: &hunch::HunchResult, json: bool, named: bool) {
    let mut map = result.to_flat_map();
    if json || named {
        map.insert("_filename".to_string(), filename.into());
    }
    let text = if json {
        // Machine-readable form of the low-confidence hint that pretty
        // mode prints to stderr, so scripts and agents can decide when to
        // retry with --context or check the result.
        let confidence = match result.confidence() {
            Confidence::High => "high",
            Confidence::Medium => "medium",
            _ => "low",
        };
        map.insert("_confidence".to_string(), confidence.into());
        serde_json::to_string(&map)
    } else {
        serde_json::to_string_pretty(&map)
    };
    match text {
        Ok(text) => print_line(&text),
        Err(e) => {
            eprintln!("Error: failed to serialize result: {e}");
            std::process::exit(1);
        }
    }
}

/// Print one line to stdout, without holding it back in a buffer.
///
/// `println!` panics when the reader has gone away, as in `hunch … | head -1`.
/// That is a normal way to stop early, so end quietly instead.
fn print_line(line: &str) {
    let mut stdout = std::io::stdout();
    if let Err(e) = writeln!(stdout, "{line}").and_then(|()| stdout.flush()) {
        if e.kind() == std::io::ErrorKind::BrokenPipe {
            std::process::exit(0);
        }
        eprintln!("Error: cannot write the result: {e}");
        std::process::exit(1);
    }
}

/// Quote `arg` for a suggested command, so that pasting the command passes
/// `arg` on unchanged and runs nothing hidden in it.
///
/// Returns `placeholder` where no quoting is safe: control characters can
/// change what the terminal shows, and cmd and PowerShell quote differently.
fn shell_arg(arg: &str, placeholder: &str) -> String {
    let plain = |c: char| {
        c.is_alphanumeric() || "/._-+:@,".contains(c) || (cfg!(windows) && "\\~".contains(c))
    };
    if !arg.is_empty() && arg.chars().all(plain) {
        return arg.to_string();
    }
    let unquotable = cfg!(windows) && arg.contains(['"', '%', '$', '`', '!', '^', '&']);
    if unquotable || arg.chars().any(char::is_control) {
        return placeholder.to_string();
    }
    if cfg!(windows) {
        format!("\"{arg}\"")
    } else {
        format!("'{}'", arg.replace('\'', r"'\''"))
    }
}

// ── File listing ────────────────────────────────────────────────────────

/// List media files in a directory (non-recursive).
///
/// **Symlink-safe** — uses [`std::fs::DirEntry::file_type`] (which does
/// NOT follow symlinks) and skips symlinked entries entirely, mirroring
/// the defense in [`walk_dir_inner`]. Without this guard, `--context`
/// mode could collect basenames of files outside the user-chosen
/// directory via a symlink, slightly broadening the parser's input
/// surface to attacker-controlled bytes. Hunch only reads basenames,
/// not file contents, so the impact is low — but matching `walk_dir`'s
/// hardening keeps the defense story consistent across both `--context`
/// and `--batch -r` entry points. (#209)
fn list_media_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        eprintln!("Error: cannot read directory {}", dir.display());
        std::process::exit(1);
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            // Use file_type() (does NOT follow symlinks) instead of
            // path.is_file() (which DOES). Skip symlinks entirely for
            // parity with walk_dir_inner.
            let ft = e.file_type().ok()?;
            if ft.is_symlink() || !ft.is_file() {
                return None;
            }
            let path = e.path();
            is_media_extension(&path).then_some(path)
        })
        .collect();
    files.sort();
    files
}

/// Maximum recursion depth for [`walk_dir`] / [`dir_contains_media`].
///
/// Real-world media libraries are very rarely deeper than 6 levels
/// (`Movies/Genre/Year/Title/Disc/file.mkv`). 32 leaves a generous safety
/// margin while bounding worst-case stack usage and preventing
/// pathological-input DoS (e.g., a directory tree built deliberately
/// to exhaust stack on traversal).
const MAX_WALK_DEPTH: usize = 32;

/// List media files in a directory tree (recursive).
fn list_media_files_recursive(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    walk_dir(dir, &mut files);
    files.sort();
    files
}

/// Recursively walk a directory tree, collecting media files.
///
/// **Defensive guarantees** (added in PR-B of the v1.1.8 release-prep wave):
///
/// - **Depth-bounded**: stops recursing past [`MAX_WALK_DEPTH`] (32) to
///   prevent stack overflow from pathologically deep trees.
/// - **Symlink-safe**: skips symlinked entries entirely (uses
///   [`std::fs::DirEntry::file_type`], which does NOT follow symlinks).
///   This avoids:
///     - Infinite recursion on symlink loops
///     - Filesystem-escape via a symlink to `/`, `/home`, etc.
///     - Surprising double-traversal when a directory is symlinked into
///       its own descendant.
///
///   Trade-off: legitimate symlink farms (e.g., a curated `Movies/` of
///   symlinks to a NAS share) will be skipped. The CLI does not currently
///   advertise symlink support, so this is the safer default. If users
///   request symlink-following, add an opt-in flag with a visited-inode
///   set rather than removing the guard.
fn walk_dir(dir: &Path, out: &mut Vec<PathBuf>) {
    walk_dir_inner(dir, out, 0);
}

fn walk_dir_inner(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    if depth >= MAX_WALK_DEPTH {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut dirs = Vec::new();
    for entry in entries.filter_map(|e| e.ok()) {
        // Use file_type() (does NOT follow symlinks) instead of
        // path.is_file() / path.is_dir() (which DO follow symlinks).
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_symlink() {
            continue;
        }
        let path = entry.path();
        if ft.is_file() && is_media_extension(&path) {
            out.push(path);
        } else if ft.is_dir() {
            dirs.push(path);
        }
    }
    dirs.sort();
    for d in dirs {
        walk_dir_inner(&d, out, depth + 1);
    }
}

/// Check if a path has a recognized media file extension.
///
/// Not a sound file called `theme`: media servers play it behind the menu of the film or show
/// beside it, and it is no medium of its own.
fn is_media_extension(path: &Path) -> bool {
    let is_theme = path.file_stem().is_some_and(|stem| stem == "theme");
    has_extension(path, MEDIA_EXTENSIONS) || has_extension(path, SOUND_EXTENSIONS) && !is_theme
}

fn has_extension(path: &Path, extensions: &[&str]) -> bool {
    let own = path.extension().and_then(|ext| ext.to_str());
    own.is_some_and(|own| extensions.iter().any(|ext| ext.eq_ignore_ascii_case(own)))
}

/// When running flat `--batch` (no `-r`), check if subdirectories contain
/// media files. If so, print a hint suggesting `-r` for better results.
///
/// This catches the #1 UX footgun: flat batch silently loses path context
/// from ancestor directories (tv/, Anime/, Season 1/), producing plausible
/// but wrong results (e.g., bonus content classified as movies).
fn warn_if_subdirs_have_media(batch_dir: &Path) {
    let Ok(entries) = std::fs::read_dir(batch_dir) else {
        return;
    };
    let subdirs_with_media: Vec<String> = entries
        .filter_map(|e| e.ok())
        .filter(|e| {
            // Use file_type() (does NOT follow symlinks) to stay
            // consistent with walk_dir's defensive guarantees.
            e.file_type()
                .map(|ft| ft.is_dir() && !ft.is_symlink())
                .unwrap_or(false)
        })
        .filter(|e| dir_contains_media(&e.path()))
        .filter_map(|e| e.file_name().to_str().map(String::from))
        .collect();

    if subdirs_with_media.is_empty() {
        return;
    }

    let n = subdirs_with_media.len();
    let dir_display = shell_arg(&batch_dir.to_string_lossy(), "<dir>");
    eprintln!(
        "hint: found media files in {n} subdirector{} being skipped. \
         Use -r to include them\n      \
         with full path context (improves type detection and title extraction).\n      \
         Example: hunch --batch {dir_display} -r -j",
        if n == 1 { "y" } else { "ies" },
    );
}

/// Check if a directory (recursively) contains at least one media file.
/// Short-circuits on the first match for performance.
///
/// Same defensive guarantees as [`walk_dir`]: depth-bounded by
/// [`MAX_WALK_DEPTH`] and skips symlinks.
fn dir_contains_media(dir: &Path) -> bool {
    dir_contains_media_inner(dir, 0)
}

fn dir_contains_media_inner(dir: &Path, depth: usize) -> bool {
    if depth >= MAX_WALK_DEPTH {
        return false;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    let mut subdirs = Vec::new();
    for entry in entries.filter_map(|e| e.ok()) {
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_symlink() {
            continue;
        }
        let path = entry.path();
        if ft.is_file() && is_media_extension(&path) {
            return true;
        } else if ft.is_dir() {
            subdirs.push(path);
        }
    }
    subdirs
        .iter()
        .any(|d| dir_contains_media_inner(d, depth + 1))
}

/// Check whether a directory name signals "auxiliary content, not show
/// episodes" — i.e., its files should NOT inherit the parent's title via
/// the ancestor-title fallback.
///
/// Two flavors of blocking:
///
/// - **Sample/preview content** (`sample`, `samples`, `subs`, `subtitles`,
///   `featurettes`) — clips and packaging, not the show itself. (#97)
/// - **Extras/specials content** (`extras`, `extra`, `specials`, `bonus`)
///   — bonus features that live alongside a show but don't share its
///   title metadata. Without blocking, a `Show/Extras/Bonus.mkv` file in
///   a batch alongside an unrelated `Movie.mkv` could inherit "Movie"
///   from the batch-root cache. (#208)
fn is_inheritance_blocking_dir(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "sample"
            | "samples"
            | "subs"
            | "subtitles"
            | "featurettes"
            | "extras"
            | "extra"
            | "specials"
            | "bonus"
    )
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    #[test]
    fn a_skipped_name_does_not_shift_the_others() {
        let dir = Path::new("tv");
        let paths = [
            dir.join(OsStr::from_bytes(b"Show.S01E01.\xff.mkv")),
            dir.join("Show.S01E02.mkv"),
        ];
        for (recursive, name) in [(false, "Show.S01E02.mkv"), (true, "tv/Show.S01E02.mkv")] {
            let (files, skipped) = name_batch_files(dir, &paths, recursive);
            assert_eq!(skipped, [paths[0].as_path()]);
            assert_eq!(files.len(), 1);
            assert_eq!(files[0].input, "tv/Show.S01E02.mkv");
            assert_eq!(files[0].name, name);
        }
    }
}
