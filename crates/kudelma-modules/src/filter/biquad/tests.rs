use super::*;
use crate::filter;
use crate::filter::test_support::{CONFIG, RATE, amplitude_at, params_with, process, sine, spoken, with_params};
use kudelma_dsp::filter::biquad::magnitude_db;

/// A Biquad with `params` set over the defaults.
fn biquad(params: &[(usize, f32)]) -> Biquad {
    with_params(Biquad::new(&CONFIG), params)
}

/// The cookbook's low-pass at `hz` and `q` for 48 kHz, as the five knob
/// values in the order of `Biquad::ORDER`.
fn low_pass(hz: f64, q: f64) -> [f32; 5] {
    let w0 = 2.0 * std::f64::consts::PI * hz / f64::from(RATE);
    let (cos, alpha) = (w0.cos(), w0.sin() / (2.0 * q));
    let a0 = 1.0 + alpha;
    [
        ((1.0 - cos) / 2.0 / a0) as f32,
        ((1.0 - cos) / a0) as f32,
        ((1.0 - cos) / 2.0 / a0) as f32,
        (-2.0 * cos / a0) as f32,
        ((1.0 - alpha) / a0) as f32,
    ]
}

/// The knob settings for five values.
fn knobs(values: [f32; 5]) -> Vec<(usize, f32)> {
    Biquad::ORDER.iter().copied().zip(values).collect()
}

/// The five coefficient jacks at zero, for `frames` frames.
fn quiet_jacks(frames: usize) -> Vec<Vec<f32>> {
    vec![vec![0.0; frames]; 5]
}

/// Runs `input` with `jacks` through `module` at `block` frames.
fn run(module: &mut Biquad, input: &[f32], jacks: &[Vec<f32>], block: usize) -> Vec<f32> {
    let mut inputs: Vec<&[f32]> = vec![input];
    inputs.extend(jacks.iter().map(Vec::as_slice));
    process(module, &inputs, 1, block).remove(0)
}

/// The defaults pass the input unchanged.
#[test]
fn the_defaults_pass_the_input() {
    let input = sine(440.0, 0.5, 0.1);
    let out = run(&mut biquad(&[]), &input, &quiet_jacks(input.len()), 512);
    assert_eq!(out, input);
}

/// A cookbook low-pass on the knobs has the response `magnitude_db` gives.
#[test]
fn the_knobs_set_the_filter() {
    let values = low_pass(1_000.0, 0.707);
    for hz in [200.0, 1_000.0, 4_000.0] {
        let input = sine(hz, 0.25, 1.0);
        let out = run(&mut biquad(&knobs(values)), &input, &quiet_jacks(input.len()), 512);
        let db = 20.0 * (amplitude_at(&out, hz) / 0.25).log10();
        let wanted = f64::from(magnitude_db(
            Coefficients::new([values[0], values[1], values[2]], [values[3], values[4]]),
            hz as f32,
            RATE,
        ));
        assert!((db - wanted).abs() < 0.05, "{hz} Hz: {db} against {wanted}");
    }
}

/// A jack adds to its knob without smoothing: Forward 0 at 0 with the jack
/// at 0.5 halves the input from the first frame (rule 49).
#[test]
fn a_jack_adds_at_once() {
    let input = vec![1.0; 64];
    let mut jacks = quiet_jacks(input.len());
    jacks[0] = vec![0.5; input.len()];
    let out = run(&mut biquad(&[(Biquad::FORWARD0, 0.0)]), &input, &jacks, 64);
    assert!(out.iter().all(|&y| y == 0.5), "{out:?}");
}

/// A knob moves over 10 ms (rule 49), and reports its glide.
#[test]
fn a_knob_glides() {
    let mut module = biquad(&[]);
    module.set_param(Biquad::FORWARD0, 0.0);
    assert!(module.param_glide(Biquad::FORWARD0).is_some());
    let input = vec![1.0; 960];
    let out = run(&mut module, &input, &quiet_jacks(input.len()), 960);
    assert!(out[0] > 0.9 && out[0] < 1.0, "{}", out[0]);
    assert!(out[959].abs() < 0.01, "{}", out[959]);
}

/// A knob and its jack together stay within the knob's range.
#[test]
fn a_jack_is_held_to_the_range() {
    let input = vec![1.0; 16];
    let mut jacks = quiet_jacks(input.len());
    jacks[0] = vec![100.0; input.len()];
    let out = run(&mut biquad(&[]), &input, &jacks, 16);
    assert!(out.iter().all(|&y| y == 4.0), "{out:?}");
}

/// Unstable knobs are held and the display says so, and the output stays
/// finite (rule 47).
#[test]
fn unstable_knobs_are_held() {
    let mut module = biquad(&[(Biquad::BACK1, -2.0), (Biquad::BACK2, 1.0)]);
    let input = sine(100.0, 1.0, 1.0);
    let out = run(&mut module, &input, &quiet_jacks(input.len()), 512);
    assert!(out.iter().all(|y| y.is_finite()));
    let mut displays = [0.0];
    module.displays(&mut displays);
    assert_eq!(displays, [1.0]);
    let mut free = biquad(&[]);
    run(&mut free, &input, &quiet_jacks(input.len()), 512);
    free.displays(&mut displays);
    assert_eq!(displays, [0.0]);
}

/// The same output at block sizes 1, 77, and 512, with a moving jack and a
/// knob change.
#[test]
fn block_size_does_not_change_the_output() {
    let input = sine(300.0, 0.5, 0.2);
    let mut jacks = quiet_jacks(input.len());
    jacks[3] = (0..input.len()).map(|n| 0.1 * (n as f32 * 0.001).sin()).collect();
    let part = |from: usize, to: usize| jacks.iter().map(|j| j[from..to].to_vec()).collect::<Vec<_>>();
    let render = |block: usize| {
        let mut module = biquad(&knobs(low_pass(800.0, 2.0)));
        let first = run(&mut module, &input[..4_800], &part(0, 4_800), block);
        module.set_param(Biquad::FORWARD0, 0.5);
        let second = run(&mut module, &input[4_800..], &part(4_800, input.len()), block);
        [first, second].concat()
    };
    let one = render(1);
    assert_eq!(one, render(77));
    assert_eq!(one, render(512));
}

/// The spoken line names the shape and the poles' radius (rule 50).
#[test]
fn the_spoken_line_names_the_shape() {
    // Poles at radius 0.95: a1 = -2 r cos θ, a2 = r².
    let r: f32 = 0.95;
    let mut values = low_pass(1_000.0, 0.707);
    values[3] = -2.0 * r * 0.1_f32.cos();
    values[4] = r * r;
    let params = params_with(BIQUAD.params, &knobs(values));
    assert_eq!(
        spoken(spoken_line, &params),
        "Biquad, low-pass shape, poles at radius 0.95."
    );
    let held = params_with(BIQUAD.params, &[(Biquad::BACK1, -2.0), (Biquad::BACK2, 1.0)]);
    assert!(spoken(spoken_line, &held).ends_with(" Held stable."));
    let defaults = params_with(BIQUAD.params, &[]);
    assert_eq!(
        spoken(spoken_line, &defaults),
        "Biquad, all-pass shape, poles at radius 0.00."
    );
}

/// A swap takes the filter's state and the knobs' glides (ADR-0022), and a
/// module of another kind is refused.
#[test]
fn copy_state_takes_the_filter() {
    let values = low_pass(500.0, 2.0);
    let input = sine(300.0, 0.5, 0.05);
    let mut first = biquad(&knobs(values));
    run(&mut first, &input, &quiet_jacks(input.len()), 64);
    let mut second = biquad(&[]);
    assert!(second.copy_state_from(&first));
    let tail = sine(300.0, 0.5, 0.01);
    let a = run(&mut first, &tail, &quiet_jacks(tail.len()), 64);
    let b = run(&mut second, &tail, &quiet_jacks(tail.len()), 64);
    assert_eq!(a, b);
    let kudelma_core::ModuleRole::Dsp(create) = filter::hilbert::HILBERT.role else {
        unreachable!()
    };
    let other = create(&CONFIG);
    assert!(!second.copy_state_from(other.as_ref()));
}

/// A knob reports its glide until it lands, and a reset clears the filter
/// and lands every knob at once.
#[test]
fn a_reset_clears_the_filter_and_lands_the_knobs() {
    let mut module = biquad(&[]);
    module.set_param(Biquad::BACK1, -1.0);
    assert!(module.param_glide(Biquad::BACK1).is_some());
    assert_eq!(module.param_glide(0), None);
    let input = sine(300.0, 0.5, 0.01);
    run(&mut module, &input, &quiet_jacks(input.len()), 64);
    module.reset();
    assert_eq!(module.param_glide(Biquad::BACK1), None);
    let mut displays = [1.0];
    module.displays(&mut displays);
    assert_eq!(displays, [0.0]);
    let silence = run(&mut module, &[0.0; 16], &quiet_jacks(16), 16);
    assert!(silence.iter().all(|&y| y == 0.0), "{silence:?}");
}

/// A NaN on a jack reads as the knob's default, so the filter stays finite.
#[test]
fn a_nan_jack_reads_as_the_default() {
    assert_eq!(
        within(Biquad::FORWARD0, f32::NAN),
        BIQUAD.params[Biquad::FORWARD0].default
    );
    let input = vec![1.0; 16];
    let mut jacks = quiet_jacks(input.len());
    jacks[3] = vec![f32::NAN; input.len()];
    let out = run(&mut biquad(&[]), &input, &jacks, 16);
    assert!(out.iter().all(|y| y.is_finite()), "{out:?}");
}
