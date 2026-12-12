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
        // 0.5 s holds the chord as the tremolo turns a quarter of a cycle.
        Some("lfo-phase-spread") => (24_000, &SLOW_CHORD),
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
        // 2 s holds the chord for half a second, then lets the hall ring as
        // its tail climbs in octaves.
        Some("shimmer-hall") => (96_000, &SLOW_CHORD),
        // 1.2 s holds the first pluck, on the second beat (0.5 s at 120
        // BPM), its echoes from the spring about 80 ms apart, and the next
        // pluck a beat later.
        Some("spring-twang") => (57_600, &[]),
        // 0.5 s holds the bell's strike and the start of its long fall.
        Some("harmonic-bell") => (24_000, &[NOTE]),
        // 1 s holds two beats at 120 BPM: the kick on each, the snare on the
        // second, and the hat between.
        Some("crushed-drums") => (48_000, &[]),
        // 1 s holds two beats of the same loop, each drum at its place in
        // the stereo field.
        Some("panned-drums") => (48_000, &[]),
        // 1 s holds two beats at 120 BPM: all four rings, each on its own
        // drum. The rings against four Euclidean Rhythms are checked in
        // `tests/euclidean_rings.rs`.
        Some("euclidean-rings") => (48_000, &[]),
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

/// A control range as (min, max).
type Span = (f32, f32);

/// One row of [`SCALE_RANGES`]: file, module path, factor range, offset range.
type ScaleRow = (&'static str, &'static [u32], Span, Span);

/// Scale's factor ranges, as (min, max), for the table below.
const TENTH: Span = (-0.1, 0.1);
/// -0.01 to 0.01, for a vibrato depth.
const HUNDREDTH: Span = (-0.01, 0.01);
/// -1 to 1, Scale's default range for both parameters.
const ONE: Span = (-1.0, 1.0);
/// -5 to 5, the first listed range that holds a factor of 3 or 4.
const FIVE: Span = (-5.0, 5.0);
/// 0 to 1, for a depth that never flips.
const UNIT: Span = (0.0, 1.0);

/// The range each Scale in the shipped and dev patches should load on:
/// (file, module path, factor range, offset range). The path is the
/// module's id, after the ids of the sub-patch instances that hold it.
/// Written by hand from the migration (ADR-0072), so a saved range that
/// goes missing, or a value that opens on a wider range, fails.
const SCALE_RANGES: &[ScaleRow] = &[
    ("crates/loom-app/library/Synth voice.ron", &[5], ONE, ONE),
    ("crates/loom-app/library/Synth voice.ron", &[12], ONE, ONE),
    ("examples/dev/all-modules.ron", &[13], ONE, ONE),
    ("examples/dev/check-loud-noise.ron", &[2], FIVE, ONE),
    ("examples/dev/check-modulated.ron", &[6], ONE, ONE),
    ("examples/dev/number-lines.ron", &[7], ONE, ONE),
    ("examples/dev/number-lines.ron", &[10], FIVE, ONE),
    ("examples/patches/chord-sequencer.ron", &[6], TENTH, ONE),
    ("examples/patches/fm-feedback-delay1.ron", &[5], TENTH, ONE),
    ("examples/patches/fm-feedback.ron", &[5], TENTH, ONE),
    ("examples/patches/lfo-phase-spread.ron", &[7], ONE, ONE),
    ("examples/patches/nested-subtractive.ron", &[2, 5, 5], ONE, ONE),
    ("examples/patches/phase-mod.ron", &[5], UNIT, ONE),
    ("examples/patches/plucked-string.ron", &[8], ONE, ONE),
    ("examples/patches/polysynth-large.ron", &[7], ONE, ONE),
    ("examples/patches/polysynth-large.ron", &[11], TENTH, ONE),
    ("examples/patches/polysynth-large.ron", &[13], ONE, ONE),
    ("examples/patches/polysynth-large.ron", &[21], ONE, ONE),
    ("examples/patches/polysynth-large.ron", &[25], TENTH, ONE),
    ("examples/patches/polysynth-large.ron", &[27], ONE, ONE),
    ("examples/patches/polysynth-large.ron", &[35], ONE, ONE),
    ("examples/patches/polysynth-large.ron", &[39], TENTH, ONE),
    ("examples/patches/polysynth-large.ron", &[41], ONE, ONE),
    ("examples/patches/polysynth-large.ron", &[49], ONE, ONE),
    ("examples/patches/polysynth-large.ron", &[53], TENTH, ONE),
    ("examples/patches/polysynth-large.ron", &[55], ONE, ONE),
    ("examples/patches/polysynth-large.ron", &[87], HUNDREDTH, ONE),
    ("examples/patches/polysynth-large.ron", &[89], HUNDREDTH, ONE),
    ("examples/patches/polysynth-large.ron", &[91], ONE, ONE),
    ("examples/patches/polysynth-large.ron", &[96], HUNDREDTH, ONE),
    ("examples/patches/polysynth.ron", &[6], TENTH, ONE),
    ("examples/patches/subtractive.ron", &[6], ONE, ONE),
    ("examples/patches/synth-voice.ron", &[2, 5], ONE, ONE),
    ("examples/patches/synth-voice.ron", &[2, 12], ONE, ONE),
    ("examples/patches/vibrato.ron", &[3, 8], ONE, ONE),
];

/// Every Scale in the example patches, the dev patches, and the app's
/// library loads on the range [`SCALE_RANGES`] gives it, read from the
/// controller after loading, and loading says nothing about a range. Every
/// Scale found must be in the table, so a new one gets a row. So no Scale
/// that replaced a Multiply or an Add (ADR-0072) opens on another range
/// than its author meant (control-ranges.md, rule 7).
#[test]
fn every_example_scale_loads_on_its_intended_range() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dev = std::fs::read_dir(root.join("examples/dev"))
        .expect("examples/dev")
        .map(|entry| entry.expect("a folder entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "ron"));
    let library = root.join("crates/loom-app/library/Synth voice.ron");
    let mut files: Vec<PathBuf> = example_patches().into_iter().chain(dev).chain([library]).collect();
    files.sort();
    let factor = loom_modules::level::SCALE.param_index("factor").unwrap();
    let offset = loom_modules::level::SCALE.param_index("offset").unwrap();
    let mut found = Vec::new();
    for path in files {
        let patch = common::load_patch(&path);
        let mut parts = create_engine(loom_modules::registry(), EngineConfig::with_sample_rate(SAMPLE_RATE));
        let mut ids = loom_patch::FlatIds::new();
        let notes = patch
            .load_with_ids(&mut parts.controller, &mut ids)
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        let ranges: Vec<String> = notes
            .iter()
            .map(ToString::to_string)
            .filter(|note| note.contains("range"))
            .collect();
        assert!(ranges.is_empty(), "{}: {ranges:?}", path.display());
        let file = path
            .strip_prefix(&root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        for (id, node) in parts.controller.graph().nodes() {
            if node.descriptor.id != loom_modules::level::SCALE.id {
                continue;
            }
            let module_path = ids.path_of(id).expect("every module has a path");
            let at = format!("{file} module {module_path}");
            let row = SCALE_RANGES
                .iter()
                .find(|(f, p, ..)| *f == file && *p == module_path.0.as_slice())
                .unwrap_or_else(|| panic!("{at} is a Scale with no row in SCALE_RANGES"));
            let range = |(min, max)| Some(loom_core::ParamRange::new(min, max));
            assert_eq!(node.range(factor), range(row.2), "{at}: factor");
            assert_eq!(node.range(offset), range(row.3), "{at}: offset");
            found.push((row.0, row.1));
        }
    }
    let missing: Vec<_> = SCALE_RANGES
        .iter()
        .filter(|(f, p, ..)| !found.contains(&(*f, *p)))
        .map(|(f, p, ..)| format!("{f} {p:?}"))
        .collect();
    assert!(missing.is_empty(), "rows with no Scale: {missing:?}");
}

/// The Note Readout example names the note a key plays: while middle C is
/// held, its first Number reads "C4" and its second "261.6 Hz", and its
/// third shows a level above silence. Each Number has a cable, so none
/// reads "Not connected" (panel-widgets.md, Number module).
#[test]
fn the_note_readout_example_names_the_played_note() {
    use loom_core::PanelRead;
    use loom_patch::{FlatIds, ModulePath};
    let config = EngineConfig {
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(SAMPLE_RATE)
    };
    let mut parts = create_engine(loom_modules::registry(), config);
    let mut ids = FlatIds::new();
    common::load_patch(&patch_path("note-readout.ron"))
        .load_with_ids(&mut parts.controller, &mut ids)
        .expect("the example loads");
    // Middle C, held past the end of the render.
    let note = Note {
        note: 60,
        on: 240,
        off: 9_600,
    };
    render(&mut parts, 4_800, 256, &[note]);
    let text = loom_modules::display::NUMBER.displays[0]
        .text
        .expect("Number forms its own text");
    // The text as the app forms it: from the display table alone, with the
    // choice the module played, `shown_as`, as its third value. The knob's
    // choice is 0 (Value) here, so a Number that read it would write a
    // number, not its saved choice.
    let shown = |id: u32, show: f32| {
        let module = ids.get(&ModulePath(vec![id])).expect("a Number in the example");
        let read = |index| parts.controller.display(module, index).expect("a display value");
        assert_eq!(read(2), show, "Number {id} plays its saved Show as");
        text(&PanelRead {
            displays: &[read(0), read(1), read(2)],
            params: &[0.0],
            tempo: 120.0,
            quarters_per_bar: 4.0,
        })
    };
    // The saved Show as values: Note is 1, Pitch in Hz 2, Peak dB 3.
    assert_eq!(shown(6, 1.0), "C4");
    assert_eq!(shown(7, 2.0), "261.6 Hz");
    let level = shown(8, 3.0);
    assert!(level.ends_with(" dB") && level != "−∞ dB", "{level}");
}
