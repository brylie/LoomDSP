use super::*;
use kudelma_core::testing::{output_high, run};
use kudelma_core::{ParamKey, param};

const RATE: f32 = 48_000.0;

/// A Swept Sine with these parameters set, and reset.
fn make(params: &[(ParamKey, f32)]) -> Box<dyn Module> {
    let mut m: Box<dyn Module> = Box::new(Sweep::new(&ModuleConfig {
        sample_rate: RATE,
        max_block: 64,
    }));
    for &(key, value) in params {
        m.set_param(key.index(), value);
    }
    m.reset();
    m
}

/// Renders `frames` frames in blocks of 64, with `trigger` and `phase` on
/// cables when given. Returns `out`, `done`, and `pitch`.
fn render(m: &mut dyn Module, frames: usize, trigger: Option<&[f32]>, phase: Option<&[f32]>) -> [Vec<f32>; 3] {
    let zeros = vec![0.0; frames];
    let trigger_in = trigger.unwrap_or(&zeros);
    let phase_in = phase.unwrap_or(&zeros);
    let mut outs: [Vec<f32>; 3] = core::array::from_fn(|_| vec![0.0; frames]);
    for start in (0..frames).step_by(64) {
        let end = (start + 64).min(frames);
        let mut slices: Vec<&mut [f32]> = outs.iter_mut().map(|o| &mut o[start..end]).collect();
        run(
            m,
            RATE,
            &[&trigger_in[start..end], &phase_in[start..end]],
            &[trigger.is_some(), phase.is_some()],
            &mut slices,
            &[],
        );
    }
    outs
}

/// The frames where `gate` goes high.
fn fires(gate: &[f32]) -> Vec<usize> {
    (0..gate.len()).filter(|&i| output_high(gate[i])).collect()
}

/// With nothing patched it sounds from the first frame and loops, firing
/// Done at the end of each sweep, and Pitch follows the frequency.
#[test]
fn it_sounds_with_nothing_patched_and_loops() {
    let mut m = make(&[(param!(SWEEP, "time"), 0.1)]);
    let [out, done, pitch_out] = render(m.as_mut(), 24_100, None, None);
    assert_eq!(out[0], 0.0, "it starts at a zero crossing");
    assert!(out[..100].iter().any(|v| v.abs() > 0.001), "it sounds at once");
    assert_eq!(fires(&done).len(), 5, "five sweeps of 0.1 s");
    assert!((pitch_out[0] - pitch::from_hz(20.0)).abs() < 1e-5);
    let last = fires(&done)[0];
    assert!(pitch_out[last] > pitch::from_hz(19_000.0), "near End at the end");
    assert!(pitch_out[last + 1] < pitch::from_hz(21.0), "back at Start after");
}

/// With Loop off it sweeps one time from load, fires Done once, falls silent, and a
/// trigger plays it again.
#[test]
fn once_sweeps_once_then_waits_for_a_trigger() {
    let mut m = make(&[
        (param!(SWEEP, "time"), 0.05),
        (param!(SWEEP, "loop"), 0.0),
        (param!(SWEEP, "start"), 200.0),
        (param!(SWEEP, "end"), 400.0),
    ]);
    let mut trigger = vec![0.0; 9_600];
    trigger[7_000] = 1.0;
    let [out, done, _] = render(m.as_mut(), 9_600, Some(&trigger), None);
    assert_eq!(
        fires(&done),
        vec![2_400, 9_400],
        "once from load, once after the trigger"
    );
    assert!(out[3_000..7_000].iter().all(|&v| v == 0.0), "silent after the end");
    assert!(
        out[7_000..7_200].iter().any(|v| v.abs() > 0.01),
        "a trigger plays it again"
    );
}

/// A phase cable sets the position: Done fires at each of its wraps, and
/// Loop and Trigger do nothing.
#[test]
fn a_phase_cable_sets_the_position() {
    let mut m = make(&[(param!(SWEEP, "loop"), 0.0)]);
    let phase: Vec<f32> = (0..9_600).map(|i| ((i as f32) / 2_400.0).fract()).collect();
    let trigger = vec![1.0; 9_600];
    let [out, done, pitch_out] = render(m.as_mut(), 9_600, Some(&trigger), Some(&phase));
    assert_eq!(
        fires(&done),
        vec![0, 2_400, 4_800, 7_200],
        "a cable that starts on 0 begins a cycle"
    );
    assert!(
        out[5_000..9_600].iter().any(|v| v.abs() > 0.5),
        "Once does not silence a cable"
    );
    assert!((pitch_out[2_400] - pitch::from_hz(20.0)).abs() < 1e-4);
}

/// The same output at block sizes 1 and 512 as in blocks of 64.
#[test]
fn block_size_does_not_change_the_output() {
    let reference = render(make(&[(param!(SWEEP, "time"), 0.02)]).as_mut(), 4_000, None, None);
    for block in [1, 512] {
        let mut m = make(&[(param!(SWEEP, "time"), 0.02)]);
        let mut out = vec![0.0; 4_000];
        let (mut done, mut pitch_out) = (vec![0.0; 4_000], vec![0.0; 4_000]);
        for start in (0..4_000).step_by(block) {
            let end = (start + block).min(4_000);
            let zeros = vec![0.0; end - start];
            let mut slices: Vec<&mut [f32]> =
                vec![&mut out[start..end], &mut done[start..end], &mut pitch_out[start..end]];
            run(m.as_mut(), RATE, &[&zeros, &zeros], &[false, false], &mut slices, &[]);
        }
        assert_eq!(out, reference[0], "block {block}");
        assert_eq!(done, reference[1], "block {block}");
    }
}

/// A setting that is not a finite number keeps the last good one.
#[test]
fn a_non_finite_setting_is_ignored() {
    let mut m = make(&[]);
    m.set_param(Sweep::START, f32::NAN);
    m.set_param(Sweep::TIME, f32::INFINITY);
    let [out, _, pitch_out] = render(m.as_mut(), 1_000, None, None);
    assert!(out.iter().all(|v| v.is_finite()));
    assert!((pitch_out[0] - pitch::from_hz(20.0)).abs() < 1e-5);
}

/// The gate is read while a Phase cable plays, so a gate that falls then
/// and rises after the cable goes still restarts the sweep.
#[test]
fn a_gate_edge_after_the_phase_cable_goes_restarts() {
    let mut m = make(&[(param!(SWEEP, "time"), 1.0)]);
    let mut out = [vec![0.0f32; 64], vec![0.0; 64], vec![0.0; 64]];
    let mut block = |m: &mut dyn Module, gate: f32, cable: bool| -> f32 {
        let gate_in = [gate; 64];
        let phase_in = [0.25f32; 64];
        let mut slices: Vec<&mut [f32]> = out.iter_mut().map(|o| &mut o[..]).collect();
        run(m, RATE, &[&gate_in, &phase_in], &[true, cable], &mut slices, &[]);
        out[2][63]
    };
    block(m.as_mut(), 1.0, false);
    let pitch_before = block(m.as_mut(), 1.0, false);
    block(m.as_mut(), 1.0, true);
    block(m.as_mut(), 0.0, true);
    let pitch_after = block(m.as_mut(), 1.0, false);
    assert!(
        pitch_after < pitch_before,
        "the rise restarted the sweep: {pitch_after} after {pitch_before}"
    );
}
