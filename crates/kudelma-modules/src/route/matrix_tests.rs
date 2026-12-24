use super::matrix::{MATRIX, Matrix};
use kudelma_core::testing::run;
use kudelma_core::{Module, ModuleConfig, ModuleRole};

const RATE: f32 = 48_000.0;

/// The index of the parameter named `name`, looked up in the descriptor.
fn param(name: &str) -> usize {
    MATRIX
        .params
        .iter()
        .position(|spec| spec.name == name)
        .unwrap_or_else(|| panic!("no parameter {name}"))
}

/// A Matrix with these parameters, as the `Controller` starts one.
fn matrix(params: &[(usize, f32)]) -> Box<dyn Module> {
    let ModuleRole::Dsp(create) = MATRIX.role else {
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

/// The four outputs for four inputs, a `rotate`, and a `reset`, all as long
/// as `rotate`.
fn process(m: &mut dyn Module, ins: [&[f32]; 4], rotate: &[f32], reset: &[f32]) -> [Vec<f32>; 4] {
    let mut outs: [Vec<f32>; 4] = std::array::from_fn(|_| vec![0.0; rotate.len()]);
    let [a, b, c, d] = &mut outs;
    run(
        m,
        RATE,
        &[ins[0], ins[1], ins[2], ins[3], rotate, reset],
        &[true; 6],
        &mut [a, b, c, d],
        &[],
    );
    outs
}

/// One frame with inputs 1, 2, 3, 4 on in1 to in4, and the given edges.
fn frame(m: &mut dyn Module, rotate: f32, reset: f32) -> [f32; 4] {
    let outs = process(m, [&[1.0], &[2.0], &[3.0], &[4.0]], &[rotate], &[reset]);
    std::array::from_fn(|o| outs[o][0])
}

/// A new Matrix passes each input to its own output, and nothing else (spec).
#[test]
fn a_new_matrix_passes_each_input_to_its_own_output() {
    let mut m = matrix(&[]);
    assert_eq!(frame(m.as_mut(), 0.0, 0.0), [1.0, 2.0, 3.0, 4.0]);
}

/// A crossing's level scales its input in its output, as a Mixer's level
/// does, and a muted crossing fades out of it over 5 ms.
#[test]
fn a_crossing_is_a_mixer_strip() {
    let mut m = matrix(&[(param("in1_to_out2"), 0.5)]);
    assert_eq!(frame(m.as_mut(), 0.0, 0.0), [1.0, 2.5, 3.0, 4.0]);
    m.set_param(param("mute_in2_to_out2"), 1.0);
    // 5 ms is 240 frames; the mute's smoother is well down after 2000.
    let ones = vec![0.0; 2_000];
    let outs = process(
        m.as_mut(),
        [&vec![1.0; 2_000], &vec![2.0; 2_000], &ones, &ones],
        &ones,
        &ones,
    );
    let last = outs[1][1_999];
    assert!((last - 0.5).abs() < 1e-3, "in 2 muted out of out 2: {last}");
    assert!(outs[1][0] > 2.0, "the mute fades, it does not jump");
}

/// Each `rotate` edge moves every row one output to the right, wrapping from
/// Out 4 to Out 1, and four come back to the start (spec).
#[test]
fn rotate_moves_every_row_one_output_right() {
    let mut m = matrix(&[(Matrix::FADE, 0.0)]);
    assert_eq!(frame(m.as_mut(), 1.0, 0.0), [4.0, 1.0, 2.0, 3.0]);
    assert_eq!(
        frame(m.as_mut(), 0.0, 0.0),
        [4.0, 1.0, 2.0, 3.0],
        "a held gate is one edge"
    );
    assert_eq!(frame(m.as_mut(), 1.0, 0.0), [3.0, 4.0, 1.0, 2.0]);
    frame(m.as_mut(), 0.0, 0.0);
    frame(m.as_mut(), 1.0, 0.0);
    frame(m.as_mut(), 0.0, 0.0);
    assert_eq!(
        frame(m.as_mut(), 1.0, 0.0),
        [1.0, 2.0, 3.0, 4.0],
        "four steps come back"
    );
}

/// The rotation carries each crossing's settings with it: a level set on
/// "In 1 to out 2" feeds Out 3 after one step.
#[test]
fn a_rotation_carries_the_settings_of_each_row() {
    let mut m = matrix(&[(Matrix::FADE, 0.0), (param("in1_to_out2"), 0.5)]);
    assert_eq!(frame(m.as_mut(), 1.0, 0.0), [4.0, 1.0, 2.5, 3.0]);
}

/// `reset` goes back to no rotation, and comes before a `rotate` edge on the
/// same frame (spec).
#[test]
fn reset_comes_before_rotate() {
    let mut m = matrix(&[(Matrix::FADE, 0.0)]);
    frame(m.as_mut(), 1.0, 0.0);
    frame(m.as_mut(), 0.0, 0.0);
    frame(m.as_mut(), 1.0, 0.0);
    assert_eq!(frame(m.as_mut(), 0.0, 1.0), [1.0, 2.0, 3.0, 4.0], "reset alone");
    frame(m.as_mut(), 1.0, 0.0);
    frame(m.as_mut(), 0.0, 0.0);
    assert_eq!(
        frame(m.as_mut(), 1.0, 1.0),
        [4.0, 1.0, 2.0, 3.0],
        "reset, then rotate, on one frame"
    );
}

/// A rotation crossfades in a straight line over `fade`, and the old and new
/// gains always add up to the whole (spec).
#[test]
fn a_rotation_fades_linearly() {
    let mut m = matrix(&[(Matrix::FADE, 10.0 / RATE)]);
    let zeros = [0.0; 12];
    let mut rotate = [0.0; 12];
    rotate[0] = 1.0;
    let outs = process(m.as_mut(), [&[1.0; 12], &zeros, &zeros, &zeros], &rotate, &zeros);
    for i in 0..12 {
        let moved = ((i + 1) as f32 / 10.0).min(1.0);
        assert!((outs[1][i] - moved).abs() < 1e-5, "frame {i}: out 2 is {}", outs[1][i]);
        assert!(
            (outs[0][i] + outs[1][i] - 1.0).abs() < 1e-5,
            "frame {i}: the parts add up"
        );
    }
    assert_eq!(outs[0][11], 0.0);
    assert_eq!(outs[1][11], 1.0);
}

/// Steps faster than the fade still give gains that add up to the whole, as
/// the weights are divided by their sum (spec).
#[test]
fn fast_steps_keep_the_whole() {
    let mut m = matrix(&[(Matrix::FADE, 100.0 / RATE)]);
    let frames = 200;
    let zeros = vec![0.0; frames];
    let rotate: Vec<f32> = (0..frames).map(|i| if i % 20 < 10 { 1.0 } else { 0.0 }).collect();
    let outs = process(
        m.as_mut(),
        [&vec![1.0; frames], &zeros, &zeros, &zeros],
        &rotate,
        &zeros,
    );
    for i in 0..frames {
        let total: f32 = outs.iter().map(|out| out[i]).sum();
        assert!((total - 1.0).abs() < 1e-5, "frame {i}: {total}");
    }
}

/// An infinite input on a closed crossing does not reach another output as
/// NaN (spec, ADR-0037).
#[test]
fn a_closed_crossing_keeps_an_infinite_input_off() {
    let mut m = matrix(&[]);
    let outs = process(m.as_mut(), [&[1.0], &[f32::INFINITY], &[3.0], &[4.0]], &[0.0], &[0.0]);
    assert_eq!([outs[0][0], outs[2][0], outs[3][0]], [1.0, 3.0, 4.0]);
    assert_eq!(outs[1][0], f32::INFINITY);
}

/// A level reports its glide, as the Mixer's does (ADR-0022).
#[test]
fn a_level_reports_its_glide() {
    let mut m = matrix(&[]);
    let level = param("in3_to_out4");
    m.set_param(level, 1.0);
    frame(m.as_mut(), 0.0, 0.0);
    assert!(m.param_glide(level).is_some());
    assert!(m.param_glide(Matrix::FADE).is_none());
}

/// A new right side copies the left side's rotation, so both sides turn
/// together (spec, Stereo).
#[test]
fn a_copy_keeps_the_rotation() {
    let mut left = matrix(&[(Matrix::FADE, 0.0)]);
    frame(left.as_mut(), 1.0, 0.0);
    let mut right = matrix(&[(Matrix::FADE, 0.0)]);
    assert!(right.copy_state_from(left.as_ref()));
    // The gate is still high on both, so this is no new edge.
    assert_eq!(frame(right.as_mut(), 1.0, 0.0), [4.0, 1.0, 2.0, 3.0]);
    frame(right.as_mut(), 0.0, 0.0);
    frame(left.as_mut(), 0.0, 0.0);
    assert_eq!(frame(right.as_mut(), 1.0, 0.0), frame(left.as_mut(), 1.0, 0.0));
    assert_eq!(frame(right.as_mut(), 0.0, 0.0), [3.0, 4.0, 1.0, 2.0]);
}

/// The displays say the rotation, the rotation a fade leaves, and how far
/// the fade has gone; with no fade, `fading` is the rotation and `mix` is 1
/// (panel-widgets.md, Crossing grid, Rotation).
#[test]
fn the_displays_follow_the_rotation_and_its_fade() {
    let read = |m: &dyn Module| {
        let mut values = [0.0; 3];
        m.displays(&mut values);
        values
    };
    let mut m = matrix(&[(Matrix::FADE, 10.0 / RATE)]);
    assert_eq!(read(m.as_ref()), [0.0, 0.0, 1.0], "at rest");
    let zeros = [0.0; 4];
    let mut rotate = [0.0; 4];
    rotate[0] = 1.0;
    process(m.as_mut(), [&zeros, &zeros, &zeros, &zeros], &rotate, &zeros);
    let [rotation, fading, mix] = read(m.as_ref());
    assert_eq!((rotation, fading), (1.0, 0.0), "in the fade");
    assert!((mix - 0.4).abs() < 1e-5, "four frames of ten: {mix}");
    let rest = [0.0; 8];
    process(m.as_mut(), [&rest, &rest, &rest, &rest], &rest, &rest);
    assert_eq!(read(m.as_ref()), [1.0, 1.0, 1.0], "after the fade");
}
