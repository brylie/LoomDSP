//! Helpers for testing algorithms against their theory.

use std::f64::consts::{PI, TAU};

/// The sample rate the tests use.
pub const RATE: f32 = 48_000.0;

/// The gain of `system` at `hz`: runs a sine of `amplitude` until it settles,
/// then measures the output at that frequency.
pub fn tone_gain(hz: f64, amplitude: f64, mut system: impl FnMut(f32) -> f32) -> f64 {
    let step = TAU * hz / f64::from(RATE);
    let (settle, length) = (96_000, 48_000);
    let (mut a, mut b) = (0.0, 0.0);
    for i in 0..settle + length {
        let phase = step * i as f64;
        let y = f64::from(system((amplitude * phase.sin()) as f32));
        if i >= settle {
            a += y * phase.sin();
            b += y * phase.cos();
        }
    }
    2.0 * f64::hypot(a, b) / f64::from(length) / amplitude
}

/// The gain and the phase, in radians, of `system` at `hz` and sample rate
/// `rate`, measured as [`tone_gain`] measures the gain. The phase is in -π
/// to π, and negative when the output lags.
pub fn tone_response(hz: f64, rate: f32, mut system: impl FnMut(f32) -> f32) -> (f64, f64) {
    let step = TAU * hz / f64::from(rate);
    // Two seconds to settle, then exactly one second, so a whole number of
    // hertz is a whole number of periods at any rate.
    let length = rate.round() as usize;
    let settle = 2 * length;
    let (mut a, mut b) = (0.0, 0.0);
    for i in 0..settle + length {
        let phase = step * i as f64;
        let y = f64::from(system(phase.sin() as f32));
        if i >= settle {
            a += y * phase.sin();
            b += y * phase.cos();
        }
    }
    (2.0 * f64::hypot(a, b) / length as f64, b.atan2(a))
}

/// `hz` as an analogue frequency relative to `cutoff`, under the bilinear
/// transform.
pub fn warped(hz: f64, cutoff: f64) -> f64 {
    let warp = |f: f64| (PI * f / f64::from(RATE)).tan();
    warp(hz) / warp(cutoff)
}

/// The share of a periodic wave's power that is not at its harmonics, so it
/// is aliasing. `wave` is called for one second, at a whole number of hertz.
pub fn alias_share(hz: u32, mut wave: impl FnMut(f32) -> f32) -> f64 {
    let frames = RATE as usize;
    let samples: Vec<f64> = (0..frames)
        .map(|i| {
            let phase = (u64::from(hz) * i as u64 % frames as u64) as f64 / frames as f64;
            f64::from(wave(phase as f32))
        })
        .collect();
    let total: f64 = samples.iter().map(|y| y * y).sum::<f64>() / frames as f64;
    let mut harmonics = samples.iter().sum::<f64>().powi(2) / (frames * frames) as f64;
    let mut n = 1;
    while n * hz < RATE as u32 / 2 {
        let step = TAU * f64::from(n * hz) / f64::from(RATE);
        let (mut a, mut b) = (0.0, 0.0);
        for (i, y) in samples.iter().enumerate() {
            a += y * (step * i as f64).sin();
            b += y * (step * i as f64).cos();
        }
        harmonics += 2.0 * (a * a + b * b) / (frames * frames) as f64;
        n += 1;
    }
    (total - harmonics).max(0.0) / total
}

/// The harmonics of one cycle of `samples`, whose length is a power of two:
/// bins 0 to `len / 2` of its FFT, each divided by the length, so bin 0 is the
/// mean and a cosine of amplitude `a` has `a / 2` in its bin.
pub fn harmonics(samples: &[f32]) -> Vec<crate::fft::Complex> {
    let n = samples.len();
    let mut points: Vec<crate::fft::Complex> = samples
        .iter()
        .map(|&x| crate::fft::Complex::new(f64::from(x), 0.0))
        .collect();
    crate::fft::Fft::new(n).forward(&mut points);
    points[..=n / 2]
        .iter()
        .map(|bin| crate::fft::Complex::new(bin.re / n as f64, bin.im / n as f64))
        .collect()
}

/// The root mean square of `samples`.
pub fn rms(samples: &[f32]) -> f64 {
    (samples.iter().map(|&x| f64::from(x).powi(2)).sum::<f64>() / samples.len() as f64).sqrt()
}

/// A harmonic `c`, as [`harmonics`] gives it, relative to `rms`, in dB: the
/// RMS of the sine it stands for, `√2·|c|`, over `rms`.
pub fn harmonic_db(c: crate::fft::Complex, rms: f64) -> f64 {
    20.0 * (2f64.sqrt() * c.re.hypot(c.im) / rms).log10()
}

/// Every subnormal number in `state`, read from how it prints itself. A processor
/// is slow with them, so an instrument that has died away holds none.
pub fn subnormals(state: &impl std::fmt::Debug) -> Vec<String> {
    format!("{state:?}")
        .split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+')))
        .filter(|word| word.parse::<f32>().is_ok_and(f32::is_subnormal))
        .map(str::to_owned)
        .collect()
}

/// The level of `sound` near `hz`, in decibels, through a Hann window.
pub(crate) fn level_at(rate: f32, sound: &[f32], hz: f32) -> f32 {
    let turn = f64::from(core::f32::consts::TAU * hz / rate);
    let (re, im) = sound.iter().enumerate().fold((0.0, 0.0), |(re, im), (i, x)| {
        let window = 1.0 - (core::f64::consts::TAU * i as f64 / sound.len() as f64).cos();
        let (sin, cos) = (turn * i as f64).sin_cos();
        (re + f64::from(*x) * window * cos, im + f64::from(*x) * window * sin)
    });
    20.0 * re.hypot(im).log10() as f32
}
