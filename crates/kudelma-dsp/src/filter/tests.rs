use super::*;

/// The analogue magnitude, squared, of sections with `dampings` in series,
/// at `w` times the cutoff: each section is `1 / (s² + d s + 1)` at `s = jw`.
fn cascade_squared(dampings: &[f32], w: f64) -> f64 {
    dampings
        .iter()
        .map(|&d| 1.0 / ((1.0 - w * w).powi(2) + (f64::from(d) * w).powi(2)))
        .product()
}

/// The sections of an order-N Butterworth have the magnitude `1 / (1 + w^2N)`
/// at every frequency, so they are 3 dB down at the cutoff and flat below it,
/// for orders 2, 4, and 8.
#[test]
fn butterworth_sections_make_a_butterworth_response() {
    fn check<const S: usize>() {
        let dampings = butterworth_dampings::<S>();
        let order = 2 * S as i32;
        for w in [0.1, 0.5, 1.0, 1.5, 2.0, 4.0] {
            let wanted = 1.0 / (1.0 + f64::powi(w, 2 * order));
            let got = cascade_squared(&dampings, w);
            assert!(
                (got / wanted - 1.0).abs() < 1e-5,
                "order {order} at {w}: {got} against {wanted}"
            );
        }
    }
    check::<1>();
    check::<2>();
    check::<4>();
}

/// Each damping is `2 sin θ` at the pole angle `θ_k = (2k + 1) π / (2N)`:
/// for the 4th order Q 1.3066 and 0.5412, and for the 8th order Q 2.5629,
/// 0.9000, 0.6013, and 0.5098, from the highest Q to the lowest.
#[test]
fn butterworth_dampings_are_the_pole_angles() {
    assert!((butterworth_dampings::<1>()[0] - core::f32::consts::SQRT_2).abs() < 1e-6);
    let fourth = butterworth_dampings::<2>().map(|d| 1.0 / d);
    for (q, wanted) in fourth.iter().zip([1.306_563, 0.541_196]) {
        assert!((q - wanted).abs() < 1e-5, "{q} against {wanted}");
    }
    let eighth = butterworth_dampings::<4>().map(|d| 1.0 / d);
    for (q, wanted) in eighth.iter().zip([2.562_915, 0.899_976, 0.601_345, 0.509_796]) {
        assert!((q - wanted).abs() < 1e-5, "{q} against {wanted}");
    }
}

/// The sum of the sizes of the impulse response of an 8th-order Butterworth
/// low-pass, four SVF sections, at `share` of the sample rate, over 4096
/// samples: its L1 norm, the most it can raise a signal's peak.
fn eighth_order_l1(share: f32) -> f64 {
    let rate = 48_000.0;
    let coefficients = butterworth_dampings::<4>().map(|d| svf::Coefficients::new(share * rate, d, rate));
    let mut sections = [svf::Svf::new(); 4];
    (0..4096)
        .map(|n| {
            let mut y = if n == 0 { 1.0 } else { 0.0 };
            for (section, &c) in sections.iter_mut().zip(&coefficients) {
                y = section.tick(y, c).low;
            }
            f64::from(y.abs())
        })
        .sum()
}

/// The L1 norm of the 8th-order Butterworth low-pass is 2.00 at 0.225 f_s
/// and 2.16 at 0.3 f_s, rounded up. The Delay's Shimmer bounds rest on these
/// figures: a buffer of at most 2 through either filter and a 4-point read
/// is at most 5.0 or 5.4 (delay-effect.md, rule 17).
#[test]
fn the_eighth_order_low_pass_raises_a_peak_by_at_most_its_l1_norm() {
    let octave = eighth_order_l1(0.225);
    let fifth = eighth_order_l1(0.3);
    assert!((1.99..=2.00).contains(&octave), "{octave}");
    assert!((2.15..=2.16).contains(&fifth), "{fifth}");
}
