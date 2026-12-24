//! Note hold acceptance checks (#997). Spec: `docs/design/note-effects.md`,
//! Note hold. Every harness test runs at block sizes 1, 77, and 512.

use crate::common::{NoteOutputs, Played, note_outputs, played};
use kudelma_core::{input, output, param};
use kudelma_modules::note::HOLD;
use kudelma_test::{Harness, Render, Signal};

/// The note outputs of the module under test.
const NOTES: NoteOutputs = note_outputs!(HOLD);

/// A gate high from `on` up to, not including, `off`.
fn gate(on: usize, off: usize) -> Signal {
    Signal::from_fn(move |f| if (on..off).contains(&f) { 1.0 } else { 0.0 })
}

/// A gate high over each of `spans`.
fn gates(spans: &'static [(usize, usize)]) -> Signal {
    Signal::from_fn(move |f| {
        if spans.iter().any(|&(on, off)| (on..off).contains(&f)) {
            1.0
        } else {
            0.0
        }
    })
}

/// The constant pitch of `semitones` above middle C.
fn pitch(semitones: i32) -> Signal {
    Signal::constant(semitones as f32 / 120.0)
}

/// The notes played, as (start, end, semitones), in start order.
fn notes(render: &Render) -> Vec<(usize, usize, i32)> {
    played(render, 8, NOTES)
        .iter()
        .map(|note: &Played| (note.start, note.end, (note.pitch * 120.0).round() as i32))
        .collect()
}

/// One key, C, held over each of `spans`, in `length_mode`.
fn one_key(length_mode: f32, spans: &'static [(usize, usize)]) -> Harness {
    Harness::new(&HOLD)
        .frames(4_000)
        .param(param!(HOLD, "length_mode"), length_mode)
        .input(input!(HOLD, "pitch"), pitch(0))
        .input(input!(HOLD, "gate"), gates(spans))
}

/// From input, the default, plays each note as its key: the module passes
/// notes through.
#[test]
fn from_input_ends_each_note_with_its_key() {
    let render = one_key(0.0, &[(100, 400), (1_000, 1_100)]).check_block_sizes();
    assert_eq!(notes(&render), vec![(100, 400, 0), (1_000, 1_100, 0)]);
}

/// Seconds gives every note the set length, whether the key is short or
/// long.
#[test]
fn seconds_sets_every_length() {
    let render = one_key(1.0, &[(100, 150), (1_000, 3_000)])
        .param(param!(HOLD, "length"), 0.01)
        .check_block_sizes();
    assert_eq!(notes(&render), vec![(100, 580, 0), (1_000, 1_480, 0)]);
}

/// Notes reads the length at the tempo: 1/16 at 120 beats per minute is
/// 0.125 s.
#[test]
fn notes_sets_the_length_at_the_tempo() {
    let render = one_key(2.0, &[(100, 150)])
        .frames(8_000)
        .param(param!(HOLD, "note"), 18.0)
        .check_block_sizes();
    assert_eq!(notes(&render), vec![(100, 6_100, 0)]);
}

/// Scaled with a factor of 2 doubles each note.
#[test]
fn scaled_doubles_each_note() {
    let render = one_key(3.0, &[(100, 400), (1_000, 1_100)])
        .param(param!(HOLD, "factor"), 2.0)
        .check_block_sizes();
    assert_eq!(notes(&render), vec![(100, 700, 0), (1_000, 1_200, 0)]);
}

/// While `hold` is high, released notes keep sounding, and all of them end
/// on the frame it falls. A note still held then goes on.
#[test]
fn hold_keeps_notes_until_it_falls() {
    let render = Harness::new(&HOLD)
        .frames(4_000)
        .bundle_input(input!(HOLD, "pitch"), vec![pitch(0), pitch(4), pitch(7)])
        .bundle_input(
            input!(HOLD, "gate"),
            vec![gate(100, 300), gate(200, 500), gate(600, 3_000)],
        )
        .input(input!(HOLD, "hold"), gate(350, 2_000))
        .check_block_sizes();
    // C ends before hold rises; E and G go on until it falls, and G after.
    assert_eq!(notes(&render), vec![(100, 300, 0), (200, 2_000, 4), (600, 3_000, 7)]);
}

/// With `latch` On, released notes keep sounding until the next key press
/// after every key was up; they end on that frame, and the new note starts.
/// A key pressed while another is down adds to the chord.
#[test]
fn latch_keeps_a_chord_until_the_next_one() {
    let render = Harness::new(&HOLD)
        .frames(4_000)
        .param(param!(HOLD, "latch"), 1.0)
        .bundle_input(input!(HOLD, "pitch"), vec![pitch(0), pitch(4), pitch(9)])
        .bundle_input(
            input!(HOLD, "gate"),
            vec![gate(100, 300), gate(200, 400), gate(1_500, 1_700)],
        )
        .check_block_sizes();
    let played = notes(&render);
    // C and E are a chord (E pressed while C was down), latched to 1,500.
    assert_eq!(played[0], (100, 1_500, 0));
    assert_eq!(played[1], (200, 1_500, 4));
    // A, pressed after every key was up, is latched to the end.
    assert_eq!(played[2], (1_500, 4_000, 9));
}

/// Turning `latch` Off ends the latched notes on that frame.
#[test]
fn turning_latch_off_ends_the_latched_notes() {
    let render = one_key(0.0, &[(100, 300)])
        .param(param!(HOLD, "latch"), 1.0)
        .param_at(0.05, param!(HOLD, "latch"), 0.0)
        .check_block_sizes();
    assert_eq!(notes(&render), vec![(100, 2_400, 0)]);
}

/// A key pressed again on a pitch that still sounds retriggers its voice:
/// one voice, with a one-sample low, not a second note on another voice.
#[test]
fn a_held_pitch_pressed_again_retriggers_its_voice() {
    let render = one_key(1.0, &[(100, 150), (1_000, 1_050)])
        .frames(8_000)
        .param(param!(HOLD, "length"), 0.1)
        .check_block_sizes();
    let played = played(&render, 8, NOTES);
    assert!(played.iter().all(|note| note.voice == played[0].voice), "{played:?}");
    // The first note is cut by the retrigger, which ends 0.1 s after it.
    assert_eq!(notes(&render), vec![(100, 1_000, 0), (1_001, 5_800, 0)]);
}

/// Two keys down on one pitch hand the note to the later key: the note
/// follows it, and the earlier key's release does nothing.
#[test]
fn a_second_key_on_a_pitch_takes_the_note() {
    let render = Harness::new(&HOLD)
        .frames(2_000)
        .bundle_input(input!(HOLD, "pitch"), vec![pitch(0), pitch(0)])
        .bundle_input(input!(HOLD, "gate"), vec![gate(100, 1_000), gate(500, 1_500)])
        .check_block_sizes();
    // The second key retriggers the note, after its one-sample low.
    assert_eq!(notes(&render), vec![(100, 500, 0), (501, 1_500, 0)]);
}

/// `hold` keeps latched notes when `latch` turns Off, until it falls.
#[test]
fn hold_keeps_latched_notes_when_latch_turns_off() {
    let render = one_key(0.0, &[(100, 300)])
        .param(param!(HOLD, "latch"), 1.0)
        .param_at(0.02, param!(HOLD, "latch"), 0.0)
        .input(input!(HOLD, "hold"), gate(200, 2_000))
        .check_block_sizes();
    assert_eq!(notes(&render), vec![(100, 2_000, 0)]);
}

/// A note that outlives its key keeps the pressure and timbre it had when
/// the key was released (rule 6).
#[test]
fn a_note_past_its_key_keeps_its_pressure_and_timbre() {
    let ramp = || Signal::from_fn(|f| f as f32 / 4_000.0);
    let render = one_key(1.0, &[(100, 300)])
        .param(param!(HOLD, "length"), 0.05)
        .input(input!(HOLD, "pressure"), ramp())
        .input(input!(HOLD, "timbre"), ramp())
        .check_block_sizes();
    for output in [output!(HOLD, "pressure"), output!(HOLD, "timbre")] {
        let values = render.voice_output(output, 0, 0);
        // The last frame the key was down, and every frame after.
        assert_eq!(values[299], 299.0 / 4_000.0);
        assert!(values[300..2_000].iter().all(|&v| v == values[299]), "{output}");
    }
}

/// `Module::reset` returns Note hold to its start, a latched note included.
#[test]
fn module_reset_returns_to_the_start() {
    one_key(1.0, &[(100, 300), (1_000, 1_100)])
        .param(param!(HOLD, "latch"), 1.0)
        .check_reset();
}
