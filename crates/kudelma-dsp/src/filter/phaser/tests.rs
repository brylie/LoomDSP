use super::*;
use crate::testing::{RATE, tone_gain, tone_response};
use core::f64::consts::PI;

/// The chain with no feedback has unit gain at every frequency, and its
/// phase is `stages` times one section's (Smith, "Allpass Filters").
#[test]
fn chain_is_flat_and_turns_stages_times_as_far() {
    let coefficients = Coefficients::new(800.0, RATE);
    for stages in [2, 4, 12] {
        for hz in [50.0, 400.0, 800.0, 3_000.0, 12_000.0] {
            let mut chain = Phaser::new();
            let (gain, measured) = tone_response(hz, RATE, |x| chain.tick(x, coefficients, stages, 0.0));
            assert!((gain - 1.0).abs() < 2e-3, "{stages} stages at {hz} Hz: gain {gain}");
            let expected = f64::from(phase(800.0, stages, hz as f32, RATE));
            // Compare on the circle: the measured phase is in -π to π.
            let difference = (measured - expected).rem_euclid(2.0 * PI);
            let difference = difference.min(2.0 * PI - difference);
            assert!(
                difference < 2e-3,
                "{stages} stages at {hz} Hz: {measured} against {expected}"
            );
        }
    }
}

/// One section turns -90 degrees at its break frequency.
#[test]
fn one_section_is_a_quarter_turn_at_the_break() {
    for cutoff in [100.0, 800.0, 5_000.0] {
        let turn = phase(cutoff, 1, cutoff, RATE);
        assert!((turn + core::f32::consts::FRAC_PI_2).abs() < 1e-5, "{cutoff}: {turn}");
    }
}

/// Dry plus wet in equal parts cancels at each predicted notch, and there
/// are exactly `stages / 2` of them below half the rate.
#[test]
fn equal_mix_cancels_at_the_closed_form_notches() {
    for stages in [2, 4, 8, 12] {
        let coefficients = Coefficients::new(1_000.0, RATE);
        let notches: Vec<f32> = (0..).map_while(|k| notch_hz(k, 1_000.0, stages, RATE)).collect();
        assert_eq!(notches.len(), stages / 2, "{stages} stages");
        for pair in notches.windows(2) {
            assert!(pair[0] < pair[1], "rising: {notches:?}");
        }
        for &hz in &notches {
            let turn = phase(1_000.0, stages, hz, RATE);
            let odd = (f64::from(-turn) / PI - 1.0) / 2.0;
            assert!(
                (odd - odd.round()).abs() < 1e-3,
                "{stages} stages at {hz}: phase {turn}"
            );
            let mut chain = Phaser::new();
            let gain = tone_gain(f64::from(hz), 1.0, |x| {
                0.5 * (x + chain.tick(x, coefficients, stages, 0.0))
            });
            assert!(gain < 1e-2, "{stages} stages: {gain} at the notch {hz} Hz");
        }
    }
}

/// The mix is near full between notches: it is not a broad cut.
#[test]
fn equal_mix_passes_between_notches() {
    let coefficients = Coefficients::new(1_000.0, RATE);
    let low = notch_hz(0, 1_000.0, 4, RATE).unwrap_or_default();
    let high = notch_hz(1, 1_000.0, 4, RATE).unwrap_or_default();
    let between = f64::from((low * high).sqrt());
    let mut chain = Phaser::new();
    let gain = tone_gain(between, 1.0, |x| 0.5 * (x + chain.tick(x, coefficients, 4, 0.0)));
    assert!(gain > 0.9, "{gain} at {between} Hz");
}

/// A notch past the count, or a chain of no sections, has no notch.
#[test]
fn notches_past_the_count_are_none() {
    assert_eq!(notch_hz(2, 1_000.0, 4, RATE), None);
    assert_eq!(notch_hz(0, 1_000.0, 0, RATE), None);
    assert_eq!(notch_hz(0, 1_000.0, 1, RATE), None);
}

/// Feedback from the last section adds one delayed copy: the first two
/// samples of an impulse match the loop's equation.
#[test]
fn feedback_adds_the_last_output_once_a_sample_later() {
    let coefficients = Coefficients::new(1_000.0, RATE);
    let (mut with, mut without) = (Phaser::new(), Phaser::new());
    let first = with.tick(1.0, coefficients, 4, 0.5);
    assert_eq!(first, without.tick(1.0, coefficients, 4, 0.0));
    // The second input to the chain is 0 + 0.5 × first.
    let mut reference = without;
    let expected = reference.tick(0.5 * first, coefficients, 4, 0.0);
    assert_eq!(with.tick(0.0, coefficients, 4, 0.5), expected);
}

/// At the most feedback, either sign, a full-swing sweep over 10 s of loud
/// noise stays bounded by the loop's peak gain, `1 / (1 - 0.9)`.
#[test]
fn most_feedback_stays_bounded_under_a_sweep() {
    for feedback in [MOST_FEEDBACK, -MOST_FEEDBACK] {
        let mut chain = Phaser::new();
        let mut seed = 0x1234_5678_u32;
        let mut peak = 0.0_f32;
        for i in 0..(10.0 * RATE) as usize {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let x = (seed as f32 / u32::MAX as f32) * 2.0 - 1.0;
            let sweep = (i as f32 * core::f32::consts::TAU * 2.0 / RATE).sin();
            let hz = 800.0 * 2.0_f32.powf(4.0 * sweep);
            let y = chain.tick(x, Coefficients::new(hz.min(0.45 * RATE), RATE), 12, feedback);
            peak = peak.max(y.abs());
        }
        assert!(
            peak.is_finite() && peak < 1.0 / (1.0 - MOST_FEEDBACK),
            "{feedback}: {peak}"
        );
    }
}

/// A lowered count sets the sections it leaves at rest, so raising it again
/// starts them quiet: the chain at 6 stages after a dip to 2 matches a chain
/// that ran 2 sections only and then 6, with no burst of old state.
#[test]
fn a_lowered_count_clears_the_sections_it_leaves() {
    let coefficients = Coefficients::new(500.0, RATE);
    let (mut dipped, mut fresh) = (Phaser::new(), Phaser::new());
    for i in 0..100 {
        let x = (i as f32 * 0.1).sin();
        dipped.tick(x, coefficients, 6, 0.0);
        fresh.tick(x, coefficients, 2, 0.0);
    }
    dipped.tick(0.3, coefficients, 2, 0.0);
    fresh.tick(0.3, coefficients, 2, 0.0);
    assert!(dipped.stages[2..].iter().all(|s| *s == OnePole::default()));
    for _ in 0..10 {
        assert_eq!(
            dipped.tick(0.0, coefficients, 6, 0.0),
            fresh.tick(0.0, coefficients, 6, 0.0)
        );
    }
}

/// A reset clears every section and the feedback memory.
#[test]
fn reset_clears_the_chain() {
    let coefficients = Coefficients::new(500.0, RATE);
    let mut chain = Phaser::new();
    chain.tick(1.0, coefficients, 12, 0.5);
    chain.reset();
    assert_eq!(chain, Phaser::new());
}
