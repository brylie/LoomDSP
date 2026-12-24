//! Tests of the LFO's Skew (p1-modules.md, LFO, Skew).

use super::tests::{made, play_all};
use super::*;

/// A free LFO at `rate` Hz with `shape` and `skew`, run for `frames` in
/// blocks of `block`. Returns every output.
fn skewed(rate: f32, shape: f32, skew: f32, frames: usize, block: usize) -> [Vec<f32>; 5] {
    let mut m = made([0.0, rate, 1.0, shape], block);
    m.set_param(Lfo::SKEW, skew);
    m.reset();
    let silence = vec![0.0; frames];
    play_all(m.as_mut(), &silence, &silence, false, block)
}

/// Skew holds no state: the output is the same, bit for bit, whatever the
/// block size, on every shape.
#[test]
fn skew_is_the_same_at_every_block_size() {
    for shape in 0..5 {
        let one = skewed(40.0, shape as f32, 0.7, 2_400, 1);
        for block in [77, 512] {
            let other = skewed(40.0, shape as f32, 0.7, 2_400, block);
            for (a, b) in one.iter().zip(&other) {
                assert!(
                    a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits()),
                    "shape {shape}, block {block}"
                );
            }
        }
    }
}

/// Skew 0 is the wave as it was, bit for bit, so saved patches play the same.
#[test]
fn skew_zero_is_the_plain_wave() {
    for shape in 0..5u8 {
        let outs = skewed(40.0, f32::from(shape), 0.0, 1_200, 64);
        for (value, phase) in outs[0].iter().zip(&outs[4]) {
            let p = f64::from(*phase);
            let wave = Lfo::wave(shape, p, 0.5);
            assert!((value - wave).abs() < 1e-6, "shape {shape}");
        }
    }
}

/// A negative skew makes the sine reach its top sooner after the trough, a
/// positive one later; the phase output does not move.
#[test]
fn skew_moves_where_the_top_falls() {
    // At 1 Hz, one cycle is 48,000 frames.
    let top = |skew: f32| {
        let outs = skewed(1.0, 0.0, skew, 48_000, 512);
        let at = outs[0]
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map_or(0, |(i, _)| i);
        (at, outs[4].clone())
    };
    let ((early, phase_a), (middle, phase_b), (late, _)) = (top(-0.5), top(0.0), top(0.5));
    assert!(early < middle && middle < late, "{early} {middle} {late}");
    assert_eq!(phase_a, phase_b);
}

/// At 50 Hz the skew is held to 95%, so the falling side of a fully skewed
/// triangle still takes a few samples: no one-sample drop.
#[test]
fn a_fast_skew_keeps_its_edge_a_slope() {
    let outs = skewed(50.0, 1.0, 1.0, 4_800, 64);
    let steepest = outs[0].windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    // The fall of 2 over 2.5% of a 960-frame cycle is 24 frames: under 0.1 a frame.
    assert!(steepest < 0.1, "{steepest}");
    assert!(skew_limit(50.0) > 0.949 && skew_limit(50.0) < 0.951);
    assert!(skew_limit(1.0) > 0.998);
}

/// A slow triangle at full skew is a ramp: half way through its rise it is at
/// half its height.
#[test]
fn a_slow_full_skew_turns_a_triangle_into_a_ramp() {
    let corner = skew_corner(1.0, skew_limit(0.1));
    // From the trough at phase 0.75, half a cycle later is phase 0.25.
    assert!(Lfo::wave(1, 0.25, corner).abs() < 1e-3);
    assert!((Lfo::wave(1, 0.5, corner) - 0.5).abs() < 1e-3);
}

/// Skew glides over 5 ms and reports its glide, as Amount and Offset do.
#[test]
fn skew_glides() {
    let mut m = made([0.0, 1.0, 1.0, 0.0], 64);
    m.set_param(Lfo::SKEW, 0.8);
    let silence = vec![0.0; 64];
    play_all(m.as_mut(), &silence, &silence, false, 64);
    let gliding = m.param_glide(Lfo::SKEW).expect("gliding");
    assert!(gliding > 0.0 && gliding < 0.8, "{gliding}");
}
