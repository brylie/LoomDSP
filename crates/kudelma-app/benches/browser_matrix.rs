//! One value change in a busy window (ui-layer.md, phase 3 acceptance
//! criteria): the module browser open over 1,000 entries and a full
//! modulation matrix showing, with memory and the browser's first build.
//!
//! The scene is generated, so the run is the same on every machine and
//! needs no file outside the repository and no device:
//! - The patch is `--generate 300`'s: about 300 modules in voices of a
//!   phase generator, a saw, a filter, and a gain (`layout::generate`).
//! - "A full modulation matrix" is one assignment from the first source the
//!   matrix's Add form offers to every target it offers, except that
//!   source's own module. The matrix has no row limit, so "full" means
//!   every parameter that can take modulation is modulated once.
//! - The browser gets 1,000 generated library entries, as the background
//!   read of a library folder would deliver them, and a search that
//!   matches only them, so its list holds exactly 1,000 rows. The real
//!   library folder is never read.
//!
//! Each run goes through the headless `Ui` harness (`ui_test.rs`): the
//! app's own runtime and layout with the window's typesetter, but no GPU,
//! so painting and GPU work are not in these times.
//!
//! What is measured:
//! - `browser_matrix/value_change`: setting the first filter's cutoff, as
//!   the control channel's `set` does, and laying out the frame that shows
//!   it. Two values take turns, so every change is a real change. The idle
//!   engine runs one block between changes, outside the timing, so its
//!   command queue never fills.
//! - `browser_matrix/first_build`: from opening the browser to its first
//!   laid out frame with 1,000 rows, each time in a fresh window with the
//!   full matrix. Building that window is outside the timing.
//!
//! Before criterion's groups, `report` prints the matrix and list sizes, the
//! first build of the first window the process makes, and memory, read
//! from a counting allocator this binary installs ([`Counting`]): the heap
//! bytes each step of the setup leaves live, and the allocations, bytes,
//! and peak heap growth of one value change. The lines report and never
//! fail, since the numbers depend on the machine.
//!
//! Run with: `cargo bench -p kudelma-app --bench browser_matrix`. Results are
//! in `docs/benchmarks/2026-11-29-matrix-incremental-layout.md`, with its
//! baseline in `docs/benchmarks/2026-11-29-browser-matrix-value-change.md`.

use criterion::{Criterion, criterion_group};
use kudelma_app::ui_test::Ui;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// About how many modules the generated patch has, as `--generate 300`.
const MODULES: usize = 300;
/// How many rows the browser's list shows.
const ENTRIES: usize = 1000;
/// The two cutoffs the value change moves between, in hertz.
const CUTOFFS: [f32; 2] = [800.0, 1200.0];
/// How many value changes the memory report averages over.
const CHANGES: usize = 100;

/// The system allocator, counting what it hands out, so the report can say
/// how much the scene holds and what one change allocates, on every OS and
/// with no extra dependency.
struct Counting;

/// Heap bytes allocated and not yet freed.
static LIVE: AtomicUsize = AtomicUsize::new(0);
/// The most [`LIVE`] has been since the last [`reset_peak`].
static PEAK: AtomicUsize = AtomicUsize::new(0);
/// Allocations made, reallocations included.
static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
/// Bytes asked for by those allocations.
static ALLOCATED: AtomicUsize = AtomicUsize::new(0);

/// Notes `size` new bytes in use.
fn grew(size: usize) {
    ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
    ALLOCATED.fetch_add(size, Ordering::Relaxed);
    let live = LIVE.fetch_add(size, Ordering::Relaxed) + size;
    PEAK.fetch_max(live, Ordering::Relaxed);
}

/// Notes `size` bytes given back.
fn shrank(size: usize) {
    LIVE.fetch_sub(size, Ordering::Relaxed);
}

/// Starts a new peak from what is live now.
fn reset_peak() {
    PEAK.store(LIVE.load(Ordering::Relaxed), Ordering::Relaxed);
}

// SAFETY: every method passes its arguments unchanged to `System`, which
// meets `GlobalAlloc`'s contract, and only adds counting on the side.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller's layout is valid for `alloc`, as the trait asks.
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            grew(layout.size());
        }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: as for `alloc`.
        let ptr = unsafe { System.alloc_zeroed(layout) };
        if !ptr.is_null() {
            grew(layout.size());
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: the caller got `ptr` from this allocator with `layout`,
        // so from `System` with the same layout.
        unsafe { System.dealloc(ptr, layout) };
        shrank(layout.size());
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: the caller's `ptr`, `layout`, and `new_size` meet
        // `realloc`'s contract, and `ptr` came from `System`.
        let new = unsafe { System.realloc(ptr, layout, new_size) };
        if !new.is_null() {
            shrank(layout.size());
            grew(new_size);
        }
        new
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Live heap bytes now.
fn live() -> usize {
    LIVE.load(Ordering::Relaxed)
}

/// Bytes as mebibytes, for the report.
fn mib(bytes: usize) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}

/// A window of the generated patch with the full matrix showing, and the
/// browser closed. Panics if the matrix has no rows.
fn with_full_matrix() -> Ui {
    let mut ui = Ui::generated(MODULES).expect("the generated patch opens");
    let rows = ui.fill_matrix();
    assert!(rows > 0, "the matrix has rows");
    assert!(ui.matrix_showing(), "the matrix tab is showing");
    ui
}

/// Opens the browser over [`ENTRIES`] rows, checks it shows them all, and
/// returns how long it took.
fn first_build(ui: &mut Ui) -> Duration {
    let start = Instant::now();
    let rows = ui.open_browser_with(ENTRIES);
    let took = start.elapsed();
    assert_eq!(rows, ENTRIES, "the browser lists every generated entry");
    took
}

/// The busy window: the full matrix and the browser over [`ENTRIES`] rows.
fn busy() -> Ui {
    let mut ui = with_full_matrix();
    let _ = first_build(&mut ui);
    ui
}

/// The first filter's cutoff, which the matrix modulates.
fn cutoff(ui: &Ui) -> (u32, usize) {
    ui.first_cutoff().expect("the generated patch has a filter")
}

/// Prints the scene's sizes, the first window's first build, and memory.
fn report() {
    let start = live();
    let mut ui = Ui::generated(MODULES).expect("the generated patch opens");
    let patch = live();
    let rows = ui.fill_matrix();
    let matrix = live();
    let build = first_build(&mut ui);
    let browser = live();
    println!(
        "browser-matrix: {MODULES} modules generated, {rows} matrix rows, {ENTRIES} browser rows; first build of the first window {:.2} ms",
        build.as_secs_f64() * 1e3
    );
    println!(
        "browser-matrix: live heap {:.1} MiB after the patch opens, +{:.1} MiB for the matrix, +{:.1} MiB for the browser, {:.1} MiB in all",
        mib(patch - start),
        mib(matrix.saturating_sub(patch)),
        mib(browser.saturating_sub(matrix)),
        mib(browser.saturating_sub(start))
    );

    let (module, index) = cutoff(&ui);
    // One change first, so the undo history and caches are warm.
    ui.set_value(module, index, CUTOFFS[1]);
    ui.run_engine_block();
    let mut allocations = 0;
    let mut allocated = 0;
    let mut peak = 0;
    for i in 0..CHANGES {
        let (count, bytes) = (ALLOCATIONS.load(Ordering::Relaxed), ALLOCATED.load(Ordering::Relaxed));
        let before = live();
        reset_peak();
        ui.set_value(module, index, CUTOFFS[i % 2]);
        allocations += ALLOCATIONS.load(Ordering::Relaxed) - count;
        allocated += ALLOCATED.load(Ordering::Relaxed) - bytes;
        peak = peak.max(PEAK.load(Ordering::Relaxed).saturating_sub(before));
        ui.run_engine_block();
    }
    assert_eq!(ui.value(module, index), Some(CUTOFFS[(CHANGES - 1) % 2]));
    println!(
        "browser-matrix: one value change allocates {} times, {:.1} KiB, on average over {CHANGES}; the heap grows at most {:.1} KiB during one",
        allocations / CHANGES,
        allocated as f64 / CHANGES as f64 / 1024.0,
        peak as f64 / 1024.0
    );
}

/// The criterion groups: one value change, and the browser's first build.
fn browser_matrix(c: &mut Criterion) {
    let mut group = c.benchmark_group("browser_matrix");
    group.sample_size(20);
    group.measurement_time(Duration::from_secs(10));

    let mut ui = busy();
    let (module, index) = cutoff(&ui);
    let mut turn = 0usize;
    group.bench_function("value_change", |b| {
        b.iter_custom(|iters| {
            let mut total = Duration::ZERO;
            for _ in 0..iters {
                turn += 1;
                let start = Instant::now();
                ui.set_value(module, index, CUTOFFS[turn % 2]);
                total += start.elapsed();
                ui.run_engine_block();
            }
            total
        });
    });
    assert_eq!(ui.browser_rows(), Some(ENTRIES), "the browser stayed open");
    assert!(ui.matrix_showing(), "the matrix stayed on show");
    drop(ui);

    group.sample_size(10);
    group.bench_function("first_build", |b| {
        b.iter_custom(|iters| {
            let mut total = Duration::ZERO;
            for _ in 0..iters {
                let mut ui = with_full_matrix();
                total += first_build(&mut ui);
            }
            total
        });
    });
    group.finish();
}

criterion_group!(benches, browser_matrix);

/// The report, then criterion's groups and summary: what `criterion_main!`
/// does, with the report first, so its first build is the process's first.
fn main() {
    report();
    benches();
    Criterion::default().configure_from_args().final_summary();
}
