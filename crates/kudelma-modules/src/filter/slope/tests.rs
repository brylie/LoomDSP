use super::*;
use crate::filter::test_support::{CONFIG, RATE, amplitude_at, params_with, process, rms, sine, spoken, with_params};
use kudelma_dsp::filter::butterworth::magnitude_db;

/// A Slope Filter with `params` set over the defaults.
fn slope(params: &[(usize, f32)]) -> Slope {
    with_params(Slope::new(&CONFIG), params)
}

/// For each response and slope, a sine through the module measures as the
/// Butterworth formula at the cutoff and two octaves away.
#[test]
fn every_setting_measures_as_its_butterworth() {
    for response in 0..2 {
        for (slope_choice, &order) in ORDERS.iter().enumerate() {
            for hz in [250.0, 1_000.0, 4_000.0] {
                let mut module = slope(&[(Slope::RESPONSE, response as f32), (Slope::SLOPE, slope_choice as f32)]);
                let input = sine(hz, 0.5, 0.3);
                let out = process(
                    &mut module,
                    &[&input, &vec![0.0; input.len()], &vec![0.0; input.len()]],
                    1,
                    512,
                );
                let measured = 20.0 * (amplitude_at(&out[0], hz) / 0.5).log10();
                let wanted = magnitude_db(response_of(response as f32), order, 1_000.0, hz as f32, RATE);
                if wanted > -80.0 {
                    assert!(
                        (measured - f64::from(wanted)).abs() < 0.05,
                        "response {response}, order {order}, {hz} Hz: {measured} against {wanted}"
                    );
                }
            }
        }
    }
}

/// The cutoff input adds pitch: +0.1 moves a 500 Hz cutoff to 1 kHz, where
/// the low-pass is 3 dB down.
#[test]
fn the_cutoff_input_adds_an_octave_per_tenth() {
    let mut module = slope(&[(Slope::CUTOFF, 500.0)]);
    let input = sine(1_000.0, 0.5, 0.3);
    let out = process(
        &mut module,
        &[&input, &vec![0.1; input.len()], &vec![0.0; input.len()]],
        1,
        512,
    );
    let db = 20.0 * (amplitude_at(&out[0], 1_000.0) / 0.5).log10();
    assert!((db + 3.01).abs() < 0.05, "{db}");
}

/// The output is the same at block sizes 1, 77, and 512, with a slope change
/// and a cutoff jack moving at audio rate.
#[test]
fn block_size_does_not_change_the_output() {
    let input = sine(440.0, 0.5, 0.2);
    let sweep: Vec<f32> = (0..input.len()).map(|n| 0.2 * (n as f32 * 0.001).sin()).collect();
    let render = |block: usize| {
        let mut module = slope(&[]);
        let first = process(
            &mut module,
            &[&input[..4_800], &sweep[..4_800], &vec![0.0; 4_800]],
            1,
            block,
        );
        module.set_param(Slope::SLOPE, 5.0);
        let second = process(
            &mut module,
            &[&input[4_800..], &sweep[4_800..], &vec![0.0; 4_800]],
            1,
            block,
        );
        [first[0].clone(), second[0].clone()].concat()
    };
    let reference = render(512);
    for block in [1, 77] {
        assert_eq!(render(block), reference, "block {block}");
    }
}

/// A change of slope crossfades: no step between frames is larger than the
/// steady signal's own largest step plus a small margin (rule 7).
#[test]
fn a_change_of_slope_crossfades() {
    let input = sine(300.0, 0.5, 0.2);
    let zeros = vec![0.0; input.len()];
    let mut module = slope(&[]);
    let before = process(
        &mut module,
        &[&input[..4_800], &zeros[..4_800], &vec![0.0; 4_800]],
        1,
        64,
    );
    module.set_param(Slope::SLOPE, 0.0);
    module.set_param(Slope::RESPONSE, 1.0);
    let after = process(
        &mut module,
        &[&input[4_800..], &zeros[4_800..], &vec![0.0; 4_800]],
        1,
        64,
    );
    let joined = [before[0].clone(), after[0].clone()].concat();
    let largest = |s: &[f32]| s.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0_f32, f32::max);
    let steady = largest(&joined[2_000..4_800]);
    let around = largest(&joined[4_790..5_400]);
    assert!(around < steady * 1.5 + 0.01, "step {around} against {steady}");
}

/// Silence in gives exact zeros, for every response and slope.
#[test]
fn silence_gives_exact_zeros() {
    for response in 0..3 {
        for slope_choice in 0..ORDERS.len() {
            let mut module = slope(&[(Slope::RESPONSE, response as f32), (Slope::SLOPE, slope_choice as f32)]);
            let zeros = vec![0.0; 1_000];
            let out = process(&mut module, &[&zeros, &zeros, &zeros], 1, 100);
            assert!(out[0].iter().all(|&y| y == 0.0));
        }
    }
}

/// The all-pass passes a sine at its own level.
#[test]
fn the_all_pass_keeps_the_level() {
    let mut module = slope(&[(Slope::RESPONSE, 2.0), (Slope::SLOPE, 5.0)]);
    let input = sine(700.0, 0.5, 0.3);
    let out = process(
        &mut module,
        &[&input, &vec![0.0; input.len()], &vec![0.0; input.len()]],
        1,
        512,
    );
    let ratio = rms(&out[0][4_800..]) / rms(&input[4_800..]);
    assert!((ratio - 1.0).abs() < 1e-3, "{ratio}");
}

/// The spoken line is the spec's sentence, and the all-pass names the phase it
/// turns and no slope (rule 14).
#[test]
fn the_spoken_line_matches_the_spec() {
    assert_eq!(
        spoken(spoken_line, &params_with(SLOPE.params, &[])),
        "Slope Filter, low-pass, 24 dB per octave. Cutoff 1000 Hz."
    );
    assert_eq!(
        spoken(
            spoken_line,
            &params_with(SLOPE.params, &[(Slope::RESPONSE, 2.0), (Slope::SLOPE, 0.0)])
        ),
        "Slope Filter, all-pass. Level unchanged, phase turned 90 degrees at the cutoff. Cutoff 1000 Hz."
    );
}
