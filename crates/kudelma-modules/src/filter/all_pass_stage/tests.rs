use super::*;
use crate::filter::test_support::{CONFIG, RATE, amplitude_at, params_with, process, sine, spoken, with_params};
use core::f64::consts::{PI, TAU};

/// An All-Pass Stage with `params` set over the defaults.
fn stage(params: &[(usize, f32)]) -> AllPassStage {
    with_params(AllPassStage::new(&CONFIG), params)
}

/// The phase of `out` against a sine at `hz` starting at phase 0, over its
/// last half, in -π to π.
fn phase_of(out: &[f32], hz: f64) -> f64 {
    let start = out.len() / 2;
    let (mut a, mut b) = (0.0, 0.0);
    for (n, &y) in out.iter().enumerate().skip(start) {
        let phase = TAU * hz * n as f64 / f64::from(RATE);
        a += f64::from(y) * phase.sin();
        b += f64::from(y) * phase.cos();
    }
    b.atan2(a)
}

/// Both orders are flat within 0.01 dB; at Frequency the phase is -90
/// degrees in First and -180 in Second, within 0.5 degree (filters.md
/// criterion).
#[test]
fn flat_with_a_quarter_or_half_turn_at_frequency() {
    for (order, wanted) in [(0.0, -PI / 2.0), (1.0, -PI)] {
        for hz in [200.0, 1_000.0, 5_000.0] {
            let mut module = stage(&[(AllPassStage::ORDER, order)]);
            let input = sine(hz, 0.5, 0.5);
            let out = process(&mut module, &[&input, &vec![0.0; input.len()]], 1, 512);
            let db = 20.0 * (amplitude_at(&out[0], hz) / 0.5).log10();
            assert!(db.abs() < 0.01, "order {order} at {hz}: {db} dB");
            if hz == 1_000.0 {
                let phase = phase_of(&out[0], hz);
                let off = (phase - wanted + PI).rem_euclid(TAU) - PI;
                assert!(off.abs() < 0.5_f64.to_radians(), "order {order}: phase {phase}");
            }
        }
    }
}

/// The frequency input adds pitch: +0.1 moves a 500 Hz stage to 1 kHz,
/// where First is at -90 degrees.
#[test]
fn the_frequency_input_adds_an_octave_per_tenth() {
    let mut module = stage(&[(AllPassStage::FREQUENCY, 500.0)]);
    let input = sine(1_000.0, 0.5, 0.5);
    let out = process(&mut module, &[&input, &vec![0.1; input.len()]], 1, 512);
    let phase = phase_of(&out[0], 1_000.0);
    assert!((phase + PI / 2.0).abs() < 0.5_f64.to_radians(), "{phase}");
}

/// The same output at block sizes 1, 77, and 512, with an order change and
/// a moving frequency jack.
#[test]
fn block_size_does_not_change_the_output() {
    let input = sine(440.0, 0.5, 0.2);
    let sweep: Vec<f32> = (0..input.len()).map(|n| 0.3 * (n as f32 * 0.002).sin()).collect();
    let render = |block: usize| {
        let mut module = stage(&[]);
        let first = process(&mut module, &[&input[..4_800], &sweep[..4_800]], 1, block);
        module.set_param(AllPassStage::ORDER, 1.0);
        let second = process(&mut module, &[&input[4_800..], &sweep[4_800..]], 1, block);
        [first[0].clone(), second[0].clone()].concat()
    };
    let reference = render(512);
    for block in [1, 77] {
        assert_eq!(render(block), reference, "block {block}");
    }
}

/// Silence in gives exact zeros.
#[test]
fn silence_gives_exact_zeros() {
    for order in [0.0, 1.0] {
        let mut module = stage(&[(AllPassStage::ORDER, order)]);
        let zeros = vec![0.0; 1_000];
        let out = process(&mut module, &[&zeros, &zeros], 1, 100);
        assert!(out[0].iter().all(|&y| y == 0.0));
    }
}

/// An impulse rings down to exact zeros in both orders, at a low and a
/// middle frequency: after 1 s of silence the last 1000 outputs are 0 and the
/// stage's state is a new one's (rule 6).
#[test]
fn an_impulse_rings_down_to_exact_zeros() {
    for order in [0.0, 1.0] {
        for frequency in [100.0, 1_000.0] {
            let mut module = stage(&[(AllPassStage::ORDER, order), (AllPassStage::FREQUENCY, frequency)]);
            let n = RATE as usize;
            let input: Vec<f32> = (0..n).map(|i| if i == 0 { 1.0 } else { 0.0 }).collect();
            let out = process(&mut module, &[&input, &vec![0.0; n]], 1, 512);
            assert!(
                out[0][n - 1_000..].iter().all(|&y| y == 0.0),
                "order {order}, {frequency} Hz"
            );
            let side = *module.fade.side(module.fade.member());
            assert_eq!(side, Side::new(order >= 0.5), "order {order}, {frequency} Hz");
        }
    }
}

/// The spoken lines (rule 28).
#[test]
fn the_spoken_line_matches_the_spec() {
    assert_eq!(
        spoken(spoken_line, &params_with(ALL_PASS_STAGE.params, &[])),
        "All-Pass Stage, first order. Frequency 1000 Hz."
    );
    assert_eq!(
        spoken(
            spoken_line,
            &params_with(ALL_PASS_STAGE.params, &[(AllPassStage::ORDER, 1.0)])
        ),
        "All-Pass Stage, second order. Frequency 1000 Hz, resonance 0.2."
    );
}

/// The face's phase is within 1 degree of the running stage's, in both
/// orders, at low, default, and high Resonance (rule 28).
#[test]
fn the_faces_phase_is_the_stages_own() {
    for (order, resonance) in [(0.0, 0.2), (1.0, 0.0), (1.0, 0.2), (1.0, 0.8)] {
        for frequency in [150.0, 1_000.0, 6_000.0] {
            let set = [
                (AllPassStage::ORDER, order),
                (AllPassStage::RESONANCE, resonance),
                (AllPassStage::FREQUENCY, frequency),
            ];
            for hz in [100.0, 900.0, 1_300.0, 9_000.0] {
                let mut module = stage(&set);
                let input = sine(hz, 0.5, 0.5);
                let out = process(&mut module, &[&input, &vec![0.0; input.len()]], 1, 512);
                let params = params_with(ALL_PASS_STAGE.params, &set);
                let drawn = f64::from(phase_cycles(&params, 0, hz as f32, RATE)) * TAU;
                // Measured phases wrap, so only the part of a cycle counts.
                let apart = (drawn - phase_of(&out[0], hz)).rem_euclid(TAU);
                let degrees = apart.min(TAU - apart).to_degrees();
                assert!(degrees < 1.0, "{set:?} at {hz} Hz: {degrees} degrees apart");
            }
        }
    }
}

/// The face's phase falls from 0 at the lowest frequencies, half a cycle in
/// First and a whole one in Second, and is half way at Frequency (rule 28).
#[test]
fn the_faces_phase_turns_half_or_a_whole_cycle() {
    for (order, whole) in [(0.0, -0.5), (1.0, -1.0)] {
        let set = [(AllPassStage::ORDER, order), (AllPassStage::FREQUENCY, 800.0)];
        let params = params_with(ALL_PASS_STAGE.params, &set);
        let at = |hz: f32| phase_cycles(&params, 0, hz, RATE);
        assert!(at(1.0).abs() < 2e-3, "{}", at(1.0));
        assert!((at(800.0) - whole * 0.5).abs() < 1e-3, "{}", at(800.0));
        assert!((at(RATE * 0.499) - whole).abs() < 1e-2, "{}", at(RATE * 0.499));
    }
}
