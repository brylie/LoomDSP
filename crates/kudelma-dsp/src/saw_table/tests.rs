use super::*;
use crate::testing::alias_share;
use std::f64::consts::{PI, TAU};

/// The level of harmonic `h` of `wave`, read once round its cycle.
fn harmonic(wave: impl Fn(f32) -> f32, h: usize) -> f64 {
    let n = 1 << 14;
    let (mut a, mut b) = (0.0, 0.0);
    for i in 0..n {
        let t = i as f64 / f64::from(n);
        let y = f64::from(wave(t as f32));
        let (sin, cos) = (TAU * h as f64 * t).sin_cos();
        a += y * sin;
        b += y * cos;
    }
    2.0 * a.hypot(b) / f64::from(n)
}

/// `x` in decibels.
fn db(x: f64) -> f64 {
    20.0 * x.log10()
}

/// Every harmonic up to two thirds of the band has the level of the saw's
/// Fourier series, `2 / (π h)`, to 0.1 dB, and no harmonic past half the
/// rate plays.
#[test]
fn the_saw_has_its_fourier_series() {
    let table = SawTable::new();
    for hz in [40.0, 55.0, 220.0, 1_000.0, 3_000.0, 7_000.0] {
        let step = hz / 48_000.0;
        let wave = |t| table.saw(t, step as f32);
        let fit = (0.5 / step) as usize;
        for h in (1..=2 * fit / 3).step_by((fit / 12).max(1)) {
            let off = db(harmonic(wave, h) * PI * h as f64 / 2.0);
            assert!(off.abs() < 0.1, "{hz} Hz, harmonic {h}: {off} dB");
        }
        assert!(db(harmonic(wave, fit + 1)) < -80.0, "{hz} Hz: past half the rate");
    }
}

/// The pulse has the Fourier series of a pulse of its width, and its mean,
/// `2 width - 1`, at widths from one end to the other.
#[test]
fn the_pulse_has_its_fourier_series_and_mean() {
    let table = SawTable::new();
    let step = 220.0 / 48_000.0;
    for width in [0.01f32, 0.1, 0.3, 0.5, 0.9, 0.99] {
        let wave = |t| table.pulse(t, width, step);
        for h in [1, 2, 3, 7, 20, 60] {
            let want = 4.0 / (PI * h as f64) * (PI * h as f64 * f64::from(width)).sin().abs();
            let got = harmonic(wave, h);
            assert!(
                (got - want).abs() < 2e-3 * (1.0 + want),
                "width {width}, {h}: {got} for {want}"
            );
        }
        let n = 1 << 14;
        let mean = (0..n).map(|i| f64::from(wave(i as f32 / n as f32))).sum::<f64>() / f64::from(n);
        let want = 2.0 * f64::from(width) - 1.0;
        assert!((mean - want).abs() < 1e-4, "width {width}: mean {mean}");
    }
}

/// From 55 Hz up, aliasing is 80 dB or more below a saw, and 60 dB below even
/// the narrowest pulse.
#[test]
fn aliasing_is_below_its_limits() {
    let table = SawTable::new();
    for hz in [55, 220, 1_760, 3_517, 7_040] {
        let step = hz as f32 / 48_000.0;
        let saw = 10.0 * alias_share(hz, |t| table.saw(t, step)).log10();
        let narrow = 10.0 * alias_share(hz, |t| table.pulse(t, 0.01, step)).log10();
        assert!(saw < -80.0, "saw at {hz} Hz: {saw} dB");
        assert!(narrow < -60.0, "narrow pulse at {hz} Hz: {narrow} dB");
    }
}

/// A still phase reads the plain waves exactly, in either direction of zero,
/// and for a step that is not a number.
#[test]
fn a_still_phase_reads_the_plain_waves() {
    let table = SawTable::new();
    for i in 0..1_000 {
        let t = i as f32 / 1_000.0;
        for step in [0.0, -0.0, 1e-9, f32::NAN] {
            assert_eq!(table.saw(t, step), 2.0 * t - 1.0);
            assert_eq!(table.pulse(t, 0.3, step), if t < 0.3 { 1.0 } else { -1.0 });
        }
    }
}

/// From a moving phase to a still one, the wave changes with no jump: a tiny
/// change of speed is a tiny change of the wave, over every level and into
/// the plain wave.
#[test]
fn the_wave_moves_smoothly_with_the_speed() {
    let table = SawTable::new();
    for t in [0.001f32, 0.01, 0.25, 0.7, 0.999] {
        let mut step = 0.49f32;
        let mut last = table.saw(t, step);
        while step > 1e-5 {
            step *= 0.9995;
            let now = table.saw(t, step);
            assert!((now - last).abs() < 0.02, "t {t} step {step}: {last} to {now}");
            last = now;
        }
        assert_eq!(last, 2.0 * t - 1.0);
    }
}

/// The ripple beside a jump stays under 1.2 for a saw, and under 1.4 for a
/// pulse at any width.
#[test]
fn the_ripple_is_bounded() {
    let table = SawTable::new();
    let (mut saw, mut pulse) = (0.0f32, 0.0f32);
    for k in 1..60 {
        let step = 0.45 * 0.87f32.powi(k);
        for i in 0..4_096 {
            let t = i as f32 / 4_096.0;
            saw = saw.max(table.saw(t, step).abs());
            for width in [0.01, 0.02, 0.05, 0.2, 0.5, 0.99] {
                pulse = pulse.max(table.pulse(t, width, step).abs());
            }
        }
    }
    assert!(saw > 1.1 && saw < 1.2, "saw {saw}");
    assert!(pulse > 1.2 && pulse < 1.4, "pulse {pulse}");
}

/// The table is the same bits on every machine: a hash of them is pinned.
#[test]
fn the_table_is_the_same_everywhere() {
    let table = SawTable::new();
    let hash = table.samples.iter().fold(0xcbf2_9ce4_8422_2325u64, |hash, x| {
        (hash ^ u64::from(x.to_bits())).wrapping_mul(0x0000_0100_0000_01b3)
    });
    assert_eq!(hash, 0xedc8_e56e_df38_88bd, "{hash:#x}");
}
