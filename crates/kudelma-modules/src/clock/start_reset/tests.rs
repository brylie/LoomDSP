use super::*;
use kudelma_core::ModuleConfig;
use kudelma_core::testing::run;

const RATE: f32 = 48_000.0;

/// A hub with a delay of `delay` seconds, as the `Controller` starts one.
fn module(delay: f32) -> Box<dyn Module> {
    let ModuleRole::Dsp(create) = START_RESET.role else {
        unreachable!()
    };
    let mut m = create(&ModuleConfig {
        sample_rate: RATE,
        max_block: 4_096,
    });
    m.set_param(Hub::DELAY, delay);
    m
}

/// The run, start, stop, and reset outputs over the inputs, both cabled.
fn process(m: &mut dyn Module, run_in: &[f32], reset: &[f32]) -> [Vec<f32>; 4] {
    let frames = run_in.len();
    let mut outs = [
        vec![0.0; frames],
        vec![0.0; frames],
        vec![0.0; frames],
        vec![0.0; frames],
    ];
    let [a, b, c, d] = &mut outs;
    run(m, RATE, &[run_in, reset], &[true, true], &mut [a, b, c, d], &[]);
    outs
}

/// The frames where `samples` is high.
fn high(samples: &[f32]) -> Vec<usize> {
    (0..samples.len()).filter(|&i| samples[i] > 0.5).collect()
}

/// With no delay, a running hub resets and starts on its first frame.
#[test]
fn no_delay_resets_and_starts_at_once() {
    let ones = vec![1.0; 100];
    let zeros = vec![0.0; 100];
    let [run_out, start, stop, reset] = process(module(0.0).as_mut(), &ones, &zeros);
    assert_eq!(high(&reset), [0]);
    assert_eq!(high(&start), [0]);
    assert!(high(&stop).is_empty());
    assert_eq!(high(&run_out).len(), 100);
}

/// A delay holds Run low and fires nothing, then resets and starts on the
/// frame the delay rounds to.
#[test]
fn a_delay_waits_then_resets_and_starts() {
    let frames = 30_000;
    let ones = vec![1.0; frames];
    let zeros = vec![0.0; frames];
    // 0.5 s at 48 kHz is 24 000 frames.
    let [run_out, start, _, reset] = process(module(0.5).as_mut(), &ones, &zeros);
    assert_eq!(high(&reset), [24_000]);
    assert_eq!(high(&start), [24_000]);
    assert_eq!(high(&run_out).first(), Some(&24_000));
}

/// After the wait, Run passes through with start and stop triggers, and
/// each reset edge fires the reset output.
#[test]
fn run_and_reset_pass_through() {
    let run_in: Vec<f32> = (0..400)
        .map(|i| if (100..300).contains(&i) { 1.0 } else { 0.0 })
        .collect();
    let reset: Vec<f32> = (0..400)
        .map(|i| if (200..210).contains(&i) { 1.0 } else { 0.0 })
        .collect();
    let [run_out, start, stop, reset_out] = process(module(0.0).as_mut(), &run_in, &reset);
    assert_eq!(high(&start), [100]);
    assert_eq!(high(&stop), [300]);
    assert_eq!(high(&reset_out), [0, 200]);
    assert_eq!(high(&run_out), (100..300).collect::<Vec<_>>());
}

/// A copy takes the running state, so a live edit neither waits nor resets
/// again.
#[test]
fn a_copy_does_not_wait_again() {
    let ones = vec![1.0; 100];
    let zeros = vec![0.0; 100];
    let mut first = module(0.0);
    process(first.as_mut(), &ones, &zeros);
    let mut copy = module(0.0);
    assert!(copy.copy_state_from(first.as_ref()));
    let [_, start, _, reset] = process(copy.as_mut(), &ones, &zeros);
    assert!(high(&start).is_empty());
    assert!(high(&reset).is_empty());
}

/// A parameter index other than `delay` changes nothing: the hub still
/// starts at once.
#[test]
fn an_unknown_parameter_changes_nothing() {
    let run_in = vec![1.0; 64];
    let reset = vec![0.0; 64];
    let mut changed = module(0.0);
    changed.set_param(START_RESET.params.len(), 1.0);
    assert_eq!(
        process(changed.as_mut(), &run_in, &reset),
        process(module(0.0).as_mut(), &run_in, &reset)
    );
}
