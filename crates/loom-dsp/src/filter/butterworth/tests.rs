use super::*;
use crate::testing::{RATE, tone_response};

/// Every order of every response is 3.01 dB down at the cutoff, for the
/// low-pass and the high-pass, by the formula.
#[test]
fn every_order_is_three_db_down_at_the_cutoff() {
    for order in 1..=MAX_ORDER {
        for response in [Response::Low, Response::High] {
            for cutoff in [100.0, 1_000.0, 5_000.0] {
                let db = magnitude_db(response, order, cutoff, cutoff, RATE);
                assert!(
                    (db + 3.0103).abs() < 0.01,
                    "{response:?} order {order} at {cutoff}: {db}"
                );
            }
        }
    }
}

/// The rates the measured tests run at (filters.md criterion).
const RATES: [f32; 2] = [44_100.0, 48_000.0];

/// What a sine measures through the chain matches [`magnitude_db`] within
/// 0.05 dB, from 20 Hz to 0.45 of the sample rate, for every order and the
/// low-pass and high-pass, at cutoffs from 100 Hz to 5 kHz, at 44.1 and
/// 48 kHz (filters.md criterion).
#[test]
fn the_chain_measures_as_the_butterworth_formula() {
    for rate in RATES {
        for order in 1..=MAX_ORDER {
            for response in [Response::Low, Response::High] {
                for cutoff in [100.0, 1_000.0, 5_000.0] {
                    let coefficients = Coefficients::new(response, order, cutoff, rate);
                    for hz in [20.0, 50.0, cutoff / 2.0, cutoff * 2.0, cutoff * 4.0, 0.45 * rate] {
                        if hz > 0.45 * rate {
                            continue;
                        }
                        let computed = f64::from(magnitude_db(response, order, cutoff, hz, rate));
                        // Below -100 dB the measure is rounding noise.
                        if computed < -100.0 {
                            continue;
                        }
                        let mut filter = Butterworth::new();
                        let (gain, _) = tone_response(f64::from(hz), rate, |x| filter.tick(x, coefficients));
                        let measured = 20.0 * gain.max(1e-12).log10();
                        assert!(
                            (measured - computed).abs() < 0.05,
                            "{rate} Hz rate, {response:?} order {order}, cutoff {cutoff}, at {hz} Hz: {measured} against {computed}"
                        );
                    }
                }
            }
        }
    }
}

/// The chain itself, measured with a sine at the cutoff, is 3.01 dB down
/// within 0.01 dB for every order, both responses, cutoffs from 100 Hz to
/// 5 kHz, at 44.1 and 48 kHz (filters.md criterion).
#[test]
fn the_chain_measures_three_db_down_at_the_cutoff() {
    for rate in RATES {
        for order in 1..=MAX_ORDER {
            for response in [Response::Low, Response::High] {
                for cutoff in [100.0, 1_000.0, 5_000.0] {
                    let coefficients = Coefficients::new(response, order, cutoff, rate);
                    let mut filter = Butterworth::new();
                    let (gain, _) = tone_response(f64::from(cutoff), rate, |x| filter.tick(x, coefficients));
                    let db = 20.0 * gain.log10();
                    assert!(
                        (db + 3.0103).abs() < 0.01,
                        "{rate} Hz rate, {response:?} order {order} at {cutoff}: {db}"
                    );
                }
            }
        }
    }
}

/// An impulse rings down to exact zeros: after 1 s of silence the last
/// 1000 outputs are 0 and the state is a new chain's, for every order and
/// response (rule 6). Without the flush, f32 state can hang in subnormal
/// numbers for hundreds of thousands of frames.
#[test]
fn an_impulse_rings_down_to_exact_zeros() {
    for order in 1..=MAX_ORDER {
        for response in [Response::Low, Response::High, Response::All] {
            for cutoff in [100.0, 1_000.0] {
                let coefficients = Coefficients::new(response, order, cutoff, RATE);
                let mut filter = Butterworth::new();
                let out: Vec<f32> = (0..48_000)
                    .map(|n| filter.tick(if n == 0 { 1.0 } else { 0.0 }, coefficients))
                    .collect();
                assert!(
                    out[out.len() - 1_000..].iter().all(|&y| y == 0.0),
                    "{response:?} order {order} at {cutoff}"
                );
                assert_eq!(filter, Butterworth::new(), "{response:?} order {order} at {cutoff}");
            }
        }
    }
}

/// [`section_dampings`] for an even order is [`super::super::butterworth_dampings`]
/// reversed: the same poles, run lowest Q first.
#[test]
fn even_dampings_match_the_shared_table() {
    let mut four = crate::filter::butterworth_dampings::<4>();
    four.reverse();
    assert_eq!(section_dampings(8), four);
    let mut two = crate::filter::butterworth_dampings::<2>();
    two.reverse();
    assert_eq!(section_dampings(4)[..2], two);
}

/// Well below half the sample rate, an octave past the cutoff the low-pass
/// falls toward `6 N` dB per octave: between two and four octaves above a
/// 200 Hz cutoff at 48 kHz, each order falls by `6.02 N` dB within 0.2 dB.
#[test]
fn the_slope_is_six_db_per_octave_per_order() {
    for order in 1..=MAX_ORDER {
        let at = |hz: f32| magnitude_db(Response::Low, order, 200.0, hz, RATE);
        let fall = at(800.0) - at(1_600.0);
        let wanted = 6.0206 * f32::from(order);
        assert!(
            (fall - wanted).abs() < 0.2,
            "order {order}: {fall} dB per octave against {wanted}"
        );
    }
}

/// The all-pass chain is flat within 0.01 dB, and its phase at the cutoff is
/// `-N × 90°` within 0.5 degree; a sine measures the formula's phase.
#[test]
fn the_all_pass_is_flat_with_n_quarter_turns_at_the_cutoff() {
    use core::f64::consts::{PI, TAU};
    for order in 1..=MAX_ORDER {
        let at_cutoff = f64::from(all_pass_phase(order, 1_000.0, 1_000.0, RATE));
        let wanted = -f64::from(order) * PI / 2.0;
        assert!(
            (at_cutoff - wanted).abs() < 0.5_f64.to_radians(),
            "order {order}: {at_cutoff}"
        );
        let coefficients = Coefficients::new(Response::All, order, 1_000.0, RATE);
        for hz in [60.0, 700.0, 1_000.0, 2_500.0, 9_000.0] {
            let mut filter = Butterworth::new();
            let (gain, phase) = tone_response(f64::from(hz), crate::testing::RATE, |x| filter.tick(x, coefficients));
            assert!((20.0 * gain.log10()).abs() < 0.01, "order {order} at {hz}: {gain}");
            let theory = f64::from(all_pass_phase(order, 1_000.0, hz, RATE));
            let difference = (phase - theory + PI).rem_euclid(TAU) - PI;
            assert!(
                difference.abs() < 0.5_f64.to_radians(),
                "order {order} at {hz}: {phase} against {theory}"
            );
        }
    }
}

/// The sections run from the highest damping to the lowest, so the
/// section with a peak comes last (rule 11).
#[test]
fn the_section_with_a_peak_comes_last() {
    let coefficients = Coefficients::new(Response::Low, 8, 1_000.0, RATE);
    let dampings: Vec<f32> = coefficients.sections.iter().take(4).map(|c| c.damping()).collect();
    assert!(dampings.windows(2).all(|w| w[0] > w[1]), "{dampings:?}");
}

/// Silence gives exact zeros, and a reset chain equals a new one.
#[test]
fn silence_gives_zeros_and_reset_clears() {
    let coefficients = Coefficients::new(Response::High, 7, 300.0, RATE);
    let mut filter = Butterworth::new();
    for _ in 0..100 {
        assert_eq!(filter.tick(0.0, coefficients), 0.0);
    }
    filter.tick(1.0, coefficients);
    filter.reset();
    assert_eq!(filter, Butterworth::new());
}
