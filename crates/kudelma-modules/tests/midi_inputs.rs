//! Held notes belong to a MIDI input (`docs/design/device-changes.md`,
//! MIDI inputs): the engine releases what an input held when it goes away.

use crate::common;

use common::*;
use kudelma_core::{EngineConfig, EngineParts, MidiEvent, MidiInputId, OutputSafety, create_engine, input, output};
use kudelma_modules::{io, midi};

const KEYS: MidiInputId = MidiInputId(1);
const PAD: MidiInputId = MidiInputId(2);

/// MIDI Note's gate into Audio Out, with no safety stage, so the output is
/// the gate.
fn gate() -> EngineParts {
    gate_with_midi_capacity(EngineConfig::default().midi_capacity)
}

/// A gate test engine with a deliberately bounded MIDI ingress and event buffer.
fn gate_with_midi_capacity(midi_capacity: usize) -> EngineParts {
    let config = EngineConfig {
        midi_capacity,
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(SAMPLE_RATE)
    };
    let mut parts = create_engine(kudelma_modules::registry(), config);
    let c = &mut parts.controller;
    let note = c.add_module(&midi::NOTE_IN).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(note, output!(midi::NOTE_IN, "gate"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    // Past the fade-in.
    run(&mut parts);
    parts
}

/// Plays a buffer and returns its last sample: the gate.
fn run(parts: &mut EngineParts) -> f32 {
    let mut left = vec![0.0; 1024];
    let mut right = vec![0.0; 1024];
    parts.engine.process(&mut left, &mut right);
    left[1023]
}

/// Sends a note on or off from `input`.
fn send(parts: &mut EngineParts, input: MidiInputId, on: bool) {
    let event = if on {
        MidiEvent::note_on(0, 0, 60, 100)
    } else {
        MidiEvent::note_off(0, 0, 60)
    };
    assert!(parts.midi.send(event.from_input(input)));
}

/// A note held on an input that goes away is released, and the engine
/// holds nothing for it.
#[test]
fn removing_an_input_releases_its_notes() {
    let mut parts = gate();
    parts.controller.open_midi_input(KEYS).unwrap();
    send(&mut parts, KEYS, true);
    assert_eq!(run(&mut parts), 1.0, "the note plays");
    assert_eq!(parts.engine.held_notes(KEYS), Some(1));
    parts.controller.release_midi_input(KEYS).unwrap();
    assert_eq!(run(&mut parts), 0.0, "a note off reached the modules");
    assert_eq!(parts.engine.held_notes(KEYS), None, "nothing is held for it");
    // A late event from the closed input is dropped.
    send(&mut parts, KEYS, true);
    assert_eq!(run(&mut parts), 0.0);
}

/// Two inputs holding the same note: removing one keeps the note on until
/// the other releases it.
#[test]
fn a_note_ends_with_its_last_holder() {
    let mut parts = gate();
    parts.controller.open_midi_input(KEYS).unwrap();
    parts.controller.open_midi_input(PAD).unwrap();
    send(&mut parts, KEYS, true);
    send(&mut parts, PAD, true);
    assert_eq!(run(&mut parts), 1.0);
    parts.controller.release_midi_input(KEYS).unwrap();
    assert_eq!(run(&mut parts), 1.0, "the pad still holds it");
    send(&mut parts, PAD, false);
    assert_eq!(run(&mut parts), 0.0, "the last holder let go");
}

/// An input opened again, many times quickly, never leaves a note stuck
/// and never doubles one.
#[test]
fn quick_unplug_and_replug_leaves_no_stuck_note() {
    let mut parts = gate();
    for _ in 0..10 {
        parts.controller.open_midi_input(KEYS).unwrap();
        send(&mut parts, KEYS, true);
        assert_eq!(run(&mut parts), 1.0);
        parts.controller.release_midi_input(KEYS).unwrap();
        assert_eq!(run(&mut parts), 0.0);
    }
    parts.controller.open_midi_input(KEYS).unwrap();
    send(&mut parts, KEYS, true);
    assert_eq!(run(&mut parts), 1.0);
    // Opening it again while a note is held starts clean: the note ends.
    parts.controller.open_midi_input(KEYS).unwrap();
    assert_eq!(run(&mut parts), 0.0);
    assert_eq!(parts.engine.held_notes(KEYS), Some(0));
}

/// An id out of range is refused.
#[test]
fn input_ids_are_checked() {
    let mut parts = gate();
    assert!(parts.controller.open_midi_input(MidiInputId(0)).is_err());
    let max = MidiInputId(kudelma_core::MAX_MIDI_INPUTS);
    assert!(parts.controller.release_midi_input(max).is_err());
}

/// Disconnect releases can span buffers without consuming and dropping another input's notes.
#[test]
fn disconnect_release_batches_preserve_queued_notes() {
    for held_count in [3, 4] {
        let mut parts = gate_with_midi_capacity(2);
        parts.controller.open_midi_input(KEYS).unwrap();
        parts.controller.open_midi_input(PAD).unwrap();
        let notes: Vec<_> = (0..held_count).map(|note| 60 + note).collect();
        for chunk in notes.chunks(2) {
            for &note in chunk {
                assert!(parts.midi.send(MidiEvent::note_on(0, 0, note, 100).from_input(KEYS)));
            }
            assert_eq!(run(&mut parts), 1.0);
        }
        parts.controller.release_midi_input(KEYS).unwrap();
        for note in [60, 64] {
            assert!(parts.midi.send(MidiEvent::note_on(0, 0, note, 100).from_input(PAD)));
        }
        run(&mut parts);
        run(&mut parts);
        assert_eq!(
            run(&mut parts),
            1.0,
            "{held_count} disconnect releases must leave the new input playable"
        );
        assert!(parts.midi.send(MidiEvent::note_off(0, 0, 60).from_input(PAD)));
        assert_eq!(run(&mut parts), 1.0, "the second queued note must still be held");
        assert!(parts.midi.send(MidiEvent::note_off(0, 0, 64).from_input(PAD)));
        assert_eq!(run(&mut parts), 0.0);
        assert_eq!(
            parts
                .controller
                .stats()
                .dropped_midi
                .load(std::sync::atomic::Ordering::Relaxed),
            0
        );
    }
}

/// A late event from a disconnected input occupies ingress space but leaves
/// room in this buffer for the next live input, alongside the synthetic release.
#[test]
fn closed_input_ingress_leaves_room_for_live_notes() {
    let mut parts = gate_with_midi_capacity(2);
    parts.controller.open_midi_input(KEYS).unwrap();
    parts.controller.open_midi_input(PAD).unwrap();
    send(&mut parts, KEYS, true);
    assert_eq!(run(&mut parts), 1.0);
    parts.controller.release_midi_input(KEYS).unwrap();
    send(&mut parts, KEYS, true);
    send(&mut parts, PAD, true);
    assert_eq!(run(&mut parts), 1.0, "the pad sounds in this buffer");
    assert_eq!(parts.engine.held_notes(KEYS), None);
    assert_eq!(parts.engine.held_notes(PAD), Some(1));
}

/// Same-frame zone changes release earlier notes, but notes after the change remain held.
#[test]
fn mpe_zone_announcement_respects_same_frame_event_order() {
    for note_first in [true, false] {
        let mut parts = gate();
        parts.controller.open_midi_input(KEYS).unwrap();
        for (controller, value) in [(101, 0), (100, 6)] {
            assert!(
                parts
                    .midi
                    .send(MidiEvent::control_change(0, 0, controller, value).from_input(KEYS))
            );
        }
        run(&mut parts);
        let on = MidiEvent::note_on(0, 1, 60, 100).from_input(KEYS);
        let zone = MidiEvent::control_change(0, 0, 6, 4).from_input(KEYS);
        for event in if note_first { [on, zone] } else { [zone, on] } {
            assert!(parts.midi.send(event));
        }
        assert_eq!(
            run(&mut parts),
            if note_first { 0.0 } else { 1.0 },
            "note first = {note_first}"
        );
    }
}

/// A deferred release waits for the original queued attack, releases even
/// without another message, and cannot silence a later accepted attack.
#[test]
fn a_release_follows_its_queued_note_on() {
    let mut parts = gate_with_midi_capacity(1);
    parts.controller.open_midi_input(KEYS).unwrap();
    send(&mut parts, KEYS, true);
    send(&mut parts, KEYS, false);
    assert_eq!(run(&mut parts), 1.0, "the earlier attack played");
    parts.engine.process(&mut [], &mut []);
    assert_eq!(run(&mut parts), 0.0, "the queued note was released");
    send(&mut parts, KEYS, true);
    assert_eq!(run(&mut parts), 1.0, "a new attack stays held");
    assert_eq!(run(&mut parts), 1.0);
}

/// Reusing an input id while an old release is pending cannot leave the old
/// gate held or let that release cut off a subsequently accepted new attack.
#[test]
fn a_reconnected_input_does_not_inherit_a_deferred_release() {
    let mut parts = gate_with_midi_capacity(1);
    parts.controller.open_midi_input(KEYS).unwrap();
    send(&mut parts, KEYS, true);
    assert_eq!(run(&mut parts), 1.0);
    assert!(parts.midi.send(MidiEvent::control_change(0, 0, 1, 0)));
    send(&mut parts, KEYS, false);
    parts.controller.release_midi_input(KEYS).unwrap();
    parts.controller.open_midi_input(KEYS).unwrap();
    // The disconnect itself delivers an immediate release. The deferred
    // release for the previous connection must finish before reusing the key.
    let attack = MidiEvent::note_on(0, 0, 60, 100).from_input(KEYS);
    assert!(!parts.midi.send(attack));
    for _ in 0..4 {
        assert_eq!(run(&mut parts), 0.0);
    }
    assert!(parts.midi.send(attack));
    for _ in 0..4 {
        assert_eq!(run(&mut parts), 1.0);
        assert_eq!(parts.engine.held_notes(KEYS), Some(1));
    }
}

/// A note the sustain pedal holds after its key is up ends when its input
/// goes away: the engine lifts the input's pedals after its note offs
/// (polyphony.md, The sustain pedal).
#[test]
fn removing_an_input_lifts_its_pedal() {
    let mut parts = gate();
    parts.controller.open_midi_input(KEYS).unwrap();
    for event in [
        MidiEvent::note_on(0, 0, 60, 100),
        MidiEvent::control_change(1, 0, 64, 127),
        MidiEvent::note_off(2, 0, 60),
    ] {
        assert!(parts.midi.send(event.from_input(KEYS)));
    }
    assert_eq!(run(&mut parts), 1.0, "the pedal keeps the note");
    assert_eq!(parts.engine.held_notes(KEYS), Some(0), "no key is down");
    parts.controller.release_midi_input(KEYS).unwrap();
    assert_eq!(run(&mut parts), 0.0, "the pedal came up with the input");
}

/// An input that goes away with its pedal down on every channel, and a
/// note waiting on each, sends a pedal up on all 16 channels: no note
/// stays held.
#[test]
fn removing_an_input_lifts_the_pedal_on_every_channel() {
    let mut parts = gate();
    parts.controller.open_midi_input(KEYS).unwrap();
    for channel in 0..16u8 {
        for event in [
            MidiEvent::control_change(0, channel, 64, 127),
            MidiEvent::note_on(1, channel, 60 + channel, 100),
            MidiEvent::note_off(2, channel, 60 + channel),
        ] {
            assert!(parts.midi.send(event.from_input(KEYS)));
        }
    }
    assert_eq!(run(&mut parts), 1.0, "the pedals keep the notes");
    parts.controller.release_midi_input(KEYS).unwrap();
    assert_eq!(run(&mut parts), 0.0, "every pedal came up");
}

/// MIDI Note's gate into Audio Out, as in [`gate`], and MIDI Note's id.
fn gate_and_note() -> (EngineParts, kudelma_core::ModuleId) {
    let config = EngineConfig {
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(SAMPLE_RATE)
    };
    let mut parts = create_engine(kudelma_modules::registry(), config);
    let c = &mut parts.controller;
    let note = c.add_module(&midi::NOTE_IN).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(note, output!(midi::NOTE_IN, "gate"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    run(&mut parts);
    (parts, note)
}

/// Holds note 60 on the pedal: the key is let go while the pedal is down.
fn hold_on_the_pedal(parts: &mut EngineParts) {
    for event in [
        MidiEvent::note_on(0, 0, 60, 100),
        MidiEvent::control_change(1, 0, 64, 127),
        MidiEvent::note_off(2, 0, 60),
    ] {
        assert!(parts.midi.send(event));
    }
    assert_eq!(run(parts), 1.0, "the pedal keeps the note");
}

/// An edit while the pedal holds a note swaps in a new schedule, and MIDI
/// Note hands over its pedal and its waiting notes: the note sounds on,
/// and the pedal coming up ends it (live-patching.md, rule 1).
#[test]
fn an_edit_keeps_the_pedal_and_its_waiting_notes() {
    let (mut parts, _) = gate_and_note();
    hold_on_the_pedal(&mut parts);
    let c = &mut parts.controller;
    c.add_module(&kudelma_modules::math::CONSTANT).unwrap();
    c.commit().unwrap();
    assert_eq!(run(&mut parts), 1.0, "the note sounds on after the swap");
    assert!(parts.midi.send(MidiEvent::control_change(0, 0, 64, 0)));
    assert_eq!(run(&mut parts), 0.0, "the pedal coming up ends it");
}

/// Turning Sustain pedal off by an edit while a note waits ends it.
#[test]
fn turning_the_pedal_off_by_an_edit_ends_the_waiting_note() {
    let (mut parts, note) = gate_and_note();
    hold_on_the_pedal(&mut parts);
    parts
        .controller
        .set_param(note, kudelma_core::param!(midi::NOTE_IN, "sustain").index(), 0.0)
        .unwrap();
    assert_eq!(run(&mut parts), 0.0, "the waiting note ends");
}
