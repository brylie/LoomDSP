use super::*;
use loom_core::testing::run;
use loom_dsp::phase::{LAST, fraction};

/// Whether a gate output is high. A module's own gate outputs are exactly 0
/// or 1, so a midpoint reads them; a gate input is read with
/// `GateReader` instead (ADR-0068).
fn output_high(value: f32) -> bool {
    value > 0.5
}

/// The step that is high on each frame, counted from 1, or 0 for none, at
/// `steps` steps. It fails when two gates are high together.
fn select(steps: f32, phase: &[f32], enable: &[f32]) -> Vec<usize> {
    let mut module = StepSelect::new();
    module.set_param(StepSelect::STEPS, steps);
    read(&mut module, phase, enable)
}

/// As [`select`], on a module that has already played.
fn read(module: &mut StepSelect, phase: &[f32], enable: &[f32]) -> Vec<usize> {
    let mut gates = vec![vec![0.0; phase.len()]; STEPS_MAX];
    let mut outputs: Vec<&mut [f32]> = gates.iter_mut().map(Vec::as_mut_slice).collect();
    run(module, 48_000.0, &[phase, enable], &[true, true], &mut outputs, &[]);
    (0..phase.len())
        .map(|i| {
            let high: Vec<usize> = (0..STEPS_MAX).filter(|&n| output_high(gates[n][i])).collect();
            assert!(high.len() <= 1, "frame {i}: {high:?}");
            high.first().map_or(0, |n| n + 1)
        })
        .collect()
}

/// The step is floor(phase × steps), at the edges too.
#[test]
fn the_phase_chooses_the_step() {
    let phase = [0.0, 0.1, 0.25f32.next_down(), 0.25, 0.5, 0.74, 0.75, LAST];
    assert_eq!(select(4.0, &phase, &[1.0; 8]), [1, 1, 1, 2, 3, 3, 4, 4]);
    assert_eq!(select(2.0, &phase, &[1.0; 8]), [1, 1, 1, 1, 2, 2, 2, 2]);
    assert_eq!(select(8.0, &phase, &[1.0; 8]), [1, 1, 2, 3, 5, 6, 7, 8]);
}

/// A phase of k / n, rounded up as a Counter gives it, is on step k for every
/// number of steps.
#[test]
fn a_count_is_its_own_step() {
    for steps in 2..=STEPS_MAX {
        let phase: Vec<f32> = (0..steps).map(|k| fraction(k as u64, steps as u64)).collect();
        let expected: Vec<usize> = (1..=steps).collect();
        assert_eq!(select(steps as f32, &phase, &vec![1.0; steps]), expected);
    }
}

/// While enable is low every gate is low, and the step follows on underneath.
#[test]
fn enable_turns_every_gate_off() {
    let enable = [1.0, 0.0, 0.0, 1.0];
    assert_eq!(select(4.0, &[0.0, 0.3, 0.6, 0.8], &enable), [1, 0, 0, 4]);
}

/// A phase outside 0 to 1 is wrapped, and a bad one holds the step.
#[test]
fn bad_phases_are_wrapped_or_held() {
    let phase = [0.6, f32::NAN, f32::INFINITY, 1.3, -0.2];
    assert_eq!(select(4.0, &phase, &[1.0; 5]), [3, 3, 3, 2, 4]);
}

/// A held step past the end, when the steps have dropped, is the last step.
#[test]
fn fewer_steps_hold_the_last_one() {
    let mut module = StepSelect::new();
    module.set_param(StepSelect::STEPS, 8.0);
    assert_eq!(read(&mut module, &[0.9], &[1.0]), [8]);
    module.set_param(StepSelect::STEPS, 3.0);
    assert_eq!(read(&mut module, &[f32::NAN], &[1.0]), [3]);
    assert_eq!(read(&mut module, &[0.1], &[1.0]), [1]);
}

/// The readout counts from 1, and is 0 while not enabled.
#[test]
fn the_readout_shows_the_step() {
    let mut module = StepSelect::new();
    let mut shown = [9.0];
    module.displays(&mut shown);
    assert_eq!(shown, [0.0]);
    read(&mut module, &[0.6], &[1.0]);
    module.displays(&mut shown);
    assert_eq!(shown, [3.0]);
    read(&mut module, &[0.6], &[0.0]);
    module.displays(&mut shown);
    assert_eq!(shown, [0.0]);
}

/// A bad number of steps is in the range: there are always at least two.
#[test]
fn a_bad_number_of_steps_is_in_range() {
    for (value, expected) in [(f32::NAN, 2), (f32::NEG_INFINITY, 2), (f32::INFINITY, 8), (2.6, 3)] {
        assert_eq!(StepSelect::count(value), expected, "{value}");
    }
    assert_eq!(select(f32::NAN, &[0.0, 0.5], &[1.0; 2]), [1, 2]);
}
