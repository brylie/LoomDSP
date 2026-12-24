//! Tests of the texture measures, on sounds whose answers are known.

use super::*;
use std::f64::consts::TAU;

/// `seconds` of a sine of `hz`, scaled by `gain` of the time.
fn sine(hz: f64, seconds: f64, gain: impl Fn(f64) -> f64) -> Vec<f64> {
    (0..(seconds * RATE as f64) as usize)
        .map(|i| {
            let t = i as f64 / RATE as f64;
            gain(t) * (TAU * hz * t).sin()
        })
        .collect()
}

/// Noise from -1 to 1, the same on every run.
fn noise(count: usize, seed: u64) -> Vec<f64> {
    let mut state = seed;
    (0..count)
        .map(|_| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 11) as f64 / (1_u64 << 52) as f64 - 1.0
        })
        .collect()
}

/// A sound of short noise bursts that start at `starts`, in seconds.
fn bursts(seconds: f64, starts: &[f64]) -> Vec<f64> {
    let mut x = vec![0.0; (seconds * RATE as f64) as usize];
    let grain = noise(480, 7);
    for &start in starts {
        let at = (start * RATE as f64) as usize;
        for (i, v) in grain.iter().enumerate() {
            if let Some(slot) = x.get_mut(at + i) {
                *slot += v * (-(i as f64) / 96.0).exp();
            }
        }
    }
    x
}

/// One tone has its brightness at its own frequency, and two tones of
/// equal power have theirs half way between.
#[test]
fn brightness_is_the_mean_frequency() {
    let spectra = Spectra::new();
    let one = spectra.power(&sine(1000.0, 0.2, |_| 1.0));
    assert!((centroid(&one).unwrap() - 1000.0).abs() < 5.0);
    let two: Vec<f64> = sine(1000.0, 0.2, |_| 1.0)
        .iter()
        .zip(sine(3000.0, 0.2, |_| 1.0))
        .map(|(a, b)| a + b)
        .collect();
    assert!((centroid(&spectra.power(&two)).unwrap() - 2000.0).abs() < 10.0);
    assert_eq!(centroid(&spectra.power(&[0.0; 4800])), None);
}

/// A tone is far from flat and noise is nearly flat, so the measure tells
/// a pitched sound from a hiss.
#[test]
fn flatness_tells_tone_from_noise() {
    let spectra = Spectra::new();
    let tone = flatness(&spectra.power(&sine(1000.0, 0.2, |_| 1.0))).unwrap();
    let hiss = flatness(&spectra.power(&noise(9600, 3))).unwrap();
    assert!(tone < -40.0, "{tone}");
    assert!((-4.0..-1.5).contains(&hiss), "{hiss}");
    let both: Vec<f64> = sine(1000.0, 0.2, |_| 1.0)
        .iter()
        .zip(noise(9600, 3))
        .map(|(a, b)| a + 0.05 * b)
        .collect();
    let mixed = flatness(&spectra.power(&both)).unwrap();
    assert!(tone < mixed && mixed < hiss, "{tone} {mixed} {hiss}");
    assert_eq!(flatness(&spectra.power(&[0.0; 4800])), None);
}

/// A level that rises in a straight line over 50 ms goes from a tenth to
/// nine tenths in 40 ms, and a sound at full level from the start has no
/// rise to speak of.
#[test]
fn the_attack_time_is_the_rise_from_a_tenth_to_nine_tenths() {
    let slow = sine(1000.0, 0.4, |t| (t / 0.05).min(1.0));
    assert!((attack_seconds(&slow).unwrap() - 0.04).abs() < 0.002);
    let fast = sine(1000.0, 0.4, |_| 1.0);
    assert!(attack_seconds(&fast).unwrap() < 0.002);
    assert_eq!(attack_seconds(&[0.0; 4800]), None);
    assert_eq!(attack_seconds(&[0.5; 100]), None);
}

/// Bursts at a steady 20 a second are counted and found even, and bursts
/// at uneven times are found uneven.
#[test]
fn hits_are_counted_and_their_spacing_measured() {
    let steady: Vec<f64> = (0..20).map(|i| 0.01 + 0.05 * f64::from(i)).collect();
    let found = hits(&bursts(1.0, &steady));
    assert_eq!(found.times.len(), 20, "{:?}", found.times);
    assert!((found.per_second - 20.0).abs() < 0.01);
    assert!(found.unevenness.unwrap() < 0.05);
    assert!(found.level_spread_db.unwrap() < 1.0);
    assert!((found.times[3] - 0.16).abs() < 0.004);

    let uneven = [0.01, 0.03, 0.2, 0.22, 0.25, 0.6, 0.62, 0.9];
    let found = hits(&bursts(1.0, &uneven));
    assert_eq!(found.times.len(), 8, "{:?}", found.times);
    assert!(found.unevenness.unwrap() > 0.8);
}

/// A steady tone is one hit, at its start, and silence has none.
#[test]
fn a_held_tone_is_one_hit() {
    let found = hits(&sine(440.0, 1.0, |_| 0.5));
    assert_eq!(found.times, vec![0.0]);
    assert_eq!((found.unevenness, found.level_spread_db), (None, None));
    assert!(hits(&[0.0; 48_000]).times.is_empty());
    assert_eq!(hits(&[]).per_second, 0.0);
}

/// A tremolo of 5 Hz and 6 dB is found at its rate and its size, and a
/// plain decay is not taken for a waver.
#[test]
fn a_waver_is_found_at_its_rate_and_size() {
    let tremolo = sine(440.0, 2.0, |t| 10.0_f64.powf(3.0 * (TAU * 5.0 * t).sin() / 20.0));
    let found = waver(&tremolo).unwrap();
    assert_eq!(found.hz, 5.0);
    assert!((found.depth_db - 6.0).abs() < 0.3, "{found:?}");
    let decay = sine(440.0, 2.0, |t| 10.0_f64.powf(-30.0 * t / 20.0));
    assert!(waver(&decay).unwrap().depth_db < 0.2);
    assert_eq!(waver(&sine(440.0, 0.3, |_| 1.0)), None);
}

/// The whole texture of a steady tone: bright where the tone is, not like
/// noise, one hit, and no waver.
#[test]
fn the_texture_of_a_tone_is_read_together() {
    let spectra = Spectra::new();
    let found = texture(&spectra, &sine(1000.0, 1.0, |_| 0.5));
    assert!((found.body_brightness_hz.unwrap() - 1000.0).abs() < 5.0);
    assert!(found.body_flatness_db.unwrap() < -40.0);
    assert!(found.attack_ms.unwrap() < 2.0);
    assert_eq!(found.hits_per_second, 1.0);
    assert!(found.waver_db.unwrap() < 0.1);
    let silent = texture(&spectra, &[0.0; 48_000]);
    assert_eq!(
        (silent.body_brightness_hz, silent.attack_ms, silent.hits_per_second),
        (None, None, 0.0)
    );
}
