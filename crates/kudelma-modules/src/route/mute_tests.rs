use super::mute::{MUTE, Mute, sine_law};
use kudelma_core::testing::run;
use kudelma_core::{Module, ModuleConfig, ModuleRole};

const RATE: f32 = 48_000.0;

/// A Mute with these parameters, as the `Controller` starts one.
fn mute(params: &[(usize, f32)]) -> Box<dyn Module> {
    let ModuleRole::Dsp(create) = MUTE.role else {
        unreachable!()
    };
    let mut m = create(&ModuleConfig {
        sample_rate: RATE,
        max_block: 4_096,
    });
    for &(index, value) in params {
        m.set_param(index, value);
    }
    m.reset();
    m
}

/// The output for `input` and `gate`, with the gate patched or not.
fn process(m: &mut dyn Module, input: &[f32], gate: &[f32], patched: bool) -> Vec<f32> {
    let mut out = vec![0.0; input.len()];
    run(m, RATE, &[input, gate], &[true, patched], &mut [&mut out], &[]);
    out
}

/// Turning the button on fades the gain down over the fade out time, and
/// off fades it back over the fade in time, each along the sine law: the
/// progress moves in a straight line and the gain is `sin(progress × π/2)`
/// (spec).
#[test]
fn mute_fades_out_and_in_along_the_sine_law() {
    // 10 frames of fade out and 20 of fade in.
    let mut m = mute(&[(Mute::FADE_OUT, 10.0 / RATE), (Mute::FADE_IN, 20.0 / RATE)]);
    // Playing first, so the mute is a change and not the starting state.
    assert_eq!(process(m.as_mut(), &[1.0], &[0.0], false), [1.0]);
    m.set_param(Mute::MUTE, 1.0);
    let out = process(m.as_mut(), &[1.0; 12], &[0.0; 12], false);
    for (i, value) in out.iter().enumerate() {
        let progress = (1.0 - (i + 1) as f32 / 10.0).max(0.0);
        let want = sine_law(progress);
        assert!((value - want).abs() < 1e-5, "frame {i}: {value}, want {want}");
    }
    // Float steps of 0.1 may leave a last sliver; the frame after is exact.
    assert!(out[9] < 1e-5 && out[10] == 0.0, "silent once the fade out ends");
    m.set_param(Mute::MUTE, 0.0);
    let out = process(m.as_mut(), &[1.0; 22], &[0.0; 22], false);
    for (i, value) in out.iter().enumerate() {
        let want = sine_law(((i + 1) as f32 / 20.0).min(1.0));
        assert!((value - want).abs() < 1e-5, "frame {i}: {value}, want {want}");
    }
    assert!(
        out[19] > 1.0 - 1e-5 && out[20] == 1.0,
        "full gain once the fade in ends"
    );
}

/// The sine law gives exactly 0 and 1 at its ends, the middle of a fade at
/// `sin(π/4)`, and rises all the way (spec).
#[test]
fn the_sine_law_meets_its_ends_exactly() {
    assert_eq!(sine_law(0.0), 0.0);
    assert_eq!(sine_law(1.0), 1.0);
    assert!((sine_law(0.5) - core::f32::consts::FRAC_1_SQRT_2).abs() < 1e-6);
    let mut last = 0.0;
    for i in 1..=100 {
        let gain = sine_law(i as f32 / 100.0);
        assert!(gain > last, "rises at {i}");
        last = gain;
    }
}

/// A fade that turns back part way takes the time for the distance left,
/// which depends on the way it goes: from progress `x`, down takes
/// `x × fade_out` and up takes `(1 − x) × fade_in` (spec). Both turn at
/// `x = 0.25`.
#[test]
fn a_turned_fade_takes_the_time_for_the_distance_left() {
    // 40 frames of fade out, 80 of fade in.
    let params = [(Mute::FADE_OUT, 40.0 / RATE), (Mute::FADE_IN, 80.0 / RATE)];

    // Up to 0.25 from silence, then down: 0.25 × 40 = 10 frames.
    let mut m = mute(&params);
    assert_eq!(process(m.as_mut(), &[1.0], &[1.0], true), [0.0], "starts muted");
    let out = process(m.as_mut(), &[1.0; 20], &[0.0; 20], true);
    assert!((out[19] - sine_law(0.25)).abs() < 1e-5, "{out:?}");
    let out = process(m.as_mut(), &[1.0; 11], &[1.0; 11], true);
    assert!(out[8] > 1e-4, "{out:?}");
    assert!(out[9] < 1e-5 && out[10] == 0.0, "down in 10 frames: {out:?}");

    // Down to 0.25 from playing, then up: 0.75 × 80 = 60 frames.
    let mut m = mute(&params);
    assert_eq!(process(m.as_mut(), &[1.0], &[0.0], true), [1.0], "starts playing");
    let out = process(m.as_mut(), &[1.0; 30], &[1.0; 30], true);
    assert!((out[29] - sine_law(0.25)).abs() < 1e-5, "{out:?}");
    let out = process(m.as_mut(), &[1.0; 61], &[0.0; 61], true);
    assert!(out[58] < 0.9999, "{out:?}");
    assert!(out[59] > 1.0 - 1e-5 && out[60] == 1.0, "up in 60 frames: {out:?}");
}

/// While a cable is in the gate, the gate decides over the button: high
/// mutes and low plays, whatever the button says (spec; naming rule 16).
#[test]
fn a_connected_gate_decides_over_the_button() {
    let mut m = mute(&[(Mute::FADE_OUT, 0.0), (Mute::FADE_IN, 0.0)]);
    let out = process(m.as_mut(), &[1.0; 4], &[0.0, 1.0, 1.0, 0.0], true);
    assert_eq!(out, [1.0, 0.0, 0.0, 1.0]);
    let mut m = mute(&[(Mute::FADE_OUT, 0.0), (Mute::FADE_IN, 0.0), (Mute::MUTE, 1.0)]);
    let out = process(m.as_mut(), &[1.0; 3], &[0.0, 1.0, 0.0], true);
    assert_eq!(out, [1.0, 0.0, 1.0], "a low gate plays with the button on");
}

/// With the gate pulled, the button decides again, and a gate value that
/// would mute is not read (spec; ADR-0043, switched input).
#[test]
fn a_pulled_gate_gives_the_button_back() {
    let mut m = mute(&[(Mute::FADE_OUT, 0.0), (Mute::FADE_IN, 0.0)]);
    let out = process(m.as_mut(), &[1.0; 3], &[1.0; 3], false);
    assert_eq!(out, [1.0; 3], "an unconnected gate is not read");
    m.set_param(Mute::MUTE, 1.0);
    let out = process(m.as_mut(), &[1.0; 3], &[0.0; 3], false);
    assert_eq!(out, [0.0; 3]);
    // Connected again, high, then pulled: the gate decides from its first
    // frame, and the button after.
    m.set_param(Mute::MUTE, 0.0);
    let out = process(m.as_mut(), &[1.0; 2], &[1.0; 2], true);
    assert_eq!(out, [0.0; 2]);
    let out = process(m.as_mut(), &[1.0; 2], &[1.0; 2], false);
    assert_eq!(out, [1.0; 2]);
}

/// A mute that ends before its fade does turns back from where the gain is,
/// with no jump (spec).
#[test]
fn a_mute_that_returns_turns_round_without_a_jump() {
    let mut m = mute(&[(Mute::FADE_OUT, 10.0 / RATE), (Mute::FADE_IN, 10.0 / RATE)]);
    // Playing on the first frame, then muted for four frames, then not.
    let gate = [0.0, 1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0];
    let out = process(m.as_mut(), &[1.0; 9], &gate, true);
    assert_eq!(out[0], 1.0);
    // The steepest step of a 10-frame sine fade is sin(π/20), at the silent end.
    let steepest = (core::f32::consts::PI / 20.0).sin();
    for pair in out.windows(2) {
        assert!((pair[1] - pair[0]).abs() <= steepest + 1e-6, "{out:?}");
    }
    assert!(out[4] < 1.0 && out[4] < out[8], "it turned back up from part way");
}

/// While muted, the output is exactly 0, even for an infinite input (spec).
#[test]
fn muted_output_is_exactly_zero_for_infinite_input() {
    let mut m = mute(&[(Mute::FADE_OUT, 0.0), (Mute::FADE_IN, 0.0), (Mute::MUTE, 1.0)]);
    let out = process(m.as_mut(), &[f32::INFINITY, f32::NAN], &[0.0; 2], false);
    let bits: Vec<u32> = out.iter().map(|v| v.to_bits()).collect();
    assert_eq!(bits, [0, 0], "exactly +0.0, not NaN");
}

/// A Mute added with its button on starts silent, with no fade from loud
/// (live patching, rule 7).
#[test]
fn a_mute_made_on_starts_silent() {
    let mut m = mute(&[(Mute::MUTE, 1.0)]);
    let out = process(m.as_mut(), &[1.0; 2], &[0.0; 2], false);
    assert_eq!(out, [0.0, 0.0]);
}

/// A gate high from the first frame mutes from the first frame: the gain
/// takes its first target at once, with no fade from loud (live patching,
/// rule 7).
#[test]
fn a_gate_high_from_the_start_is_silent_from_the_start() {
    let mut m = mute(&[]);
    let out = process(m.as_mut(), &[1.0; 4], &[1.0; 4], true);
    assert_eq!(out, [0.0; 4]);
}

/// A reset part way through a fade moves at once to the state the button
/// gives, with no fade (live patching, rule 7).
#[test]
fn a_reset_mid_fade_moves_at_once() {
    let mut m = mute(&[(Mute::FADE_OUT, 100.0 / RATE), (Mute::FADE_IN, 100.0 / RATE)]);
    assert_eq!(process(m.as_mut(), &[1.0], &[0.0], false), [1.0]);
    m.set_param(Mute::MUTE, 1.0);
    let out = process(m.as_mut(), &[1.0; 10], &[0.0; 10], false);
    assert!(out[9] > 0.5, "still fading: {out:?}");
    m.reset();
    assert_eq!(process(m.as_mut(), &[1.0; 2], &[0.0; 2], false), [0.0, 0.0]);
}

/// The output is the same whether the module runs a frame at a time or in
/// one block, through a fade out and a fade in (hard rule 2).
#[test]
fn mute_does_not_depend_on_the_block_size() {
    let gate: Vec<f32> = (0..300)
        .map(|i| if (40..160).contains(&i) { 1.0 } else { 0.0 })
        .collect();
    let input: Vec<f32> = (0..300).map(|i| (i as f32 * 0.07).sin()).collect();
    let params = [(Mute::FADE_OUT, 50.0 / RATE), (Mute::FADE_IN, 90.0 / RATE)];
    let mut whole = mute(&params);
    let block = process(whole.as_mut(), &input, &gate, true);
    let mut single = mute(&params);
    let frames: Vec<f32> = (0..300)
        .flat_map(|i| process(single.as_mut(), &input[i..=i], &gate[i..=i], true))
        .collect();
    assert_eq!(block, frames);
}

/// The `muted` display is what decides now, for the button on the tile: the
/// gate while a cable is in it, and the button when it is pulled. It follows
/// a gate that falls.
#[test]
fn the_display_shows_what_decides_now() {
    let mut m = mute(&[]);
    let muted = |m: &mut dyn Module, gate: f32, patched: bool| {
        process(m, &[1.0; 4], &[gate; 4], patched);
        let mut values = [f32::NAN; 1];
        m.displays(&mut values);
        values[0]
    };
    assert_eq!(muted(m.as_mut(), 1.0, true), 1.0, "a high gate mutes");
    assert_eq!(muted(m.as_mut(), 0.0, true), 0.0, "a gate that falls plays");
    m.set_param(Mute::MUTE, 1.0);
    assert_eq!(muted(m.as_mut(), 0.0, true), 0.0, "the gate decides over the button");
    assert_eq!(muted(m.as_mut(), 0.0, false), 1.0, "pulled, the button decides");
}
