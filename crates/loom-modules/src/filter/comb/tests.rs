use super::*;
use crate::filter::test_support::{CONFIG, RATE, amplitude_at, params_with, process, sine, spoken, with_params};

/// A Comb Filter with `params` set over the defaults.
fn comb(params: &[(usize, f32)]) -> Comb {
    with_params(Comb::new(&CONFIG), params)
}

/// The gain in dB of a sine at `hz` through a comb with `params`.
fn gain_db(params: &[(usize, f32)], hz: f64) -> f64 {
    let mut module = comb(params);
    let input = sine(hz, 0.25, 1.0);
    let out = process(&mut module, &[&input, &vec![0.0; input.len()]], 1, 512);
    20.0 * (amplitude_at(&out[0], hz) / 0.25).log10()
}

/// Peaks at 220 Hz and Feedback 90%: 0 dB on the harmonics, and the
/// formula's dip between them (rules 15 and 16).
#[test]
fn peaks_boost_the_harmonics_at_zero_db() {
    for hz in [220.0, 440.0, 660.0] {
        let db = gain_db(&[], hz);
        assert!(db.abs() < 0.1, "{hz} Hz: {db}");
    }
    let between = gain_db(&[], 330.0);
    let wanted = f64::from(loom_dsp::filter::comb::magnitude_db(
        Form::Peaks,
        220.0,
        0.9,
        0.0,
        330.0,
        RATE,
    ));
    assert!((between - wanted).abs() < 0.1, "{between} against {wanted}");
}

/// Notches at Depth 100% silence the odd harmonics of 110 Hz and pass the
/// harmonics of 220 Hz.
#[test]
fn notches_cut_between_the_harmonics() {
    let notches = [(Comb::FORM, 1.0)];
    assert!(gain_db(&notches, 330.0) < -60.0);
    assert!(gain_db(&notches, 440.0).abs() < 0.1);
}

/// The frequency input adds pitch: +0.1 tunes a 110 Hz comb to 220 Hz.
#[test]
fn the_frequency_input_adds_an_octave_per_tenth() {
    let mut module = comb(&[(Comb::FREQUENCY, 110.0), (Comb::FORM, 1.0)]);
    let input = sine(330.0, 0.25, 1.0);
    let out = process(&mut module, &[&input, &vec![0.1; input.len()]], 1, 512);
    let db = 20.0 * (amplitude_at(&out[0], 330.0) / 0.25).log10();
    assert!(db < -60.0, "{db}");
}

/// The frequency stops at a third of the sample rate: a jack that asks for
/// far more tunes Notches to 16 kHz at 48 kHz, so 8 kHz, the lowest notch,
/// is silenced (rule 17).
#[test]
fn the_frequency_stops_at_a_third_of_the_sample_rate() {
    let mut module = comb(&[(Comb::FORM, 1.0), (Comb::FREQUENCY, 5_000.0)]);
    let input = sine(8_000.0, 0.25, 0.5);
    let out = process(&mut module, &[&input, &vec![0.5; input.len()]], 1, 512);
    let db = 20.0 * (amplitude_at(&out[0], 8_000.0) / 0.25).log10();
    assert!(db < -60.0, "{db}");
}

/// The same output at block sizes 1, 77, and 512, with a form change and a
/// moving frequency jack.
#[test]
fn block_size_does_not_change_the_output() {
    let input = sine(300.0, 0.5, 0.2);
    let sweep: Vec<f32> = (0..input.len()).map(|n| 0.1 * (n as f32 * 0.001).sin()).collect();
    let render = |block: usize| {
        let mut module = comb(&[(Comb::DAMPING, 0.4)]);
        let first = process(&mut module, &[&input[..4_800], &sweep[..4_800]], 1, block);
        module.set_param(Comb::FORM, 1.0);
        let second = process(&mut module, &[&input[4_800..], &sweep[4_800..]], 1, block);
        [first[0].clone(), second[0].clone()].concat()
    };
    let reference = render(512);
    for block in [1, 77] {
        assert_eq!(render(block), reference, "block {block}");
    }
}

/// Silence in gives exact zeros, in both forms, and an impulse rings down to
/// exact zeros even at Feedback 100%.
#[test]
fn silence_and_decay_give_exact_zeros() {
    for form in [0.0, 1.0] {
        let mut module = comb(&[(Comb::FORM, form)]);
        let zeros = vec![0.0; 1_000];
        let out = process(&mut module, &[&zeros, &zeros], 1, 100);
        assert!(out[0].iter().all(|&y| y == 0.0));
    }
    let mut module = comb(&[(Comb::FEEDBACK, 1.0), (Comb::FREQUENCY, 2_000.0)]);
    let mut impulse = vec![0.0; RATE as usize * 30];
    impulse[0] = 1.0;
    let out = process(&mut module, &[&impulse, &vec![0.0; impulse.len()]], 1, 512);
    assert_eq!(*out[0].last().unwrap(), 0.0);
}

/// A copy takes the whole state, the lines included, with no new buffers.
#[test]
fn copy_state_takes_the_lines() {
    let input = sine(300.0, 0.5, 0.05);
    let mut first = comb(&[]);
    process(&mut first, &[&input, &vec![0.0; input.len()]], 1, 64);
    let mut second = comb(&[]);
    assert!(second.copy_state_from(&first));
    let tail = sine(300.0, 0.5, 0.01);
    let a = process(&mut first, &[&tail, &vec![0.0; tail.len()]], 1, 64);
    let b = process(&mut second, &[&tail, &vec![0.0; tail.len()]], 1, 64);
    assert_eq!(a, b);
}

/// The spoken lines (rule 20).
#[test]
fn the_spoken_line_matches_the_spec() {
    // Feedback's percent is the descriptor's own value text: "90%" once
    // `.percent()` reads the value times 100 (naming rule 1, Audit PR B).
    let feedback = COMB.params[Comb::FEEDBACK].value_text(0.9);
    assert_eq!(
        spoken(spoken_line, &params_with(COMB.params, &[])),
        format!("Comb Filter, peaks at 220 Hz. Feedback {feedback}.")
    );
    assert_eq!(
        spoken(
            spoken_line,
            &params_with(COMB.params, &[(Comb::FORM, 1.0), (Comb::DAMPING, 0.4)])
        ),
        "Comb Filter, notches at 220 Hz. Depth 100%, damping 40%."
    );
}
