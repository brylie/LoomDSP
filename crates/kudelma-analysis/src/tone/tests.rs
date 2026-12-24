//! The tone measurements against signals whose answers are known from their
//! formulas.

use super::*;

/// The rate of every test signal.
const RATE: f64 = 48_000.0;

/// `seconds` of harmonics of `hz`, harmonic `k` (from 1) at `level(k, t)` of
/// amplitude.
fn tone(hz: f64, count: usize, seconds: f64, level: impl Fn(usize, f64) -> f64) -> Vec<f32> {
    (0..(seconds * RATE) as usize)
        .map(|i| {
            let t = i as f64 / RATE;
            (1..=count)
                .map(|k| level(k, t) * (TAU * hz * k as f64 * t).sin())
                .sum::<f64>() as f32
        })
        .collect()
}

/// White noise, from kudelma-dsp's generator.
fn noise(len: usize) -> Vec<f32> {
    let mut state = 1;
    (0..len).map(|_| kudelma_dsp::noise::next_white(&mut state)).collect()
}

/// The pitch is within half a cent, over five octaves, with a wide search and
/// with a harmonic louder than the first. The error grows with pitch, as the
/// period then holds fewer samples.
#[test]
fn pitch_is_within_half_a_cent() {
    for hz in [55.0, 110.3, 261.63, 440.0, 1318.5] {
        let sound = tone(hz, 5, 0.1, |k, _| if k == 2 { 0.3 } else { 0.1 });
        let found = pitch(&sound, RATE, 40.0, 2000.0).unwrap();
        assert!(cents(found.hz, hz).abs() < 0.5, "{hz}: {found:?}");
        assert!(found.clarity > 0.98);
    }
}

/// Noise, silence, too few samples, and a range that makes no sense have no
/// pitch.
#[test]
fn what_has_no_pitch_gives_none() {
    assert_eq!(pitch(&noise(9600), RATE, 40.0, 2000.0), None);
    assert_eq!(pitch(&vec![0.0; 9600], RATE, 40.0, 2000.0), None);
    let sound = tone(100.0, 1, 0.1, |_, _| 0.5);
    assert_eq!(pitch(&sound[..500], RATE, 40.0, 2000.0), None);
    assert_eq!(pitch(&sound, RATE, 2000.0, 40.0), None);
    assert_eq!(pitch(&sound, RATE, 0.0, 40.0), None);
}

/// A sine of peak 1 reads 0 dB at its bin, and one of peak 0.1 reads -20 dB.
#[test]
fn a_spectrum_reads_a_sines_level() {
    let mut spectrum = Spectrum::new(4000);
    assert_eq!((spectrum.samples(), spectrum.bins()), (4096, 2049));
    let bin = 100;
    let hz = bin as f64 * RATE / 4096.0;
    for (peak, expected) in [(1.0, 0.0), (0.1, -20.0)] {
        let mut levels = vec![0.0; spectrum.bins()];
        spectrum.read(&tone(hz, 1, 0.1, |_, _| peak), &mut levels);
        assert!((levels[bin] - expected).abs() < 0.001, "{}", levels[bin]);
        assert!(levels[bin + 3] < expected - 100.0);
    }
}

/// Missing and broken samples count as silence.
#[test]
fn a_spectrum_of_nothing_is_silent() {
    let mut spectrum = Spectrum::new(64);
    let mut levels = vec![0.0; spectrum.bins()];
    spectrum.read(&[f32::NAN, f32::INFINITY], &mut levels);
    assert!(levels.iter().all(|&l| f64::from(l) == SILENCE_DB));
}

/// Each harmonic is within 0.1 dB of its level, at a pitch that fits no
/// power of two, and one above half the rate is silent.
#[test]
fn harmonics_are_within_a_tenth_of_a_decibel() {
    let hz = 311.13;
    let sound = tone(hz, 8, 0.2, |k, _| 0.5 / k as f64);
    for (i, level) in harmonics(&sound, RATE, hz, 8).iter().enumerate() {
        let expected = 20.0 * (0.5 / (i + 1) as f64).log10();
        assert!((level - expected).abs() < 0.1, "harmonic {}: {level}", i + 1);
    }
    assert_eq!(harmonics(&sound, RATE, 13_000.0, 2)[1], SILENCE_DB);
}

/// A harmonic that dies twice as fast as the first is measured so, each within
/// 2 percent.
#[test]
fn each_harmonic_has_its_own_decay() {
    let hz = 220.0;
    let sound = tone(hz, 3, 1.5, |k, t| 0.3 * 0.001f64.powf(t * k as f64 / 1.2));
    let read = envelopes(&sound, RATE, hz, 3, 0.01);
    assert_eq!(read.harmonics.len(), 3);
    assert!((read.step - 0.01).abs() < 1e-9);
    for (i, levels) in read.harmonics.iter().enumerate() {
        let expected = 1.2 / (i + 1) as f64;
        let found = decay_seconds(levels, read.step).unwrap();
        assert!(
            (found / expected - 1.0).abs() < 0.02,
            "harmonic {}: {found} for {expected}",
            i + 1
        );
    }
}

/// A steady sine has a flat envelope at its own level, and no decay.
#[test]
fn a_steady_tone_does_not_decay() {
    let sound = tone(200.0, 1, 0.5, |_, _| 0.5);
    let read = envelopes(&sound, RATE, 200.0, 1, 0.01);
    assert!(read.whole.iter().all(|l| (l + 6.02).abs() < 0.01));
    assert_eq!(decay_seconds(&[-6.0; 20], 0.01), None);
    assert_eq!(decay_seconds(&[-6.0, -7.0], 0.01), None);
    assert_eq!(decay_seconds(&[SILENCE_DB; 20], 0.01), None);
}

/// A note that starts after 200 ms speaks there, within one block, and silence
/// never speaks.
#[test]
fn the_onset_is_where_the_note_speaks() {
    let sound = tone(440.0, 1, 0.5, |_, t| if t < 0.2 { 0.0 } else { 0.5 });
    let at = onset_seconds(&sound, RATE).unwrap();
    assert!((at - 0.2).abs() <= ONSET_SECONDS, "{at}");
    assert_eq!(onset_seconds(&[0.0; 4800], RATE), None);
}

/// Halving a sound lowers its loudness by 6 dB, and low bass counts for less
/// than a middle tone of the same size.
#[test]
fn loudness_follows_level_and_discounts_bass() {
    let loud = loudness(&tone(1000.0, 1, 0.5, |_, _| 0.5), RATE);
    let half = loudness(&tone(1000.0, 1, 0.5, |_, _| 0.25), RATE);
    let bass = loudness(&tone(30.0, 1, 0.5, |_, _| 0.5), RATE);
    assert!((loud - half - 6.02).abs() < 0.01);
    assert!(bass < loud - 3.0);
}

/// Inharmonic partials are found at their pitches and levels, and the window's
/// own side peaks are not listed.
#[test]
fn partials_are_found_where_they_are() {
    let wanted = [(220.0, 0.5), (607.3, 0.1), (1190.8, 0.02)];
    let sound: Vec<f32> = (0..16_384)
        .map(|i| {
            let t = f64::from(i) / RATE;
            wanted.iter().map(|(hz, a)| a * (TAU * hz * t).sin()).sum::<f64>() as f32
        })
        .collect();
    let mut spectrum = Spectrum::new(16_384);
    let mut levels = vec![0.0; spectrum.bins()];
    spectrum.read(&sound, &mut levels);
    let found = partials(&levels, RATE, 10);
    assert_eq!(found.len(), 3, "{found:?}");
    for (partial, (hz, a)) in found.iter().zip(wanted) {
        assert!((partial.hz - hz).abs() < 0.3, "{partial:?}");
        assert!((partial.level - 20.0 * a.log10()).abs() < 0.3, "{partial:?}");
    }
    assert_eq!(partials(&levels, RATE, 1).len(), 1);
    assert!(partials(&[SILENCE_DB as f32; 65], RATE, 10).is_empty());
}

/// The brightness of one sine is its pitch, and of two equal ones the middle.
#[test]
fn brightness_is_the_middle_of_the_spectrum() {
    let mut spectrum = Spectrum::new(4096);
    let mut levels = vec![0.0; spectrum.bins()];
    let sine = |hz: f64| tone(hz, 1, 0.1, |_, _| 0.4);
    spectrum.read(&sine(1500.0), &mut levels);
    assert!((brightness(&levels, RATE).unwrap() - 1500.0).abs() < 5.0);
    let both: Vec<f32> = sine(1500.0).iter().zip(sine(3000.0)).map(|(a, b)| a + b).collect();
    spectrum.read(&both, &mut levels);
    assert!((brightness(&levels, RATE).unwrap() - 2250.0).abs() < 10.0);
    spectrum.read(&[], &mut levels);
    assert_eq!(brightness(&levels, RATE), None);
}

/// A partial is placed within half a cent beside a stronger neighbour, and one
/// that is not there is not found.
#[test]
fn a_partial_is_found_near_a_pitch() {
    let rate = 48_000.0;
    let sound: Vec<f32> = (0..19_200)
        .map(|i| {
            let t = f64::from(i) / rate;
            (0.5 * (TAU * 163.0 * t).sin() + 0.2 * (TAU * 201.3 * t).sin()) as f32
        })
        .collect();
    let found = partial_near(&sound, rate, 200.0, 100.0).unwrap();
    assert!(cents(found, 201.3).abs() < 0.5, "{found}");
    assert_eq!(partial_near(&[0.0; 9600], rate, 200.0, 100.0), None);
    assert_eq!(partial_near(&sound, rate, 0.0, 100.0), None);
}

/// A sine's level is in its own octave, the same at any rate.
#[test]
fn bands_hold_a_sine() {
    for rate in [44_100.0, 48_000.0, 96_000.0] {
        let sound: Vec<f32> = (0..(rate * 0.7) as usize)
            .map(|i| (0.5 * (TAU * 1000.0 * i as f64 / rate).sin()) as f32)
            .collect();
        let read = bands(&sound, rate);
        assert!((read[4] + 6.02).abs() < 0.1, "{read:?}");
        assert!(read[0] < -40.0 && read[7] < -40.0, "{read:?}");
    }
}

/// The loudest fifth of a second does not depend on the silence around it.
#[test]
fn the_loudest_part_counts() {
    let rate = 48_000.0;
    let sine = |i: usize| (0.5 * (TAU * 1000.0 * i as f64 / rate).sin()) as f32;
    let long: Vec<f32> = (0..96_000).map(sine).collect();
    let short: Vec<f32> = (0..96_000).map(|i| if i < 14_400 { sine(i) } else { 0.0 }).collect();
    assert!((loudest(&long, rate) - loudest(&short, rate)).abs() < 0.1);
    assert!((loudest(&long, rate) - loudness(&long, rate)).abs() < 0.1);
    assert_eq!(loudest(&[], rate), SILENCE_DB);
}
