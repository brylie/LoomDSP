//! Note Filter acceptance checks (#997). Spec: `docs/design/note-effects.md`,
//! Note filter. Every test runs at block sizes 1, 77, and 512.
use kudelma_core::{input, output, param};
use kudelma_modules::note::FILTER;
use kudelma_test::{Harness, Render, Signal};

/// A gate high from `on` up to, not including, `off`.
fn gate(on: usize, off: usize) -> Signal {
    Signal::from_fn(move |f| if (on..off).contains(&f) { 1.0 } else { 0.0 })
}

/// Two notes: frames 10 to 100 and 200 to 300.
fn two_notes() -> Signal {
    Signal::from_fn(|f| {
        if (10..100).contains(&f) || (200..300).contains(&f) {
            1.0
        } else {
            0.0
        }
    })
}

/// Whether `port` is high at `frame`.
fn high(render: &Render, port: kudelma_core::OutputKey, frame: usize) -> bool {
    render.output(port)[frame] > 0.5
}

/// A note inside the range goes to `gate`, and one outside to `rest`, never
/// both at once.
#[test]
fn notes_go_to_one_output_by_range() {
    // Middle C (0) is in, an octave up (12 semitones, pitch 0.1) is out.
    let render = Harness::new(&FILTER)
        .frames(400)
        .param(param!(FILTER, "lowest_note"), -5.0)
        .param(param!(FILTER, "highest_note"), 5.0)
        .input(
            input!(FILTER, "pitch"),
            Signal::from_fn(|f| if f < 150 { 0.0 } else { 0.1 }),
        )
        .input(input!(FILTER, "gate"), two_notes())
        .check_block_sizes();
    assert!(high(&render, output!(FILTER, "gate"), 50) && !high(&render, output!(FILTER, "rest"), 50));
    assert!(high(&render, output!(FILTER, "rest"), 250) && !high(&render, output!(FILTER, "gate"), 250));
    assert!(!high(&render, output!(FILTER, "gate"), 150) && !high(&render, output!(FILTER, "rest"), 150));
}

/// The test is made on the rise: a note decided in range stays on `gate`
/// while its pitch glides out, and the next note goes to `rest`.
#[test]
fn a_note_keeps_its_output_while_it_glides() {
    let render = Harness::new(&FILTER)
        .frames(400)
        .param(param!(FILTER, "lowest_note"), -5.0)
        .param(param!(FILTER, "highest_note"), 5.0)
        .input(input!(FILTER, "pitch"), Signal::from_fn(|f| f as f32 * 0.001))
        .input(input!(FILTER, "gate"), two_notes())
        .check_block_sizes();
    // At frame 90 the pitch is 0.09, 10.8 semitones: out of range, still on gate.
    assert!((10..100).all(|f| high(&render, output!(FILTER, "gate"), f)));
    assert!((10..100).all(|f| !high(&render, output!(FILTER, "rest"), f)));
    assert!((200..300).all(|f| high(&render, output!(FILTER, "rest"), f)));
}

/// Velocity is tested too: a soft note is out of a range that starts at 50 %.
#[test]
fn velocity_is_a_second_range() {
    let render = Harness::new(&FILTER)
        .frames(400)
        .param(param!(FILTER, "lowest_velocity"), 0.5)
        .input(
            input!(FILTER, "velocity"),
            Signal::from_fn(|f| if f < 150 { 0.8 } else { 0.2 }),
        )
        .input(input!(FILTER, "gate"), two_notes())
        .check_block_sizes();
    assert!(high(&render, output!(FILTER, "gate"), 50));
    assert!(high(&render, output!(FILTER, "rest"), 250));
}

/// A crossed range reads the lower value as the low end.
#[test]
fn a_crossed_range_reads_the_lower_end_as_low() {
    let render = Harness::new(&FILTER)
        .frames(200)
        .param(param!(FILTER, "lowest_note"), 5.0)
        .param(param!(FILTER, "highest_note"), -5.0)
        .input(input!(FILTER, "pitch"), Signal::constant(0.0))
        .input(input!(FILTER, "gate"), gate(10, 100))
        .check_block_sizes();
    assert!(high(&render, output!(FILTER, "gate"), 50));
}

/// A range turned during a note does not move it; the next note reads the
/// new range.
#[test]
fn a_turned_range_reaches_the_next_note() {
    let render = Harness::new(&FILTER)
        .frames(400)
        .param(param!(FILTER, "highest_note"), 67.0)
        .param_at(0.0005, param!(FILTER, "highest_note"), -10.0)
        .input(input!(FILTER, "pitch"), Signal::constant(0.0))
        .input(input!(FILTER, "gate"), two_notes())
        .sample_rate(48_000.0)
        .check_block_sizes();
    assert!((10..100).all(|f| high(&render, output!(FILTER, "gate"), f)));
    assert!((200..300).all(|f| high(&render, output!(FILTER, "rest"), f)));
}

/// Every MIDI note, as its `f32` pitch from `pitch_of`, passes a range that
/// starts and ends on it: an `f32` pitch can land a hair under its semitone
/// (63 reads 62.999996), and the note ends still include it.
#[test]
fn every_note_passes_a_range_of_itself() {
    let tuning = kudelma_core::scale::Tuning::EQUAL_12;
    for semitone in -60i32..=67 {
        let pitch = tuning.pitch_of(semitone.rem_euclid(12) as usize, semitone.div_euclid(12));
        let render = Harness::new(&FILTER)
            .frames(40)
            .param(param!(FILTER, "lowest_note"), semitone as f32)
            .param(param!(FILTER, "highest_note"), semitone as f32)
            .input(input!(FILTER, "pitch"), Signal::constant(pitch))
            .input(input!(FILTER, "gate"), gate(10, 30))
            .check_block_sizes();
        assert!(high(&render, output!(FILTER, "gate"), 20), "semitone {semitone}");
    }
}
