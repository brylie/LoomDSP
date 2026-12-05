use super::*;
use core::f64::consts::TAU;

/// The level of one frequency in a signal, from a single DFT bin.
fn level(signal: &[f32], hz: f64, rate: f64) -> f64 {
    let (mut re, mut im) = (0.0, 0.0);
    for (n, &x) in signal.iter().enumerate() {
        let angle = TAU * hz * n as f64 / rate;
        re += f64::from(x) * angle.cos();
        im += f64::from(x) * angle.sin();
    }
    2.0 * (re * re + im * im).sqrt() / signal.len() as f64
}

/// `ln cosh` is exact against its definition where that does not overflow,
/// and finite far beyond.
#[test]
fn ln_cosh_matches_its_definition() {
    for x in [0.0, 0.1, -0.7, 2.0, 10.0, -30.0] {
        assert!((ln_cosh(x) - x.cosh().ln()).abs() < 1e-12, "{x}");
    }
    assert!((ln_cosh(1e6) - (1e6 - LN_2)).abs() < 1e-6);
}

/// A held input comes out as its tanh, and at low levels the shaper is a
/// half-sample delay, the mean of two samples (section 4).
#[test]
fn it_is_tanh_when_still_and_an_average_when_quiet() {
    let mut shaper = Tanh::new();
    for x in [0.3_f32, 0.3, -2.0, -2.0, 5.0, 5.0] {
        let y = shaper.tick(x);
        let held = shaper.tick(x);
        assert!((held - x.tanh()).abs() < 1e-6, "{x}: {y} then {held}");
    }
    let mut quiet = Tanh::new();
    quiet.tick(1e-3);
    let y = quiet.tick(-1e-3);
    assert!(y.abs() < 1e-9, "{y}");
    let y = quiet.tick(3e-3);
    assert!((y - 1e-3).abs() < 1e-8, "{y}");
}

/// Two nearly equal inputs give the curve at their midpoint, with no
/// division by a tiny step.
#[test]
fn nearly_equal_inputs_are_well_behaved() {
    let mut shaper = Tanh::new();
    shaper.tick(0.8);
    let y = shaper.tick(0.8 + 1e-7);
    assert!((y - 0.8_f32.tanh()).abs() < 1e-6, "{y}");
}

/// A full-scale 10 kHz sine at 48 kHz: plain tanh folds its third harmonic,
/// 30 kHz, back to 18 kHz. The shaper puts it at least 10 dB lower. At a low
/// level the fundamental loses only what the half-sample average does.
#[test]
fn it_folds_back_less_than_plain_tanh() {
    let rate = 48_000.0;
    let hz = 10_000.0;
    let frames = 48_000;
    let sine: Vec<f32> = (0..frames).map(|n| (TAU * hz * n as f64 / rate).sin() as f32).collect();
    let plain: Vec<f32> = sine.iter().map(|x| x.tanh()).collect();
    let mut shaper = Tanh::new();
    let smooth: Vec<f32> = sine.iter().map(|&x| shaper.tick(x)).collect();
    let folded = rate - 3.0 * hz;
    let plain_alias = level(&plain, folded, rate);
    let smooth_alias = level(&smooth, folded, rate);
    let drop = 20.0 * (plain_alias / smooth_alias).log10();
    assert!(drop >= 10.0, "alias {plain_alias} -> {smooth_alias}: {drop} dB");
    // At a low level, where tanh is a line, the fundamental keeps the mean
    // of two samples' response, cos(π f / fs) (section 4).
    let quiet: Vec<f32> = sine.iter().map(|x| x * 1e-3).collect();
    let mut shaper = Tanh::new();
    let through: Vec<f32> = quiet.iter().map(|&x| shaper.tick(x)).collect();
    let expected = (core::f64::consts::PI * hz / rate).cos();
    let kept = level(&through, hz, rate) / level(&quiet, hz, rate);
    assert!((kept - expected).abs() < 1e-3, "fundamental {kept} vs {expected}");
}

/// A reset forgets the last input.
#[test]
fn a_reset_forgets() {
    let mut shaper = Tanh::new();
    shaper.tick(3.0);
    shaper.reset();
    assert_eq!(shaper, Tanh::new());
}
