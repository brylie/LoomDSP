//! Reference renders of the note set's modules.

use super::*;
use kudelma_core::{data, input, output, param};
use kudelma_modules::note;

/// Reference render for `core.note.to-gates`: one voice climbing a
/// semitone every 10 ms with its gate pulsing, so each name's gate lights
/// in turn and the count follows the gate.
#[test]
fn note_values() {
    Harness::new(&note::NOTE_VALUES)
        .seconds(0.13)
        .input(
            input!(note::NOTE_VALUES, "pitch"),
            Signal::from_fn(|frame| (frame / 480) as f32 / 120.0),
        )
        .input(
            input!(note::NOTE_VALUES, "gate"),
            Signal::from_fn(|frame| if frame % 480 < 360 { 1.0 } else { 0.0 }),
        )
        .check(reference!("note_values"));
}

/// Reference render for `core.seq.chords`: four chords in Clock mode, one
/// every 1,200 frames, with their inversions written and voice leading off,
/// on 8 voices in Oldest. Voice leading is checked against the
/// specification's worked example in `chord_leading.rs`. The gate falls and rises again in the third chord, and the
/// velocity rises at each step.
#[test]
fn note_chord() {
    use kudelma_core::{Chord, ChordEntry, ChordRoot, ChordShape, Lane, NoteName, Pattern, SlotData};
    let chord = |root: &str, shape: &str, inversion: Option<u8>| {
        Some(ChordEntry::Chord(Chord {
            root: ChordRoot::Name(NoteName::parse(root).unwrap()),
            shape: ChordShape::parse(shape).unwrap(),
            inversion,
            octave_spread: None,
        }))
    };
    let steps = vec![
        chord("C", "major", Some(2)),
        chord("A", "minor", None),
        chord("F", "major", Some(1)),
        chord("G", "7", None),
    ];
    let lane = SlotData::Pattern(std::sync::Arc::new(
        Pattern::new(vec![Lane::Chords(steps)], Vec::new()).0,
    ));
    Harness::new(&note::CHORD_SEQUENCER)
        .reference_outputs(&[
            output!(note::CHORD_SEQUENCER, "pitch"),
            output!(note::CHORD_SEQUENCER, "gate"),
            output!(note::CHORD_SEQUENCER, "velocity"),
        ])
        .seconds(0.1)
        .data(data!(note::CHORD_SEQUENCER, "chords"), lane)
        .param(param!(note::CHORD_SEQUENCER, "voice_leading"), 0.0)
        .param(param!(note::CHORD_SEQUENCER, "read"), 1.0)
        .input(
            input!(note::CHORD_SEQUENCER, "clock"),
            Signal::from_fn(|frame| trigger(frame % 1_200 == 0)),
        )
        .input(
            input!(note::CHORD_SEQUENCER, "gate"),
            Signal::from_fn(|frame| if (3_000..3_300).contains(&frame) { 0.0 } else { 1.0 }),
        )
        .input(
            input!(note::CHORD_SEQUENCER, "velocity"),
            Signal::from_fn(|frame| 0.5 + (frame / 1_200) as f32 * 0.1),
        )
        .check(reference!("note_chord"));
}

/// Reference render for `core.seq.chords` with Voice leading on, its
/// default: the worked example's four chords, C, A minor, F, and G 7, all in
/// root position, one every 1,200 frames in Clock mode. It holds the voicings
/// C4 E4 G4, C4 E4 A4, C4 F4 A4, and B3 D4 F4 G4 (p2-modules.md, Voice
/// leading) in the output, at every block size.
#[test]
fn note_chord_led() {
    use kudelma_core::{Chord, ChordEntry, ChordRoot, ChordShape, Lane, NoteName, Pattern, SlotData};
    let chord = |root: &str, shape: &str| {
        Some(ChordEntry::Chord(Chord {
            root: ChordRoot::Name(NoteName::parse(root).unwrap()),
            shape: ChordShape::parse(shape).unwrap(),
            inversion: None,
            octave_spread: None,
        }))
    };
    let steps = vec![
        chord("C", "major"),
        chord("A", "minor"),
        chord("F", "major"),
        chord("G", "7"),
    ];
    let lane = SlotData::Pattern(std::sync::Arc::new(
        Pattern::new(vec![Lane::Chords(steps)], Vec::new()).0,
    ));
    Harness::new(&note::CHORD_SEQUENCER)
        .reference_outputs(&[
            output!(note::CHORD_SEQUENCER, "pitch"),
            output!(note::CHORD_SEQUENCER, "gate"),
        ])
        .seconds(0.1)
        .data(data!(note::CHORD_SEQUENCER, "chords"), lane)
        .param(param!(note::CHORD_SEQUENCER, "read"), 1.0)
        .input(
            input!(note::CHORD_SEQUENCER, "clock"),
            Signal::from_fn(|frame| trigger(frame % 1_200 == 0)),
        )
        .check(reference!("note_chord_led"));
}

/// Note Variation: twelve notes over a slow pitch wave in C major, each
/// with a chance to drop, up to 4 ms late, up to half as loud, and up to 2
/// scale steps away.
#[test]
fn note_variation() {
    Harness::new(&note::VARIATION)
        .reference_outputs(&[
            output!(note::VARIATION, "pitch"),
            output!(note::VARIATION, "gate"),
            output!(note::VARIATION, "velocity"),
        ])
        .seconds(0.1)
        .scale_tables(c_major_tables())
        .param(param!(note::VARIATION, "chance"), 0.8)
        .param(param!(note::VARIATION, "delay"), 0.004)
        .param(param!(note::VARIATION, "velocity"), 0.5)
        .param(param!(note::VARIATION, "scale_steps"), 2.0)
        .param(param!(note::VARIATION, "seed"), 11.0)
        .input(
            input!(note::VARIATION, "pitch"),
            Signal::from_fn(|frame| 0.05 * (std::f32::consts::TAU * frame as f32 / 4_800.0).sin()),
        )
        .input(
            input!(note::VARIATION, "gate"),
            Signal::from_fn(|frame| if frame % 400 < 250 { 1.0 } else { 0.0 }),
        )
        .input(input!(note::VARIATION, "velocity"), Signal::constant(0.9))
        .check(reference!("note_variation"));
}

/// Note repeat: three keys a fifth apart, Bounce with 5 repeats at a ratio
/// of 0.7 from a 15 ms gap, each copy one scale step up in C major.
#[test]
fn note_repeat() {
    Harness::new(&note::REPEAT)
        .reference_outputs(&[
            output!(note::REPEAT, "pitch"),
            output!(note::REPEAT, "gate"),
            output!(note::REPEAT, "velocity"),
        ])
        .seconds(0.1)
        .scale_tables(c_major_tables())
        .param(param!(note::REPEAT, "pattern"), 2.0)
        .param(param!(note::REPEAT, "time"), 0.015)
        .param(param!(note::REPEAT, "repeats"), 5.0)
        .param(param!(note::REPEAT, "ratio"), 0.7)
        .param(param!(note::REPEAT, "scale_steps"), 1.0)
        .param(param!(note::REPEAT, "gate_length"), 0.6)
        .bundle_input(
            input!(note::REPEAT, "pitch"),
            [0, 7, 14]
                .map(|semitones| Signal::constant(semitones as f32 / 120.0))
                .into(),
        )
        .bundle_input(
            input!(note::REPEAT, "gate"),
            (0..3)
                .map(|v| {
                    Signal::from_fn(move |frame| {
                        if (v * 1_500..v * 1_500 + 300).contains(&frame) {
                            1.0
                        } else {
                            0.0
                        }
                    })
                })
                .collect(),
        )
        .check(reference!("note_repeat"));
}

/// Arpeggiator: C, E, and G held, then A added, Up and down over two
/// octaves, one note per clock every 300 frames, Gate length 60 %.
#[test]
fn arpeggiator() {
    Harness::new(&note::ARPEGGIATOR)
        .reference_outputs(&[
            output!(note::ARPEGGIATOR, "pitch"),
            output!(note::ARPEGGIATOR, "gate"),
            output!(note::ARPEGGIATOR, "velocity"),
        ])
        .seconds(0.1)
        .param(param!(note::ARPEGGIATOR, "read"), 1.0)
        .transport(TransportSettings::default())
        .param(param!(note::ARPEGGIATOR, "pattern"), 2.0)
        .param(param!(note::ARPEGGIATOR, "octaves"), 2.0)
        .param(param!(note::ARPEGGIATOR, "gate_length"), 0.6)
        .bundle_input(
            input!(note::ARPEGGIATOR, "pitch"),
            [0, 4, 7, 9]
                .map(|semitones| Signal::constant(semitones as f32 / 120.0))
                .into(),
        )
        .bundle_input(
            input!(note::ARPEGGIATOR, "gate"),
            (0..4)
                .map(|v| Signal::from_fn(move |frame| if v < 3 || frame >= 2_400 { 1.0 } else { 0.0 }))
                .collect(),
        )
        .bundle_input(
            input!(note::ARPEGGIATOR, "velocity"),
            (0..4).map(|v| Signal::constant(0.4 + v as f32 * 0.15)).collect(),
        )
        .input(
            input!(note::ARPEGGIATOR, "clock"),
            Signal::from_fn(|frame| if frame % 300 < 20 { 1.0 } else { 0.0 }),
        )
        .check(reference!("arpeggiator"));
}

/// Note hold: a climbing line of short keys on two input voices, Scaled by
/// 1.5, with `hold` high over the middle third, into 8 voices.
#[test]
fn note_hold() {
    Harness::new(&note::HOLD)
        .reference_outputs(&[
            output!(note::HOLD, "pitch"),
            output!(note::HOLD, "gate"),
            output!(note::HOLD, "velocity"),
        ])
        .seconds(0.1)
        .param(param!(note::HOLD, "length_mode"), 3.0)
        .param(param!(note::HOLD, "factor"), 1.5)
        .bundle_input(
            input!(note::HOLD, "pitch"),
            (0..2)
                .map(|v| Signal::from_fn(move |frame| ((frame / 600) * 2 + v) as f32 / 120.0))
                .collect(),
        )
        .bundle_input(
            input!(note::HOLD, "gate"),
            (0..2)
                .map(|v| Signal::from_fn(move |frame| if (frame + v * 300) % 600 < 250 { 1.0 } else { 0.0 }))
                .collect(),
        )
        .input(
            input!(note::HOLD, "hold"),
            Signal::from_fn(|frame| if (1_600..3_200).contains(&frame) { 1.0 } else { 0.0 }),
        )
        .check(reference!("note_hold"));
}

/// Strum: a C major triad struck three times on four input voices (the
/// fourth adds the octave), strummed 4 ms apart, Alternate, into 8 voices.
#[test]
fn strum() {
    let strikes = || Signal::from_fn(|frame| if frame % 1_600 < 1_000 { 1.0 } else { 0.0 });
    Harness::new(&note::STRUM)
        .reference_outputs(&[
            output!(note::STRUM, "pitch"),
            output!(note::STRUM, "gate"),
            output!(note::STRUM, "velocity"),
        ])
        .seconds(0.1)
        .param(param!(note::STRUM, "time"), 0.004)
        .param(param!(note::STRUM, "direction"), 2.0)
        .bundle_input(
            input!(note::STRUM, "pitch"),
            [0, 4, 7, 12]
                .map(|semitones| Signal::constant(semitones as f32 / 120.0))
                .into(),
        )
        .bundle_input(input!(note::STRUM, "gate"), (0..4).map(|_| strikes()).collect())
        .bundle_input(
            input!(note::STRUM, "velocity"),
            (0..4).map(|v| Signal::constant(0.5 + v as f32 * 0.1)).collect(),
        )
        .check(reference!("strum"));
}

/// Note Split: six notes climbing an octave each half-step of the range,
/// with soft and loud velocities, split by a range around middle C and a
/// velocity range from 50 %.
#[test]
fn note_filter() {
    Harness::new(&note::FILTER)
        .reference_outputs(&[output!(note::FILTER, "gate"), output!(note::FILTER, "rest")])
        .seconds(0.1)
        .param(param!(note::FILTER, "lowest_note"), -7.0)
        .param(param!(note::FILTER, "highest_note"), 7.0)
        .param(param!(note::FILTER, "lowest_velocity"), 0.5)
        .input(
            input!(note::FILTER, "pitch"),
            Signal::from_fn(|frame| ((frame / 800) as f32 - 2.5) * 0.04),
        )
        .input(
            input!(note::FILTER, "gate"),
            Signal::from_fn(|frame| if frame % 800 < 500 && frame < 4800 { 1.0 } else { 0.0 }),
        )
        .input(
            input!(note::FILTER, "velocity"),
            Signal::from_fn(|frame| if (frame / 800) % 3 == 0 { 0.3 } else { 0.9 }),
        )
        .check(reference!("note_filter"));
}
