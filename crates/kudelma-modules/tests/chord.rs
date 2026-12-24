//! Chord acceptance checks (#679). Spec: `docs/design/p2-modules.md`, Chord.
//! Every test with `check_block_sizes` runs at block sizes 1, 77, and 512.
//! Most run at 1 kHz in Clock mode, with a clock pulse on chosen frames, so a
//! step is entered on a known frame.

use crate::common;
use kudelma_core::scale::BuiltIn;
use kudelma_core::scale::{Scale, ScaleSet, Tuning};
use kudelma_core::{
    Chord, ChordEntry, ChordRoot, ChordShape, Lane, NoteName, Pattern, ScaleTables, SlotData, TransportSettings, data,
    data_index, display, input, output, param,
};
use kudelma_core::{EngineConfig, EngineParts, ModuleId, OutputSafety, Step, TimeSignature};
use kudelma_modules::note::CHORD;
use kudelma_modules::pitch::SCALE;
use kudelma_modules::{io, math, midi, note, phase, pitch, voice};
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

/// The chord of root `root` and shape `shape`, at the module's voicing.
fn named(root: &str, shape: &str) -> ChordEntry {
    ChordEntry::Chord(Chord {
        root: ChordRoot::Name(NoteName::parse(root).unwrap()),
        shape: ChordShape::parse(shape).unwrap(),
        inversion: None,
        octave_spread: None,
    })
}

/// `entry` with its own inversion.
fn inverted(entry: ChordEntry, inversion: u8) -> ChordEntry {
    match entry {
        ChordEntry::Chord(chord) => ChordEntry::Chord(Chord {
            inversion: Some(inversion),
            ..chord
        }),
        ChordEntry::Rest => ChordEntry::Rest,
    }
}

/// Scale step `degree` with shape `shape`.
fn degree(degree: u8, shape: &str) -> ChordEntry {
    ChordEntry::Chord(Chord {
        root: ChordRoot::Degree(degree),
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

/// 12 equal divisions with one scale of these classes, root 0.
fn tables(classes: &[usize]) -> ScaleTables {
    ScaleTables {
        tuning: Tuning::EQUAL_12,
        scales: ScaleSet::new(&[Scale::from_classes(0, classes)]).unwrap(),
    }
}

/// A one-sample pulse on each of these frames.
fn pulses(at: &[usize]) -> Signal {
    let at = at.to_vec();
    Signal::from_fn(move |f| if at.contains(&f) { 1.0 } else { 0.0 })
}

/// Chord at 1 kHz in Clock mode over `entries`, clocked on `clocks`, with
/// `gate` held high.
fn clocked(entries: &[(usize, ChordEntry)], clocks: &[usize]) -> Harness {
    Harness::new(&CHORD)
        .sample_rate(1_000.0)
        .frames(FRAMES)
        .data(data!(CHORD, "chords"), lane(entries))
        .param(param!(CHORD, "read"), 1.0)
        .input(input!(CHORD, "clock"), pulses(clocks))
        .input(input!(CHORD, "gate"), Signal::constant(1.0))
}

/// The output voices whose gate is high at `frame`.
fn high(render: &Render, voices: usize, frame: usize) -> Vec<usize> {
    (0..voices)
        .filter(|&v| render.voice_output(output!(CHORD, "gate"), v, 0)[frame] > 0.5)
        .collect()
}

/// The pitches sounding at `frame`, from the highest.
fn sounding(render: &Render, voices: usize, frame: usize) -> Vec<f32> {
    let mut pitches: Vec<f32> = high(render, voices, frame)
        .into_iter()
        .map(|v| render.voice_output(output!(CHORD, "pitch"), v, 0)[frame])
        .collect();
    pitches.sort_by(|a, b| b.total_cmp(a));
    pitches
}

/// The voice sounding `pitch` at `frame`.
fn voice_of(render: &Render, voices: usize, pitch: f32, frame: usize) -> Option<usize> {
    high(render, voices, frame)
        .into_iter()
        .find(|&v| render.voice_output(output!(CHORD, "pitch"), v, 0)[frame] == pitch)
}

/// How many times an output gate rises over frames `from..to`, counting a
/// voice high on `from` after a low frame before it.
fn rises(render: &Render, voices: usize, from: usize, to: usize) -> usize {
    (0..voices)
        .map(|v| {
            let gate = render.voice_output(output!(CHORD, "gate"), v, 0);
            (from.max(1)..to)
                .filter(|&f| gate[f] > 0.5 && gate[f - 1] <= 0.5)
                .count()
        })
        .sum()
}

/// How many times an output gate falls over frames `from..to`.
fn falls(render: &Render, voices: usize, from: usize, to: usize) -> usize {
    (0..voices)
        .map(|v| {
            let gate = render.voice_output(output!(CHORD, "gate"), v, 0);
            (from.max(1)..to)
                .filter(|&f| gate[f] <= 0.5 && gate[f - 1] > 0.5)
                .count()
        })
        .sum()
}

/// Criterion 478, the library item's first change: C major in second
/// inversion (G4 C5 E5) to A minor (A4 C5 E5). C5 and E5 keep their voices
/// with their gates high, G4 gets a note-off, and A4 takes the voice free
/// longest, which is one never used, not the one G4 left.
#[test]
fn shared_pitches_keep_their_voices() {
    let render = clocked(
        &[(0, inverted(named("C", "major"), 2)), (1, named("A", "minor"))],
        &[10, 500],
    )
    .check_block_sizes();
    assert_eq!(sounding(&render, VOICES, 400), [p(4, 1), p(0, 1), p(7, 0)]);
    assert_eq!(sounding(&render, VOICES, 600), [p(4, 1), p(0, 1), p(9, 0)]);
    for pitch in [p(4, 1), p(0, 1)] {
        let voice = voice_of(&render, VOICES, pitch, 400).unwrap();
        assert_eq!(voice_of(&render, VOICES, pitch, 600), Some(voice));
        let gate = render.voice_output(output!(CHORD, "gate"), voice, 0);
        assert!(gate[10..FRAMES].iter().all(|&g| g == 1.0), "{pitch} stays held");
    }
    let g4 = voice_of(&render, VOICES, p(7, 0), 400).unwrap();
    assert_eq!(render.voice_output(output!(CHORD, "gate"), g4, 0)[500], 0.0);
    let a4 = voice_of(&render, VOICES, p(9, 0), 600).unwrap();
    assert_ne!(a4, g4);
    assert!(
        render.voice_output(output!(CHORD, "gate"), a4, 0)[..500]
            .iter()
            .all(|&g| g == 0.0)
    );
    assert_eq!(rises(&render, VOICES, 11, FRAMES), 1);
    assert_eq!(falls(&render, VOICES, 11, FRAMES), 1);
}

/// Criterion 480: the same chord on two steps, an empty step, and a step
/// with an unknown shape send no note-off and no note-on; a Rest sends a
/// note-off for every held pitch, and plays nothing until the next chord.
#[test]
fn only_a_change_sends_events() {
    let unknown = ChordEntry::Chord(Chord {
        shape: ChordShape::Unknown(0),
        ..named("C", "major").chord().unwrap()
    });
    let render = Harness::new(&CHORD)
        .sample_rate(1_000.0)
        .frames(FRAMES)
        .data(
            data!(CHORD, "chords"),
            SlotData::Pattern(Arc::new(
                Pattern::new(
                    vec![Lane::Chords(
                        [
                            Some(named("C", "major")),
                            Some(named("C", "major")),
                            None,
                            Some(unknown),
                            Some(ChordEntry::Rest),
                            None,
                        ]
                        .into_iter()
                        .chain(std::iter::repeat(None))
                        .take(64)
                        .collect(),
                    )],
                    vec!["future".to_string()],
                )
                .0,
            )),
        )
        .param(param!(CHORD, "read"), 1.0)
        .param(param!(CHORD, "steps"), 8.0)
        .input(input!(CHORD, "clock"), pulses(&[10, 100, 200, 300, 400, 500]))
        .input(input!(CHORD, "gate"), Signal::constant(1.0))
        .check_block_sizes();
    assert_eq!(sounding(&render, VOICES, 50), [p(7, 0), p(4, 0), p(0, 0)]);
    assert_eq!(rises(&render, VOICES, 11, 400), 0);
    assert_eq!(falls(&render, VOICES, 11, 400), 0);
    assert_eq!(sounding(&render, VOICES, 350), [p(7, 0), p(4, 0), p(0, 0)]);
    assert!(sounding(&render, VOICES, 450).is_empty(), "a Rest releases");
    assert!(
        sounding(&render, VOICES, 550).is_empty(),
        "an empty step after a Rest stays silent"
    );
}

/// Criterion 481: an empty step plays the last entry at or before it in the
/// lane, wrapping round, in Select mode, after `reset`, and under a backward
/// phase.
#[test]
fn an_empty_step_plays_the_entry_before_it() {
    let entries = [(1, named("F", "major")), (3, named("G", "major"))];
    let f = vec![p(0, 1), p(9, 0), p(5, 0)];
    let g = vec![p(2, 1), p(11, 0), p(7, 0)];
    // Select mode: step 0 wraps round to step 3's G; step 2 plays step 1's F.
    let select = |value: f32| {
        let render = clocked(&entries, &[])
            .param(param!(CHORD, "read"), 2.0)
            .input(input!(CHORD, "select"), Signal::constant(value))
            .check_block_sizes();
        sounding(&render, VOICES, 100)
    };
    assert_eq!(select(0.0), g);
    assert_eq!(select(0.6), f);
    // After `reset` in Phase mode on a cable: step 0, which wraps to G.
    let phase = Signal::from_fn(|f| (f as f32 / 1_000.0 + 0.55).fract());
    let render = clocked(&entries, &[])
        .param(param!(CHORD, "division"), 4.0)
        .input(input!(CHORD, "phase"), phase)
        .input(input!(CHORD, "reset"), pulses(&[300]))
        .check_block_sizes();
    assert_eq!(sounding(&render, VOICES, 100), f, "phase 0.65 is step 2");
    assert_eq!(sounding(&render, VOICES, 350), g, "the reset makes step 0");
    // A backward phase from step 2 into step 1 and on into step 0.
    let backward = Signal::from_fn(|f| 0.74 - f as f32 / 1_000.0);
    let render = clocked(&entries, &[])
        .param(param!(CHORD, "division"), 4.0)
        .input(input!(CHORD, "phase"), backward)
        .check_block_sizes();
    assert_eq!(sounding(&render, VOICES, 10), f);
    assert_eq!(sounding(&render, VOICES, 600), g, "step 0 wraps round to step 3");
}

/// What the chord picker says each cell plays is what Chord plays there:
/// the words and the module both read `Pattern::chord_entry_at`, so a lane
/// with empty steps and a Rest sounds, step by step, as the same lane with
/// each step written out as the entry the words name ("continues A minor",
/// "plays nothing, after a rest"), on the first step too, which wraps
/// (p2-modules.md, The chord picker; ruling 6).
#[test]
fn every_cell_plays_what_its_words_name() {
    let steps = 6;
    let entries = [
        (1, inverted(named("A", "minor"), 1)),
        (3, ChordEntry::Rest),
        (4, named("F", "maj7")),
    ];
    let SlotData::Pattern(pattern) = lane(&entries) else {
        unreachable!("a pattern");
    };
    let named_entries: Vec<(usize, ChordEntry)> = (0..steps)
        .filter_map(|step| pattern.chord_entry_at(0, step, steps).map(|entry| (step, entry)))
        .collect();
    assert_eq!(named_entries.len(), steps, "every step names an entry");
    let played = |entries: &[(usize, ChordEntry)], step: usize| {
        let select = (step as f32 + 0.5) / steps as f32;
        let render = clocked(entries, &[])
            .param(param!(CHORD, "read"), 2.0)
            .param(param!(CHORD, "steps"), steps as f32)
            .input(input!(CHORD, "select"), Signal::constant(select))
            .check_block_sizes();
        sounding(&render, VOICES, 100)
    };
    for step in 0..steps {
        assert_eq!(played(&entries, step), played(&named_entries, step), "step {step}");
    }
    assert!(played(&entries, 3).is_empty(), "the Rest plays nothing");
    assert_eq!(played(&entries, 2), played(&entries, 1), "step 3 continues A minor");
}

/// Criterion 484: with `voices` 1 in Legato, G major to C major sounds C4,
/// the lowest note that arrived, since note-ons go from the highest.
#[test]
fn one_legato_voice_plays_the_bass() {
    let render = clocked(&[(0, named("G", "major")), (1, named("C", "major"))], &[10, 500])
        .param(param!(CHORD, "voices"), 1.0)
        .param(param!(CHORD, "mode"), 2.0)
        .check_block_sizes();
    assert_eq!(sounding(&render, 1, 400), [p(7, 0)]);
    assert_eq!(sounding(&render, 1, 600), [p(0, 0)]);
}

/// With `voices` 1 in Legato, C major 7 to E minor: C4 leaves and nothing
/// arrives, so the voice goes back to a held pitch, E4, legato, with its gate
/// staying high.
#[test]
fn a_legato_voice_falls_back_to_a_held_pitch() {
    let render = clocked(&[(0, named("C", "maj7")), (1, named("E", "minor"))], &[10, 500])
        .param(param!(CHORD, "voices"), 1.0)
        .param(param!(CHORD, "mode"), 2.0)
        .check_block_sizes();
    assert_eq!(sounding(&render, 1, 400), [p(0, 0)]);
    assert_eq!(sounding(&render, 1, 600), [p(4, 0)]);
    let gate = render.voice_output(output!(CHORD, "gate"), 0, 0);
    assert!(gate[10..FRAMES].iter().all(|&g| g == 1.0));
}

/// Criterion 485: C dominant 7 into 3 voices in Oldest mode. C4 steals Bb4,
/// and on that frame the stolen voice's gate is low for one sample, then
/// high with C4. A next step of G minor (G4 Bb4 D5) sounds G4 and D5, and
/// Bb4 stays silent until the next `gate` rise.
#[test]
fn a_stolen_pitch_stays_silent_until_a_rise() {
    let render = clocked(&[(0, named("C", "7")), (1, named("G", "minor"))], &[10, 500])
        .param(param!(CHORD, "voices"), 3.0)
        .input(
            input!(CHORD, "gate"),
            Signal::from_fn(|f| if (800..820).contains(&f) { 0.0 } else { 1.0 }),
        )
        .check_block_sizes();
    assert_eq!(sounding(&render, 3, 400), [p(7, 0), p(4, 0), p(0, 0)]);
    let stolen = voice_of(&render, 3, p(0, 0), 400).unwrap();
    let gate = render.voice_output(output!(CHORD, "gate"), stolen, 0);
    assert_eq!((gate[10], gate[11]), (0.0, 1.0), "one low sample on the steal");
    assert_eq!(render.voice_output(output!(CHORD, "pitch"), stolen, 0)[11], p(0, 0));
    assert_eq!(sounding(&render, 3, 600), [p(2, 1), p(7, 0)]);
    let after = sounding(&render, 3, 900);
    assert!(after.contains(&p(10, 0)), "Bb4 sounds after the rise: {after:?}");
}

/// The frame order: `level` is read before the note-on, so in Quietest mode
/// the voice that is quieter on the frame of the steal is stolen. C major
/// into 2 voices: G4 and E4 take the two voices, and C4 steals one of them.
/// The levels cross on that frame, so a level read after the note-on would
/// steal the other voice.
#[test]
fn quietest_steals_by_this_frames_level() {
    let steal = |quiet_first: bool| {
        let level = move |voice: usize| {
            Signal::from_fn(move |f| {
                let quiet = (f >= 10) == quiet_first;
                if quiet == (voice == 0) { 0.1 } else { 0.9 }
            })
        };
        let render = clocked(&[(0, named("C", "major"))], &[10])
            .param(param!(CHORD, "voices"), 2.0)
            .param(param!(CHORD, "mode"), 1.0)
            .bundle_input(input!(CHORD, "level"), vec![level(0), level(1)])
            .check_block_sizes();
        voice_of(&render, 2, p(0, 0), 100)
    };
    assert_ne!(steal(true), steal(false));
    assert!(steal(true).is_some());
}

/// Criterion 486: a `gate` fall releases every note and a rise strikes the
/// whole chord; a `gate` high on the first frame strikes; a rise on the frame
/// a step is entered strikes only the new chord; a fall on that frame sends
/// no note-on.
#[test]
fn the_gate_strikes_and_releases() {
    let entries = [
        (0, named("C", "major")),
        (1, named("F", "major")),
        (2, named("G", "major")),
    ];
    let gate = Signal::from_fn(|f| match f {
        0..200 => 1.0,
        200..300 => 0.0,
        300..500 => 1.0,
        500..700 => 0.0,
        _ => 1.0,
    });
    let render = Harness::new(&CHORD)
        .sample_rate(1_000.0)
        .frames(FRAMES)
        .data(data!(CHORD, "chords"), lane(&entries))
        .param(param!(CHORD, "read"), 1.0)
        .input(input!(CHORD, "clock"), pulses(&[0, 500, 700]))
        .input(input!(CHORD, "gate"), gate)
        .check_block_sizes();
    assert_eq!(
        sounding(&render, VOICES, 0),
        [p(7, 0), p(4, 0), p(0, 0)],
        "high on the first frame"
    );
    assert!(sounding(&render, VOICES, 250).is_empty());
    assert_eq!(
        sounding(&render, VOICES, 350),
        [p(7, 0), p(4, 0), p(0, 0)],
        "a rise strikes"
    );
    assert!(
        sounding(&render, VOICES, 500).is_empty(),
        "a fall on an entry sends no note-on"
    );
    assert_eq!(rises(&render, VOICES, 450, 700), 0);
    assert_eq!(
        sounding(&render, VOICES, 700),
        [p(2, 1), p(11, 0), p(7, 0)],
        "only the new chord"
    );
    assert_eq!(rises(&render, VOICES, 700, 701), 3, "G4 B4 D5, struck at once");
}

/// Criterion 486, last part: with `gate` unplugged it reads the play gate,
/// so stopping the transport releases the chord.
#[test]
fn stopping_the_transport_releases_the_chord() {
    let stopped = TransportSettings {
        running: false,
        ..TransportSettings::default()
    };
    let render = Harness::new(&CHORD)
        .sample_rate(1_000.0)
        .frames(FRAMES)
        .data(data!(CHORD, "chords"), lane(&[(0, named("C", "major"))]))
        .transport(TransportSettings::default())
        .transport_at(0.5, stopped)
        .check_block_sizes();
    assert_eq!(sounding(&render, VOICES, 100), [p(7, 0), p(4, 0), p(0, 0)]);
    assert!(sounding(&render, VOICES, 600).is_empty());
}

/// Criterion 487: Clock mode waits for its first clock and moves one step per
/// clock; Select mode plays `floor(select × steps)`; a cable in `phase` wins
/// over Clock and Select, and `reset` then makes step 0.
#[test]
fn each_source_picks_the_step() {
    let entries = [
        (0, named("C", "major")),
        (1, named("D", "minor")),
        (2, named("E", "minor")),
        (3, named("F", "major")),
    ];
    let render = clocked(&entries, &[100, 200, 300]).check_block_sizes();
    assert!(sounding(&render, VOICES, 50).is_empty(), "Clock waits");
    assert_eq!(sounding(&render, VOICES, 150)[2], p(0, 0));
    assert_eq!(sounding(&render, VOICES, 250)[2], p(2, 0));
    assert_eq!(sounding(&render, VOICES, 350)[2], p(4, 0));
    let select = clocked(&entries, &[])
        .param(param!(CHORD, "read"), 2.0)
        .input(input!(CHORD, "select"), Signal::constant(0.74))
        .check_block_sizes();
    assert_eq!(sounding(&select, VOICES, 50)[2], p(4, 0), "floor(0.74 × 4) is step 2");
    for read in [1.0, 2.0] {
        let cabled = clocked(&entries, &[100, 200])
            .param(param!(CHORD, "read"), read)
            .param(param!(CHORD, "division"), 4.0)
            .input(input!(CHORD, "select"), Signal::constant(0.9))
            .input(input!(CHORD, "phase"), Signal::constant(0.3))
            .input(input!(CHORD, "reset"), pulses(&[500]))
            .check_block_sizes();
        assert_eq!(
            sounding(&cabled, VOICES, 300)[2],
            p(2, 0),
            "phase 0.3 is step 1, read {read}"
        );
        assert_eq!(
            sounding(&cabled, VOICES, 600)[2],
            p(0, 0),
            "the reset makes step 0, read {read}"
        );
    }
}

/// A reset in Clock mode releases the chord: the lane waits for its next
/// clock, with no chord.
#[test]
fn a_clock_reset_releases_and_waits() {
    let render = clocked(&[(0, named("C", "major")), (1, named("D", "minor"))], &[10, 200, 600])
        .input(input!(CHORD, "reset"), pulses(&[400]))
        .check_block_sizes();
    assert_eq!(sounding(&render, VOICES, 300)[2], p(2, 0));
    assert!(sounding(&render, VOICES, 500).is_empty());
    assert_eq!(
        sounding(&render, VOICES, 700)[2],
        p(0, 0),
        "the first clock after a reset is step 1"
    );
}

/// Criterion 488: a 4-voice cable into `phase` is read from voice 1. Voice
/// spread in Even mode gives the four voices −0.4, −0.13, 0.13, and 0.4, so
/// voice 1 wraps to 0.6, which is step 2 at `division` 4, while their mean
/// would be step 0. The engine's Voice merge follows the highest pitch
/// playing, which tells the chords apart.
#[test]
fn a_bundle_into_phase_is_read_from_voice_one() {
    let entries = [
        (0, named("C", "major")),
        (1, named("D", "minor")),
        (2, named("E", "minor")),
        (3, named("F", "major")),
    ];
    for block in [1, 77, 512] {
        let config = EngineConfig {
            output_safety: OutputSafety::Off,
            ..EngineConfig::with_sample_rate(1_000.0)
        };
        let mut parts = kudelma_core::create_engine(kudelma_modules::registry(), config);
        let c = &mut parts.controller;
        let notes = c.add_module(&midi::NOTE_IN).unwrap();
        c.set(notes, param!(midi::NOTE_IN, "voices"), 4.0).unwrap();
        let spread = c.add_module(&voice::SPREAD).unwrap();
        common::set_wide(c, spread, param!(voice::SPREAD, "amount"), 0.4);
        c.connect_ports(
            notes,
            output!(midi::NOTE_IN, "gate"),
            spread,
            input!(voice::SPREAD, "in"),
        )
        .unwrap();
        let chord = c.add_module(&note::CHORD).unwrap();
        c.set(chord, param!(note::CHORD, "division"), 4.0).unwrap();
        c.set_data(chord, data_index!(CHORD, "chords"), lane(&entries)).unwrap();
        c.connect_ports(
            spread,
            output!(voice::SPREAD, "out"),
            chord,
            input!(note::CHORD, "phase"),
        )
        .unwrap();
        let merge = c.add_module(&voice::MERGE).unwrap();
        c.set(merge, param!(voice::MERGE, "mode"), 4.0).unwrap();
        c.connect_ports(chord, output!(note::CHORD, "pitch"), merge, input!(voice::MERGE, "in"))
            .unwrap();
        c.connect_ports(chord, output!(note::CHORD, "gate"), merge, input!(voice::MERGE, "gate"))
            .unwrap();
        let out = c.add_module(&io::AUDIO_OUT).unwrap();
        c.connect_ports(merge, output!(voice::MERGE, "out"), out, input!(io::AUDIO_OUT, "in"))
            .unwrap();
        c.set_running(true).unwrap();
        c.commit().unwrap();
        let (left, _) = common::render(&mut parts, 300, block, &[]);
        assert_eq!(left[200], p(11, 0), "E minor's B4 is highest, block {block}");
    }
}

/// Criterion 489: `velocity` is taken at each note-on; a non-finite
/// `velocity` reads its port default, 1, and a non-finite `select` reads its
/// port default, 0.
#[test]
fn velocity_is_taken_at_each_note_on() {
    let velocity = Signal::from_fn(|f| match f {
        0..300 => 0.25,
        300..550 => f32::NAN,
        _ => 0.75,
    });
    let render = clocked(&[(0, named("C", "major")), (1, named("E", "minor"))], &[10, 500])
        .input(input!(CHORD, "velocity"), velocity)
        .check_block_sizes();
    let b4 = voice_of(&render, VOICES, p(11, 0), 600).unwrap();
    assert_eq!(
        render.voice_output(output!(CHORD, "velocity"), b4, 0)[600],
        1.0,
        "struck at 500 with NaN"
    );
    let e4 = voice_of(&render, VOICES, p(4, 0), 600).unwrap();
    assert_eq!(
        render.voice_output(output!(CHORD, "velocity"), e4, 0)[600],
        0.25,
        "kept from 10"
    );
    let select = clocked(&[(0, named("C", "major")), (3, named("F", "major"))], &[])
        .param(param!(CHORD, "read"), 2.0)
        .input(input!(CHORD, "select"), Signal::constant(f32::NAN))
        .check_block_sizes();
    assert_eq!(sounding(&select, VOICES, 100)[2], p(0, 0));
}

/// Criterion 489, last part: a pitch that is twice in a chord sounds once.
/// `scale3` over a scale of C and G gives C, G, and C an octave up; at spread
/// 0 they stay apart, but at `octave` 4 the fold lands two notes on one
/// pitch.
#[test]
fn a_pitch_twice_in_a_chord_sounds_once() {
    let render = clocked(&[(0, degree(1, "scale7"))], &[10])
        .scale_tables(tables(&[0, 7]))
        .param(param!(CHORD, "octave"), 4.0)
        .check_block_sizes();
    let pitches = sounding(&render, VOICES, 100);
    let mut unique = pitches.clone();
    unique.dedup();
    assert_eq!(pitches, unique);
    assert!(pitches.len() < 4, "{pitches:?}");
}

/// Criterion 482, without the Scale and Tuning module: a scale step resolves
/// with the scale in force at its entry, and a chord written by name with an
/// interval shape ignores the scale.
#[test]
fn scale_steps_follow_the_scale_and_names_do_not() {
    let render = clocked(&[(0, degree(5, "scale7")), (1, named("G", "7"))], &[10, 500])
        .scale_tables(tables(&[0, 2, 4, 5, 7, 9, 11]))
        .check_block_sizes();
    // G B D F, folded no higher than pitch 0.5.
    assert_eq!(sounding(&render, VOICES, 100), [p(5, 1), p(2, 1), p(11, 0), p(7, 0)]);
    assert_eq!(sounding(&render, VOICES, 600), [p(5, 1), p(2, 1), p(11, 0), p(7, 0)]);
}

/// The light-independent parts of reset: after `reset()` the module starts
/// again from before its first step (the harness's reset check).
#[test]
fn reset_starts_again() {
    clocked(&[(0, named("C", "major")), (1, named("A", "minor"))], &[10, 500]).check_reset();
}

/// An engine at 1 kHz with output safety off, at 120 BPM in 1/4, so a bar is
/// 500 frames, with the transport running.
fn engine() -> EngineParts {
    let config = EngineConfig {
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(1_000.0)
    };
    let mut parts = kudelma_core::create_engine(kudelma_modules::registry(), config);
    let c = &mut parts.controller;
    c.set_time_signature(TimeSignature::new(1, 4)).unwrap();
    c.set_tempo(120.0).unwrap();
    c.set_running(true).unwrap();
    parts
}

/// A Chord of `voices` voices over `entries`, its pitches summed by a Voice
/// merge into the audio output.
fn summed_chord(parts: &mut EngineParts, entries: &[(usize, ChordEntry)], voices: f32) -> ModuleId {
    let c = &mut parts.controller;
    let chord = c.add_module(&note::CHORD).unwrap();
    c.set(chord, param!(note::CHORD, "voices"), voices).unwrap();
    c.set_data(chord, data_index!(CHORD, "chords"), lane(entries)).unwrap();
    let merge = c.add_module(&voice::MERGE).unwrap();
    c.connect_ports(chord, output!(note::CHORD, "pitch"), merge, input!(voice::MERGE, "in"))
        .unwrap();
    c.connect_ports(chord, output!(note::CHORD, "gate"), merge, input!(voice::MERGE, "gate"))
        .unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(merge, output!(voice::MERGE, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    chord
}

/// A Scale and Tuning module holding C major, then C minor, switching on each
/// wrap of the bar phase times `multiply`.
fn major_then_minor(parts: &mut EngineParts, multiply: f32) {
    let gates = |classes: &[usize]| {
        Lane::Steps(
            (0..12)
                .map(|class| Step {
                    on: classes.contains(&class),
                    ..Step::DEFAULT
                })
                .collect(),
        )
    };
    let scales = Pattern::new(
        vec![gates(&[0, 2, 4, 5, 7, 9, 11]), gates(&[0, 2, 3, 5, 7, 8, 10])],
        Vec::new(),
    )
    .0;
    let c = &mut parts.controller;
    let scale = c.add_module(&pitch::SCALE).unwrap();
    c.set(scale, param!(pitch::SCALE, "scales"), 2.0).unwrap();
    c.set_data(scale, data_index!(SCALE, "scales"), SlotData::Pattern(Arc::new(scales)))
        .unwrap();
    let times = c.add_module(&phase::SCALE).unwrap();
    c.set(times, param!(phase::SCALE, "multiply"), multiply).unwrap();
    let trigger = c.add_module(&phase::PHASE_TRIGGER).unwrap();
    c.connect_ports(
        times,
        output!(phase::SCALE, "phase"),
        trigger,
        input!(phase::PHASE_TRIGGER, "phase"),
    )
    .unwrap();
    c.connect_ports(
        trigger,
        output!(phase::PHASE_TRIGGER, "trigger"),
        scale,
        input!(pitch::SCALE, "clock"),
    )
    .unwrap();
}

/// The sum of these pitches, as close as a sum in another order.
fn near(value: f32, pitches: &[f32]) -> bool {
    (value - pitches.iter().sum::<f32>()).abs() < 1e-5
}

/// Criterion 482 through the Scale and Tuning module: `Degree(5)` with
/// `scale7` over C major is G B D F, and over C minor G Bb D F. With one
/// switch per bar, on the frame a step is entered, each bar takes the new
/// scale. The first trigger plays the first scale, C major, as every first
/// clock after a start does (module audit A-08). With a second switch in the
/// middle of each bar, the chord does not change there, before its next
/// entry. A chord written by name with an
/// interval shape never changes, while a name with `scale3` counts scale steps
/// from its root, so C `scale3` is C Eb G in C minor and C E G in C major,
/// taken at each entry as `Degree(5)` is. Block sizes 1, 77, and 512.
#[test]
fn a_scale_step_follows_the_scale_at_its_entry() {
    let major = [p(7, 0), p(11, 0), p(2, 1), p(5, 1)];
    let minor = [p(7, 0), p(10, 0), p(2, 1), p(5, 1)];
    let g7 = [p(7, 0), p(11, 0), p(2, 1), p(5, 1)];
    for block in [1, 77, 512] {
        // A chord of `voices` notes on as many voices, so every voice sounds.
        let run_on = |voices: f32, multiply: f32, entry: ChordEntry| {
            let mut parts = engine();
            let chord = summed_chord(&mut parts, &[(0, entry)], voices);
            parts.controller.set(chord, param!(note::CHORD, "steps"), 1.0).unwrap();
            major_then_minor(&mut parts, multiply);
            parts.controller.commit().unwrap();
            common::render(&mut parts, 1_500, block, &[]).0
        };
        let run = |multiply, entry| run_on(4.0, multiply, entry);
        let once = run(1.0, degree(5, "scale7"));
        // The trigger fires on the first frame too, and the first trigger
        // plays the first scale, so bar 1 is in C major.
        assert!(near(once[250], &major), "bar 1 on its entry, block {block}");
        assert!(near(once[750], &minor), "bar 2 switched on its entry, block {block}");
        assert!(near(once[1_250], &major), "bar 3, block {block}");
        // Each entry is in C major, and each switch to C minor in the middle
        // of a bar changes nothing.
        let twice = run(2.0, degree(5, "scale7"));
        for frame in [100, 400, 600, 900, 1_100, 1_400] {
            assert!(near(twice[frame], &major), "frame {frame}, block {block}");
        }
        let named_7 = run(1.0, named("G", "7"));
        assert!(
            near(named_7[750], &g7),
            "a name does not follow the scale, block {block}"
        );
        let c_minor = [p(0, 0), p(3, 0), p(7, 0)];
        let c_major = [p(0, 0), p(4, 0), p(7, 0)];
        let named_scale = run_on(3.0, 1.0, named("C", "scale3"));
        assert!(near(named_scale[250], &c_major), "bar 1, a named scale3, block {block}");
        assert!(near(named_scale[750], &c_minor), "bar 2, a named scale3, block {block}");
        assert!(
            near(named_scale[1_250], &c_major),
            "bar 3, a named scale3, block {block}"
        );
        let named_twice = run_on(3.0, 2.0, named("C", "scale3"));
        for frame in [100, 400, 600, 900] {
            assert!(near(named_twice[frame], &c_major), "frame {frame}, block {block}");
        }
    }
}

/// A tuning change while a chord is held sends nothing before the next step
/// entry. At the entry the chord resolves again: E and G move to the just
/// tuning, and C, which does not move, is kept.
#[test]
fn a_tuning_change_waits_for_the_next_entry() {
    let mut parts = engine();
    let chord = summed_chord(&mut parts, &[(0, named("C", "major"))], 3.0);
    let c = &mut parts.controller;
    c.set(chord, param!(note::CHORD, "steps"), 1.0).unwrap();
    let scale = c.add_module(&pitch::SCALE).unwrap();
    c.commit().unwrap();
    let just = BuiltIn::ALL.iter().position(|&t| t == BuiltIn::Just5Limit).unwrap() as f32;
    let (out, _) = common::render_with(&mut parts, 1_000, 100, &[], |start, parts| {
        if start == 300 {
            parts
                .controller
                .set(scale, param!(pitch::SCALE, "tuning"), just)
                .unwrap();
            parts.controller.commit().unwrap();
        }
    });
    let equal = [p(0, 0), p(4, 0), p(7, 0)];
    let tuning = BuiltIn::Just5Limit.tuning();
    let pure = [tuning.pitch_of(0, 0), tuning.pitch_of(4, 0), tuning.pitch_of(7, 0)];
    assert!(near(out[250], &equal));
    assert!(near(out[450], &equal), "nothing moves before the entry");
    assert!(near(out[750], &pure), "the entry at bar 2 resolves in the new tuning");
}

/// The `gate` light: "Lane is empty" wins, then "Waiting for play" while
/// `gate` reads the play gate and the transport is stopped, then lit while a
/// note is held.
#[test]
fn the_gate_light_names_its_state() {
    let light = |entries: &[(usize, ChordEntry)], running: bool, gate_cable: bool| {
        let mut parts = engine();
        let chord = summed_chord(&mut parts, entries, 3.0);
        let c = &mut parts.controller;
        c.set_running(running).unwrap();
        if gate_cable {
            let constant = c.add_module(&math::CONSTANT).unwrap();
            c.connect_ports(
                constant,
                output!(math::CONSTANT, "out"),
                chord,
                input!(note::CHORD, "gate"),
            )
            .unwrap();
        }
        c.commit().unwrap();
        common::render(&mut parts, 200, 100, &[]);
        let index = common::display_index(&parts, chord, display!(note::CHORD, "gate"));
        parts.controller.display(chord, index)
    };
    let c_major = [(0, named("C", "major"))];
    assert_eq!(light(&[], true, false), Some(-2.0));
    assert_eq!(light(&[], false, false), Some(-2.0), "empty wins over waiting");
    assert_eq!(light(&c_major, false, false), Some(-1.0));
    assert_eq!(light(&c_major, true, false), Some(1.0));
    assert_eq!(light(&c_major, false, true), Some(0.0), "a cable that is low");
}

/// Criterion 492: the Chord sequencer library item plays its four chords
/// over four bars, one a bar at 120 BPM in 4/4, with the pitches its table
/// lists, and each chord keeps the voices of the notes it shares with the
/// one before, across the loop back to the first chord too.
#[test]
fn the_chord_sequencer_plays_its_progression() {
    let patch = kudelma_patch::Patch::from_ron(include_str!("../../kudelma-app/library/Chord sequencer.ron"))
        .expect("the library item reads");
    let module = patch
        .modules
        .iter()
        .find(|m| m.kind == note::CHORD.kind())
        .expect("one Chord");
    let Some(kudelma_patch::PatchData::Inline(chords)) = module.data.get("chords") else {
        panic!("the chords are written in the patch");
    };
    let mut harness = Harness::new(&CHORD)
        .sample_rate(1_000.0)
        .frames(9_000)
        .data(data!(CHORD, "chords"), chords.value())
        .transport(TransportSettings::default());
    // The patch names its parameters, as data.
    for (name, value) in &module.params {
        let key = CHORD
            .param_keys()
            .find(|key| key.name() == name)
            .expect("a Chord parameter");
        let value = CHORD.params[key.index()].read_saved(value).expect("a Chord value");
        harness = harness.param(key, value);
    }
    let render = harness.check_block_sizes();
    // The middle of each bar, then the first bar again.
    let bars = [1_000, 3_000, 5_000, 7_000, 8_500];
    let table = [
        vec![p(4, 1), p(0, 1), p(7, 0)],
        vec![p(4, 1), p(0, 1), p(9, 0)],
        vec![p(5, 1), p(0, 1), p(9, 0)],
        vec![p(5, 1), p(2, 1), p(11, 0), p(7, 0)],
        vec![p(4, 1), p(0, 1), p(7, 0)],
    ];
    for (&frame, pitches) in bars.iter().zip(&table) {
        assert_eq!(&sounding(&render, VOICES, frame), pitches, "frame {frame}");
    }
    let kept = [
        (p(0, 1), 0),
        (p(4, 1), 0),
        (p(9, 0), 1),
        (p(0, 1), 1),
        (p(5, 1), 2),
        (p(7, 0), 3),
    ];
    for (pitch, bar) in kept {
        let (from, to) = (bars[bar], bars[bar + 1]);
        let voice = voice_of(&render, VOICES, pitch, from);
        assert!(voice.is_some(), "{pitch} sounds at {from}");
        assert_eq!(
            voice,
            voice_of(&render, VOICES, pitch, to),
            "{pitch} keeps its voice from {from} to {to}"
        );
        let new = table[bar + 1].iter().filter(|p| !table[bar].contains(p)).count();
        assert_eq!(
            rises(&render, VOICES, from, to),
            new,
            "only new notes start from {from} to {to}"
        );
    }
}
