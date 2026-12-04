//! Opening a patch takes the memory that was counted for it (module-data.md, What a patch
//! can take). The test counts what is allocated, so it is a binary of its own.

use loom_codecs::flac::{Format, Writer};
use loom_core::{EngineConfig, Registry};
use loom_host_desktop::opening::{Decision, ReadPatch};
use loom_test::TempDir;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Counts the bytes that are allocated.
struct Counting;

static NOW: AtomicUsize = AtomicUsize::new(0);
static MOST: AtomicUsize = AtomicUsize::new(0);

// SAFETY: every call goes to the system's allocator with the same arguments,
// and the counters are atomic.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let now = NOW.fetch_add(layout.size(), Ordering::Relaxed) + layout.size();
        MOST.fetch_max(now, Ordering::Relaxed);
        // SAFETY: the caller keeps the rules of `alloc`.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        NOW.fetch_sub(layout.size(), Ordering::Relaxed);
        // SAFETY: the caller keeps the rules of `dealloc`.
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// The rate of the files, in Hz, and what a slot keeps of them, 2 seconds.
const RATE: u32 = 96_000;
const FRAMES: usize = 192_000;
/// How many files the patch has.
const FILES: usize = 6;
/// What opening takes besides its audio: the engine, the text, and the blocks of one file.
/// None of it grows with the audio.
const BESIDES: usize = 8_000_000;

/// The built-in modules and the test ones.
fn registry() -> Arc<Registry> {
    let mut registry = Registry::new();
    loom_modules::register_all(&mut registry).unwrap();
    loom_modules::test_modules::register(&mut registry).unwrap();
    Arc::new(registry)
}

/// A patch that opens with no question, as its memory is exactly the asking point, takes
/// no more than that, also while its audio is read and converted. The files that it names
/// have twice what its slots keep. So the 512 MB of every patch hold. The look and the
/// decision take none of it.
#[test]
fn opening_takes_what_was_counted() {
    let dir = TempDir::new("memory");
    std::fs::create_dir(dir.path().join("Song.audio")).unwrap();
    let mut modules = Vec::new();
    for id in 1..=FILES {
        let format = Format {
            sample_rate: RATE,
            channels: 2,
            bits: 16,
        };
        let mut writer = Writer::new(format).unwrap();
        let ramp: Vec<i32> = (0..2 * FRAMES).map(|frame| ((frame * id) % 30_000) as i32).collect();
        writer.write(&[&ramp, &ramp]).unwrap();
        let file = format!("Song.audio/{id}.flac");
        std::fs::write(dir.path().join(&file), writer.finish().unwrap()).unwrap();
        modules.push(format!(
            "(id: {id}, kind: \"test.data@1\", data: {{\"audio\": Buffer(file: \"{file}\")}})"
        ));
    }
    let path = dir.path().join("Song.ron");
    std::fs::write(&path, format!("Patch(version: 1, modules: [{}])", modules.join(", "))).unwrap();
    let registry = registry();
    let rate = 48_000.0;

    let before = NOW.load(Ordering::Relaxed);
    MOST.store(before, Ordering::Relaxed);
    let mut read = ReadPatch::file(&path, None).unwrap();
    let counted = FILES * (FRAMES + FRAMES / 2) * 2 * size_of::<f32>();
    read.limits.ask_memory = counted as u64;
    let looked = read.look_now();
    let Ok(Decision::Open(opening)) = looked.decide(&registry, rate, None) else {
        panic!("it opens with no question");
    };
    let most = MOST.load(Ordering::Relaxed) - before;
    assert!(most < 1_000_000, "{most} bytes before it opens");

    let config = EngineConfig::with_sample_rate(rate);
    let (mut opened, store) = opening.prepare(registry, config).unwrap();
    let said = store.load_all(&mut opened.parts.controller, &opened.hierarchy);
    assert!(said.iter().all(|said| !said.contains("Could not")), "{said:?}");
    let most = MOST.load(Ordering::Relaxed) - before;
    assert!(most >= counted, "{most} bytes are its audio");
    assert!(most <= counted + BESIDES, "{most} bytes, and {counted} were counted");
}
