use super::super::{Coefficients, Section, Shape};
use super::*;
use crate::testing::tone_response;

/// The analogue bell's gain in dB at `at`, written out from the textbook
/// formula on its own, so a mistake in the design cannot agree with itself.
fn analogue_db(hz: f64, gain_db: f64, q: f64, at: f64) -> f64 {
    let a = 10f64.powf(gain_db / 40.0);
    let w = at / hz;
    let real = 1.0 - w * w;
    20.0 * (f64::hypot(real, w * a / q) / f64::hypot(real, w / (a * q))).log10()
}

/// The measured gain in dB of a bell at `at` hertz, a whole number, on the
/// real `f32` section.
fn measured_db(shape: Shape, at: f64, rate: f32) -> f64 {
    let coefficients = Coefficients::new(shape, rate);
    let mut section = Section::new();
    20.0 * tone_response(at, rate, |x| section.tick(x, coefficients)).0.log10()
}

/// Whole-number frequencies every third of an octave from 20 Hz, and 20 kHz,
/// all below 0.49 of `rate`.
fn probes(rate: f32) -> impl Iterator<Item = f64> {
    (0..=30)
        .map(|i| (20.0 * 2f64.powf(f64::from(i) / 3.0)).round())
        .chain([20_000.0])
        .filter(move |at| *at <= 20_000.0 && *at < 0.49 * f64::from(rate))
}

/// Every setting the EQ reaches, and more, has a solution with the positive
/// `g` and `k` that the filter's stability under modulation needs: 1 Hz to
/// 0.49 of the rate, 8 to 192 kHz, ±48 dB, and Q 0.1 to 10.
#[test]
fn every_setting_keeps_a_positive_g_and_k() {
    for rate in [8_000.0f32, 22_050.0, 44_100.0, 48_000.0, 96_000.0, 192_000.0] {
        for step in 0..=60 {
            let hz = (0.49 * rate).powf(step as f32 / 60.0);
            for gain_db in [-48.0f32, -24.0, -6.0, -0.01, 0.0, 0.01, 6.0, 24.0, 48.0] {
                for q in [0.1f32, 0.3, 1.0, 3.0, 10.0] {
                    let biquad = bell(hz, gain_db, q, rate);
                    let mixed = biquad.map(to_svf);
                    assert!(
                        mixed.is_some_and(|m| m.g > 0.0
                            && m.k > 0.0
                            && [m.g, m.k, m.dry, m.band, m.low].iter().all(|v| v.is_finite())),
                        "{hz} Hz, {gain_db} dB, Q {q} at {rate}: {mixed:?}"
                    );
                }
            }
        }
    }
}

/// The bell keeps its analogue shape up to 20 kHz: within 0.9 dB of the
/// analogue bell at every probe, near half the sample rate too, where the
/// bilinear bell was 8 dB short for a bell at 16 kHz, +12 dB, at 44.1 kHz.
#[test]
fn the_bell_keeps_its_analogue_shape() {
    let cases = [
        (16_000.0, 12.0, 1.0, 44_100.0),
        (16_000.0, 12.0, 1.0, 48_000.0),
        (16_000.0, 12.0, 1.0, 96_000.0),
        (8_000.0, -12.0, 1.0, 48_000.0),
        (16_000.0, -24.0, 1.0, 44_100.0),
        (16_000.0, -24.0, 0.3, 44_100.0),
        (16_000.0, 24.0, 10.0, 44_100.0),
        (16_000.0, 12.0, 0.1, 44_100.0),
        (1_000.0, 12.0, 1.0, 48_000.0),
        (40.0, 12.0, 1.0, 96_000.0),
        (40.0, -24.0, 10.0, 192_000.0),
    ];
    for (hz, gain_db, q, rate) in cases {
        let shape = Shape::Bell { hz, gain_db, q };
        for at in probes(rate) {
            let error = measured_db(shape, at, rate) - analogue_db(f64::from(hz), f64::from(gain_db), f64::from(q), at);
            assert!(error.abs() < 0.9, "{shape:?} at {rate}, {at} Hz: {error} dB");
        }
    }
}

/// The curve a panel draws is the gain of the filter the audio runs, within
/// 0.05 dB, near half the sample rate too.
#[test]
fn the_curve_is_the_sound() {
    for (hz, gain_db, q, rate) in [
        (16_000.0, 12.0, 1.0, 44_100.0),
        (16_000.0, -18.0, 2.0, 48_000.0),
        (40.0, 9.0, 0.5, 96_000.0),
        (2_000.0, -6.0, 4.0, 48_000.0),
    ] {
        let shape = Shape::Bell { hz, gain_db, q };
        for at in probes(rate).chain([8_000.0, 16_000.0, 20_000.0]) {
            if at >= 0.49 * f64::from(rate) {
                continue;
            }
            let drawn = f64::from(shape.gain_db(at as f32, rate));
            let measured = measured_db(shape, at, rate);
            assert!(
                (drawn - measured).abs() < 0.05,
                "{shape:?} at {rate}, {at} Hz: drawn {drawn}, measured {measured}"
            );
        }
    }
}

/// A cut is the exact inverse of the boost of the same size, so a boost and
/// then a cut leave the input, within rounding.
#[test]
fn a_cut_undoes_the_same_boost() {
    let rate = 44_100.0;
    for (hz, gain_db, q) in [(16_000.0f32, 12.0f32, 1.0f32), (100.0, 24.0, 0.3), (3_000.0, 6.0, 8.0)] {
        let up = Coefficients::new(Shape::Bell { hz, gain_db, q }, rate);
        let down = Coefficients::new(
            Shape::Bell {
                hz,
                gain_db: -gain_db,
                q,
            },
            rate,
        );
        let (mut first, mut second) = (Section::new(), Section::new());
        let mut worst = 0.0f32;
        for i in 0..20_000 {
            let x = (i as f32 * 0.37).sin() * 0.5 + (i as f32 * 2.1).sin() * 0.3;
            let y = second.tick(first.tick(x, up), down);
            worst = worst.max((y - x).abs());
        }
        assert!(worst < 1e-3, "{hz} Hz, {gain_db} dB, Q {q}: {worst}");
    }
}

/// The bell, as `Coefficients::new` gives it, with its centre, gain, and Q
/// swept through their whole ranges at audio rate on full-scale noise, stays
/// bounded. The gain crosses 0 dB, and so the switch from a boost to a cut, on
/// almost every cycle.
#[test]
fn a_bell_swept_at_audio_rate_stays_bounded() {
    let rate = 44_100.0f32;
    let mut section = Section::new();
    let mut noise = 0x1234_5678u32;
    let mut most = 0.0f32;
    for i in 0..200_000 {
        let t = f64::from(i) / f64::from(rate);
        let shape = Shape::Bell {
            hz: (40.0 * 400f64.powf(0.5 + 0.5 * (TAU * 3_000.0 * t).sin())) as f32,
            gain_db: (24.0 * (TAU * 1_700.0 * t).sin()) as f32,
            q: (0.1 * 100f64.powf(0.5 + 0.5 * (TAU * 2_300.0 * t).sin())) as f32,
        };
        noise ^= noise << 13;
        noise ^= noise >> 17;
        noise ^= noise << 5;
        let x = (noise as f32 / u32::MAX as f32) * 2.0 - 1.0;
        let y = section.tick(x, Coefficients::new(shape, rate));
        assert!(y.is_finite(), "frame {i}");
        most = most.max(y.abs());
    }
    // +24 dB is a factor of 15.85; a modulated filter may overshoot a little.
    assert!(most < 100.0, "largest output {most}");
}

/// A Q far below the panel's range, which the public `Shape` still allows,
/// gives finite coefficients and a finite sound: the two real poles are summed,
/// not taken as 0 · ∞ (CodeRabbit on #1159: 16 kHz, +6 dB, Q 0.001 at
/// 44.1 kHz).
#[test]
fn a_tiny_q_stays_finite() {
    for gain_db in [6.0f32, -6.0, 24.0, -48.0] {
        for q in [0.001f32, 1e-6] {
            let shape = Shape::Bell {
                hz: 16_000.0,
                gain_db,
                q,
            };
            let c = Coefficients::new(shape, 44_100.0);
            let mut section = Section::new();
            for i in 0..1_000 {
                let y = section.tick(if i == 0 { 1.0 } else { 0.0 }, c);
                assert!(y.is_finite(), "gain {gain_db} Q {q} frame {i}");
            }
            assert!(
                shape.gain_db(1_000.0, 44_100.0).is_finite(),
                "curve, gain {gain_db} Q {q}"
            );
        }
    }
}
