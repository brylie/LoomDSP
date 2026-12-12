use super::*;
use crate::random::Rng;
use crate::testing::{RATE, tone_response};

/// A cookbook recipe's coefficients, divided by its `a0` (R. Bristow-Johnson,
/// "Audio EQ Cookbook", W3C Note, 2021).
fn cookbook(kind: &str, hz: f64, q: f64, gain_db: f64, rate: f64) -> ([f32; 3], [f32; 2]) {
    let w0 = 2.0 * PI * hz / rate;
    let (cos, alpha) = (w0.cos(), w0.sin() / (2.0 * q));
    let a = 10f64.powf(gain_db / 40.0);
    let (b, a0, a1, a2) = match kind {
        "low" => (
            [(1.0 - cos) / 2.0, 1.0 - cos, (1.0 - cos) / 2.0],
            1.0 + alpha,
            -2.0 * cos,
            1.0 - alpha,
        ),
        "high" => (
            [(1.0 + cos) / 2.0, -(1.0 + cos), (1.0 + cos) / 2.0],
            1.0 + alpha,
            -2.0 * cos,
            1.0 - alpha,
        ),
        "peak" => (
            [1.0 + alpha * a, -2.0 * cos, 1.0 - alpha * a],
            1.0 + alpha / a,
            -2.0 * cos,
            1.0 - alpha / a,
        ),
        _ => unreachable!(),
    };
    (
        [(b[0] / a0) as f32, (b[1] / a0) as f32, (b[2] / a0) as f32],
        [(a1 / a0) as f32, (a2 / a0) as f32],
    )
}

/// Full-scale noise from -1 to 1.
fn noise(frames: usize, seed: u32) -> Vec<f32> {
    let mut rng = Rng::new(seed);
    (0..frames).map(|_| rng.draw() * 2.0 - 1.0).collect()
}

/// The filter in direct form I in `f64`, the formula of rule 46 written out.
fn direct_form(forward: [f32; 3], back: [f32; 2], input: &[f32]) -> Vec<f64> {
    let (b, a) = (forward.map(f64::from), back.map(f64::from));
    let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
    input
        .iter()
        .map(|&x| {
            let x = f64::from(x);
            let y = b[0] * x + b[1] * x1 + b[2] * x2 - a[0] * y1 - a[1] * y2;
            (x2, x1, y2, y1) = (x1, x, y1, y);
            y
        })
        .collect()
}

/// Rule 46 and its criterion: the cookbook's low-pass, high-pass, and
/// peaking recipes match a direct-form reference in `f64` within 1e-6.
#[test]
fn cookbook_recipes_match_the_direct_form() {
    let input = noise(48_000, 7);
    for (kind, hz, q, gain) in [
        ("low", 1_000.0, 0.707, 0.0),
        ("low", 40.0, 0.707, 0.0),
        ("high", 200.0, 2.0, 0.0),
        ("peak", 3_000.0, 1.5, 9.0),
        ("peak", 100.0, 4.0, -12.0),
    ] {
        let (forward, back) = cookbook(kind, hz, q, gain, f64::from(RATE));
        let coefficients = Coefficients::new(forward, back);
        assert!(!coefficients.is_held(), "{kind} {hz} Hz should be stable");
        let mut filter = Biquad::new();
        let expected = direct_form(forward, back, &input);
        for (i, (&x, want)) in input.iter().zip(expected).enumerate() {
            let got = f64::from(filter.tick(x, coefficients));
            assert!(
                (got - want).abs() < 1e-6,
                "{kind} {hz} Hz, frame {i}: {got} against {want}"
            );
        }
    }
}

/// Rule 47 and its criterion: unstable coefficients with full-scale noise
/// for 10 s stay finite and under the bound a filter with both poles within
/// radius `R` cannot pass, `(|b0| + |b1| + |b2|) / (1 - R)²` times the
/// input's peak, and say they are held.
#[test]
fn unstable_coefficients_stay_bounded() {
    let forward = [1.0, 0.0, 0.0];
    let coefficients = Coefficients::new(forward, [-2.1, 1.0]);
    assert!(coefficients.is_held());
    assert!(coefficients.pole_radius() <= POLE_LIMIT + 1e-12);
    let input = noise(10 * RATE as usize, 11);
    let peak_in = input.iter().fold(0.0_f64, |m, x| m.max(f64::from(x.abs())));
    let mut filter = Biquad::new();
    let peak_out = input
        .iter()
        .fold(0.0_f64, |m, &x| m.max(f64::from(filter.tick(x, coefficients).abs())));
    let sum: f64 = forward.iter().map(|b| f64::from(b.abs())).sum();
    let bound = peak_in * sum / (1.0 - POLE_LIMIT).powi(2);
    assert!(
        peak_out.is_finite() && peak_out < bound,
        "peak {peak_out} against {bound}"
    );
}

/// The roots of `z² + a1 z + a2`, as their largest magnitude, computed
/// with complex numbers rather than the triangle.
fn largest_root(a1: f64, a2: f64) -> f64 {
    let disc = a1 * a1 - 4.0 * a2;
    if disc < 0.0 {
        (a1 * a1 / 4.0 + -disc / 4.0).sqrt()
    } else {
        ((-a1 + disc.sqrt()) / 2.0).abs().max(((-a1 - disc.sqrt()) / 2.0).abs())
    }
}

/// Rule 47: a pair is held exactly when a pole lies beyond radius `R`, and
/// a held pair has both poles within it.
#[test]
fn the_clamp_keeps_the_poles_within_the_radius() {
    let mut rng = Rng::new(3);
    for _ in 0..100_000 {
        let a1 = f64::from(rng.draw()) * 8.0 - 4.0;
        let a2 = f64::from(rng.draw()) * 4.0 - 2.0;
        let (h1, h2, held) = stable(a1, a2);
        let radius = largest_root(h1, h2);
        assert!(
            radius <= POLE_LIMIT + 1e-9,
            "({a1}, {a2}) held to ({h1}, {h2}) has a pole at {radius}"
        );
        assert_eq!(held, largest_root(a1, a2) > POLE_LIMIT, "({a1}, {a2})");
        if !held {
            assert!(h1 == a1 && h2 == a2, "({a1}, {a2}) was moved");
        }
    }
}

/// Rule 47: low cutoffs, whose poles are near 1, are left alone at every
/// sample rate up to 192 kHz from 20 Hz at Q 2, and up to 48 kHz from 5 Hz.
/// Lower still, `f32` coefficients cannot hold the poles' distance from 1.
/// A narrower low resonance rings longer than a pole at radius `R` can, and
/// is held.
#[test]
fn low_cutoffs_are_not_held() {
    for rate in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
        for (hz, q) in [(5.0, 0.5), (5.0, 0.707), (20.0, 2.0), (40.0, 2.0), (100.0, 2.0)] {
            if hz < 20.0 && rate > 48_000.0 {
                continue;
            }
            let (forward, back) = cookbook("low", hz, q, 0.0, rate);
            assert!(!Coefficients::new(forward, back).is_held(), "{hz} Hz, Q {q} at {rate}");
        }
    }
    let (forward, back) = cookbook("low", 20.0, 10.0, 0.0, 192_000.0);
    assert!(Coefficients::new(forward, back).is_held());
}

/// `pole_radius` agrees with the roots, for real and complex pairs.
#[test]
fn pole_radius_matches_the_roots() {
    for (a1, a2) in [(-1.8, 0.9025), (-0.5, -0.3), (0.2, 0.0), (1.2, 0.35)] {
        let coefficients = Coefficients::new([1.0, 0.0, 0.0], [a1 as f32, a2 as f32]);
        let [h1, h2] = coefficients.back();
        let want = largest_root(h1, h2);
        assert!((coefficients.pole_radius() - want).abs() < 1e-9, "({a1}, {a2})");
    }
    // A complex pair at radius 0.95.
    let coefficients = Coefficients::new([1.0, 0.0, 0.0], [-1.8, 0.9025]);
    assert!((coefficients.pole_radius() - 0.95).abs() < 1e-6);
}

/// `magnitude_db` matches the measured gain of a tone, for the curve the
/// face draws.
#[test]
fn magnitude_matches_a_measured_tone() {
    for rate in [44_100.0, RATE] {
        let (forward, back) = cookbook("peak", 2_000.0, 2.0, 6.0, 48_000.0);
        let coefficients = Coefficients::new(forward, back);
        for hz in [100.0, 1_000.0, 2_000.0, 5_000.0, 15_000.0] {
            let mut filter = Biquad::new();
            let measured = 20.0 * tone_response(hz, rate, |x| filter.tick(x, coefficients)).0.log10();
            let computed = f64::from(magnitude_db(coefficients, hz as f32, rate));
            assert!(
                (measured - computed).abs() < 0.01,
                "{hz} Hz at {rate}: {measured} against {computed}"
            );
        }
    }
}

/// Rule 48: the same numbers put the peak at a frequency in proportion to
/// the sample rate.
#[test]
fn the_response_moves_with_the_sample_rate() {
    let (forward, back) = cookbook("peak", 4_800.0, 4.0, 12.0, 48_000.0);
    let coefficients = Coefficients::new(forward, back);
    assert!((magnitude_db(coefficients, 4_800.0, 48_000.0) - 12.0).abs() < 0.01);
    assert!((magnitude_db(coefficients, 4_410.0, 44_100.0) - 12.0).abs() < 0.01);
    assert!(magnitude_db(coefficients, 4_800.0, 44_100.0) < 11.0);
}

/// Rule 50: the shape word for each recipe.
#[test]
fn shapes_are_named_from_three_points() {
    let rate = f64::from(RATE);
    let named = |forward: [f32; 3], back: [f32; 2]| Coefficients::new(forward, back).shape();
    let (f, b) = cookbook("low", 1_000.0, 0.707, 0.0, rate);
    assert_eq!(named(f, b), Shape::LowPass);
    let (f, b) = cookbook("high", 1_000.0, 0.707, 0.0, rate);
    assert_eq!(named(f, b), Shape::HighPass);
    // The cookbook's band-pass with 0 dB peak gain, at f_s / 4.
    let alpha = (PI / 2.0).sin() / (2.0 * 2.0);
    let a0 = 1.0 + alpha;
    let band = [(alpha / a0) as f32, 0.0, (-alpha / a0) as f32];
    let back = [0.0, ((1.0 - alpha) / a0) as f32];
    assert_eq!(named(band, back), Shape::BandPass);
    // The cookbook's notch at f_s / 4.
    let notch = [(1.0 / a0) as f32, 0.0, (1.0 / a0) as f32];
    assert_eq!(named(notch, back), Shape::Notch);
    // The defaults pass the input unchanged.
    assert_eq!(named([1.0, 0.0, 0.0], [0.0, 0.0]), Shape::AllPass);
    // A first-order all-pass written as a biquad.
    assert_eq!(named([0.5, 1.0, 0.0], [0.5, 0.0]), Shape::AllPass);
    let (f, b) = cookbook("peak", 12_000.0, 1.0, 3.0, rate);
    assert_eq!(named(f, b), Shape::Other);
    assert_eq!(Shape::LowPass.words(), "low-pass");
}

/// Rule 6 of the spec: an impulse into a resonant low-pass rings down to
/// exact zeros.
#[test]
fn an_impulse_rings_down_to_exact_zeros() {
    let (forward, back) = cookbook("low", 30.0, 8.0, 0.0, f64::from(RATE));
    let coefficients = Coefficients::new(forward, back);
    let mut filter = Biquad::new();
    filter.tick(1.0, coefficients);
    let zero_at = (0..60 * RATE as usize).find(|_| filter.tick(0.0, coefficients) == 0.0 && filter == Biquad::new());
    assert!(zero_at.is_some(), "never settled: {filter:?}");
}

/// Values that are not finite read 0, so the filter stays finite.
#[test]
fn non_finite_coefficients_read_zero() {
    let coefficients = Coefficients::new([f32::NAN, 1.0, f32::INFINITY], [f32::NEG_INFINITY, f32::NAN]);
    assert_eq!(coefficients, Coefficients::new([0.0, 1.0, 0.0], [0.0, 0.0]));
}

/// Rule 47: two coefficient sets, each with both poles at radius 0.9, that
/// swap every frame grow the sums of a plain filter by about 2.17 times a
/// frame. Here they are held at the state limit, so full-scale noise in for
/// 1 s gives finite output, and once the swapping stops the filter decays to
/// exact zeros.
#[test]
fn coefficients_that_swap_every_frame_stay_bounded() {
    let up = Coefficients::new([1.0, 0.0, 0.0], [1.8, 0.81]);
    let down = Coefficients::new([1.0, 0.0, 0.0], [-1.8, 0.81]);
    assert!(!up.is_held() && !down.is_held());
    let mut filter = Biquad::new();
    let input = noise(RATE as usize, 7);
    let mut peak = 0.0_f32;
    for (n, &x) in input.iter().enumerate() {
        let y = filter.tick(x, if n % 2 == 0 { up } else { down });
        assert!(y.is_finite(), "frame {n}: {y}");
        peak = peak.max(y.abs());
    }
    assert!(f64::from(peak) <= STATE_LIMIT * 1.01, "{peak}");
    let mut last = 1.0;
    for _ in 0..RATE as usize {
        last = filter.tick(0.0, up);
    }
    assert_eq!(last, 0.0);
}
