use super::*;
use core::f64::consts::TAU;

/// Every curve: the six plain ones and each Harmonic order.
fn every_curve() -> Vec<Curve> {
    let mut curves = vec![
        Curve::Saturate,
        Curve::SoftClip,
        Curve::HardClip,
        Curve::Fold,
        Curve::Rectify,
        Curve::HalfRectify,
    ];
    curves.extend((Order::LOWEST..=Order::HIGHEST).map(|n| Curve::Harmonic(Order::new(n))));
    curves
}

/// The level of one frequency in a signal, from a single DFT bin.
fn level(signal: &[f64], hz: f64, rate: f64) -> f64 {
    let (mut re, mut im) = (0.0, 0.0);
    for (n, &x) in signal.iter().enumerate() {
        let angle = TAU * hz * n as f64 / rate;
        re += x * angle.cos();
        im += x * angle.sin();
    }
    2.0 * (re * re + im * im).sqrt() / signal.len() as f64
}

/// The Delay's `tanh` shaper as it was before the curves came here, kept as
/// an oracle: the Tape stage must give the same bits.
struct OldTanh {
    last: f64,
    last_integral: f64,
}

impl OldTanh {
    fn new() -> Self {
        Self {
            last: 0.0,
            last_integral: 0.0,
        }
    }

    fn tick(&mut self, x: f32) -> f32 {
        let x = f64::from(x);
        let size = x.abs();
        let integral = size + (-2.0 * size).exp().ln_1p() - LN_2;
        let step = x - self.last;
        let y = if step.abs() < NEAR {
            (0.5 * (x + self.last)).tanh()
        } else {
            (integral - self.last_integral) / step
        };
        self.last = x;
        self.last_integral = integral;
        y as f32
    }
}

/// Saturate started by `reset_to(0.0)` gives the old shaper's bits, sample
/// for sample: on silence, on steps just under, at, and over `NEAR`, on huge
/// values, on sines and noise at many levels, and again after each restart.
#[test]
fn saturate_from_zero_gives_the_old_tanh_bits() {
    let mut inputs: Vec<f32> = vec![0.0; 64];
    for &centre in &[0.0_f32, 0.3, -0.8, 2.5] {
        for step in [0.5e-5_f32, 0.9e-5, 0.99e-5, 1e-5, 1.01e-5, 1.1e-5, 2e-5] {
            for k in 0..8 {
                inputs.push(centre + step * k as f32);
            }
        }
    }
    inputs.extend([1e3, -1e3, 1e10, -1e10, 1e15, 1e30, -1e38, 3e38, 0.0, 1e-30, -1e-38]);
    for level in [1e-4_f32, 0.01, 0.5, 1.0, 4.0, 64.0] {
        inputs.extend((0..2_000).map(|n| level * (TAU as f32 * 997.0 * n as f32 / 48_000.0).sin()));
    }
    let mut rng = crate::random::Rng::new(3);
    inputs.extend((0..20_000).map(|n| (2.0 * rng.draw() - 1.0) * 10.0_f32.powi(n % 7 - 3)));
    let (mut old, mut new) = (OldTanh::new(), Waveshaper::new(Curve::Saturate));
    new.reset_to(0.0);
    for (i, &x) in inputs.iter().enumerate() {
        if i % 5_000 == 4_999 {
            old = OldTanh::new();
            new.reset_to(0.0);
        }
        let (want, got) = (old.tick(x), new.tick(x) as f32);
        assert_eq!(got.to_bits(), want.to_bits(), "frame {i}, input {x}: {got} vs {want}");
    }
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

/// Every curve gives exactly 0 for 0, and so does its antiderivative, so
/// silence stays silence. Every curve but Harmonic has slope 1 just above 0,
/// so a quiet signal keeps its level; the odd ones have it on both sides.
#[test]
fn every_curve_is_zero_at_zero() {
    for curve in every_curve() {
        assert_eq!(curve.f(0.0), 0.0, "{curve:?}");
        assert_eq!(curve.antiderivative(0.0), 0.0, "{curve:?}");
        if matches!(curve, Curve::Harmonic(_)) {
            continue;
        }
        let above = curve.f(1e-6) / 1e-6;
        assert!((above - 1.0).abs() < 1e-6, "{curve:?}: {above}");
        if !matches!(curve, Curve::Rectify | Curve::HalfRectify) {
            let below = curve.f(-1e-6) / -1e-6;
            assert!((below - 1.0).abs() < 1e-6, "{curve:?}: {below}");
        }
    }
}

/// A held input comes out as its curve, and at low levels Saturate is a
/// half-sample delay, the mean of two samples (section 4).
#[test]
fn it_is_the_curve_when_still_and_an_average_when_quiet() {
    for curve in every_curve() {
        let mut shaper = Waveshaper::new(curve);
        for x in [0.3_f32, 0.3, -2.0, -2.0, 0.9, 0.9] {
            shaper.tick(x);
            let held = shaper.tick(x);
            assert!((held - curve.f(f64::from(x))).abs() < 1e-12, "{curve:?} {x}: {held}");
        }
    }
    let mut quiet = Waveshaper::new(Curve::Saturate);
    quiet.reset_to(0.0);
    quiet.tick(1e-3);
    let y = quiet.tick(-1e-3);
    assert!(y.abs() < 1e-9, "{y}");
    let y = quiet.tick(3e-3);
    assert!((y - 1e-3).abs() < 1e-8, "{y}");
}

/// After `new` and `reset`, the first input fills the memory, so the first
/// output is `f` of it. `reset_to` starts from the value given.
#[test]
fn the_first_input_fills_the_memory() {
    for curve in every_curve() {
        let mut shaper = Waveshaper::new(curve);
        assert_eq!(shaper.tick(0.75), curve.f(0.75), "{curve:?}");
        shaper.reset();
        assert_eq!(shaper, Waveshaper::new(curve));
        assert_eq!(shaper.tick(-0.375), curve.f(-0.375), "{curve:?}");
    }
    let mut from_zero = Waveshaper::new(Curve::Saturate);
    from_zero.reset_to(0.0);
    let y = from_zero.tick(0.5);
    assert!((y - ln_cosh(0.5) / 0.5).abs() < 1e-15, "{y}");
}

/// Two nearly equal inputs give the curve at their midpoint, with no
/// division by a tiny step.
#[test]
fn nearly_equal_inputs_are_well_behaved() {
    let mut shaper = Waveshaper::new(Curve::Saturate);
    shaper.tick(0.8);
    let next = 0.8_f32 + 1e-7;
    let y = shaper.tick(next);
    let mid = 0.5 * (f64::from(next) + 0.8_f32 as f64);
    assert!((y - mid.tanh()).abs() < 1e-12, "{y}");
}

/// A change of curve keeps the last input and computes its `F` again, so the
/// next output is the new curve's mean over the step, with no spike.
#[test]
fn a_curve_change_computes_the_memory_again() {
    let curve = Curve::Harmonic(Order::new(3));
    let mut shaper = Waveshaper::new(Curve::Saturate);
    shaper.tick(0.6);
    shaper.set_curve(curve);
    let y = shaper.tick(0.601);
    let mid = 0.5 * (f64::from(0.6_f32) + f64::from(0.601_f32));
    assert!((y - curve.f(mid)).abs() < 1e-6, "{y}");
}

/// A full-scale 10 kHz sine at 48 kHz: plain tanh folds its third harmonic,
/// 30 kHz, back to 18 kHz. The shaper puts it at least 10 dB lower. At a low
/// level the fundamental loses only what the half-sample average does.
#[test]
fn it_folds_back_less_than_plain_tanh() {
    let rate = 48_000.0;
    let hz = 10_000.0;
    let sine: Vec<f32> = (0..48_000)
        .map(|n| (TAU * hz * f64::from(n) / rate).sin() as f32)
        .collect();
    let plain: Vec<f64> = sine.iter().map(|&x| f64::from(x).tanh()).collect();
    let mut shaper = Waveshaper::new(Curve::Saturate);
    let smooth: Vec<f64> = sine.iter().map(|&x| shaper.tick(x)).collect();
    let folded = rate - 3.0 * hz;
    let drop = 20.0 * (level(&plain, folded, rate) / level(&smooth, folded, rate)).log10();
    assert!(drop >= 10.0, "{drop} dB");
    let quiet: Vec<f32> = sine.iter().map(|x| x * 1e-3).collect();
    let mut shaper = Waveshaper::new(Curve::Saturate);
    let through: Vec<f64> = quiet.iter().map(|&x| shaper.tick(x)).collect();
    let quiet: Vec<f64> = quiet.iter().map(|&x| f64::from(x)).collect();
    let expected = (core::f64::consts::PI * hz / rate).cos();
    let kept = level(&through, hz, rate) / level(&quiet, hz, rate);
    assert!((kept - expected).abs() < 1e-3, "fundamental {kept} vs {expected}");
}
