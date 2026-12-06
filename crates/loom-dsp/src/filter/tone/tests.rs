use super::*;
use core::f64::consts::TAU;

/// The level a sine at `hz` keeps through Tone at `tone`, after it settles.
fn kept(tone: f32, hz: f64) -> f64 {
    let rate = 48_000.0;
    let coefficients = ToneCoefficients::new(tone, rate as f32);
    let mut filter = Tone::new();
    let mut peak: f64 = 0.0;
    for n in 0..48_000 {
        let x = (TAU * hz * n as f64 / rate).sin() as f32;
        let y = f64::from(filter.tick(x, coefficients));
        if n >= 24_000 {
            peak = peak.max(y.abs());
        }
    }
    peak
}

/// At 0, Tone is exactly the input, sample by sample.
#[test]
fn it_is_exact_at_zero() {
    let coefficients = ToneCoefficients::new(0.0, 48_000.0);
    let mut tone = Tone::new();
    for x in [0.3_f32, -0.9, 1e-7, 12.0, -0.0] {
        assert_eq!(tone.tick(x, coefficients).to_bits(), x.to_bits(), "{x}");
    }
}

/// Below 0 it darkens: at -1 a 10 kHz sine loses far more than a 100 Hz one.
/// Above 0 it thins: at 1 a 100 Hz sine loses far more than a 10 kHz one.
/// It never boosts.
#[test]
fn it_darkens_below_and_thins_above() {
    assert!(kept(-1.0, 10_000.0) < 0.05, "{}", kept(-1.0, 10_000.0));
    assert!(kept(-1.0, 100.0) > 0.99);
    assert!(kept(1.0, 100.0) < 0.02, "{}", kept(1.0, 100.0));
    assert!(kept(1.0, 10_000.0) > 0.99);
    for tone in [-1.0, -0.4, -0.02, 0.02, 0.4, 1.0] {
        for hz in [50.0, 1_000.0, 15_000.0] {
            assert!(kept(tone, hz) <= 1.0 + 1e-3, "{tone} at {hz}");
        }
    }
}

/// A reset returns to rest.
#[test]
fn a_reset_returns_to_rest() {
    let mut tone = Tone::new();
    tone.tick(0.7, ToneCoefficients::new(-0.5, 48_000.0));
    tone.reset();
    assert_eq!(tone, Tone::new());
}
