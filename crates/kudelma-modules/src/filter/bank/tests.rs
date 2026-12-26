use super::*;
use crate::filter::test_support::{CONFIG, RATE, amplitude_at, params_with, process, sine, spoken, with_params};
use kudelma_core::scale::{Scale, ScaleSet, Tuning};
use kudelma_core::{ResponseContext, ScaleTables};

/// C major's classes in a 12-note tuning.
const MAJOR: [usize; 7] = [0, 2, 4, 5, 7, 9, 11];
/// C minor's classes in a 12-note tuning.
const MINOR: [usize; 7] = [0, 2, 3, 5, 7, 8, 10];

/// A Filter Bank with `params` set over the defaults.
fn bank(params: &[(usize, f32)]) -> Bank {
    with_params(Bank::new(&CONFIG), params)
}

/// Twelve-tone equal tables with C major, then C minor.
fn tables() -> ScaleTables {
    ScaleTables {
        tuning: Tuning::EQUAL_12,
        scales: ScaleSet::new(&[Scale::from_classes(0, &MAJOR), Scale::from_classes(0, &MINOR)]).unwrap(),
    }
}

/// Runs `input` through `module` in one call, following scale `active` of
/// [`tables`] on every frame.
fn run_scaled(module: &mut Bank, input: &[f32], active: &[f32]) -> Vec<f32> {
    let tables = tables();
    let mut out = vec![0.0; input.len()];
    let silent = vec![0.0; input.len()];
    let ctx = ProcessContext::new(RATE, input.len(), &[]).with_scale(&tables, active);
    kudelma_core::testing::run_with_context(module, &ctx, &[input, &silent], &[true, true], &mut [&mut out]);
    out
}

/// The gain in dB of a sine at `hz` through a bank with `params`, after
/// settling.
fn gain_db(params: &[(usize, f32)], hz: f64) -> f64 {
    let input = sine(hz, 0.25, 4.0);
    let out = process(&mut bank(params), &[&input, &vec![0.0; input.len()]], 1, 512);
    20.0 * (amplitude_at(&out[0], hz) / 0.25).log10()
}

/// Three narrow bands from 440 Hz in `tuning`.
fn narrow(tuning: usize) -> Vec<(usize, f32)> {
    vec![
        (Bank::TUNING, tuning as f32),
        (Bank::FREQUENCY, 440.0),
        (Bank::BANDS, 3.0),
        (Bank::RESONANCE, 1.0),
    ]
}

/// Checks a narrow bank peaks at each of `wanted`: the bank's level,
/// `1 / sqrt(3)`, there, and at least 10 dB less 1% to either side.
fn peaks_at(params: &[(usize, f32)], wanted: &[f64]) {
    let level = -10.0 * 3f64.log10();
    for &hz in wanted {
        let db = gain_db(params, hz);
        assert!((db - level).abs() < 0.3, "{hz} Hz: {db} dB");
        for off in [hz * 0.99, hz * 1.01] {
            let side = gain_db(params, off);
            assert!(side < db - 10.0, "{off} Hz beside {hz}: {side} dB");
        }
    }
}

/// Rule 35, Spaced: band `i` is at `f × 2^(i × spacing)`, and the level is
/// `1 / sqrt(bands)` (rule 36).
#[test]
fn spaced_bands_peak_where_the_rule_says() {
    peaks_at(&narrow(SPACED), &[440.0, 440.0 * 2f64.sqrt(), 880.0]);
}

/// Rule 35, Harmonic: band `i` is at `f × (i + 1)`.
#[test]
fn harmonic_bands_peak_on_the_harmonics() {
    peaks_at(&narrow(HARMONIC), &[440.0, 880.0, 1_320.0]);
}

/// The twelve-tone equal frequency of `class` in the octave of A 440.
fn equal(semitones_from_a: f64) -> f64 {
    440.0 * 2f64.powf(semitones_from_a / 12.0)
}

/// Rule 35, Scale: from 450 Hz in C major, step 0 is A, the note at or
/// below, then B and C; when the patch scale changes to C minor, the bank
/// follows at once, from G#.
#[test]
fn scale_bands_follow_the_patch_scale() {
    let mut params = narrow(SCALE);
    params[1].1 = 450.0;
    let measure = |hz: f64, minor: bool| {
        let input = sine(hz, 0.25, 4.0);
        let active = vec![if minor { 0.5 } else { 0.0 }; input.len()];
        let out = run_scaled(&mut bank(&params), &input, &active);
        20.0 * (amplitude_at(&out, hz) / 0.25).log10()
    };
    let level = -10.0 * 3f64.log10();
    for hz in [equal(0.0), equal(2.0), equal(3.0)] {
        assert!((measure(hz, false) - level).abs() < 0.3, "major {hz}");
    }
    for hz in [equal(-1.0), equal(1.0), equal(3.0)] {
        assert!((measure(hz, true) - level).abs() < 0.3, "minor {hz}");
    }
    assert!(measure(equal(0.0), true) < level - 10.0);
}

/// Rule 35: the band frequencies follow a change of scale on the frame it
/// comes.
#[test]
fn a_scale_change_moves_the_bands_on_its_frame() {
    let mut module = bank(&narrow(SCALE));
    let input = vec![0.0; 32];
    run_scaled(&mut module, &input, &[0.0; 32]);
    let major = module.hz[SCALE];
    let mut active = [0.0; 32];
    active[31] = 0.5;
    run_scaled(&mut module, &input, &active);
    // From 440 Hz: A, B, C in major; G#, A#, C in minor.
    assert!((f64::from(major[1]) - equal(2.0)).abs() < 0.01);
    assert!(
        (f64::from(module.hz[SCALE][0]) - equal(-1.0)).abs() < 0.01,
        "{:?}",
        module.hz[SCALE]
    );
}

/// Rule 37: a band above `0.45 f_s` is silent, not piled on the top.
#[test]
fn bands_above_the_top_are_silent() {
    // Harmonic from 5 kHz: bands 5 and up are above 21.6 kHz.
    let mut hz = [0.0; MOST];
    band_hz(HARMONIC, pitch::from_hz(5_000.0), 0.5, None, &mut hz);
    assert!(hz[4] > HIGHEST_SHARE * RATE);
    // Sixteen bands sound as the four below the top, at their own level.
    let input = sine(7_000.0, 0.25, 0.5);
    let quiet = vec![0.0; input.len()];
    let render = |count: f32| {
        let params = [(Bank::TUNING, 1.0), (Bank::FREQUENCY, 5_000.0), (Bank::BANDS, count)];
        process(&mut bank(&params), &[&input, &quiet], 1, 512).remove(0)
    };
    let (all, four) = (render(16.0), render(4.0));
    for (a, b) in all.iter().zip(&four) {
        assert!((a * 4.0 - b * 2.0).abs() < 1e-5, "{a} against {b}");
    }
}

/// Rule 6: silence in gives exact silence out after a ring.
#[test]
fn a_click_rings_down_to_exact_zeros() {
    let mut module = bank(&[(Bank::RESONANCE, 0.5)]);
    let mut input = vec![0.0; 10 * RATE as usize];
    input[0] = 1.0;
    let out = process(&mut module, &[&input, &vec![0.0; input.len()]], 1, 512);
    assert!(out[0][..100].iter().any(|&y| y != 0.0));
    assert!(out[0][out[0].len() - 1_000..].iter().all(|&y| y == 0.0));
}

/// Rule 39: a change of count fades over 10 ms rather than stepping.
#[test]
fn a_count_change_fades() {
    let input = sine(110.0 * 2f64.powf(3.5), 0.5, 1.0);
    let mut module = bank(&[(Bank::BANDS, 8.0)]);
    let quiet = vec![0.0; input.len()];
    let first = process(&mut module, &[&input[..24_000], &quiet[..24_000]], 1, 512);
    module.set_param(Bank::BANDS, 1.0);
    let second = process(&mut module, &[&input[24_000..], &quiet[24_000..]], 1, 512);
    let joined = [first[0].clone(), second[0].clone()].concat();
    let largest_step = joined[23_000..25_000]
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0, f32::max);
    let typical = joined[22_000..23_000]
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0, f32::max);
    assert!(largest_step < 1.5 * typical, "{largest_step} against {typical}");
}

/// Acceptance: a change of tuning crossfades rather than stepping. The
/// sine at 220 Hz is a band in both Spaced and Harmonic from 110 Hz.
#[test]
fn a_tuning_change_crossfades() {
    let input = sine(220.0, 0.5, 1.0);
    let mut module = bank(&[]);
    let quiet = vec![0.0; input.len()];
    let first = process(&mut module, &[&input[..24_000], &quiet[..24_000]], 1, 512);
    module.set_param(Bank::TUNING, 1.0);
    let second = process(&mut module, &[&input[24_000..], &quiet[24_000..]], 1, 512);
    let joined = [first[0].clone(), second[0].clone()].concat();
    let largest_step = joined[23_000..25_000]
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0, f32::max);
    let typical = joined[22_000..23_000]
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0, f32::max);
    assert!(largest_step < 1.5 * typical, "{largest_step} against {typical}");
}

/// The same output at block sizes 1, 77, and 512, with a tuning change.
#[test]
fn block_size_does_not_change_the_output() {
    let input = sine(300.0, 0.5, 0.2);
    let sweep: Vec<f32> = (0..input.len()).map(|n| 0.05 * (n as f32 * 0.001).sin()).collect();
    let render = |block: usize| {
        let mut module = bank(&[]);
        let first = process(&mut module, &[&input[..4_800], &sweep[..4_800]], 1, block);
        module.set_param(Bank::TUNING, 1.0);
        let second = process(&mut module, &[&input[4_800..], &sweep[4_800..]], 1, block);
        [first[0].clone(), second[0].clone()].concat()
    };
    let one = render(1);
    assert_eq!(one, render(77));
    assert_eq!(one, render(512));
}

/// The spoken line (rule 40).
#[test]
fn the_spoken_line() {
    let params = params_with(BANK.params, &[]);
    assert_eq!(
        spoken(spoken_line, &params),
        "Filter Bank. 8 bands, spaced half an octave from 110 Hz. Resonance 30%."
    );
    let harmonic = params_with(BANK.params, &[(Bank::TUNING, 1.0), (Bank::BANDS, 1.0)]);
    assert_eq!(
        spoken(spoken_line, &harmonic),
        "Filter Bank. 1 band, on the harmonics of 110 Hz. Resonance 30%."
    );
}

/// Rule 40: the face's curve is the sound, in every tuning: at a band, between
/// two bands, below the first, and where the top bands are silent.
#[test]
fn the_sound_matches_the_face() {
    let top = HIGHEST_SHARE * RATE;
    for (tuning, base) in [(SPACED, 220.0), (HARMONIC, 220.0), (HARMONIC, 3_000.0)] {
        let set = [
            (Bank::TUNING, tuning as f32),
            (Bank::FREQUENCY, base),
            (Bank::RESONANCE, 0.4),
        ];
        let params = params_with(BANK.params, &set);
        let face = face::Settled::new(&params, &RATE.into());
        assert!(face.hz.iter().all(|&hz| hz < top));
        if base > 1_000.0 {
            assert!(face.hz.len() < 8, "the top bands are silent: {:?}", face.hz);
        }
        for hz in [base * 0.7, base, face.hz[1], (face.hz[1] * face.hz[2]).sqrt()] {
            let drawn = f64::from(face.levels(&[hz], RATE)[0]);
            let heard = gain_db(&set, f64::from(hz));
            assert!(
                (drawn - heard).abs() < 0.3,
                "tuning {tuning}, {hz} Hz: drawn {drawn}, heard {heard}"
            );
        }
    }
}

/// Rule 40: in Scale the face follows the scale it is given: from 450 Hz it
/// starts at A in C major, and at G# in C minor.
#[test]
fn the_face_follows_the_scale() {
    let tables = tables();
    let set = [(Bank::TUNING, SCALE as f32), (Bank::FREQUENCY, 450.0)];
    let params = params_with(BANK.params, &set);
    let first = |scale| {
        let context = ResponseContext {
            sample_rate: RATE,
            scale: tables.view(scale),
        };
        face::Settled::new(&params, &context).hz[0]
    };
    assert!((f64::from(first(0)) - 440.0).abs() < 0.1, "{}", first(0));
    assert!((f64::from(first(1)) - equal(-1.0)).abs() < 0.1, "{}", first(1));
}

/// The display value is the frequency in use, with the input's pitch in it.
#[test]
fn the_frequency_in_use_is_published() {
    let mut module = bank(&[(Bank::FREQUENCY, 440.0)]);
    process(&mut module, &[&[0.0; 64], &[0.1; 64]], 1, 64);
    let mut values = [0.0];
    module.displays(&mut values);
    assert!((values[0] - 880.0).abs() < 0.5, "{}", values[0]);
}

/// Rule 40: the Spacing handle stands on the highest band the face shows, in
/// Spaced with two or more in sight, and on the band a drag holds wherever
/// that went.
#[test]
fn the_spacing_handle_stands_on_the_highest_band_in_sight() {
    let stands = |set: &[(usize, f32)], held| {
        let stand = face::FACE.stand().expect("the Spacing handle");
        (stand.at)(&params_with(BANK.params, set), &RATE.into(), held)
    };
    let near = |got: Option<(usize, f32)>, band: usize, hz: f32| {
        let (at, place) = got.expect("a handle");
        assert_eq!(at, band);
        assert!((place / hz - 1.0).abs() < 1e-3, "{place} Hz, not {hz}");
    };
    near(stands(&[], None), 7, 110.0 * 3.5f32.exp2());
    // Bands past 20 kHz are out of sight: 2,000 Hz and an octave each.
    let high = [(Bank::FREQUENCY, 2_000.0), (Bank::SPACING, 1.0)];
    near(stands(&high, None), 3, 16_000.0);
    near(stands(&high, Some(5)), 5, 64_000.0);
    assert_eq!(stands(&[(Bank::BANDS, 1.0)], None), None, "one band has no distance");
    assert_eq!(stands(&[(Bank::TUNING, HARMONIC as f32)], None), None);
    assert_eq!(stands(&[(Bank::TUNING, SCALE as f32)], Some(3)), None);
}
