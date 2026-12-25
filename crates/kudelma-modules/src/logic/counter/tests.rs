use super::*;
use crate::phase::SCALE;
use kudelma_core::ParamKey;
use kudelma_core::param;
use kudelma_core::signal::WrapDetector;
use kudelma_core::testing::run;
use kudelma_core::{ModuleConfig, ModuleRole};

/// A trigger on every second frame, `count` of them, from frame 0.
fn pulses(count: usize) -> Vec<f32> {
    (0..count * 2).map(|i| trigger(i % 2 == 0)).collect()
}

/// A gate of `frames` frames that is high on the frames in `at`.
fn high(frames: usize, at: &[usize]) -> Vec<f32> {
    (0..frames).map(|i| trigger(at.contains(&i))).collect()
}

/// The phase and wrap outputs of a counter of `n` steps.
fn count(n: f32, triggers: &[f32], reset: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let mut module = Counter::new();
    module.set_param(Counter::STEPS, n);
    play(&mut module, triggers, reset)
}

/// As [`count`], on a module that has already played.
fn play(module: &mut Counter, triggers: &[f32], reset: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let (mut phase, mut wrap) = (vec![0.0; triggers.len()], vec![0.0; triggers.len()]);
    run(
        module,
        48_000.0,
        &[triggers, reset],
        &[true, true],
        &mut [&mut phase, &mut wrap],
        &[],
    );
    (phase, wrap)
}

/// The frames where a gate is high.
fn frames(gate: &[f32]) -> Vec<usize> {
    (0..gate.len()).filter(|&i| gate[i] == trigger(true)).collect()
}

/// It counts from 0 to N - 1 and starts again. The first trigger plays step 1,
/// the phase is count / N, and wrap fires on the trigger that starts again.
#[test]
fn it_counts_round_and_round() {
    let input = pulses(9);
    let (phase, wrap) = count(4.0, &input, &vec![0.0; input.len()]);
    let on_triggers: Vec<f32> = phase.iter().copied().step_by(2).collect();
    assert_eq!(on_triggers, [0.0, 0.25, 0.5, 0.75, 0.0, 0.25, 0.5, 0.75, 0.0]);
    assert_eq!(frames(&wrap), [8, 16]);
}

/// Before any trigger the phase is 0, and wrap stays low.
#[test]
fn it_starts_on_the_first_step() {
    let (phase, wrap) = count(4.0, &[0.0; 8], &[0.0; 8]);
    assert!(phase.iter().chain(&wrap).all(|&x| x == 0.0));
}

/// Every count of every length is the same step to a reader with that many
/// steps, and the right one to a reader with any other number.
#[test]
fn every_step_reads_back_exactly() {
    for n in 1..=64u64 {
        let input = pulses(n as usize);
        let (phase, _) = count(n as f32, &input, &vec![0.0; input.len()]);
        for (k, &phase) in phase.iter().step_by(2).enumerate() {
            let expected = k as u64 % n;
            for readers in 1..=64u64 {
                let step = (phase * readers as f32) as u64;
                assert_eq!(
                    step,
                    expected * readers / n,
                    "step {expected} of {n}, {readers} readers"
                );
            }
        }
    }
}

/// A reset goes back to the first step and does not fire wrap, and the next
/// trigger plays that step.
#[test]
fn a_reset_goes_back_without_a_wrap() {
    let input = high(8, &[0, 2, 6]);
    let (phase, wrap) = count(4.0, &input, &high(8, &[4]));
    assert_eq!(phase, [0.0, 0.0, 0.25, 0.25, 0.0, 0.0, 0.0, 0.0]);
    assert!(frames(&wrap).is_empty());
}

/// A trigger on the same frame as a reset counts as the first after it, so it
/// plays step 1, and it fires no wrap.
#[test]
fn a_reset_comes_before_a_trigger_on_its_frame() {
    let input = high(8, &[0, 2, 4, 6]);
    let (phase, wrap) = count(4.0, &input, &high(8, &[6]));
    assert_eq!(phase[6], 0.0);
    assert!(frames(&wrap).is_empty());
}

/// With one step, a trigger on the same frame as a reset plays the one step and
/// does not wrap.
#[test]
fn one_step_with_a_reset_does_not_wrap() {
    let mut module = Counter::new();
    module.set_param(Counter::STEPS, 1.0);
    let on = high(4, &[0, 2]);
    let (phase, wrap) = play(&mut module, &on, &on);
    assert_eq!(phase, [0.0; 4]);
    assert!(frames(&wrap).is_empty());
}

/// The first wrap comes on trigger N + 1, and the next N triggers later.
#[test]
fn the_first_wrap_is_on_trigger_n_plus_1() {
    let mut module = Counter::new();
    let input = pulses(9);
    let (_, wrap) = play(&mut module, &input, &vec![0.0; input.len()]);
    let triggers: Vec<usize> = frames(&wrap).iter().map(|frame| frame / 2 + 1).collect();
    assert_eq!(triggers, [5, 9]);
}

/// Turning Steps down past the count shows the last step, and the next trigger
/// wraps. Turning it up again goes on from the count.
#[test]
fn fewer_steps_show_the_last_one() {
    let mut module = Counter::new();
    module.set_param(Counter::STEPS, 8.0);
    let (phase, _) = play(&mut module, &high(12, &[0, 2, 4, 6, 8]), &[0.0; 12]);
    assert_eq!(phase[11], 0.5);
    module.set_param(Counter::STEPS, 4.0);
    let (phase, wrap) = play(&mut module, &high(4, &[2]), &[0.0; 4]);
    assert_eq!(phase, [0.75, 0.75, 0.0, 0.0]);
    assert_eq!(frames(&wrap), [2]);
}

/// With one step, every trigger after the first wraps and the phase stays 0.
#[test]
fn one_step_wraps_on_every_trigger_after_the_first() {
    let input = pulses(3);
    let (phase, wrap) = count(1.0, &input, &[0.0; 6]);
    assert!(phase.iter().all(|&x| x == 0.0));
    assert_eq!(frames(&wrap), [2, 4]);
}

/// With two steps the phase goes 0, 0.5, 0: never a jump of more than half a
/// cycle. So neither a wrap detector nor Phase Scale sees a wrap, and the wrap
/// output is the one to use.
#[test]
fn two_steps_do_not_look_like_a_wrap() {
    let through = |descriptor: &ModuleDescriptor, inputs: &[&[f32]], params: &[(ParamKey, f32)]| {
        let ModuleRole::Dsp(create) = descriptor.role else {
            unreachable!()
        };
        let frames = inputs[0].len();
        let mut module = create(&ModuleConfig {
            sample_rate: 48_000.0,
            max_block: frames,
        });
        for &(key, value) in params {
            assert!(key.is_of(descriptor));
            module.set_param(key.index(), value);
        }
        let (mut out, mut trigger) = (vec![0.0; frames], vec![0.0; frames]);
        let connected = vec![true; inputs.len()];
        run(
            module.as_mut(),
            48_000.0,
            inputs,
            &connected,
            &mut [&mut out, &mut trigger],
            &[],
        );
        out
    };
    let input = pulses(20);
    let silent = vec![0.0; input.len()];
    let (phase, wrap) = count(2.0, &input, &silent);
    assert_eq!(frames(&wrap).len(), 9);
    let mut rule = WrapDetector::new();
    let fired: Vec<bool> = phase.iter().map(|&p| rule.wrapped(p)).collect();
    assert!(fired[1..].iter().all(|&fired| !fired), "{fired:?}");
    // Divided by 4, a counted wrap would lift the output past 0.125.
    let scaled = through(&SCALE, &[&phase, &silent], &[(param!(SCALE, "divide"), 4.0)]);
    assert!(scaled.iter().all(|&x| x <= 0.125), "{scaled:?}");
}

/// The readout counts from 1, and the light flashes once for each wrap.
#[test]
fn the_panel_shows_the_step_and_the_wrap() {
    let mut module = Counter::new();
    module.set_param(Counter::STEPS, 3.0);
    let mut shown = [0.0; 2];
    for expected in [[1.0, 0.0], [2.0, 0.0], [3.0, 0.0], [1.0, 1.0]] {
        play(&mut module, &[1.0, 0.0], &[0.0; 2]);
        module.displays(&mut shown);
        assert_eq!(shown, expected);
    }
}

/// A high trigger is one step, however long, and bad values are low.
#[test]
fn it_counts_rising_edges() {
    let input = [1.0, 1.0, 0.0, f32::NAN, 1.0, f32::NAN, 1.0];
    let (phase, _) = count(8.0, &input, &[0.0; 7]);
    assert_eq!(phase, [0.0, 0.0, 0.0, 0.0, 0.125, 0.125, 0.25]);
}

/// The first trigger after the start or a reset plays the first step, and the
/// next one moves. A trigger on the reset's own frame is that first one.
#[test]
fn after_a_reset_the_first_trigger_plays_step_1() {
    let mut module = Counter::new();
    let (phase, wrap) = play(&mut module, &pulses(6), &[0.0; 12]);
    let on_triggers: Vec<f32> = phase.iter().copied().step_by(2).collect();
    assert_eq!(on_triggers, [0.0, 0.25, 0.5, 0.75, 0.0, 0.25]);
    assert_eq!(frames(&wrap), [8]);
    // A reset between triggers, then one on a trigger's frame.
    let input = high(12, &[2, 4, 8, 10]);
    let (phase, _) = play(&mut module, &input, &high(12, &[0, 8]));
    assert_eq!(phase[0..4], [0.0; 4], "the first trigger after a reset stays");
    assert_eq!(phase[4], 0.25);
    assert_eq!(phase[8], 0.0, "the trigger on the reset's frame stays");
    assert_eq!(phase[10], 0.25);
}

/// The output is the same at any block size.
#[test]
fn block_size_does_not_change_the_output() {
    let triggers: Vec<f32> = (0..2_000).map(|i| trigger(i % 37 < 5)).collect();
    let reset: Vec<f32> = (0..2_000).map(|i| trigger(i % 500 == 111)).collect();
    let (whole, whole_wrap) = count(5.0, &triggers, &reset);
    for block in [1, 77, 512] {
        let mut module = Counter::new();
        module.set_param(Counter::STEPS, 5.0);
        let (mut phase, mut wrap) = (Vec::new(), Vec::new());
        for (t, r) in triggers.chunks(block).zip(reset.chunks(block)) {
            let (p, w) = play(&mut module, t, r);
            phase.extend(p);
            wrap.extend(w);
        }
        assert_eq!((&phase, &wrap), (&whole, &whole_wrap), "block {block}");
    }
}

/// A bad number of steps is in the range: there is always at least one step.
#[test]
fn a_bad_number_of_steps_is_in_range() {
    for (value, expected) in [(f32::NAN, 1), (f32::NEG_INFINITY, 1), (f32::INFINITY, 64), (2.6, 3)] {
        assert_eq!(Counter::count(value), expected, "{value}");
    }
    let (phase, wrap) = count(f32::NAN, &pulses(3), &[0.0; 6]);
    assert!(phase.iter().all(|&x| x == 0.0));
    assert_eq!(frames(&wrap), [2, 4]);
}
