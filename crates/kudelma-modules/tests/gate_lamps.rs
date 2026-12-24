//! Gate lamps: a module whose lamp is of the Gate kind publishes 1.0 for a
//! block in which its gate was high at any frame, so a gate shorter than a
//! block still lights the lamp (telemetry.md, Gate values). What it
//! publishes over a render is the same at every block size, and its outputs
//! are too (the reference renders check they did not change).

use kudelma_core::{DisplayKey, MidiEvent, TransportSettings, display, input, param};
use kudelma_modules::{env, gate, midi, note, voice};
use kudelma_test::{BLOCK_SIZES, Harness, Signal};

/// Panics unless, at every block size, `key` was published as 1.0 at
/// some block of `harness`'s render and as 0.0 after its last block, by
/// which the gate has ended, and the outputs match across sizes.
#[track_caller]
fn lights_at_every_block_size(harness: &Harness, key: DisplayKey) {
    harness.check_block_sizes();
    for block in BLOCK_SIZES {
        let render = harness.render_with_block(block);
        assert_eq!(render.display_seen(key), 1.0, "`{}` at block size {block}", key.name());
        assert_eq!(
            render.display_last(key),
            0.0,
            "`{}` dark at the end, block size {block}",
            key.name()
        );
    }
}

/// A gate high for frames 100 to 102 only, inside the first block at every
/// size but 1.
fn short_gate() -> Signal {
    Signal::from_fn(|frame| if (100..103).contains(&frame) { 1.0 } else { 0.0 })
}

/// A note held for 3 frames only: on at 100, off at 103.
fn short_note() -> [MidiEvent; 2] {
    [MidiEvent::note_on(100, 0, 60, 100), MidiEvent::note_off(103, 0, 60)]
}

/// Gate Shaper: its shortest gate, 1 ms, after one rising edge, which
/// starts and ends inside one block of 512 frames.
#[test]
fn gate_shaper_shows_a_short_gate() {
    let harness = Harness::new(&gate::SHAPER)
        .frames(1_024)
        .param(param!(gate::SHAPER, "length"), 0.001)
        .input(input!(gate::SHAPER, "gate"), short_gate());
    lights_at_every_block_size(&harness, display!(gate::SHAPER, "gate"));
}

/// MIDI Note: a 3-frame note.
#[test]
fn note_in_shows_a_short_note() {
    let harness = Harness::new(&midi::NOTE_IN).frames(1_024).midi(short_note());
    lights_at_every_block_size(&harness, display!(midi::NOTE_IN, "gate"));
}

/// Key State: a 3-frame note on the chosen key lights Held and Any.
#[test]
fn key_state_shows_a_short_note() {
    let harness = Harness::new(&midi::KEY_STATE).frames(1_024).midi(short_note());
    lights_at_every_block_size(&harness, display!(midi::KEY_STATE, "held"));
    lights_at_every_block_size(&harness, display!(midi::KEY_STATE, "any"));
}

/// Voice Assigner: a 3-frame gate on its input.
#[test]
fn voice_assigner_shows_a_short_gate() {
    let harness = Harness::new(&voice::ASSIGN)
        .frames(1_024)
        .input(input!(voice::ASSIGN, "gate"), short_gate());
    lights_at_every_block_size(&harness, display!(voice::ASSIGN, "gate"));
}

/// Arpeggiator: three notes held and a clock every 300 frames, as its
/// reference render plays them, at its shortest gate length (15 frames).
/// The clock stops at frame 3000, so the gate has ended by the last block.
#[test]
fn arpeggiator_shows_a_short_gate() {
    let harness = Harness::new(&note::ARPEGGIATOR)
        .seconds(0.1)
        .param(param!(note::ARPEGGIATOR, "read"), 1.0)
        .transport(TransportSettings::default())
        .param_clamped(param!(note::ARPEGGIATOR, "gate_length"), 0.05)
        .bundle_input(
            input!(note::ARPEGGIATOR, "pitch"),
            [0, 4, 7]
                .map(|semitones| Signal::constant(semitones as f32 / 120.0))
                .into(),
        )
        .bundle_input(
            input!(note::ARPEGGIATOR, "gate"),
            (0..3).map(|_| Signal::constant(1.0)).collect(),
        )
        .bundle_input(
            input!(note::ARPEGGIATOR, "velocity"),
            (0..3).map(|_| Signal::constant(0.5)).collect(),
        )
        .input(
            input!(note::ARPEGGIATOR, "clock"),
            Signal::from_fn(|frame| if frame < 3_000 && frame % 300 < 20 { 1.0 } else { 0.0 }),
        );
    lights_at_every_block_size(&harness, display!(note::ARPEGGIATOR, "gate"));
}

/// Envelope Follower: a loud burst a few frames long opens the gate.
#[test]
fn envelope_follower_shows_a_short_hit() {
    let hit = || Signal::from_fn(|frame| if (100..110).contains(&frame) { 1.0 } else { 0.0 });
    let harness = Harness::new(&env::ENVELOPE_FOLLOWER)
        .frames(4_096)
        .param(param!(env::ENVELOPE_FOLLOWER, "attack"), 0.001)
        .param(param!(env::ENVELOPE_FOLLOWER, "release"), 0.001)
        .param(param!(env::ENVELOPE_FOLLOWER, "threshold"), -20.0)
        .stereo_input(input!(env::ENVELOPE_FOLLOWER, "in"), [hit(), hit()]);
    lights_at_every_block_size(&harness, display!(env::ENVELOPE_FOLLOWER, "gate"));
}

/// With no gate at all, nothing lights.
#[test]
fn a_quiet_render_lights_nothing() {
    for block in BLOCK_SIZES {
        let render = Harness::new(&midi::NOTE_IN).frames(1_024).render_with_block(block);
        assert_eq!(
            render.display_seen(display!(midi::NOTE_IN, "gate")),
            0.0,
            "block size {block}"
        );
    }
}

/// Key State: while only another key is held, Any lights and Held does
/// not, so the two lamps cannot be swapped.
#[test]
fn key_state_lights_any_for_another_key() {
    let other = [MidiEvent::note_on(100, 0, 64, 100), MidiEvent::note_off(103, 0, 64)];
    let harness = Harness::new(&midi::KEY_STATE).frames(1_024).midi(other);
    for block in BLOCK_SIZES {
        let render = harness.render_with_block(block);
        assert_eq!(
            render.display_seen(display!(midi::KEY_STATE, "held")),
            0.0,
            "held, block size {block}"
        );
        assert_eq!(
            render.display_seen(display!(midi::KEY_STATE, "any")),
            1.0,
            "any, block size {block}"
        );
    }
}
