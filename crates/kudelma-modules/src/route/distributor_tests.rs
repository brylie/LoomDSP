use super::distributor::{DISTRIBUTOR, Distributor};
use super::picker::PLACES;
use kudelma_core::testing::run;
use kudelma_core::{Module, ModuleConfig, ModuleRole};

/// A Distributor with these parameters, as the `Controller` starts one, with
/// no fade unless a test sets one.
fn distributor(params: &[(usize, f32)]) -> Box<dyn Module> {
    let ModuleRole::Dsp(create) = DISTRIBUTOR.role else {
        unreachable!()
    };
    let mut m = create(&ModuleConfig {
        sample_rate: 48_000.0,
        max_block: 4_096,
    });
    m.set_param(Distributor::FADE, 0.0);
    for &(index, value) in params {
        m.set_param(index, value);
    }
    m.reset();
    m
}

/// The eight outputs for `input`, with `clock`, `select`, and `reset` on those
/// inputs.
fn process(m: &mut dyn Module, input: &[f32], clock: &[f32], select: &[f32], reset: &[f32]) -> Vec<Vec<f32>> {
    let frames = input.len();
    let mut outs = vec![vec![0.0; frames]; PLACES];
    let inputs: [&[f32]; 4] = [input, clock, select, reset];
    let mut refs: Vec<&mut [f32]> = outs.iter_mut().map(Vec::as_mut_slice).collect();
    run(m, 48_000.0, &inputs, &[true; 4], &mut refs, &[]);
    outs
}

/// The output that carries the input on frame `i`, from 1, or 0 for none.
fn chosen(outs: &[Vec<f32>], i: usize) -> usize {
    outs.iter().position(|o| o[i] != 0.0).map_or(0, |n| n + 1)
}

/// A clock edge on each of these frames of a render.
fn edges(frames: usize, at: &[usize]) -> Vec<f32> {
    (0..frames).map(|i| if at.contains(&i) { 1.0 } else { 0.0 }).collect()
}

/// Step waits on output 1 after a start, then moves on and wraps after
/// `count`, as Selector does (spec, picking is Selector's).
#[test]
fn step_mode_waits_on_output_one_then_moves() {
    let mut m = distributor(&[(Distributor::COUNT, 3.0)]);
    let step = edges(8, &[0, 2, 4, 6]);
    let outs = process(m.as_mut(), &[1.0; 8], &step, &[0.0; 8], &[0.0; 8]);
    let picks: Vec<usize> = (0..8).map(|i| chosen(&outs, i)).collect();
    assert_eq!(picks, [1, 1, 2, 2, 3, 3, 1, 1]);
}

/// Select picks `floor(select × count)`, clamped (spec).
#[test]
fn select_picks_floor_of_select_times_count() {
    for (value, want) in [(0.6, 3), (-1.0, 1), (2.0, 4), (0.24, 1), (0.25, 2)] {
        let mut m = distributor(&[(Distributor::MODE, 1.0)]);
        let outs = process(m.as_mut(), &[1.0], &[0.0], &[value], &[0.0]);
        assert_eq!(chosen(&outs, 0), want, "select {value}");
    }
}

/// Random never picks the current output while `repeats` is Avoid (spec).
#[test]
fn random_avoids_the_current_output() {
    let mut m = distributor(&[(Distributor::MODE, 2.0), (Distributor::COUNT, 3.0)]);
    let frames = 400;
    let step = (0..frames)
        .map(|i| if i % 2 == 0 { 1.0 } else { 0.0 })
        .collect::<Vec<_>>();
    let outs = process(
        m.as_mut(),
        &vec![1.0; frames],
        &step,
        &vec![0.0; frames],
        &vec![0.0; frames],
    );
    let picks: Vec<usize> = (0..frames).step_by(2).map(|i| chosen(&outs, i)).collect();
    assert!(picks.windows(2).all(|w| w[0] != w[1]), "{picks:?}");
    assert!(picks.iter().all(|&p| (1..=3).contains(&p)));
}

/// During switches faster than the fade, the outputs still add up to the
/// input (spec, fade).
#[test]
fn parts_always_sum_to_the_input_during_fast_switches() {
    let mut m = distributor(&[(Distributor::FADE, 0.01)]);
    let frames = 2_000;
    let step = (0..frames)
        .map(|i| if i % 50 == 0 { 1.0 } else { 0.0 })
        .collect::<Vec<_>>();
    let input: Vec<f32> = (0..frames).map(|i| (i as f32 * 0.01).sin()).collect();
    let outs = process(m.as_mut(), &input, &step, &vec![0.0; frames], &vec![0.0; frames]);
    for i in 0..frames {
        let sum: f32 = outs.iter().map(|o| o[i]).sum();
        assert!((sum - input[i]).abs() <= 1e-6, "frame {i}: {sum} against {}", input[i]);
    }
    let busy = (0..frames)
        .filter(|&i| outs.iter().filter(|o| o[i] != 0.0).count() > 1)
        .count();
    assert!(busy > 0, "the fade overlapped outputs");
}

/// An output that is not chosen is exactly 0, even for an infinite input
/// (spec).
#[test]
fn an_unchosen_output_is_exactly_zero_even_for_infinite_input() {
    let mut m = distributor(&[(Distributor::MODE, 1.0)]);
    let outs = process(m.as_mut(), &[f32::INFINITY], &[0.0], &[0.3], &[0.0]);
    assert_eq!(outs[1][0], f32::INFINITY);
    for (n, out) in outs.iter().enumerate().filter(|&(n, _)| n != 1) {
        assert_eq!(out[0].to_bits(), 0.0f32.to_bits(), "out{}", n + 1);
    }
}

/// A large finite input whose share rounds above 1 is held at the largest
/// finite value, never infinity (ADR-0037).
#[test]
fn a_large_finite_input_stays_finite_during_a_fade() {
    let mut m = distributor(&[(Distributor::FADE, 0.001)]);
    let frames = 200;
    let step = edges(frames, &[0, 10, 30]);
    let outs = process(
        m.as_mut(),
        &vec![f32::MAX; frames],
        &step,
        &vec![0.0; frames],
        &vec![0.0; frames],
    );
    assert!(outs.iter().flatten().all(|v| v.is_finite()));
}

/// The face's displays: `picked` names the output in use, and with no fade
/// running `from` is 0 and `mix` is 1 (module-faces.md, The lamp column).
#[test]
fn the_displays_name_the_output_picked() {
    let mut m = distributor(&[]);
    let frames = 64;
    let input = vec![1.0; frames];
    let zero = vec![0.0; frames];
    process(m.as_mut(), &input, &edges(frames, &[0, 10]), &zero, &zero);
    let mut values = [0.0; kudelma_core::MAX_DISPLAYS];
    m.displays(&mut values);
    assert_eq!(&values[..3], &[2.0, 0.0, 1.0]);
}

/// During a 1 s fade, `from` names the output the fade leaves and `mix`
/// is how far it has gone, so the face lights both cells in part.
#[test]
fn the_displays_follow_a_fade() {
    let mut m = distributor(&[(Distributor::FADE, 1.0)]);
    let frames = 24_000 + 2;
    let input = vec![1.0; frames];
    let zero = vec![0.0; frames];
    // A clock waits on output 1 after a start, then the second moves on
    // to output 2, half a second before the render ends.
    process(m.as_mut(), &input, &edges(frames, &[0, 2]), &zero, &zero);
    let mut values = [0.0; kudelma_core::MAX_DISPLAYS];
    m.displays(&mut values);
    assert_eq!(&values[..2], &[2.0, 1.0]);
    assert!((values[2] - 0.5).abs() < 0.01, "mix {}", values[2]);
}
