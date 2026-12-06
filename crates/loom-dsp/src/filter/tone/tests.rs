use super::*;
use core::f64::consts::TAU;

/// The level a sine at `hz` keeps through Tone at `tone`, after it settles.
fn kept(tone: f32, hz: f64) -> f64 {
    let rate = 48_000.0;
    let coefficients = Coefficients::new(tone, rate as f32);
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

/// At 0, Tone is exactly the input, sample by sample. The sign of a zero
/// input is not kept: `-0.0 + 0.0` is `+0.0`.
#[test]
fn it_is_exact_at_zero() {
    let coefficients = Coefficients::new(0.0, 48_000.0);
    let mut tone = Tone::new();
    for x in [0.3_f32, -0.9, 1e-7, 12.0, 0.0] {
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
    tone.tick(0.7, Coefficients::new(-0.5, 48_000.0));
    tone.reset();
    assert_eq!(tone, Tone::new());
}

/// The Delay's Tone as it was before it came here, kept as an oracle: the
/// coefficients and the per-sample lines, with their own constants.
struct OldTone {
    filter: svf::Svf,
    tone: f32,
    coefficients: svf::Coefficients,
}

impl OldTone {
    fn new(tone: f32, sample_rate: f32) -> Self {
        let hz = if tone < 0.0 {
            20_000.0 * 0.05_f32.powf(-tone)
        } else {
            20.0 * 50.0_f32.powf(tone)
        };
        Self {
            filter: svf::Svf::new(),
            tone,
            coefficients: svf::Coefficients::new(hz.min(0.45 * sample_rate), core::f32::consts::SQRT_2, sample_rate),
        }
    }

    fn tick(&mut self, input: f32) -> f32 {
        let filtered = self.filter.tick(input, self.coefficients);
        let toned = if self.tone < 0.0 { filtered.low } else { filtered.high };
        let blend = (self.tone.abs() / 0.05).min(1.0);
        input + blend * (toned - input)
    }
}

/// Tone gives the Delay's old bits, sample for sample: at tones across the
/// blend and the whole knob, at rates where the corner is held at 0.45 of
/// the rate, on noise.
#[test]
fn it_gives_the_old_delay_bits() {
    for rate in [8_000.0_f32, 44_100.0, 48_000.0, 192_000.0] {
        for value in [-1.0_f32, -0.3, -0.04, -0.0, 0.0, 0.02, 0.049, 0.05, 0.3, 1.0] {
            let (mut old, mut new) = (OldTone::new(value, rate), Tone::new());
            let coefficients = Coefficients::new(value, rate);
            let mut rng = crate::random::Rng::new(11);
            for n in 0..20_000 {
                let x = 2.0 * rng.draw() - 1.0;
                let (want, got) = (old.tick(x), new.tick(x, coefficients));
                assert_eq!(got.to_bits(), want.to_bits(), "{value} at {rate} Hz, frame {n}");
            }
        }
    }
}
