//! Golden-audio tests for every example patch (#93, NFR-OSS-05).
//!
//! Each patch in `examples/patches/` runs its performance ([`performance`])
//! through the engine, and its stereo output is compared with
//! `tests/reference/patches/<name>.wav`. A change that keeps every module
//! correct can still change how a patch sounds, for example through the
//! compiler's feedback-loop handling; these tests catch it.
//!
//! The render is also played in several host buffer sizes, which must give
//! bit-identical output (AGENTS.md hard rule 2). After an intended change,
//! update the files with `LOOM_UPDATE_REFERENCES=1 cargo test -p
//! loom-modules --test integration patches::`, listen to them, and commit
//! them.

use crate::common;

use common::{Note, SAMPLE_RATE, patch_path, render};
use loom_core::{EngineConfig, OutputSafety, create_engine};
use loom_test::check_channels;
use std::path::{Path, PathBuf};

/// Default render length: 0.2 s, so most references stay under 80 KB.
const DEFAULT_FRAMES: usize = 9_600;

/// The default note: middle C, from 5 ms to 150 ms, so the
/// reference holds the attack, the held part, and the release.
const NOTE: Note = Note {
    note: 60,
    on: 240,
    off: 7_200,
};

/// The chord the polyphonic examples play: C, E, G, and B up from middle C. The
/// notes start on different frames inside the engine block from frame 128
/// to 255 and end on different frames, so four voices sound at once and
/// their release tails overlap (polyphony.md, The shipped example).
const CHORD: [Note; 4] = [
    Note {
        note: 60,
        on: 240,
        off: 4_800,
    },
    Note {
        note: 64,
        on: 243,
        off: 5_600,
    },
    Note {
        note: 67,
        on: 247,
        off: 6_400,
    },
    Note {
        note: 71,
        on: 251,
        off: 7_200,
    },
];

/// The slow chord Shimmer Pad plays: the same four notes held for half a
/// second, so the pad swells and its first echoes climb while it holds.
const SLOW_CHORD: [Note; 4] = [
    Note {
        note: 60,
        on: 240,
        off: 24_000,
    },
    Note {
        note: 64,
        on: 243,
        off: 24_000,
    },
    Note {
        note: 67,
        on: 247,
        off: 24_000,
    },
    Note {
        note: 71,
        on: 251,
        off: 24_000,
    },
];

/// Host buffer sizes the render is played in. 1 is the smallest a host
/// can ask for, 77 does not divide the engine's block, and 1,000 is larger
/// than it, so the engine splits each buffer.
const BUFFER_SIZES: [usize; 4] = [1, 77, 256, 1_000];

/// Largest allowed difference from a reference, per sample. Ten times the
/// module harness default: a patch runs several modules in a row, some in
/// feedback loops, so each platform's maths library can move the last bits
/// further than in one module (module-test-harness.md, rule 6).
const TOLERANCE: f32 = 1e-4;

/// Every example patch, sorted by file name, so a new patch is tested as
/// soon as it is added.
fn example_patches() -> Vec<PathBuf> {
    let folder = patch_path("");
    let mut patches: Vec<PathBuf> = std::fs::read_dir(&folder)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", folder.display()))
        .map(|entry| entry.expect("a folder entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == "ron"))
        .collect();
    patches.sort();
    patches
}

/// Render length in frames and the MIDI notes to send.
fn performance(patch: &Path) -> (usize, &'static [Note]) {
    match patch.file_stem().and_then(|name| name.to_str()) {
        Some("glass-chords" | "polysynth" | "polysynth-large") => (DEFAULT_FRAMES, &CHORD),
        // 0.8 s includes several chances to fire the envelope.
        Some("broken-pulse") => (38_400, &[]),
        // 0.7 s includes the dry pluck and two returns from the 278 ms delay.
        Some("tidal-echo") => (33_600, &[]),
        // 1 s includes the first pluck and its first two echoes, a dotted
        // eighth (0.47 s at 96 BPM) apart. The next pluck, a half note
        // later, comes at 1.25 s.
        Some("tape-echo") => (48_000, &[]),
        // 1 s includes the first pluck, its three taps across a quarter
        // note (0.55 s at 110 BPM), and the first two taps of its repeat.
        Some("analog-taps") => (48_000, &[]),
        // 1.2 s holds the chord for half a second and three echoes 0.3 s
        // apart, each an octave above the last.
        Some("shimmer-pad") => (57_600, &SLOW_CHORD),
        // 0.8 s holds the first note only. The walk steps at 0 s and 0.625 s;
        // the key change, in bar 2, is checked by the engine tests in
        // `tests/quantise.rs`, not by this render.
        Some("wandering-in-key") => (38_400, &[]),
        // 0.8 s holds the first chord as its envelopes rise. The chord
        // changes, one a bar, are checked by the library item's test in
        // `tests/chord.rs`, not by this render.
        Some("chord-sequencer") => (38_400, &[]),
        // 1.2 s holds the first pluck and the hall ringing under the walk's
        // second step, a beat (0.6 s at 100 BPM) later.
        Some("hall-pluck") => (57_600, &[]),
        // 2 s holds the first note's swell, 0.6 s, and the start of the
        // second, a beat (1.5 s at 40 BPM) later, over the cloud.
        Some("cloud-wash") => (96_000, &[]),
        _ => (DEFAULT_FRAMES, &[NOTE]),
    }
}

/// Plays `patch` in host buffers of `buffer` frames. The
/// output safety stage is off, so the reference holds what the patch makes,
/// not what the limiter does to it (ADR-0019).
fn play(patch: &Path, buffer: usize) -> Vec<Vec<f32>> {
    let config = EngineConfig {
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(SAMPLE_RATE)
    };
    let loaded = common::load_patch(patch);
    let mut parts = create_engine(loom_modules::registry(), config);
    loaded
        .load_into(&mut parts.controller)
        .unwrap_or_else(|e| panic!("{} is valid: {e}", patch.display()));
    let (frames, notes) = performance(patch);
    let (left, right) = render(&mut parts, frames, buffer, notes);
    vec![left, right]
}

/// Where the reference of `patch` lives.
fn reference_path(patch: &Path) -> PathBuf {
    let stem = patch.file_stem().expect("a file name").to_string_lossy();
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/reference/patches")
        .join(format!("{stem}.wav"))
}

/// Every example patch sounds as its reference does, and the same at every
/// host buffer size. A patch without a reference fails, with how to make
/// one.
#[test]
fn every_example_patch_matches_its_reference() {
    let patches = example_patches();
    assert!(!patches.is_empty(), "examples/patches holds patches");
    for patch in &patches {
        let name = patch.file_name().expect("a file name").to_string_lossy();
        let first = play(patch, BUFFER_SIZES[0]);
        for &buffer in &BUFFER_SIZES[1..] {
            let other = play(patch, buffer);
            for (side, (a, b)) in ["left", "right"].iter().zip(first.iter().zip(&other)) {
                let frame = a.iter().zip(b).position(|(x, y)| x.to_bits() != y.to_bits());
                assert_eq!(
                    frame, None,
                    "{name}: the {side} output in buffers of {buffer} differs from buffers of {} at that frame",
                    BUFFER_SIZES[0]
                );
            }
        }
        assert!(
            first.iter().flatten().all(|s| s.is_finite()),
            "{name}: the output is finite"
        );
        check_channels(
            &name,
            &["left", "right"],
            &first,
            SAMPLE_RATE,
            &reference_path(patch),
            TOLERANCE,
        );
    }
}

/// Shimmer Pad's output, with the output safety stage off, peaks below
/// -1 dBFS, so what a player hears is the patch, not the limiter
/// (delay-effect.md, the example patch).
#[test]
fn shimmer_pad_peaks_below_minus_1_dbfs() {
    let output = play(&patch_path("shimmer-pad.ron"), 256);
    let peak = output.iter().flatten().fold(0.0f32, |top, s| top.max(s.abs()));
    assert!(peak < 10f32.powf(-1.0 / 20.0), "peak {peak}");
    assert!(peak > 0.1, "the pad sounds: peak {peak}");
}

/// Phase Mod's output, with the output safety stage off, peaks below
/// -1 dBFS, so what a player hears is the patch, not the limiter
/// (oscillators.md, Phase modulation).
#[test]
fn phase_mod_peaks_below_minus_1_dbfs() {
    let output = play(&patch_path("phase-mod.ron"), 256);
    let peak = output.iter().flatten().fold(0.0f32, |top, s| top.max(s.abs()));
    assert!(peak < 10f32.powf(-1.0 / 20.0), "peak {peak}");
    assert!(peak > 0.1, "the pair sounds: peak {peak}");
}

/// Every reference belongs to an example patch, so a removed or renamed
/// patch leaves no stale file behind.
#[test]
fn every_patch_reference_has_its_patch() {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/reference/patches");
    let Ok(entries) = std::fs::read_dir(&folder) else {
        return;
    };
    let wanted: Vec<PathBuf> = example_patches().iter().map(|p| reference_path(p)).collect();
    for entry in entries {
        let path = entry.expect("a folder entry").path();
        assert!(
            wanted.contains(&path),
            "{} has no patch in examples/patches; remove it",
            path.display()
        );
    }
}

/// Every Scale in an example patch and in the app's library loads on the
/// range its author meant: the saved one, offered and holding the value, or,
/// with none saved, the default range, which holds the value. So no Scale
/// that replaced a Multiply or an Add (ADR-0072) opens silently on a wider
/// range (control-ranges.md, rule 7), and loading says nothing about one.
#[test]
fn every_example_scale_loads_on_its_intended_range() {
    let library = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../loom-app/library/Synth voice.ron");
    let scale = &loom_modules::level::SCALE;
    let mut checked = 0;
    for path in example_patches().into_iter().chain([library]) {
        let patch = common::load_patch(&path);
        let modules = patch
            .modules
            .iter()
            .chain(patch.subpatches.values().flat_map(|definition| &definition.modules));
        for module in modules.filter(|m| m.kind.starts_with("loom.level.scale@")) {
            for spec in scale.params {
                let value = module.params.get(spec.name).copied().unwrap_or(spec.default);
                let at = format!("{} module {} {}", path.display(), module.id, spec.name);
                let range = match module.ranges.get(spec.name) {
                    Some(&(min, max)) => {
                        let saved = loom_core::ParamRange::new(min, max);
                        assert!(spec.options.ranges.contains(&saved), "{at}: {saved} is offered");
                        saved
                    }
                    None => spec.default_range().expect("Scale's parameters offer ranges"),
                };
                assert!(range.contains(value), "{at}: {value} is inside {range}");
                checked += 1;
            }
        }
        let mut parts = create_engine(loom_modules::registry(), EngineConfig::with_sample_rate(SAMPLE_RATE));
        let notes = patch.load_into(&mut parts.controller).unwrap();
        let ranges: Vec<String> = notes
            .iter()
            .map(ToString::to_string)
            .filter(|note| note.contains("range"))
            .collect();
        assert!(ranges.is_empty(), "{}: {ranges:?}", path.display());
    }
    assert!(checked > 20, "the examples have Scales: {checked}");
}
