//! Signals with known answers. No recordings are needed for these checks.

use super::*;
use std::f64::consts::TAU;

/// The second and third harmonics are both louder than the fundamental.
fn note(hz: f64, first: f64) -> Vec<f64> {
    (0..RATE * 3 / 5)
        .map(|i| {
            let phase = TAU * hz * i as f64 / RATE as f64;
            first * phase.cos() + 0.35 * (3.0 * phase + 0.42).sin() + 0.28 * (2.0 * phase - 0.7).cos()
        })
        .collect()
}

/// The upper harmonics make the 55-sample match much weaker than
/// the 109-sample match. The note still repeats every 54.55 samples.
#[test]
fn a_bright_a5_keeps_its_octave_between_samples() {
    let x: Vec<_> = (0..RATE * 3 / 5)
        .map(|i| {
            let phase = TAU * 880.0 * i as f64 / RATE as f64;
            (1..=7).map(|h| (phase * f64::from(h)).sin()).sum::<f64>() / 7.0
        })
        .collect();
    let reading = measure(&Spectra::new(), &x);
    assert!(tone::cents(reading.pitch().unwrap(), 880.0).abs() < 0.1);
    assert!(tone::cents(reading.period_hz.unwrap(), 880.0).abs() < 0.5);
}

/// A missing first harmonic cannot move the estimate up to the louder second or third.
#[test]
fn finds_the_note_with_or_without_the_fundamental() {
    let spectra = Spectra::new();
    for (hz, first) in [(39.813, 0.0), (135.35, 0.1), (787.77, 0.0)] {
        let reading = measure(&spectra, &note(hz, first));
        assert!(reading.agreed >= 3, "{hz}: {reading:?}");
        assert!(
            tone::cents(reading.pitch().unwrap(), hz).abs() < 0.1,
            "{hz}: {reading:?}"
        );
        assert!(tone::cents(reading.period_hz.unwrap(), hz).abs() < 0.5);
    }
}

/// Ignore lead-in, quiet tail, low rumble and the listening level.
#[test]
fn reports_the_same_note_through_rumble_and_quiet_ends() {
    let spectra = Spectra::new();
    let x = note(258.26, 0.21);
    let mut y = vec![0.0; RATE / 2];
    y.extend(
        x.iter()
            .enumerate()
            .map(|(i, v)| 0.075 * (v + 0.04 * (TAU * 12.0 * i as f64 / RATE as f64).sin())),
    );
    y.resize(y.len() + RATE, 0.0);
    let steady = measure(&spectra, &x).pitch().unwrap();
    let soft = measure(&spectra, &y).pitch().unwrap();
    assert!(tone::cents(soft, steady).abs() < 0.1);
}

/// Two different pitches in the clip must not turn into a single note between them.
#[test]
fn changing_notes_are_marked_for_review() {
    let mut x = note(220.0, 0.20);
    x.extend(note(261.6, 0.15));
    let reading = measure(&Spectra::new(), &x);
    assert!(reading.spread_cents.unwrap() > 200.0, "{reading:?}");
    assert!(reading.pitch().is_none());
}

/// A burst, a single sine and silence cannot give three reliable measurements.
#[test]
fn avoids_a_note_when_there_is_too_little_evidence() {
    let spectra = Spectra::new();
    let tone = note(440.0, 0.25);
    for x in [
        &[][..],
        &[0.0; 35],
        &[f64::NAN; RATE / 3],
        &[0.0; RATE / 2],
        &tone[..RATE / 3],
    ] {
        assert!(measure(&spectra, x).pitch().is_none());
    }
    let sine: Vec<_> = (0..RATE / 2)
        .map(|i| (TAU * 440.0 * i as f64 / RATE as f64).sin())
        .collect();
    assert!(measure(&spectra, &sine).pitch().is_none());
    let mut seed = 173_941;
    let noise: Vec<_> = (0..RATE / 2)
        .map(|_| f64::from(kudelma_dsp::noise::next_white(&mut seed)))
        .collect();
    assert!(measure(&spectra, &noise).pitch().is_none());
}

/// The two estimates must agree on enough windows. Keep the diagnostics
/// even for a pitch that cannot be used for a comparison.
#[test]
fn three_pairs_must_also_cover_half_the_windows() {
    let data = Reading {
        agreed: 3,
        windows: 7,
        spacing_hz: Some(262.0),
        period_hz: Some(262.1),
        spread_cents: Some(1.0),
    };
    assert!(data.pitch().is_none());
    assert_eq!(Reading { windows: 6, ..data }.pitch(), Some(262.0));
    assert!(
        Reading {
            windows: 3,
            agreed: 2,
            ..data
        }
        .pitch()
        .is_none()
    );
}
