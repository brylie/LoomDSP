//! Golden-audio tests for every example patch (#93, NFR-OSS-05).
//!
//! Each patch in `patch-library/patches/` and `examples/held/` runs its performance ([`performance`])
//! through the engine, and its stereo output is compared with
//! `tests/reference/patches/<name>.wav`. A change that keeps every module
//! correct can still change how a patch sounds, for example through the
//! compiler's feedback-loop handling; these tests catch it.
//!
//! The render is also played in several host buffer sizes, which must give
//! bit-identical output (AGENTS.md hard rule 2). After an intended change,
//! update the files with `KUDELMA_UPDATE_REFERENCES=1 cargo test -p
//! kudelma-modules --test integration patches::`, listen to them, and commit
//! them.

use crate::common;

use common::{Note, SAMPLE_RATE, assert_parts_hold_each_case_once, held_folder, in_part, in_parts, patch_path, render};
use kudelma_core::{EngineConfig, OutputSafety, create_engine, param_index};
use kudelma_modules::{display, level};
use kudelma_test::check_channels;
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
/// soon as it is added: the library's, and the ones kept outside it because
/// they use an instrument held back (patch-library.md, What is left out).
fn example_patches() -> Vec<PathBuf> {
    let mut patches: Vec<PathBuf> = [patch_path(""), held_folder()].iter().flat_map(|f| ron_in(f)).collect();
    patches.sort_by_key(|path| path.file_name().map(ToOwned::to_owned));
    patches
}

/// The patch files in `folder`.
fn ron_in(folder: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(folder)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", folder.display()))
        .map(|entry| entry.expect("a folder entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == "ron"))
        .collect()
}

/// True when the patch at `path` uses something held back: a module, a
/// choice, or an assignment that can move a parameter to a held choice.
fn uses_what_is_held(path: &Path) -> bool {
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::with_sample_rate(SAMPLE_RATE));
    common::load_patch(path)
        .load_into(&mut parts.controller)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let graph = parts.controller.graph();
    let holds = graph.nodes().any(|(_, node)| {
        let mut params = node.descriptor.params.iter().zip(&node.params);
        node.descriptor.is_held_back()
            || params.any(|(spec, value)| spec.options.held_back.contains(&((value - spec.min).round() as u32)))
    });
    let moves = graph.assignments().any(|(_, assignment)| {
        let node = graph.node(assignment.target).expect("the target is in the patch");
        !node.descriptor.params[assignment.param].options.held_back.is_empty()
    });
    holds || moves
}

/// The library offers no patch with an instrument held back. Every patch
/// kept outside it uses one, so a patch comes back with its instrument.
#[test]
fn the_library_uses_nothing_held_back() {
    let app = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../kudelma-app/library");
    for path in ron_in(&patch_path("")).into_iter().chain(ron_in(&app)) {
        assert!(!uses_what_is_held(&path), "{}", path.display());
    }
    let kept = ron_in(&held_folder());
    assert!(!kept.is_empty());
    for path in kept {
        assert!(uses_what_is_held(&path), "{}", path.display());
    }
}

/// Render length in frames and the MIDI notes to send.
fn performance(patch: &Path) -> (usize, &'static [Note]) {
    match patch.file_stem().and_then(|name| name.to_str()) {
        Some("glass-chords" | "polysynth" | "polysynth-large" | "string-section-in-a-room") => (DEFAULT_FRAMES, &CHORD),
        // 0.8 s includes several chances to fire the envelope.
        Some("broken-pulse") => (38_400, &[]),
        // 1 s is half a bar at 120 BPM: a kick on beat 1, a snare on beat 2, and
        // four hats.
        Some("drum-voice") => (48_000, &[]),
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
        // 1.5 s holds the first pluck, its first echo on the left a dotted
        // eighth later (0.47 s at 96 BPM), and its second on the right. The
        // next pluck, a half note later, comes at 1.25 s.
        Some("ping-pong-tape") => (72_000, &[]),
        // 1.2 s holds the chord for half a second and three echoes 0.3 s
        // apart, each an octave above the last.
        Some("shimmer-pad") => (57_600, &SLOW_CHORD),
        // 0.8 s holds the first note only. The walk steps at 0 s and 0.625 s;
        // the key change, in bar 2, is checked by the engine tests in
        // `tests/quantise.rs`, not by this render.
        Some("wandering-in-key") => (38_400, &[]),
        // 2 s holds the drone and the start of the pad's 4 s swell. The
        // hour-long run of this patch was checked once by hand, in the
        // practitioner review of 2026-12-12, not by this render.
        Some("drifting-bed") => (96_000, &[]),
        // 2.6 s holds the first heartbeat, which ends at 2 s, and the lead's
        // first note. The voices that listen to the lead, and the hour-long
        // run, were checked once by hand, in the practitioner review of
        // 2026-12-13, not by this render.
        Some("listening-voices") => (124_800, &[]),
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
        // 2 s holds a bar at 120 BPM: the kick on each beat, the 5-step
        // bass line coming round three times, and the hat at x2. The rows
        // drifting against each other are checked in `tests/seq_lanes.rs`.
        Some("polymeter") => (96_000, &[]),
        // 2 s holds a bar at 120 BPM: three beats of the groove, then the
        // last beat, where Stutter stutters a sixteenth.
        Some("broken-beat") => (96_000, &[]),
        // 2 s holds the pendulum's first four strikes, from 0.5 s, and the
        // hall under them. The swing's timing is checked by its own module
        // reference.
        Some("pendulum-bells") => (96_000, &[]),
        // 1 s holds the first notes and five turns of the motor.
        Some("vibraphone-motor") => (48_000, &[]),
        // 1 s holds the first plucks.
        Some("moving-hand") => (48_000, &[]),
        // 2 s holds a bar, with every drum in it.
        Some("wandering-stick") => (96_000, &[]),
        // 2 s holds eight throws and two scrapes there and back.
        Some("hand-on-an-lfo") => (96_000, &[]),
        // 2.4 s holds one bar, with every accent in it.
        Some("shaken-groove") => (115_200, &[]),
        // 2 s holds one swing of the arm, there and back, under the section's first note.
        Some("arm-on-an-lfo") => (96_000, &[]),
        // 1 s holds the first strikes of the garden's four players.
        Some("mallet-garden") => (48_000, &[]),
        // 1 s holds the first three notes of each tour. The order of the
        // instruments is checked in `tests/tours.rs`.
        Some("eight-bells-one-tune" | "six-plucked-strings-one-tune" | "six-bowed-strings-one-tune") => (48_000, &[]),
        // 1.5 s holds the first strum at 84 BPM, and the start of the second.
        Some("harp-lute-and-guitar") => (72_000, &[]),
        // 2 s holds two of the cellos' plucks under the bows, at 76 BPM.
        Some("pizzicato-and-bow") => (96_000, &[]),
        // 2 s holds the first chord at 80 BPM, up to the tambourine.
        Some("pocket-orchestra") => (96_000, &[]),
        // 1.5 s holds four strokes of the drum at 90 BPM, and the cello that
        // follows it. The bow first turns at 6 s.
        Some("drum-draws-the-bow") => (72_000, &[]),
        // 2 s holds the plates as the first bow stroke wakes them.
        Some("bowed-plates") => (96_000, &[]),
        // 1.2 s holds two beats at 102 BPM.
        Some("kalimba-machine") => (57_600, &[]),
        // 2 s holds the first half of the beat at 112 BPM, with every drum.
        Some("six-drums-and-sleigh-bells") => (96_000, &[]),
        // 1 s holds two beats: four of Melody Chain's eighth notes on the string.
        Some("markov-strings") => (48_000, &[]),
        // 2 s holds the first chord's 1.5 s swell. The slow moves of the
        // attractor and the Matrix's turns are checked by their modules'
        // tests, not by this render.
        Some("lorenz-pad") => (96_000, &[]),
        // 1 s holds the first notes of the phrase as the curve opens the
        // table.
        Some("drawn-lead") => (48_000, &[]),
        // 1 s holds two beats of the riff on both voices.
        Some("chaos-groove") => (48_000, &[]),
        // 1 s holds the glissando and the drone as they start.
        Some("shepard-drift") => (48_000, &[]),
        // 1 s holds two beats of the two drums and the start of the riser.
        Some("mandelbrot-kit") => (48_000, &[]),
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
    let mut parts = create_engine(kudelma_modules::registry(), config);
    loaded
        .load_into(&mut parts.controller)
        .unwrap_or_else(|e| panic!("{} is valid: {e}", patch.display()));
    // As every host does before any audio. Without it a wavetable is silent,
    // unless another test of the process built its table (wavetables.md,
    // rule 15).
    parts
        .controller
        .build_levels_now()
        .unwrap_or_else(|e| panic!("{}: its wavetables build: {e}", patch.display()));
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

in_parts!(
    /// Every example patch sounds as its reference does, and the same at
    /// every host buffer size. A patch without a reference fails, with how
    /// to make one.
    every_example_patch_matches_its_reference,
    check_references
);

/// The parts of the reference check together hold every example patch, each
/// once.
#[test]
fn the_reference_parts_hold_every_example_patch() {
    assert_parts_hold_each_case_once(|| example_patches().into_iter().map(|patch| patch.display().to_string()));
}

/// Compares the patches of part `part` ([`in_part`]) with their references,
/// and their renders at each of [`BUFFER_SIZES`] with each other.
fn check_references(part: usize) {
    for patch in &in_part(example_patches().into_iter(), part).collect::<Vec<_>>() {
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
            "{} has no patch in patch-library/patches; remove it",
            path.display()
        );
    }
}

/// A control range as (min, max).
type Span = (f32, f32);

/// One row of [`SCALE_RANGES`]: file, module path, depth range, offset range.
type ScaleRow = (&'static str, &'static [u32], Span, Span);

/// Depth and Offset's depth ranges, as (min, max), for the table below.
const TENTH: Span = (-0.1, 0.1);
/// -0.01 to 0.01, for a vibrato depth.
const HUNDREDTH: Span = (-0.01, 0.01);
/// -1 to 1, Scale's default range for both parameters.
const ONE: Span = (-1.0, 1.0);
/// -5 to 5, the first listed range that holds a depth of 3 or 4.
const FIVE: Span = (-5.0, 5.0);
/// -10 to 10, the widest, for a gain of 10.
const TEN: Span = (-10.0, 10.0);
/// 0 to 1, for a depth that never flips.
const UNIT: Span = (0.0, 1.0);

/// The range each Scale in the shipped and dev patches should load on:
/// (file, module path, depth range, offset range). The path is the
/// module's id, after the ids of the sub-patch instances that hold it.
/// Written by hand from the migration (ADR-0072), so a saved range that
/// goes missing, or a value that opens on a wider range, fails.
const SCALE_RANGES: &[ScaleRow] = &[
    ("crates/kudelma-app/library/Synth voice.ron", &[5], ONE, ONE),
    ("crates/kudelma-app/library/Synth voice.ron", &[12], ONE, ONE),
    ("examples/dev/blank-info.ron", &[6], ONE, ONE),
    ("examples/dev/check-loud-noise.ron", &[2], FIVE, ONE),
    ("examples/dev/check-modulated.ron", &[6], ONE, ONE),
    ("examples/dev/number-lines.ron", &[7], ONE, ONE),
    ("examples/dev/number-lines.ron", &[10], FIVE, ONE),
    ("patch-library/patches/chord-sequencer.ron", &[6], TENTH, ONE),
    ("patch-library/patches/cross-modulated-pair.ron", &[5, 14], ONE, ONE),
    ("patch-library/patches/cross-modulated-pair.ron", &[5, 17], ONE, ONE),
    ("patch-library/patches/endless-glissando.ron", &[5, 7], ONE, ONE),
    ("patch-library/patches/endless-glissando.ron", &[5, 10, 4], ONE, ONE),
    ("patch-library/patches/envelope-filter.ron", &[5, 4], ONE, ONE),
    ("patch-library/patches/envelope-filter.ron", &[5, 5], ONE, ONE),
    ("patch-library/patches/fm-feedback-delay1.ron", &[5], TENTH, ONE),
    ("patch-library/patches/fm-feedback.ron", &[5], TENTH, ONE),
    ("patch-library/patches/harmonic-tremolo.ron", &[5, 5], ONE, ONE),
    ("patch-library/patches/lfo-drawn-curve.ron", &[5], ONE, ONE),
    ("patch-library/patches/lfo-phase-spread.ron", &[7], ONE, ONE),
    ("patch-library/patches/nested-subtractive.ron", &[2, 5, 5], ONE, ONE),
    ("patch-library/patches/phase-mod.ron", &[5], UNIT, ONE),
    ("patch-library/patches/plucked-string.ron", &[8], ONE, ONE),
    ("patch-library/patches/polysynth-large.ron", &[7], ONE, ONE),
    ("patch-library/patches/polysynth-large.ron", &[11], TENTH, ONE),
    ("patch-library/patches/polysynth-large.ron", &[13], ONE, ONE),
    ("patch-library/patches/polysynth-large.ron", &[21], ONE, ONE),
    ("patch-library/patches/polysynth-large.ron", &[25], TENTH, ONE),
    ("patch-library/patches/polysynth-large.ron", &[27], ONE, ONE),
    ("patch-library/patches/polysynth-large.ron", &[35], ONE, ONE),
    ("patch-library/patches/polysynth-large.ron", &[39], TENTH, ONE),
    ("patch-library/patches/polysynth-large.ron", &[41], ONE, ONE),
    ("patch-library/patches/polysynth-large.ron", &[49], ONE, ONE),
    ("patch-library/patches/polysynth-large.ron", &[53], TENTH, ONE),
    ("patch-library/patches/polysynth-large.ron", &[55], ONE, ONE),
    ("patch-library/patches/polysynth-large.ron", &[87], HUNDREDTH, ONE),
    ("patch-library/patches/polysynth-large.ron", &[89], HUNDREDTH, ONE),
    ("patch-library/patches/polysynth-large.ron", &[91], ONE, ONE),
    ("patch-library/patches/polysynth-large.ron", &[96], HUNDREDTH, ONE),
    ("patch-library/patches/polysynth.ron", &[6], TENTH, ONE),
    ("patch-library/patches/string-model.ron", &[5, 16], ONE, ONE),
    ("patch-library/patches/subtractive.ron", &[6], ONE, ONE),
    ("patch-library/patches/drum-voice.ron", &[5, 6], ONE, ONE),
    ("patch-library/patches/drum-voice.ron", &[6, 6], ONE, ONE),
    ("patch-library/patches/drum-voice.ron", &[7, 6], ONE, ONE),
    ("patch-library/patches/broken-beat.ron", &[6, 6], ONE, ONE),
    ("patch-library/patches/broken-beat.ron", &[7, 6], ONE, ONE),
    ("patch-library/patches/broken-beat.ron", &[8, 6], ONE, ONE),
    ("patch-library/patches/fm-operator.ron", &[2, 7], ONE, ONE),
    ("patch-library/patches/fm-operator.ron", &[2, 13], FIVE, ONE),
    ("patch-library/patches/fm-operator.ron", &[3, 7], ONE, ONE),
    ("patch-library/patches/fm-operator.ron", &[3, 13], FIVE, ONE),
    ("patch-library/patches/synth-voice.ron", &[2, 5], ONE, ONE),
    ("patch-library/patches/synth-voice.ron", &[2, 12], ONE, ONE),
    ("patch-library/patches/vibrato.ron", &[3, 8], ONE, ONE),
    ("patch-library/patches/chaos-groove.ron", &[4], ONE, ONE),
    ("patch-library/patches/chaos-groove.ron", &[15, 7], ONE, ONE),
    ("patch-library/patches/chaos-groove.ron", &[15, 13], FIVE, ONE),
    ("patch-library/patches/chaos-groove.ron", &[16, 7], ONE, ONE),
    ("patch-library/patches/chaos-groove.ron", &[16, 13], FIVE, ONE),
    ("patch-library/patches/chaos-groove.ron", &[21], ONE, ONE),
    ("patch-library/patches/drawn-lead.ron", &[9, 4], ONE, ONE),
    ("patch-library/patches/drawn-lead.ron", &[9, 5], ONE, ONE),
    ("patch-library/patches/lorenz-pad.ron", &[13], ONE, ONE),
    ("patch-library/patches/lorenz-pad.ron", &[14], ONE, ONE),
    ("patch-library/patches/lorenz-pad.ron", &[15, 5], ONE, ONE),
    ("patch-library/patches/mandelbrot-kit.ron", &[7], ONE, ONE),
    ("patch-library/patches/mandelbrot-kit.ron", &[8, 6], ONE, ONE),
    ("patch-library/patches/mandelbrot-kit.ron", &[9, 6], ONE, ONE),
    ("patch-library/patches/markov-strings.ron", &[4, 16], ONE, ONE),
    ("patch-library/patches/markov-strings.ron", &[6], ONE, ONE),
    ("patch-library/patches/pendulum-bells.ron", &[7, 7], ONE, ONE),
    ("patch-library/patches/pendulum-bells.ron", &[7, 13], FIVE, ONE),
    ("patch-library/patches/pendulum-bells.ron", &[8, 7], ONE, ONE),
    ("patch-library/patches/pendulum-bells.ron", &[8, 13], FIVE, ONE),
    ("patch-library/patches/pendulum-bells.ron", &[9, 7], ONE, ONE),
    ("patch-library/patches/pendulum-bells.ron", &[9, 13], FIVE, ONE),
    ("patch-library/patches/pendulum-bells.ron", &[10, 7], ONE, ONE),
    ("patch-library/patches/pendulum-bells.ron", &[10, 13], FIVE, ONE),
    ("patch-library/patches/shepard-drift.ron", &[2, 7], ONE, ONE),
    ("patch-library/patches/shepard-drift.ron", &[2, 10, 4], ONE, ONE),
    ("patch-library/patches/shepard-drift.ron", &[4, 14], ONE, ONE),
    ("patch-library/patches/shepard-drift.ron", &[4, 17], ONE, ONE),
    ("patch-library/patches/shepard-drift.ron", &[10], ONE, ONE),
    ("examples/held/bowed-plates.ron", &[6], TENTH, ONE),
    ("examples/held/bowed-plates.ron", &[9], TEN, ONE),
    ("examples/held/pizzicato-and-bow.ron", &[7], ONE, ONE),
    ("examples/held/pizzicato-and-bow.ron", &[11], HUNDREDTH, ONE),
    ("examples/held/six-bowed-strings-one-tune.ron", &[6], ONE, ONE),
    ("patch-library/patches/six-plucked-strings-one-tune.ron", &[6], ONE, ONE),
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
        .filter(|path| path.extension().is_some_and(|ext| ext == "ron"))
        // Written on demand from the registry and ignored by Git, so it is
        // there only on machines that wrote it.
        .filter(|path| !path.ends_with("all-modules.ron"));
    let library = root.join("crates/kudelma-app/library/Synth voice.ron");
    let mut files: Vec<PathBuf> = example_patches().into_iter().chain(dev).chain([library]).collect();
    files.sort();
    let depth = param_index!(level::SCALE, "depth");
    let offset = param_index!(level::SCALE, "offset");
    let mut found = Vec::new();
    for path in files {
        let patch = common::load_patch(&path);
        let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::with_sample_rate(SAMPLE_RATE));
        let mut ids = kudelma_patch::FlatIds::new();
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
            if node.descriptor.id != level::SCALE.id {
                continue;
            }
            let module_path = ids.path_of(id).expect("every module has a path");
            let at = format!("{file} module {module_path}");
            // A copy in a stack loads as copy 0 does, so it takes copy 0's
            // row (sub-patches.md, Copies in the editor).
            let copy0 = module_path
                .without_copies()
                .map_or_else(|| module_path.clone(), |(path, _)| path);
            let row = SCALE_RANGES
                .iter()
                .find(|(f, p, ..)| *f == file && *p == copy0.0.as_slice())
                .unwrap_or_else(|| panic!("{at} is a Depth and Offset with no row in SCALE_RANGES"));
            let range = |(min, max)| Some(kudelma_core::ParamRange::new(min, max));
            assert_eq!(node.range(depth), range(row.2), "{at}: depth");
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
/// reads "Not connected" (panel-widgets.md, Number Display module).
#[test]
fn the_note_readout_example_names_the_played_note() {
    use kudelma_core::PanelRead;
    use kudelma_patch::{FlatIds, ModulePath};
    let config = EngineConfig {
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(SAMPLE_RATE)
    };
    let mut parts = create_engine(kudelma_modules::registry(), config);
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
    let text = display::NUMBER.displays[0].text.expect("Number forms its own text");
    // The text as the app forms it: from the display table alone, with the
    // choice the module played, `shown_as`, as its third value. The knob's
    // choice is 0 (Value) here, so a Number that read it would write a
    // number, not its saved choice.
    let shown = |id: u32, show: f32| {
        let module = ids.get(&ModulePath(vec![id])).expect("a Number in the example");
        let read = |index| parts.controller.display(module, index).expect("a display value");
        assert_eq!(read(2), show, "Number {id} plays its saved Show as");
        text(&PanelRead {
            data: &[],
            displays: &[read(0), read(1), read(2)],
            params: &[0.0],
            tempo: 120.0,
            quarters_per_bar: 4.0,
            inputs_cabled: 0,
            link: None,
        })
    };
    // The saved Show as values: Note is 1, Pitch in Hz 2, Peak dB 3.
    assert_eq!(shown(6, 1.0), "C4");
    assert_eq!(shown(7, 2.0), "261.6 Hz");
    let level = shown(8, 3.0);
    assert!(level.ends_with(" dB") && level != "−∞ dB", "{level}");
}
