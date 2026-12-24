//! Reference renders of the midi set's modules.

use super::*;
use kudelma_core::{output, param};

#[test]
fn note_in() {
    Harness::new(&midi::NOTE_IN)
        .reference_outputs(&[
            output!(midi::NOTE_IN, "pitch"),
            output!(midi::NOTE_IN, "gate"),
            output!(midi::NOTE_IN, "velocity"),
        ])
        .seconds(0.1)
        .midi([
            MidiEvent::note_on(100, 0, 60, 100),
            MidiEvent::note_on(1_000, 0, 67, 64),
            // Pitch bend halfway up.
            MidiEvent::from_bytes(2_000, &[0xE0, 0x00, 0x60]),
            MidiEvent::note_off(3_000, 0, 67),
            MidiEvent::note_off(4_000, 0, 60),
        ])
        .check(reference!("note_in"));
}

/// Reference render for `core.io.midi-controller`: controller 1 moves and
/// is smoothed, and a message for another controller changes nothing.
#[test]
fn controller_in() {
    Harness::new(&midi::CONTROLLER_IN)
        .seconds(0.1)
        .midi([
            MidiEvent::control_change(100, 0, 1, 127),
            MidiEvent::control_change(1_000, 0, 2, 10),
            MidiEvent::control_change(2_000, 0, 1, 40),
            MidiEvent::control_change(3_500, 0, 1, 90),
        ])
        .param(param!(midi::CONTROLLER_IN, "smoothing"), 0.01)
        .check(reference!("controller_in"));
}

/// Reference render for `core.io.midi-controller` following the pitch bend,
/// with no smoothing.
#[test]
fn controller_in_bend() {
    Harness::new(&midi::CONTROLLER_IN)
        .seconds(0.05)
        .midi([
            MidiEvent::pitch_bend(500, 0, 8191),
            MidiEvent::pitch_bend(1_200, 0, -2048),
            MidiEvent::pitch_bend(2_000, 0, 0),
        ])
        .param(param!(midi::CONTROLLER_IN, "source"), 1.0)
        .param(param!(midi::CONTROLLER_IN, "smoothing"), 0.0)
        .check(reference!("controller_in_bend"));
}

/// Reference render for `core.io.key-state`: two keys overlap on two
/// channels while it watches E4, so `held`, `any`, and `count` each move on
/// their own frames.
#[test]
fn key_state() {
    Harness::new(&midi::KEY_STATE)
        .seconds(0.05)
        .midi([
            MidiEvent::note_on(100, 0, 60, 100),
            MidiEvent::note_on(500, 1, 64, 100),
            MidiEvent::note_off(1_000, 0, 60),
            MidiEvent::note_off(1_500, 1, 64),
        ])
        .param(param!(midi::KEY_STATE, "key"), 4.0)
        .check(reference!("key_state"));
}
