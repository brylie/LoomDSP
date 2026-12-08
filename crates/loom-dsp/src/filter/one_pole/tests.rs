use super::*;
use crate::testing::{RATE, tone_gain, warped};

/// Both outputs match the analogue response under the bilinear transform,
/// and the cutoff is exactly the -3 dB point.
#[test]
fn response_matches_the_theory() {
    for cutoff in [100.0, 1_000.0, 10_000.0] {
        let coefficients = Coefficients::new(cutoff, RATE);
        for ratio in [0.1, 0.5, 1.0, 2.0] {
            let hz = f64::from(cutoff) * ratio;
            let w = warped(hz, f64::from(cutoff));
            let mut low = OnePole::new();
            let measured = tone_gain(hz, 1.0, |x| low.tick(x, coefficients).low);
            let expected = 1.0 / (1.0 + w * w).sqrt();
            assert!(
                (measured - expected).abs() < 2e-3,
                "low at {hz}: {measured} against {expected}"
            );
            let mut high = OnePole::new();
            let measured = tone_gain(hz, 1.0, |x| high.tick(x, coefficients).high);
            let expected = w / (1.0 + w * w).sqrt();
            assert!(
                (measured - expected).abs() < 2e-3,
                "high at {hz}: {measured} against {expected}"
            );
        }
    }
}

/// The two outputs always sum to the input.
#[test]
fn outputs_sum_to_the_input() {
    let coefficients = Coefficients::new(700.0, RATE);
    let mut filter = OnePole::new();
    for i in 0..1_000 {
        let input = (i as f32 * 0.3).sin();
        let o = filter.tick(input, coefficients);
        assert!((o.low + o.high - input).abs() < 1e-5);
    }
}

/// `reset` clears the memory.
#[test]
fn reset_clears_the_state() {
    let mut filter = OnePole::new();
    filter.tick(1.0, Coefficients::new(700.0, RATE));
    assert_ne!(filter, OnePole::new());
    filter.reset();
    assert_eq!(filter, OnePole::new());
}

/// [`magnitude_db`] gives what a sine measures through the filter, within
/// 0.05 dB, and the low-pass is 3 dB down at the cutoff.
#[test]
fn magnitude_db_is_what_the_filter_measures() {
    for cutoff in [5.0, 1_000.0, 12_000.0] {
        let coefficients = Coefficients::new(cutoff, RATE);
        for hz in [20.0, 300.0, 1_000.0, 4_000.0, 18_000.0] {
            for (response, pick) in [
                (Response::Low, (|o: Outputs| o.low) as fn(Outputs) -> f32),
                (Response::High, |o: Outputs| o.high),
            ] {
                let mut filter = OnePole::new();
                let measured = 20.0 * tone_gain(f64::from(hz), 1.0, |x| pick(filter.tick(x, coefficients))).log10();
                let computed = f64::from(magnitude_db(response, cutoff, hz, RATE));
                assert!(
                    (measured - computed).abs() < 0.05,
                    "{response:?} at {hz} Hz, cutoff {cutoff}: {measured} against {computed}"
                );
            }
        }
    }
    assert!((magnitude_db(Response::Low, 1_000.0, 1_000.0, RATE) + 3.0103).abs() < 0.01);
}

/// The all-pass output has a gain of 1 and the phase `-2 atan(w)`, -90
/// degrees at the cutoff, at frequencies on both sides of it.
#[test]
fn all_pass_is_flat_with_the_theory_phase() {
    let coefficients = Coefficients::new(1_000.0, crate::testing::RATE);
    for hz in [50.0, 300.0, 1_000.0, 3_000.0, 12_000.0] {
        let mut filter = OnePole::new();
        let (gain, phase) = crate::testing::tone_response(f64::from(hz), crate::testing::RATE, |x| {
            filter.tick(x, coefficients).all_pass()
        });
        let wanted = f64::from(all_pass_phase(1_000.0, hz, crate::testing::RATE));
        assert!((gain - 1.0).abs() < 1e-3, "{hz} Hz: gain {gain}");
        assert!((phase - wanted).abs() < 1e-3, "{hz} Hz: phase {phase} against {wanted}");
    }
    let at_cutoff = all_pass_phase(1_000.0, 1_000.0, crate::testing::RATE);
    assert!((at_cutoff + core::f32::consts::FRAC_PI_2).abs() < 1e-5, "{at_cutoff}");
}
