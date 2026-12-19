//! Counts heap allocations for parsing a fixed corpus, so allocation-free
//! improvements can be measured. `cargo run --release --example alloc_count`.
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Counting;

static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static BYTES: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        BYTES.fetch_add(layout.size(), Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        BYTES.fetch_add(new_size, Ordering::Relaxed);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

const CORPUS: &[&str] = &[
    "Learning.to.Drive.Fahrstunden.fuers.Leben.2014.German.DL.1080p.BluRay.x264-ENCOUNTERS",
    "The.Matrix.1999.1080p.BluRay.x264-GROUP",
    "Show.S01E03.720p.WEB-DL.DDP5.1.H.264-GRP",
    "3.Days.to.Kill.2014.720p.BluRay.x264-YIFY",
    "Brave (2006)",
    "curse.of.chucky.2013.stv.unrated.multi.1080p",
    "Breaking.Bad.S01E01.en.forced",
    "Dune.Part.Two.2024.2160p.UHD.BluRay.Remux.HDR.HEVC.DTS-HD.MA-GROUP",
    "Paw Patrol/S01E10 - Pups Save Ryder's Robot.mkv",
    "Der.Untergang.2004.German.1080p.BluRay.x264",
];

fn main() {
    let pipeline = hunch::Pipeline::new();
    // Warm up lazily compiled statics so only per-parse allocations count.
    for name in CORPUS {
        let _ = std::hint::black_box(pipeline.run(name));
    }

    ALLOCS.store(0, Ordering::Relaxed);
    BYTES.store(0, Ordering::Relaxed);
    for name in CORPUS {
        let _ = std::hint::black_box(pipeline.run(name));
    }

    let allocs = ALLOCS.load(Ordering::Relaxed);
    let bytes = BYTES.load(Ordering::Relaxed);
    println!(
        "files={} allocs={} allocs/file={:.1} bytes={} bytes/file={:.0}",
        CORPUS.len(),
        allocs,
        allocs as f64 / CORPUS.len() as f64,
        bytes,
        bytes as f64 / CORPUS.len() as f64
    );
}
