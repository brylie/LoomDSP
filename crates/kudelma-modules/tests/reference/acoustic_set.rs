//! Reference renders of the acoustic set's modules.

use super::*;
use kudelma_core::{input, param};

/// Reference render for `core.acoustic.bars`: a vibraphone struck
/// twice, the second time higher and softer, with Let ring off.
#[test]
fn bars() {
    Harness::new(&acoustic::BARS)
        .seconds(0.25)
        .input(
            input!(acoustic::BARS, "gate"),
            Signal::from_fn(|frame| f32::from(u8::from(frame % 6000 < 4000))),
        )
        .input(
            input!(acoustic::BARS, "pitch"),
            Signal::from_fn(|frame| if frame < 6000 { 0.0 } else { 0.07 }),
        )
        .input(
            input!(acoustic::BARS, "velocity"),
            Signal::from_fn(|frame| if frame < 6000 { 1.0 } else { 0.5 }),
        )
        .param(param!(acoustic::BARS, "instrument"), 2.0)
        .param(param!(acoustic::BARS, "let_ring"), 0.0)
        .check(reference!("bars"));
}

/// Strike C6 twice on the glockenspiel. The second blow is light.
#[test]
fn bars_glockenspiel() {
    Harness::new(&acoustic::BARS)
        .seconds(0.5)
        .input(
            input!(acoustic::BARS, "gate"),
            Signal::from_fn(|frame| f32::from(u8::from(frame % 12000 < 480))),
        )
        .input(
            input!(acoustic::BARS, "pitch"),
            Signal::from_fn(|_| kudelma_core::signal::pitch::from_midi_note(84.0)),
        )
        .input(
            input!(acoustic::BARS, "velocity"),
            Signal::from_fn(|frame| if frame < 12000 { 1.0 } else { 0.4 }),
        )
        .param(param!(acoustic::BARS, "instrument"), 3.0)
        .check(reference!("bars_glockenspiel"));
}

/// Reference render for `core.acoustic.bells`: a tubular bell struck at G4,
/// then a softer one a fourth higher, with Beats at 2 Hz and Let ring off for
/// the second.
#[test]
fn bells() {
    Harness::new(&acoustic::BELLS)
        .seconds(0.5)
        .input(
            input!(acoustic::BELLS, "gate"),
            Signal::from_fn(|frame| f32::from(u8::from(frame % 12000 < 8000))),
        )
        .input(
            input!(acoustic::BELLS, "pitch"),
            Signal::from_fn(|frame| {
                kudelma_core::signal::pitch::from_midi_note(if frame < 12000 { 67.0 } else { 72.0 })
            }),
        )
        .input(
            input!(acoustic::BELLS, "velocity"),
            Signal::from_fn(|frame| if frame < 12000 { 1.0 } else { 0.5 }),
        )
        .param(param!(acoustic::BELLS, "instrument"), 0.0)
        .param(param!(acoustic::BELLS, "beats"), 2.0)
        .param(param!(acoustic::BELLS, "let_ring"), 0.0)
        .check(reference!("bells"));
}

/// A singing bowl struck once at A3, and left to ring.
#[test]
fn bells_singing_bowl() {
    Harness::new(&acoustic::BELLS)
        .seconds(0.5)
        .input(
            input!(acoustic::BELLS, "gate"),
            Signal::from_fn(|frame| f32::from(u8::from(frame < 480))),
        )
        .input(
            input!(acoustic::BELLS, "pitch"),
            Signal::from_fn(|_| kudelma_core::signal::pitch::from_midi_note(57.0)),
        )
        .param(param!(acoustic::BELLS, "instrument"), 1.0)
        .check(reference!("bells_singing_bowl"));
}

/// Reference render for `core.acoustic.plucked-string`: a koto plucked, bent up
/// while it rings as a hand presses the string, and plucked again softer, with
/// Let ring off.
#[test]
fn plucked_string() {
    Harness::new(&acoustic::PLUCKED_STRING)
        .seconds(0.25)
        .input(
            input!(acoustic::PLUCKED_STRING, "gate"),
            Signal::from_fn(|frame| f32::from(u8::from(frame % 6000 < 4800))),
        )
        .input(
            input!(acoustic::PLUCKED_STRING, "pitch"),
            Signal::from_fn(|frame| ((frame as f32 - 1500.0) / 1500.0).clamp(0.0, 1.0) / 60.0),
        )
        .input(
            input!(acoustic::PLUCKED_STRING, "velocity"),
            Signal::from_fn(|frame| if frame < 6000 { 1.0 } else { 0.5 }),
        )
        .param(param!(acoustic::PLUCKED_STRING, "instrument"), 4.0)
        .param(param!(acoustic::PLUCKED_STRING, "let_ring"), 0.0)
        .check(reference!("plucked_string"));
}

/// A softer B3 stops a ringing G3 on the nylon guitar.
#[test]
fn plucked_string_nylon() {
    Harness::new(&acoustic::PLUCKED_STRING)
        .seconds(0.5)
        .input(
            input!(acoustic::PLUCKED_STRING, "gate"),
            Signal::from_fn(|frame| f32::from(u8::from(frame % 12000 < 480))),
        )
        .input(
            input!(acoustic::PLUCKED_STRING, "pitch"),
            Signal::from_fn(|frame| {
                kudelma_core::signal::pitch::from_midi_note(if frame < 12000 { 55.0 } else { 59.0 })
            }),
        )
        .input(
            input!(acoustic::PLUCKED_STRING, "velocity"),
            Signal::from_fn(|frame| if frame < 12000 { 1.0 } else { 0.4 }),
        )
        .check(reference!("plucked_string_nylon"));
}

/// A harp D4. Let the soundboard ring, then stop it with the gate.
#[test]
fn plucked_string_harp() {
    Harness::new(&acoustic::PLUCKED_STRING)
        .seconds(0.5)
        .input(
            input!(acoustic::PLUCKED_STRING, "gate"),
            Signal::from_fn(|frame| f32::from(u8::from(frame < 18000))),
        )
        .input(
            input!(acoustic::PLUCKED_STRING, "pitch"),
            Signal::from_fn(|_| kudelma_core::signal::pitch::from_midi_note(62.0)),
        )
        .param(param!(acoustic::PLUCKED_STRING, "instrument"), 2.0)
        .param(param!(acoustic::PLUCKED_STRING, "let_ring"), 0.0)
        .check(reference!("plucked_string_harp"));
}

/// Reference render for `core.acoustic.drum`: a snare drum struck hard on its
/// usual note, tuned up while it rings, and struck again softer.
#[test]
fn drum() {
    Harness::new(&acoustic::DRUM)
        .seconds(0.25)
        .input(
            input!(acoustic::DRUM, "gate"),
            Signal::from_fn(|frame| f32::from(u8::from(frame % 6000 < 2400))),
        )
        .input(
            input!(acoustic::DRUM, "pitch"),
            Signal::from_fn(|frame| ((frame as f32 - 1500.0) / 1500.0).clamp(0.0, 1.0) / 60.0 - 0.05),
        )
        .input(
            input!(acoustic::DRUM, "velocity"),
            Signal::from_fn(|frame| if frame < 6000 { 1.0 } else { 0.5 }),
        )
        .param(param!(acoustic::DRUM, "instrument"), 3.0)
        .check(reference!("drum"));
}

/// Reference render for `core.acoustic.drum`'s kick drum: struck hard, then
/// softer, so the beater and the damped skin show at two strengths.
#[test]
fn drum_kick() {
    Harness::new(&acoustic::DRUM)
        .seconds(0.25)
        .input(
            input!(acoustic::DRUM, "gate"),
            Signal::from_fn(|frame| f32::from(u8::from(frame % 6000 < 2400))),
        )
        .input(
            input!(acoustic::DRUM, "velocity"),
            Signal::from_fn(|frame| if frame < 6000 { 1.0 } else { 0.4 }),
        )
        .param(param!(acoustic::DRUM, "instrument"), 6.0)
        .check(reference!("drum_kick"));
}

/// Reference render for `core.acoustic.cymbal`: a closed hi-hat struck, then
/// struck open, and the foot closes it with a chick while it rings.
#[test]
fn cymbal() {
    Harness::new(&acoustic::CYMBAL)
        .seconds(0.25)
        .input(
            input!(acoustic::CYMBAL, "gate"),
            Signal::from_fn(|frame| f32::from(u8::from(frame % 6000 < 1200))),
        )
        .input(
            input!(acoustic::CYMBAL, "pedal"),
            Signal::from_fn(|frame| if (5000..10_000).contains(&frame) { 0.0 } else { 1.0 }),
        )
        .check(reference!("cymbal"));
}

/// The bass drum rings freely, then the hand lands and stays for a second stroke.
#[test]
fn drum_bass() {
    Harness::new(&acoustic::DRUM)
        .seconds(0.4)
        .input(
            input!(acoustic::DRUM, "gate"),
            Signal::from_fn(|frame| f32::from(u8::from(frame % 9600 < 480))),
        )
        .param(param!(acoustic::DRUM, "instrument"), 2.0)
        .param_at(0.15, param!(acoustic::DRUM, "damp"), 0.5)
        .check(reference!("drum_bass"));
}

/// Two tom strokes at the usual tuning. The second is softer.
#[test]
fn drum_tom() {
    Harness::new(&acoustic::DRUM)
        .seconds(0.25)
        .input(
            input!(acoustic::DRUM, "gate"),
            Signal::from_fn(|frame| f32::from(u8::from(frame % 6000 < 480))),
        )
        .input(
            input!(acoustic::DRUM, "velocity"),
            Signal::from_fn(|frame| if frame < 6000 { 1.0 } else { 0.45 }),
        )
        .check(reference!("drum_tom"));
}

/// Reference render for `core.acoustic.shaker`: maracas struck by a
/// gate, whose end is the stroke back, and then shaken by a moving hand.
#[test]
fn shaker() {
    Harness::new(&acoustic::SHAKER)
        .seconds(0.5)
        .input(
            input!(acoustic::SHAKER, "gate"),
            Signal::from_fn(|frame| f32::from(u8::from(frame < 4800))),
        )
        .input(
            input!(acoustic::SHAKER, "motion"),
            Signal::from_fn(|frame| {
                let turn = (frame as f32 - 12_000.0).max(0.0) / 48_000.0 * 6.0;
                (std::f32::consts::TAU * turn).sin()
            }),
        )
        .check(reference!("shaker"));
}

/// The same shaker makes a strong stroke, a lighter return and a soft stroke.
#[test]
fn shaker_shaker() {
    Harness::new(&acoustic::SHAKER)
        .seconds(0.7)
        .input(
            input!(acoustic::SHAKER, "gate"),
            Signal::from_fn(|frame| f32::from(u8::from(frame % 16800 < 6000))),
        )
        .input(
            input!(acoustic::SHAKER, "velocity"),
            Signal::from_fn(|frame| if frame < 16800 { 1.0 } else { 0.4 }),
        )
        .param(param!(acoustic::SHAKER, "instrument"), 1.0)
        .param(param!(acoustic::SHAKER, "seed"), 42.0)
        .check(reference!("shaker_shaker"));
}

/// Reference render for `core.acoustic.bowed-string`: a viola bowed by a gate while
/// its note slides, and then drawn by the arm alone.
#[test]
fn bowed_string() {
    Harness::new(&acoustic::BOWED_STRING)
        .seconds(0.5)
        .input(
            input!(acoustic::BOWED_STRING, "gate"),
            Signal::from_fn(|frame| f32::from(u8::from(frame < 12_000))),
        )
        .input(
            input!(acoustic::BOWED_STRING, "pitch"),
            Signal::from_fn(|frame| ((frame as f32 - 6000.0) / 3000.0).clamp(0.0, 1.0) / 60.0),
        )
        .input(
            input!(acoustic::BOWED_STRING, "arm"),
            Signal::from_fn(|frame| ((frame as f32 - 14_000.0) / 48_000.0).max(0.0)),
        )
        .check(reference!("bowed_string"));
}

/// The string that a hand plucks, on a cello, with no bow.
#[test]
fn bowed_string_plucked() {
    Harness::new(&acoustic::BOWED_STRING)
        .seconds(0.25)
        .input(
            input!(acoustic::BOWED_STRING, "gate"),
            Signal::from_fn(|frame| f32::from(u8::from(frame < 6000))),
        )
        .param(param!(acoustic::BOWED_STRING, "instrument"), 2.0)
        .param(param!(acoustic::BOWED_STRING, "technique"), 8.0)
        .check(reference!("bowed_string_plucked"));
}

/// Reference render for `core.acoustic.string-section`: four violas that differ,
/// and stop.
#[test]
fn string_section() {
    Harness::new(&acoustic::STRING_SECTION)
        .seconds(0.5)
        .input(
            input!(acoustic::STRING_SECTION, "gate"),
            Signal::from_fn(|frame| f32::from(u8::from(frame < 18_000))),
        )
        .param(param!(acoustic::STRING_SECTION, "players"), 2.0)
        .check(reference!("string_section"));
}

/// With no wander and no lean, the section is as it was before them: this is the
/// render `string_section` had then (bowed-string.md, rules 19 and 20).
#[test]
fn string_section_still() {
    Harness::new(&acoustic::STRING_SECTION)
        .seconds(0.5)
        .input(
            input!(acoustic::STRING_SECTION, "gate"),
            Signal::from_fn(|frame| f32::from(u8::from(frame < 18_000))),
        )
        .param(param!(acoustic::STRING_SECTION, "players"), 2.0)
        .param(param!(acoustic::STRING_SECTION, "wander"), 0.0)
        .param(param!(acoustic::STRING_SECTION, "lean"), 0.0)
        .check(reference!("string_section_still"));
}

/// A slow Legato note that leans in, and a second that comes 0.22 s after it and
/// does not (rule 20).
#[test]
fn string_section_legato() {
    Harness::new(&acoustic::STRING_SECTION)
        .seconds(1.0)
        .input(
            input!(acoustic::STRING_SECTION, "gate"),
            Signal::from_fn(|frame| f32::from(u8::from(frame < 10_000 || (10_480..45_000).contains(&frame)))),
        )
        .param(param!(acoustic::STRING_SECTION, "technique"), 1.0)
        .param(param!(acoustic::STRING_SECTION, "players"), 2.0)
        .check(reference!("string_section_legato"));
}
