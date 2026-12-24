//! Signals with known spectra and times. No reference library is needed.

use super::*;
use std::f64::consts::TAU;

/// A sine wave at an exact frequency. Time is in seconds.
fn tone(hz: f64, seconds: f64) -> f64 {
    (TAU * hz * seconds).sin()
}

/// Sample a test signal at the review rate.
fn sound(ms: usize, mut at: impl FnMut(f64) -> f64) -> Vec<f64> {
    (0..ms * MS).map(|i| at(i as f64 / RATE as f64)).collect()
}

/// Look up the fixed interval starting at the given millisecond.
fn row(e: &Envelope, ms: usize) -> &Window {
    e.windows
        .iter()
        .find(|w| w.part == Part::Fixed && w.from_ms == ms)
        .unwrap()
}

/// Power calibration includes both halves of a real spectrum as well as
/// the energy of the window. Two bands at a 2:1 amplitude ratio differ by
/// just over 6 dB, whatever the length of the window or the playback gain.
#[test]
fn levels_keep_the_energy_and_share_one_reference() {
    let spectra = Spectra::new();
    let x = sound(1000, |t| tone(1800., t) + 0.5 * tone(3600., t));
    let e = measure(&spectra, &x, 48000.).unwrap();
    let quiet: Vec<_> = x.iter().map(|x| x * 0.125).collect();
    assert_eq!(e, measure(&spectra, &quiet, 48000.).unwrap());
    assert_eq!(e, measure(&spectra, &x, 48000.).unwrap());
    for w in e.windows.iter().filter(|w| w.part == Part::Fixed) {
        let low = w.readings[5].as_ref().unwrap();
        let high = w.readings[6].as_ref().unwrap();
        assert!((low.level_db - db(0.8)).abs() < 0.03, "{low:?}");
        assert!((high.level_db - db(0.2)).abs() < 0.03, "{high:?}");
        assert!((low.peak_hz.unwrap() - 1800.).abs() <= 0.5);
    }
    assert!(e.windows.iter().all(|w| w.part != Part::Tail));
    assert_eq!(e.bands[5].fall_10_ms, None);
}

/// At two pitches the same mixed note has the same relative levels.
/// The extra bands never enter the shared estimate of the note's parts.
#[test]
fn groups_follow_the_pitch_without_double_counting_the_sound() {
    let spectra = Spectra::new();
    for hz in [100., 800.] {
        let x = sound(1000, |t| (tone(hz, t) + 0.5 * tone(2. * hz, t)) * (-6. * t).exp());
        let e = with_pitch(&spectra, &x, 48000., Some(hz)).unwrap();
        let fixed = measure(&spectra, &x, 48000.).unwrap();
        assert_eq!(&e.bands[..BANDS], fixed.bands.as_slice());
        assert_eq!(e.windows.len(), fixed.windows.len());
        for (window, mut more) in fixed.windows.iter().zip(e.windows.clone()) {
            more.readings.truncate(BANDS);
            assert_eq!(window, &more);
        }
        let first = &e.bands[BANDS];
        assert_eq!((first.low_hz, first.high_hz), (0.5 * hz, 1.5 * hz));
        assert_eq!(first.width_ms, if hz == 100. { 80. } else { 10. });
        assert!(first.fall_20_ms.is_some());
        let values = &row(&e, 150).readings;
        let level = |n: usize| values[BANDS + n].as_ref().unwrap().level_db;
        assert!((level(0) - level(1) - db(4.)).abs() < 0.03);
        assert!(e.bands.last().unwrap().high_hz <= 20_000.);
        assert_eq!(fixed, with_pitch(&spectra, &x, 48000., Some(f64::NAN)).unwrap());
    }
}

/// Equal whole-note RMS hides a difference between one line and many
/// neighbouring frequencies. Use deterministic white noise for the latter.
#[test]
fn a_ringing_tone_stands_out_in_its_band() {
    let spectra = Spectra::new();
    let mut state = 0x1234_5678u32;
    let noise = sound(100, |_| {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        (f64::from(state) / f64::from(u32::MAX) - 0.5) * 6.0_f64.sqrt()
    });
    let height = |x: &[f64]| {
        let e = measure(&spectra, x, 48000.).unwrap();
        row(&e, 35).readings[5].as_ref().unwrap().above_median_db.unwrap()
    };
    assert!(height(&noise) < 20.);
    assert!(height(&sound(100, |t| tone(1740., t))) > 60.);
}

/// The first 80 ms include only the lower tone. Once the second arrives
/// it takes a fifth of the new total even as both tones become quieter.
#[test]
fn each_window_has_its_own_power_shares() {
    let x = sound(600, |t| {
        let upper = if t < 0.1 { 0. } else { 0.5 * tone(3600., t) };
        (tone(1800., t) + upper) * if t < 0.31 { 1. } else { 0.01 }
    });
    let e = measure(&Spectra::new(), &x, 48000.).unwrap();
    assert!((row(&e, 35).readings[5].as_ref().unwrap().share_percent - 100.).abs() < 0.01);
    for (time, fall) in [(150, 0.), (310, 40.)] {
        let high = row(&e, time).readings[6].as_ref().unwrap();
        assert!((high.share_percent - 20.).abs() < 0.01);
        assert!((high.level_db + fall - db(0.25)).abs() < 0.01);
    }
}

/// Two equal, separated tones occupy twice as much of the same band.
/// A band too narrow to show a peak cannot support a spread either.
#[test]
fn spread_counts_the_power_over_all_bins() {
    let spectra = Spectra::new();
    let spread = |gain| {
        let x = sound(400, |t| tone(1520., t) + gain * tone(2220., t) + tone(200., t));
        let e = measure(&spectra, &x, 48000.).unwrap();
        assert!(row(&e, 12).readings[2].as_ref().unwrap().spread_percent.is_none());
        row(&e, 35).readings[5].as_ref().unwrap().spread_percent.unwrap()
    };
    let single = spread(0.);
    assert!(single > 0.);
    assert!((spread(1.) / single - 2.).abs() < 0.02);
}

/// A high partial that enters late has a different peak and fall from
/// the steady lower tone. The amplitude drops 20 dB in 200 ms.
#[test]
fn a_delayed_partial_has_its_own_decay() {
    let x = sound(650, |t| {
        let u = (t - 0.1).max(0.);
        tone(410., t) + (u * 100.).min(1.) * 10_f64.powf(-5. * (u - 0.01).max(0.)) * tone(3520., t)
    });
    let e = measure(&Spectra::new(), &x, 48000.).unwrap();
    let high = &e.bands[6];
    assert!((high.peak_ms.unwrap() - 110.).abs() <= 5., "{high:?}");
    assert!((high.fall_10_ms.unwrap() - 100.).abs() <= 5.);
    assert!((high.fall_20_ms.unwrap() - 200.).abs() <= 5.);
    assert!(row(&e, 35).readings[6].is_none());
    assert!(e.bands[3].fall_10_ms.is_none());
}

/// A slow rise and a second stroke test both ends of the body. The
/// gap between strikes must not be labelled as the final tail.
#[test]
fn landmarks_follow_the_sound_and_keep_the_actual_time() {
    let spectra = Spectra::new();
    let build = |rise: f64, again: bool| {
        let x = sound(960, |t| {
            let at = if again && t >= 0.5 { t - 0.5 } else { t };
            tone(1200., t) * (at / rise).min(1.) * 10_f64.powf(-5. * (at - rise).max(0.))
        });
        measure(&spectra, &x, 48000.).unwrap()
    };
    let early = build(0.02, false);
    let late = build(0.12, true);
    let start = |e: &Envelope, part| e.windows.iter().find(|w| w.part == part).unwrap().from_ms;
    assert!(start(&early, Part::Body) < 40);
    assert!((95..=130).contains(&start(&late, Part::Body)));
    assert!((190..=215).contains(&start(&early, Part::Tail)));
    assert!((790..=815).contains(&start(&late, Part::Tail)));
    assert_eq!(row(&late, 35).to_ms, 85);
}

/// A quiet input, a click, a low sample rate or too little time should
/// leave holes in the table rather than invent a body or a high tone.
#[test]
fn unsupported_measurements_are_missing() {
    let spectra = Spectra::new();
    assert!(measure(&spectra, &[], 48000.).is_none());
    assert!(measure(&spectra, &[0.; 80 * MS], 48000.).is_none());
    assert!(measure(&spectra, &[0.1; 79 * MS], 48000.).is_none());
    let x = sound(84, |t| tone(50., t) + tone(6000., t));
    let e = measure(&spectra, &x, 8000.).unwrap();
    assert_eq!(e.windows.iter().filter(|w| w.part == Part::Fixed).count(), 2);
    assert!(row(&e, 0).readings[0].is_none());
    assert!(e.windows.iter().all(|w| w.readings[7].is_none()));
    assert!(e.bands[7].peak_ms.is_none());
    let click = sound(350, |t| if t < 0.004 { tone(1400., t) } else { 0. });
    let short = measure(&spectra, &click, 48000.).unwrap();
    assert!(short.windows.iter().all(|w| w.part == Part::Fixed));
    assert!(row(&short, 150).readings.iter().all(Option::is_none));
}

/// The last nonzero frame of a cut note can straddle the cut and appear
/// to be a quiet tail. Test cuts within the step as well as on it.
#[test]
fn a_cut_to_silence_leaves_no_tail() {
    let spectra = Spectra::new();
    for stop in [0.26, 0.262, 0.2645] {
        let x = sound(500, |t| if t < stop { tone(980., t) } else { 0. });
        let e = measure(&spectra, &x, 48000.).unwrap();
        assert!(e.windows.iter().any(|w| w.part == Part::Body));
        assert!(e.windows.iter().all(|w| w.part != Part::Tail));
    }
}

/// A bad rate or a non-finite sample after the reference cannot support
/// an estimate. Samples outside the measurement play no part.
#[test]
fn invalid_input_gives_no_estimate() {
    let spectra = Spectra::new();
    let mut x = sound(120, |t| tone(700., t));
    for rate in [-1., 0., f64::NAN, f64::INFINITY] {
        assert!(measure(&spectra, &x, rate).is_none());
    }
    x[90 * MS] = f64::NAN;
    assert!(measure(&spectra, &x, 48000.).is_none());
}
