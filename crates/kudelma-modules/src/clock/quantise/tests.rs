use super::*;
use kudelma_core::testing::{run, run_with_context};
use kudelma_core::{ModuleConfig, TransportInfo, TransportSettings};

const RATE: f32 = 48_000.0;

/// A Quantise to Clock with these parameters, as the `Controller` starts one.
fn module(params: &[(usize, f32)]) -> Box<dyn Module> {
    let ModuleRole::Dsp(create) = QUANTISE.role else {
        unreachable!()
    };
    let mut m = create(&ModuleConfig {
        sample_rate: RATE,
        max_block: 4_096,
    });
    for &(index, value) in params {
        m.set_param(index, value);
    }
    m
}

/// The frames where `samples` is high.
fn high(samples: &[f32]) -> Vec<usize> {
    (0..samples.len()).filter(|&i| samples[i] > 0.5).collect()
}

/// The trigger and gate outputs over the inputs, every input cabled.
fn process(m: &mut dyn Module, input: &[f32], phase: &[f32], clock: &[f32], reset: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let (mut trigger, mut gate) = (vec![0.0; input.len()], vec![0.0; input.len()]);
    run(
        m,
        RATE,
        &[input, phase, clock, reset],
        &[true, true, true, true],
        &mut [&mut trigger, &mut gate],
        &[],
    );
    (trigger, gate)
}

/// A ramp that wraps every `period` frames, for `frames` frames.
fn ramp(period: usize, frames: usize) -> Vec<f32> {
    (0..frames).map(|i| (i % period) as f32 / period as f32).collect()
}

/// Pulses of one frame at `at`.
fn pulses(frames: usize, at: &[usize]) -> Vec<f32> {
    (0..frames).map(|i| if at.contains(&i) { 1.0 } else { 0.0 }).collect()
}

/// A trigger between grid points waits for the next one; one on a grid
/// frame goes at once; several rises before one grid point give one.
#[test]
fn a_trigger_waits_for_the_next_grid_point() {
    // A cycle of 400 frames with 4 steps: grid points at 0, 100, 200, 300.
    let phase = ramp(400, 400);
    let zeros = vec![0.0; 400];
    let mut m = module(&[(Quantise::STEPS, 4.0)]);
    let input = pulses(400, &[30, 100, 210, 230, 250]);
    let (trigger, gate) = process(m.as_mut(), &input, &phase, &zeros, &zeros);
    assert_eq!(high(&trigger), [100, 300]);
    // The first: one grid step of gate, 100 to 199. The rise on 100 is on a
    // grid point, so the gate stays high, and falls at 200 where the input is
    // low with no rise since. The three rises from 210 give one, at 300.
    assert_eq!(high(&gate), (100..200).chain(300..400).collect::<Vec<_>>());
}

/// A held gate starts and ends on grid points.
#[test]
fn a_held_gate_starts_and_ends_on_the_grid() {
    let phase = ramp(400, 800);
    let zeros = vec![0.0; 800];
    let input: Vec<f32> = (0..800)
        .map(|i| if (130..520).contains(&i) { 1.0 } else { 0.0 })
        .collect();
    let mut m = module(&[(Quantise::STEPS, 4.0)]);
    let (trigger, gate) = process(m.as_mut(), &input, &phase, &zeros, &zeros);
    assert_eq!(high(&trigger), [200]);
    assert_eq!(high(&gate), (200..600).collect::<Vec<_>>());
}

/// A reset drops a held event and ends the gate, with no trigger; a reset
/// and a rise on one frame still hold the rise.
#[test]
fn a_reset_drops_what_waits() {
    let phase = ramp(400, 400);
    let zeros = vec![0.0; 400];
    let mut m = module(&[(Quantise::STEPS, 4.0)]);
    let input = pulses(400, &[30, 250]);
    let reset = pulses(400, &[60, 250]);
    let (trigger, _) = process(m.as_mut(), &input, &phase, &zeros, &reset);
    assert_eq!(high(&trigger), [300]);
}

/// In Clock mode with no phase cable, each clock is a grid point.
#[test]
fn clock_mode_uses_the_clock() {
    let mut m = module(&[(Quantise::SOURCE, 1.0)]);
    let input = pulses(300, &[5, 150]);
    let clock = pulses(300, &[0, 100, 200]);
    let zeros = vec![0.0; 300];
    let (mut trigger, mut gate) = (vec![0.0; 300], vec![0.0; 300]);
    run(
        m.as_mut(),
        RATE,
        &[&input, &zeros, &clock, &zeros],
        &[true, false, true, true],
        &mut [&mut trigger, &mut gate],
        &[],
    );
    assert_eq!(high(&trigger), [100, 200]);
    // A phase cable wins over the mode: the grid is then the phase.
    let mut m = module(&[(Quantise::SOURCE, 1.0), (Quantise::STEPS, 2.0)]);
    let phase = ramp(300, 300);
    let (trigger, _) = process(m.as_mut(), &input, &phase, &clock, &zeros);
    assert_eq!(high(&trigger), [150]);
}

/// A launch pressed while the transport is stopped waits, and plays on bar
/// 1 when it starts.
#[test]
fn a_launch_while_stopped_plays_on_bar_one() {
    let mut m = module(&[]);
    let stopped = TransportInfo::new(
        RATE,
        TransportSettings {
            running: false,
            ..TransportSettings::default()
        },
        0.0,
    );
    let input = pulses(64, &[10]);
    let zeros = vec![0.0; 64];
    let (mut trigger, mut gate) = (vec![0.0; 64], vec![0.0; 64]);
    let ctx = ProcessContext::new(RATE, 64, &[]).with_transport(stopped);
    run_with_context(
        m.as_mut(),
        &ctx,
        &[&input, &zeros, &zeros, &zeros],
        &[true, false, true, true],
        &mut [&mut trigger, &mut gate],
    );
    assert!(high(&trigger).is_empty());
    let running = TransportInfo::new(RATE, TransportSettings::default(), 0.0);
    let ctx = ProcessContext::new(RATE, 64, &[]).with_transport(running);
    let bar: Vec<f32> = (0..64).map(|i| running.bar_phase_at(i)).collect();
    run_with_context(
        m.as_mut(),
        &ctx,
        &[&zeros, &bar, &zeros, &zeros],
        &[true, false, true, true],
        &mut [&mut trigger, &mut gate],
    );
    assert_eq!(high(&trigger), [0]);
}
