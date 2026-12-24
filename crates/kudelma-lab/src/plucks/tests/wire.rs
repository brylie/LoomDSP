//! One string of `kudelma-dsp` against what theory says of one, measured.

use kudelma_analysis::tone;
use kudelma_dsp::string::{Loop, Make, Wire};

/// The sound of the string `make` after a push in one sample.
fn plucked(make: Make, rate: f32, seconds: f32) -> Vec<f32> {
    let mut wire = Wire::new(30.0, rate);
    wire.set(Loop::new(make, rate), true);
    (0..(seconds * rate) as usize)
        .map(|i| wire.tick(if i == 0 { 1.0 } else { 0.0 }, 1.0))
        .collect()
}

/// A nylon string near `hz`.
fn nylon(hz: f32, stiffness: f32) -> Make {
    Make {
        hz,
        ring: 4.0,
        middle_ring: 3.0,
        high_ring: 0.8,
        middle_hz: 900.0,
        high_hz: 2500.0,
        stiffness,
    }
}

/// How far the level of the partial near `hz` falls from one time to another,
/// as the time it would take to fall by 60 dB.
fn falls(sound: &[f32], rate: f32, hz: f64, from: f32, to: f32) -> f64 {
    let len = tone::harmonic_window(f64::from(rate), 80.0);
    let at = |time: f32| {
        let start = (time * rate) as usize;
        tone::harmonics(&sound[start..start + len], f64::from(rate), hz, 1)[0]
    };
    60.0 * f64::from(to - from) / (at(from) - at(to))
}

/// The first partial is in tune over the whole range, stiff or not, at every
/// rate.
#[test]
fn a_string_is_in_tune() {
    for rate in [44_100.0, 48_000.0, 96_000.0] {
        for hz in [41.2, 110.0, 440.0, 1046.5, 3136.0] {
            for stiffness in [0.0, 1e-4] {
                let sound = plucked(nylon(hz, stiffness), rate, 0.6);
                let found = tone::partial_near(&sound, f64::from(rate), f64::from(hz), 40.0).unwrap();
                let off = tone::cents(found, f64::from(hz));
                assert!(off.abs() < 1.0, "{hz} Hz at {rate}: {off} cents");
            }
        }
    }
}

/// A partial `n` of a stiff string lies at `n f sqrt((1 + B n²) / (1 + B))`,
/// up to the point of the fit.
#[test]
fn a_stiff_string_stretches() {
    for (hz, stiffness) in [(146.83, 3e-5), (246.94, 7e-5), (440.0, 2e-4)] {
        let sound = plucked(nylon(hz, stiffness), 48_000.0, 0.6);
        for n in 2..=(2500.0 / hz) as i32 {
            let n = n as f32;
            let said = n * hz * ((1.0 + stiffness * n * n) / (1.0 + stiffness)).sqrt();
            let found = tone::partial_near(&sound, 48_000.0, f64::from(said), 40.0).unwrap();
            let off = tone::cents(found, f64::from(said));
            assert!(off.abs() < 3.0, "partial {n} of {hz} Hz: {off} cents");
        }
    }
}

/// The first partial and the one at the point of the fit ring as long as asked.
#[test]
fn partials_ring_as_asked() {
    for rate in [44_100.0, 96_000.0] {
        for hz in [82.41, 196.0, 493.88] {
            let sound = plucked(nylon(hz, 0.0), rate, 1.5);
            let first = falls(&sound, rate, f64::from(hz), 0.1, 1.0);
            assert!((first / 4.0 - 1.0).abs() < 0.05, "{hz} Hz rings {first} s");
            let high = (2500.0 / hz).round() * hz;
            let high = falls(&sound, rate, f64::from(high), 0.05, 0.3);
            assert!((high / 0.8 - 1.0).abs() < 0.1, "near 2500 Hz it rings {high} s");
        }
    }
}

/// A string that is made new is still, and one that is moved glides.
#[test]
fn a_new_string_is_still() {
    let rate = 48_000.0;
    let mut wire = Wire::new(30.0, rate);
    let first = Loop::new(nylon(100.0, 1e-4), rate);
    wire.set(first, true);
    for i in 0..4800 {
        wire.tick(if i < 100 { 0.1 } else { 0.0 }, 1.0);
    }
    let bent = first.moved(nylon(120.0, 1e-4), rate);
    wire.set(bent, false);
    let moved: Vec<f32> = (0..24_000).map(|_| wire.tick(0.0, 1.0)).collect();
    let found = tone::partial_near(&moved[4800..], f64::from(rate), 120.0, 60.0).unwrap();
    assert!(tone::cents(found, 120.0).abs() < 2.0, "{found}");
    wire.set(first, true);
    assert!((0..4800).all(|_| wire.tick(0.0, 1.0).abs() < 1e-3));
}
