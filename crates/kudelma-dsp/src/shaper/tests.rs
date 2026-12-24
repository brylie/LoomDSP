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
/// an oracle: the Tape stage must give the same bits. It keeps its own
/// threshold, so a change to [`NEAR`] fails the test below.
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
        let y = if step.abs() < 1e-5 {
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
/// values, on sines and noise at many levels, at each power of two with its
/// f32 neighbours, on adjacent f32 pairs of every size, and again after each
/// restart.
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
    for k in -30..=127 {
        for sign in [1.0_f32, -1.0] {
            let edge = sign * 2.0_f32.powi(k);
            inputs.extend([edge.next_down(), edge, edge.next_up(), edge, edge.next_down()]);
        }
    }
    let mut state = 0x9E37_79B9_u32;
    for _ in 0..40_000 {
        let x = f32::from_bits(crate::random::xorshift32(&mut state) & 0xFF7F_FFFE);
        inputs.extend([x, x.next_up(), x, x.next_down()]);
    }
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

// The spec's criteria for the curves and the method
// (`docs/design/shapers.md`, Acceptance criteria, "The curves and the
// method"), and the match promise of rule 12 at the algorithm's level.

/// The sample rate the criteria run at.
const RATE: f64 = 48_000.0;

/// The power spectrum of `signal`, whose length is a power of two.
fn power_spectrum(signal: &[f64]) -> Vec<f64> {
    let fft = crate::fft::Fft::new(signal.len());
    let mut data: Vec<crate::fft::Complex> = signal.iter().map(|&x| crate::fft::Complex::new(x, 0.0)).collect();
    fft.forward(&mut data);
    data[..=signal.len() / 2]
        .iter()
        .map(|c| c.re * c.re + c.im * c.im)
        .collect()
}

/// The first prime at or above `n`.
fn prime_at_or_above(mut n: usize) -> usize {
    while (2..).take_while(|p| p * p <= n).any(|p| n.is_multiple_of(p)) {
        n += 1;
    }
    n
}

/// `F' = f`: by central differences with a step of 1e-6 in `f64`, at 1000
/// points from -8 to 8 that are at least two steps from any corner, within
/// 1e-6 for every curve and every order.
#[test]
fn the_antiderivative_has_the_curve_as_its_slope() {
    let h = 1e-6;
    for curve in every_curve() {
        let mut worst: f64 = 0.0;
        for i in 0..1000 {
            let x = -8.0 + 16.0 * f64::from(i) / 999.0 + 1.234e-4;
            if curve.corners().iter().any(|c| (x - c).abs() < 2.0 * h) {
                continue;
            }
            let slope = (curve.antiderivative(x + h) - curve.antiderivative(x - h)) / (2.0 * h);
            worst = worst.max((slope - curve.f(x)).abs());
        }
        assert!(worst < 1e-6, "{curve:?}: {worst:e}");
    }
}

/// Corners: for input pairs either side of every corner, Fold's from -63 to
/// 63, with gaps from 1e-4 to 1, `(F(b) - F(a)) / (b - a)` lies within the
/// range of `f` on `[a, b]`, within 1e-9.
#[test]
fn the_mean_across_a_corner_stays_in_the_curve_range() {
    for curve in every_curve() {
        let corners: Vec<f64> = if matches!(curve, Curve::Fold) {
            (-31..=31).map(|k| f64::from(2 * k + 1)).collect()
        } else {
            curve.corners().to_vec()
        };
        for &corner in &corners {
            for step in 0..9 {
                let gap = 10.0_f64.powf(-4.0 + f64::from(step) / 2.0);
                for share in [0.1, 0.5, 0.9] {
                    let (a, b) = (corner - gap * share, corner + gap * (1.0 - share));
                    let mean = (curve.antiderivative(b) - curve.antiderivative(a)) / (b - a);
                    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
                    for i in 0..=2000 {
                        let y = curve.f(a + (b - a) * f64::from(i) / 2000.0);
                        lo = lo.min(y);
                        hi = hi.max(y);
                    }
                    assert!(
                        mean >= lo - 1e-9 && mean <= hi + 1e-9,
                        "{curve:?} at {corner}, gap {gap}: {mean} outside {lo} to {hi}"
                    );
                }
            }
        }
    }
}

/// Slow input: a 20 Hz sine at amplitude 0.5 and +12 dB, through the method,
/// is within 1e-3 of `f` at the midpoint of the two inputs for every curve,
/// and within 2e-3 for Harmonic 7 and 8.
#[test]
fn a_slow_input_follows_the_curve() {
    let g = 10.0_f64.powf(12.0 / 20.0);
    let input: Vec<f32> = (0..48_000)
        .map(|n| (g * 0.5 * (TAU * 20.0 * f64::from(n) / RATE).sin()) as f32)
        .collect();
    for curve in every_curve() {
        let within = match curve {
            Curve::Harmonic(order) if order.n() >= 7 => 2e-3,
            _ => 1e-3,
        };
        let mut shaper = Waveshaper::new(curve);
        let mut last = input[0];
        for &x in &input {
            let y = shaper.tick(x);
            let expected = curve.f(0.5 * (f64::from(x) + f64::from(last)));
            assert!((y - expected).abs() <= within, "{curve:?} at {x}: {y} vs {expected}");
            last = x;
        }
    }
}

/// The folded-back power of `curve` at `gain_db` on a sine at amplitude 0.5
/// near `hz`, relative to the harmonics' power, in dB: plain, then by the
/// method. The sine sits on a prime bin, so true harmonics land on its
/// multiples and every folded one elsewhere. The method runs a frame first,
/// so its memory has settled.
fn folded_db(curve: Curve, gain_db: f64, hz: f64) -> (f64, f64) {
    let points = 1 << 16;
    let bin = prime_at_or_above((hz * points as f64 / RATE).round() as usize);
    let g = 10.0_f64.powf(gain_db / 20.0);
    let input: Vec<f32> = (0..points)
        .map(|n| (g * 0.5 * (TAU * (bin * n) as f64 / points as f64).sin()) as f32)
        .collect();
    let share = |signal: &[f64]| {
        let spectrum = power_spectrum(signal);
        let (mut harmonics, mut other) = (0.0, 0.0);
        for (k, p) in spectrum.iter().enumerate().skip(1) {
            if k % bin == 0 { harmonics += p } else { other += p }
        }
        10.0 * (other / harmonics + 1e-30).log10()
    };
    let plain: Vec<f64> = input.iter().map(|&x| curve.f(f64::from(x))).collect();
    let mut shaper = Waveshaper::new(curve);
    input.iter().for_each(|&x| {
        shaper.tick(x);
    });
    let smooth: Vec<f64> = input.iter().map(|&x| shaper.tick(x)).collect();
    (share(&plain), share(&smooth))
}

/// Less aliasing: with sines at 1 kHz and 5 kHz, amplitude 0.5, at 48 kHz,
/// the folded-back power is at least 4.5 dB below the plain curve's for
/// Saturate at +24 dB and for Soft clip, Hard clip, and Fold at +12 dB. The
/// least margin is 5.0 dB, Saturate at +24 dB with a 1 kHz sine.
#[test]
fn the_method_folds_back_less_than_the_plain_curve() {
    for (curve, gain_db) in [
        (Curve::Saturate, 24.0),
        (Curve::SoftClip, 12.0),
        (Curve::HardClip, 12.0),
        (Curve::Fold, 12.0),
    ] {
        for hz in [1_000.0, 5_000.0] {
            let (plain, smooth) = folded_db(curve, gain_db, hz);
            assert!(
                plain - smooth >= 4.5,
                "{curve:?} at {hz} Hz: {plain:.1} dB plain, {smooth:.1} dB"
            );
        }
    }
}

/// Harmonic: a cosine at amplitude 1, Drive 0, at 100 Hz and 48 kHz,
/// measured after 1 s, gives its `n`th harmonic with every other component
/// at least 60 dB down, DC aside, for `n` from 2 to 8. The worst is about
/// 73 dB, for T8, so the margin is about 13 dB.
#[test]
fn a_full_scale_cosine_becomes_one_harmonic() {
    let period = 480; // 100 Hz at 48 kHz
    for n in Order::LOWEST..=Order::HIGHEST {
        let mut shaper = Waveshaper::new(Curve::Harmonic(Order::new(n)));
        let cosine = |i: usize| (TAU * (i % period) as f64 / period as f64).cos() as f32;
        for i in 0..48_000 {
            shaper.tick(cosine(i));
        }
        let measured: Vec<f64> = (48_000..96_000).map(|i| shaper.tick(cosine(i))).collect();
        // Every component of a 100 Hz periodic signal, folded ones too,
        // lies on a multiple of 100 Hz.
        let at = |k: usize| level(&measured, 100.0 * k as f64, RATE);
        let wanted = at(n as usize);
        let strongest = (1..240).filter(|&k| k != n as usize).map(at).fold(0.0, f64::max);
        let down = 20.0 * (wanted / strongest).log10();
        assert!(down >= 60.0, "T{n}: the strongest other component is {down:.1} dB down");
    }
}

/// Bounded: an input of 1e15 held while the drive sweeps up to +36 dB, and
/// full-scale noise at +36 dB, give a finite output within the curve's range
/// for every curve.
#[test]
fn huge_inputs_stay_in_the_curve_range() {
    let mut rng = crate::random::Rng::new(7);
    for curve in every_curve() {
        let (lo, hi) = curve.range();
        let mut shaper = Waveshaper::new(curve);
        for i in 0..4_800 {
            let g = 10.0_f64.powf(36.0 * f64::from(i) / 4_799.0 / 20.0);
            let y = shaper.tick((g * 1e15) as f32);
            assert!(y.is_finite() && (lo..=hi).contains(&y), "{curve:?} at {i}: {y}");
        }
        let most = 10.0_f64.powf(36.0 / 20.0);
        for _ in 0..48_000 {
            let y = shaper.tick((most * f64::from(2.0 * rng.draw() - 1.0)) as f32);
            assert!(y.is_finite() && (lo..=hi).contains(&y), "{curve:?}: {y}");
        }
    }
}

/// `range()` is the curve's own range: sampled densely from -8 to 8, every
/// curve's least and most values are its range's ends, within 1e-9.
/// Saturate only comes near its ends, so it stays inside them and comes
/// within 1e-6 of each.
#[test]
fn the_range_is_the_curves_own() {
    for curve in every_curve() {
        let (lo, hi) = curve.range();
        let (mut least, mut most) = (f64::INFINITY, f64::NEG_INFINITY);
        for i in 0..=1_600_000 {
            let y = curve.f(-8.0 + f64::from(i) * 1e-5);
            least = least.min(y);
            most = most.max(y);
        }
        if curve == Curve::Saturate {
            assert!(lo <= least && least - lo < 1e-6, "{curve:?}: least {least}");
            assert!(most <= hi && hi - most < 1e-6, "{curve:?}: most {most}");
        } else {
            assert!((least - lo).abs() < 1e-9, "{curve:?}: least {least}, range {lo}");
            assert!((most - hi).abs() < 1e-9, "{curve:?}: most {most}, range {hi}");
        }
    }
}

/// Rule 12's promise, through the method and the checked-in rows: a sine at
/// -6 dBFS keeps its RMS level over the whole drive range, at every step and
/// every midpoint between steps. Near 100 Hz within 0.5 dB for the six plain
/// curves and within 2.6 dB for every Harmonic; near 1 kHz within 0.5 dB for
/// Saturate, Soft clip, Hard clip, and Half rectify.
///
/// Each runs at two frequencies. One is the research snapshot's, 99.6 Hz
/// (bin 17 of 8,192) and 999.0 Hz (bin 341 of 16,384), whose periods are not
/// whole numbers of samples. The other is exactly 100 Hz and 1 kHz, whose
/// periods are 480 and 48 samples: the folded parts then land on the true
/// harmonics and add together, the worst case. There Harmonic 8 at full
/// drive is 2.50 dB quieter (2.504), and Harmonic 6 2.16 dB. The input is
/// formed in `f32`, as a module forms `u`. The method's memory is one input,
/// so the frame's last input first settles it, as a frame played before
/// would.
#[test]
fn the_match_keeps_a_minus_6_db_sine_at_its_level() {
    use super::match_table::{REFERENCE, STEPS, gain, shaper_row};
    let low = every_curve();
    let high = vec![Curve::Saturate, Curve::SoftClip, Curve::HardClip, Curve::HalfRectify];
    for (points, cycles, curves) in [
        (8_192, 17, &low),
        (4_800, 10, &low),
        (16_384, 341, &high),
        (4_800, 100, &high),
    ] {
        let input: Vec<f32> = (0..points)
            .map(|i| (REFERENCE * (TAU * (cycles * i) as f64 / points as f64).sin()) as f32)
            .collect();
        let rms = |y: &[f64]| {
            let mean = y.iter().sum::<f64>() / y.len() as f64;
            (y.iter().map(|v| (v - mean) * (v - mean)).sum::<f64>() / y.len() as f64).sqrt()
        };
        let level = rms(&input.iter().map(|&x| f64::from(x)).collect::<Vec<_>>());
        for &curve in curves {
            let within = if matches!(curve, Curve::Harmonic(_)) { 2.6 } else { 0.5 };
            for half_step in 0..2 * STEPS - 1 {
                let drive = half_step as f32 / (2 * (STEPS - 1)) as f32;
                let g = 10.0_f32.powf(36.0 * drive / 20.0);
                let m = f64::from(gain(shaper_row(curve), drive));
                let mut shaper = Waveshaper::new(curve);
                shaper.reset_to(g * input[points - 1]);
                let out: Vec<f64> = input.iter().map(|&x| m * shaper.tick(g * x)).collect();
                let error = 20.0 * (rms(&out) / level).log10();
                assert!(
                    error.abs() <= within,
                    "{curve:?} at drive {drive}, {cycles} cycles in {points}: {error:+.2} dB"
                );
            }
        }
    }
}
