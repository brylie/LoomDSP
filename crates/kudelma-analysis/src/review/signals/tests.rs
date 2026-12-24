//! Tests of the review measurements, on tones whose answers are known.

use super::*;
use std::f64::consts::TAU;

/// One second of a sine of `hz` and peak 1.
fn sine(hz: f64) -> Vec<f64> {
    (0..RATE).map(|i| (TAU * hz * i as f64 / RATE as f64).sin()).collect()
}

/// `a` plus `b`, sample by sample, with `b` scaled by `gain` of the time in
/// seconds.
fn mixed(a: &[f64], b: &[f64], gain: impl Fn(f64) -> f64) -> Vec<f64> {
    a.iter()
        .zip(b)
        .enumerate()
        .map(|(i, (a, b))| a + gain(i as f64 / RATE as f64) * b)
        .collect()
}

/// One second of noise from -1 to 1, the same on every run.
fn noise() -> Vec<f64> {
    let mut state = 1_u64;
    (0..RATE)
        .map(|_| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 11) as f64 / (1_u64 << 52) as f64 - 1.0
        })
        .collect()
}

/// A steady second harmonic has no span, and a missing third has none to
/// give.
#[test]
fn a_steady_harmonic_does_not_move() {
    let spectra = Spectra::new();
    let x = mixed(&sine(440.0), &sine(880.0), |_| 0.2);
    let Motion::Measured { span_db, windows_db } = motion(&spectra, &x, Some(440.0), 48_000.0) else {
        panic!("a clear note is measured");
    };
    assert_eq!(windows_db.len(), 11);
    assert!(span_db[1].unwrap() < 0.05);
    assert_eq!(span_db[2], None);
    // The second harmonic is 0.2 of the fundamental: 14 dB below it.
    assert!((windows_db[0][1].unwrap() + 13.979).abs() < 0.01);
}

/// A second harmonic that grows through the note has a wide span.
#[test]
fn a_growing_harmonic_moves() {
    let spectra = Spectra::new();
    let x = mixed(&sine(440.0), &sine(880.0), |t| 0.01 + t);
    assert!(motion(&spectra, &x, Some(440.0), 48_000.0).spans()[1].unwrap() > 6.0);
}

/// A short note, silence, a wrong pitch, a pitch too high for six
/// harmonics, and noise each give a reason and no numbers.
#[test]
fn a_note_that_cannot_be_measured_says_why() {
    let spectra = Spectra::new();
    let tone = sine(440.0);
    let cases: [(Vec<f64>, f64); 5] = [
        (tone[..9000].to_vec(), 440.0),
        (vec![0.0; RATE], 440.0),
        (tone.clone(), 700.0),
        (tone.clone(), 4000.0),
        (noise(), 440.0),
    ];
    for (x, hz) in cases {
        let found = motion(&spectra, &x, Some(hz), 48_000.0);
        assert!(matches!(found, Motion::Unavailable { .. }), "{hz}: {found:?}");
        assert_eq!(found.spans(), vec![None; 6]);
    }
    assert!(matches!(
        motion(&spectra, &tone, None, 48_000.0),
        Motion::Unavailable { .. }
    ));
}

/// The quietest 10 ms is found to the sample: a gap from 812.5 to 822.5 ms
/// has its middle at 817.5 ms.
#[test]
fn the_quietest_window_is_placed_to_the_sample() {
    let mut x = vec![1.0; RATE];
    x[39_000..39_480].fill(0.0);
    let found = minimum(&x, 0.76, 0.89).unwrap();
    assert_eq!(found.centre_ms, 817.5);
    assert_eq!(found.level_dbfs, -140.0);
    assert!(minimum(&x, 0.76, 0.765).is_err());
}

/// The onset is the first loud block and the end follows the last one.
#[test]
fn bounds_find_the_loud_part() {
    let mut x = vec![0.0; RATE];
    for (i, v) in sine(440.0).iter().enumerate().take(24_000).skip(4800) {
        x[i] = *v;
    }
    assert_eq!(bounds(&x), (4800, 24_000));
    assert_eq!(bounds(&[0.5; 100]), (0, 100));
}

/// A time is rounded to the nearest sample, a half to the even one, and a
/// frame past the end is cut short.
#[test]
fn a_frame_is_cut_at_the_nearest_samples() {
    let x = vec![0.0; 1000];
    assert_eq!(sample_at(0.5 / RATE as f64), 0);
    assert_eq!(sample_at(1.5 / RATE as f64), 2);
    assert_eq!(frame(&x, 0.01, 0.5).len(), 520);
    assert!(frame(&x, 0.5, 0.6).is_empty());
    assert_eq!(rms(frame(&x, 0.5, 0.6)), None);
    assert_eq!(level(&x), -140.0);
}

/// A sine's peak is found at its frequency, and a range with no bin is an
/// error.
#[test]
fn a_peak_is_found_near_a_frequency() {
    let spectra = Spectra::new();
    let p = spectra.power(&sine(1000.0)[..4800]);
    let (hz, power) = peak(&p, 990.0, 50.0).unwrap();
    assert!((hz - 1000.0).abs() < 0.74);
    assert!(power > 0.0);
    assert!(peak(&p, 30_000.0, 10.0).is_err());
}

/// Two tones of equal power split a band share in half: -3 dB each.
#[test]
fn shares_split_the_power_by_band() {
    let spectra = Spectra::new();
    let x = mixed(&sine(500.0), &sine(3000.0), |_| 1.0);
    let found = shares(&spectra, &x[..9600], 500.0).unwrap();
    assert!((found[0] + 3.0103).abs() < 0.01, "{found:?}");
    assert_eq!(found[1], -45.0);
    assert!((found[3] + 3.0103).abs() < 0.01);
    assert!(shares(&spectra, &[0.0; 4800], 500.0).is_err());
}

/// A note compared with itself has no gap, and a note far from the pitch
/// asked for is refused.
#[test]
fn features_compare_a_note_with_itself() {
    let spectra = Spectra::new();
    let x = sine(500.0);
    let found = compare_features(&spectra, &x, 500.0, false).unwrap();
    assert!(found.cents.abs() < 2.0);
    assert_eq!(gaps(&found, &found).mean, 0.0);
    assert!(compare_features(&spectra, &x, 700.0, false).is_err());
    assert!(compare_features(&spectra, &x[..9600], 500.0, false).is_err());
}

/// Silence and a very short window have no picture.
#[test]
fn a_thumbnail_needs_a_sound() {
    let spectra = Spectra::new();
    assert!(thumbnail(&spectra, &[0.0; 4800]).is_empty());
    assert!(thumbnail(&spectra, &[0.5; 32]).is_empty());
    let found = thumbnail(&spectra, &sine(1000.0)[..4800]);
    assert_eq!(found.len(), 512);
    // 1 kHz is in group 42 of 23.4 Hz each.
    assert_eq!(found[42], 0.0);
    assert_eq!(found[400], -80.0);
}

/// Matched previews differ by the difference of their levels, and no
/// preview passes 0.78.
#[test]
fn previews_are_matched_then_given_headroom() {
    let loud: Vec<f64> = sine(440.0).iter().map(|v| v * 0.5).collect();
    let soft: Vec<f64> = sine(440.0).iter().map(|v| v * 0.1).collect();
    let gains = playback_gains(&[0.5, 0.1], &[&loud, &soft], &[0, 0], Some(0.6));
    assert!((gains[1] / gains[0] - 5.0).abs() < 1e-9);
    assert!(0.5 * gains[0] <= 0.78);
    let linked = playback_gains(&[2.0, 1.0], &[&loud, &soft], &[0, 0], None);
    assert_eq!(linked, vec![0.39, 0.39]);
}

/// The high-pass filter removes a steady offset, leaves a tone far above its
/// corner alone, and halves the power of a tone at the corner.
#[test]
fn the_high_pass_filter_has_its_corner_where_asked() {
    let offset = highpass(&vec![1.0; RATE], 65.0);
    assert!(offset[RATE - 1].abs() < 1e-6);
    let high = highpass(&sine(2000.0), 65.0);
    assert!((level(&high[RATE / 2..]) - level(&sine(2000.0)[RATE / 2..])).abs() < 0.01);
    let corner = highpass(&sine(65.0), 65.0);
    assert!((level(&corner[RATE / 2..]) - level(&sine(65.0)[RATE / 2..]) + 3.0103).abs() < 0.05);
}
