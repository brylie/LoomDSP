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
