use super::*;
use test_support::{fires, outputs};

/// The first output of `descriptor` over `inputs`, with its parameters at
/// `params`.
fn process(descriptor: &'static ModuleDescriptor, params: &[(usize, f32)], inputs: &[&[f32]]) -> Vec<f32> {
    let cables: Vec<(usize, &[f32])> = inputs.iter().copied().enumerate().collect();
    outputs(descriptor, params, &cables).swap_remove(0)
}

/// The frames where the trigger fires on a shift of `offset` over a phase
/// that moves one cycle in 1000 frames.
fn fires_at(phase: &[f32], offset: f32) -> Vec<usize> {
    let out = outputs(
        &SHIFT,
        &[(PhaseShift::OFFSET, offset)],
        &[(PhaseShift::PHASE_IN, phase)],
    );
    fires(&out[kudelma_core::output_index!(SHIFT, "trigger")])
}

/// A shift by -0.3 fires when a rising phase passes 0.3
/// (spec, acceptance).
#[test]
fn a_shift_fires_at_its_point_on_a_rising_phase() {
    assert_eq!(fires_at(&test_support::ramp(1_000, 1), -0.3), [300]);
}

/// The same when the phase falls past 0.3 (spec, acceptance). Frame 700 lands
/// on 0.3, and frame 701 is the first below it.
#[test]
fn a_shift_fires_at_its_point_on_a_falling_phase() {
    let falling: Vec<f32> = (0..1_000).map(|i| 1.0 - i as f32 / 1_000.0).collect();
    assert_eq!(fires_at(&falling, -0.3), [701]);
}

/// The output is the phase plus the knob and the input, wrapped.
#[test]
fn the_knob_and_the_input_add() {
    let out = process(&SHIFT, &[(PhaseShift::OFFSET, 0.25)], &[&[0.5, 0.9], &[0.125, -0.25]]);
    assert_eq!(out[0], 0.875);
    assert!((out[1] - 0.9).abs() < 1e-6, "{out:?}");
}

/// A bad phase gives 0, and a bad offset input counts as no offset. Neither
/// reaches a later module as NaN.
#[test]
fn non_finite_inputs_stay_out() {
    let out = process(&SHIFT, &[], &[&[f32::NAN, 0.5, 0.5], &[0.0, f32::NAN, f32::INFINITY]]);
    assert_eq!(out, [0.0, 0.5, 0.5]);
}

/// A huge phase or offset leaves a value inside 0 to 1, not an overflow.
#[test]
fn huge_inputs_stay_in_range() {
    let out = process(
        &SHIFT,
        &[],
        &[&[f32::MAX, -f32::MAX, 0.5], &[f32::MAX, f32::MAX, -f32::MAX]],
    );
    assert!(out.iter().all(|value| (0.0..1.0).contains(value)), "{out:?}");
}
