//! Chord Sequencer's voice leading (ADR-0082). Spec:
//! `docs/design/p2-modules.md`, Chord Sequencer, Voice leading. Every test
//! runs at block sizes 1, 77, and 512, at 1 kHz, so a step is entered on a
//! known frame.

use kudelma_core::scale::Tuning;
use kudelma_core::{Chord, ChordEntry, ChordRoot, ChordShape, Lane, NoteName, Pattern, SlotData, TransportSettings};
use kudelma_core::{data, input, output, param};
use kudelma_modules::note::CHORD_SEQUENCER;
use kudelma_test::{Harness, Render, Signal};
use std::sync::Arc;

/// Frames in a render.
const FRAMES: usize = 1_000;

/// Output voices at the default.
const VOICES: usize = 8;

/// The 12-equal pitch of `class` in octave `octave`, octave 0 holding middle
/// C.
fn p(class: usize, octave: i32) -> f32 {
    Tuning::EQUAL_12.pitch_of(class, octave)
}

/// The chord of root `root` and shape `shape`, with no inversion of its own.
fn named(root: &str, shape: &str) -> ChordEntry {
    ChordEntry::Chord(Chord {
        root: ChordRoot::Name(NoteName::parse(root).unwrap()),
        shape: ChordShape::parse(shape).unwrap(),
        inversion: None,
        octave_spread: None,
    })
}

/// A chord lane with these entries, the other steps empty.
fn lane(entries: &[(usize, ChordEntry)]) -> SlotData {
    let mut steps = vec![None; 64];
    for &(step, entry) in entries {
        steps[step] = Some(entry);
    }
    SlotData::Pattern(Arc::new(Pattern::new(vec![Lane::Chords(steps)], Vec::new()).0))
}

/// A one-sample pulse on each of these frames.
fn pulses(at: &[usize]) -> Signal {
    let at = at.to_vec();
    Signal::from_fn(move |f| if at.contains(&f) { 1.0 } else { 0.0 })
}

/// The pitches sounding at `frame`, from the highest.
fn sounding(render: &Render, frame: usize) -> Vec<f32> {
    let mut pitches: Vec<f32> = (0..VOICES)
        .filter(|&v| render.voice_output(output!(CHORD_SEQUENCER, "gate"), v, 0)[frame] > 0.5)
        .map(|v| render.voice_output(output!(CHORD_SEQUENCER, "pitch"), v, 0)[frame])
        .collect();
    pitches.sort_by(|a, b| b.total_cmp(a));
    pitches
}

/// The voice sounding `pitch` at `frame`.
fn voice_of(render: &Render, pitch: f32, frame: usize) -> Option<usize> {
    (0..VOICES).find(|&v| {
        render.voice_output(output!(CHORD_SEQUENCER, "gate"), v, 0)[frame] > 0.5
            && render.voice_output(output!(CHORD_SEQUENCER, "pitch"), v, 0)[frame] == pitch
    })
}

/// C major, A minor, F major and G 7 on steps 1 to 4, all written in root
/// position: the specification's worked example.
fn worked_example() -> [(usize, ChordEntry); 4] {
    [
        (0, named("C", "major")),
        (1, named("A", "minor")),
        (2, named("F", "major")),
        (3, named("G", "7")),
    ]
}

/// The worked example's pitches, worked by hand in the specification, from
/// the highest: C4 E4 G4, C4 E4 A4, C4 F4 A4, B3 D4 F4 G4.
fn worked_pitches() -> [Vec<f32>; 4] {
    [
        vec![p(7, 0), p(4, 0), p(0, 0)],
        vec![p(9, 0), p(4, 0), p(0, 0)],
        vec![p(9, 0), p(5, 0), p(0, 0)],
        vec![p(7, 0), p(5, 0), p(2, 0), p(11, -1)],
    ]
}

/// A Chord Sequencer at its defaults, voice leading on, over `entries`, in
/// Clock mode, clocked on `clocks`, with `gate` held high.
fn clocked(entries: &[(usize, ChordEntry)], clocks: &[usize]) -> Harness {
    Harness::new(&CHORD_SEQUENCER)
        .sample_rate(1_000.0)
        .frames(FRAMES)
        .data(data!(CHORD_SEQUENCER, "chords"), lane(entries))
        .param(param!(CHORD_SEQUENCER, "read"), 1.0)
        .input(input!(CHORD_SEQUENCER, "clock"), pulses(clocks))
        .input(input!(CHORD_SEQUENCER, "gate"), Signal::constant(1.0))
}

/// Voice leading is on for a new module.
#[test]
fn voice_leading_is_on_by_default() {
    let key = param!(CHORD_SEQUENCER, "voice_leading");
    assert_eq!(CHORD_SEQUENCER.params[key.index()].default, 1.0);
}

/// The worked example plays the pitches the specification works out by
/// hand, and the notes two chords share keep their voices.
#[test]
fn the_worked_example_plays_its_voicings() {
    let render = clocked(&worked_example(), &[0, 200, 400, 600]).check_block_sizes();
    for (bar, pitches) in worked_pitches().iter().enumerate() {
        assert_eq!(&sounding(&render, bar * 200 + 100), pitches, "step {}", bar + 1);
    }
    for (pitch, from) in [
        (p(0, 0), 100),
        (p(4, 0), 100),
        (p(0, 0), 300),
        (p(9, 0), 300),
        (p(5, 0), 500),
    ] {
        assert!(voice_of(&render, pitch, from).is_some(), "{pitch} sounds at {from}");
        assert_eq!(
            voice_of(&render, pitch, from),
            voice_of(&render, pitch, from + 200),
            "{pitch} keeps its voice"
        );
    }
}

/// Select mode, which jumps straight to a step, plays each step with the
/// same notes as a run from the first step: the voicing comes from the lane,
/// never from what played before.
#[test]
fn a_jump_plays_the_same_notes_as_a_run() {
    for (step, pitches) in worked_pitches().iter().enumerate() {
        let select = (step as f32 + 0.5) / 4.0;
        let render = Harness::new(&CHORD_SEQUENCER)
            .sample_rate(1_000.0)
            .frames(FRAMES)
            .data(data!(CHORD_SEQUENCER, "chords"), lane(&worked_example()))
            .param(param!(CHORD_SEQUENCER, "read"), 2.0)
            .input(input!(CHORD_SEQUENCER, "select"), Signal::constant(select))
            .input(input!(CHORD_SEQUENCER, "gate"), Signal::constant(1.0))
            .check_block_sizes();
        assert_eq!(&sounding(&render, 500), pitches, "step {}", step + 1);
    }
}

/// A step's own inversion is kept, and voice leading only moves it by whole
/// octaves: A minor in root position after C major is A3 C4 E4.
#[test]
fn a_steps_own_inversion_is_kept() {
    let a_minor = match named("A", "minor") {
        ChordEntry::Chord(chord) => ChordEntry::Chord(Chord {
            inversion: Some(0),
            ..chord
        }),
        ChordEntry::Rest => unreachable!(),
    };
    let render = clocked(&[(0, named("C", "major")), (1, a_minor)], &[0, 200]).check_block_sizes();
    assert_eq!(sounding(&render, 300), [p(4, 0), p(0, 0), p(9, -1)]);
}

/// A rest between two chords is passed over: the chord after it is voiced
/// from the chord before it, and the rest plays nothing.
#[test]
fn a_rest_is_passed_over() {
    let entries = [
        (0, named("C", "major")),
        (1, ChordEntry::Rest),
        (2, named("A", "minor")),
    ];
    let render = clocked(&entries, &[0, 200, 400]).check_block_sizes();
    assert!(sounding(&render, 300).is_empty(), "the rest plays nothing");
    assert_eq!(sounding(&render, 500), [p(9, 0), p(4, 0), p(0, 0)]);
}

/// The step back from the last chord to the first is not smoothed: the first
/// chord plays its own voicing each time round.
#[test]
fn the_loop_starts_again_at_the_anchor() {
    let render = clocked(&worked_example(), &[0, 200, 400, 600, 800]).check_block_sizes();
    assert_eq!(sounding(&render, 900), worked_pitches()[0]);
}

/// With voice leading off, every chord plays as it is written: A minor in
/// root position is A4 C5 E5, where voice leading gives C4 E4 A4.
#[test]
fn off_plays_each_chord_as_written() {
    let render = clocked(&worked_example(), &[0, 200])
        .param(param!(CHORD_SEQUENCER, "voice_leading"), 0.0)
        .check_block_sizes();
    assert_eq!(sounding(&render, 300), [p(4, 1), p(0, 1), p(9, 0)]);
}

/// The example patch `chord-sequencer.ron` plays C, A minor, F and G7, one a
/// bar at 120 BPM in 4/4, voiced by voice leading, and back to C. Each chord
/// keeps the voices of the notes it shares with the one before.
#[test]
fn the_example_plays_its_progression() {
    let patch = kudelma_patch::Patch::from_ron(include_str!("../../../patch-library/patches/chord-sequencer.ron"))
        .expect("the example reads");
    let module = patch
        .modules
        .iter()
        .find(|m| m.kind == CHORD_SEQUENCER.kind())
        .expect("one Chord Sequencer");
    let Some(kudelma_patch::PatchData::Inline(chords)) = module.data.get("chords") else {
        panic!("the chords are written in the patch");
    };
    let mut harness = Harness::new(&CHORD_SEQUENCER)
        .sample_rate(1_000.0)
        .frames(9_000)
        .data(data!(CHORD_SEQUENCER, "chords"), chords.value())
        .transport(TransportSettings::default());
    for (name, value) in &module.params {
        let key = CHORD_SEQUENCER
            .param_keys()
            .find(|key| key.name() == name)
            .expect("a Chord Sequencer parameter");
        let value = CHORD_SEQUENCER.params[key.index()].read_saved(value).expect("a value");
        harness = harness.param(key, value);
    }
    let render = harness.check_block_sizes();
    // The middle of each bar, then the first bar again.
    let bars = [1_000, 3_000, 5_000, 7_000, 8_500];
    let mut table = worked_pitches().to_vec();
    table.push(worked_pitches()[0].clone());
    for (&frame, pitches) in bars.iter().zip(&table) {
        assert_eq!(&sounding(&render, frame), pitches, "frame {frame}");
    }
    for (pitch, bar) in [
        (p(0, 0), 0),
        (p(4, 0), 0),
        (p(0, 0), 1),
        (p(9, 0), 1),
        (p(5, 0), 2),
        (p(7, 0), 3),
    ] {
        let (from, to) = (bars[bar], bars[bar + 1]);
        assert!(voice_of(&render, pitch, from).is_some(), "{pitch} sounds at {from}");
        assert_eq!(
            voice_of(&render, pitch, from),
            voice_of(&render, pitch, to),
            "{pitch} keeps its voice"
        );
    }
}
