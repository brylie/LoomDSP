//! Unit tests for Note Variation's queue of late notes and its amounts. The
//! module's behaviour through its ports is tested in
//! `tests/note_variation.rs`.

use super::{Variation, WAITING};
use kudelma_core::ProcessContext;

/// Every note plays, late by up to the longest delay, with no velocity or
/// pitch change: chance, delay, velocity, and scale steps.
const ALL_PLAY: [f32; 4] = [1.0, 0.25, 0.0, 0.0];

/// With the oldest note not yet started, 40 rises fill the queue to
/// `WAITING`. The 33rd rise does not play, so its fall changes nothing,
/// and every rise still draws its four numbers.
#[test]
fn a_full_queue_drops_the_rise_and_its_fall() {
    assert_eq!(WAITING, 32, "note-effects.md, Note variation: at most 32 wait");
    let mut variation = Variation::new(48_000.0);
    let mut twin = variation.clone();
    let ctx = ProcessContext::new(48_000.0, 1, &[]);
    for rise in 1..=40 {
        variation.rise(&ctx, None, 0, 0.0, ALL_PLAY);
        // A fall at a new time would set a new end, so a fall that wrongly
        // ends the last queued note changes the queue.
        variation.now = rise as u64 * 10;
        if rise <= WAITING {
            assert!(variation.input_plays, "rise {rise}");
            variation.fall();
            continue;
        }
        assert!(!variation.input_plays, "rise {rise}");
        let queue = variation.queue;
        variation.fall();
        assert_eq!(variation.queue, queue, "rise {rise}");
        assert_eq!(variation.len, WAITING, "rise {rise}");
    }
    assert!(!variation.sounding);
    // The streams moved on by four draws per rise, dropped or not.
    for _ in 0..40 {
        twin.streams.iter_mut().for_each(|rng| {
            rng.draw();
        });
    }
    let next = |v: &mut Variation| v.streams.each_mut().map(|rng| rng.draw());
    assert_eq!(next(&mut variation), next(&mut twin));
}

/// A non-finite amount reads its parameter's default (note effects,
/// rule 6), and a finite one passes as it is.
#[test]
fn a_non_finite_amount_reads_its_default() {
    let defaults = Variation::AMOUNTS.map(|index| super::VARIATION.params[index].default);
    for (n, default) in defaults.into_iter().enumerate() {
        for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(Variation::amount(n, value), default, "amount {n}, {value}");
        }
        assert_eq!(Variation::amount(n, 0.125), 0.125);
    }
}
