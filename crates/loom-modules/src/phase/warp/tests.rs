use super::*;
use crate::phase::{PHASE_TRIGGER, REVERSE};
use loom_core::testing::run;
use loom_dsp::phase::LAST;

/// Whether a gate output is high. A module's own gate outputs are exactly 0
/// or 1, so a midpoint reads them; a gate input is read with
/// `GateReader` instead (ADR-0068).
fn output_high(value: f32) -> bool {
    value > 0.5
}

/// Runs a module of `descriptor` over `phase` in one block, with its parameters
/// at `params`, and returns its output.
fn process(descriptor: &ModuleDescriptor, params: &[(usize, f32)], phase: &[f32]) -> Vec<f32> {
    let ModuleRole::Dsp(create) = descriptor.role else {
        unreachable!()
    };
    let mut module = create(&ModuleConfig {
        sample_rate: 48_000.0,
        max_block: phase.len(),
    });
    for &(index, value) in params {
        module.set_param(index, value);
    }
    module.reset();
    let mut out = vec![0.0; phase.len()];
    run(module.as_mut(), 48_000.0, &[phase], &[true], &mut [&mut out], &[]);
    out
}

/// Phase Warp over `phase`.
fn warped(shape: f32, amount: f32, phase: &[f32]) -> Vec<f32> {
    process(&WARP, &[(PhaseWarp::SHAPE, shape), (PhaseWarp::AMOUNT, amount)], phase)
}

/// `cycles` cycles of a rising phase, `frames` each.
fn ramp(frames: usize, cycles: usize) -> Vec<f32> {
    (0..frames * cycles)
        .map(|i| (i % frames) as f32 / frames as f32)
        .collect()
}

/// The frames where Phase Trigger fires on `phase`.
fn fires(phase: &[f32]) -> Vec<usize> {
    let out = process(&PHASE_TRIGGER, &[], phase);
    (0..out.len()).filter(|&i| output_high(out[i])).collect()
}

/// Each choice plays its own curve, by the theory of loom-dsp.
#[test]
fn each_shape_plays_its_curve() {
    let phase = ramp(100, 1);
    for (choice, curve) in [
        (0.0, warp::bend as fn(f32, f32) -> f32),
        (1.0, warp::s_curve),
        (2.0, warp::skew),
    ] {
        for amount in [-1.0, -0.3, 0.8] {
            let expected: Vec<f32> = phase.iter().map(|&p| curve(p, amount)).collect();
            assert_eq!(warped(choice, amount, &phase), expected, "shape {choice} at {amount}");
        }
    }
}

/// At amount 0, the default, the phase passes through bit for bit.
#[test]
fn amount_zero_passes_the_phase() {
    let phase = ramp(977, 2);
    for shape in [0.0, 1.0, 2.0] {
        assert_eq!(warped(shape, 0.0, &phase), phase);
    }
}

/// The wraps stay where they were, at every shape and end of the knob, on a
/// phase that rises and one that falls, up to the stated speed.
#[test]
fn the_wraps_stay_where_they_were() {
    for frames in [17, 100, 4_801] {
        let rising = ramp(frames, 5);
        let falling = process(&REVERSE, &[], &rising);
        for phase in [&rising, &falling] {
            for shape in [0.0, 1.0, 2.0] {
                for amount in [-1.0, -0.5, 0.5, 1.0] {
                    assert_eq!(
                        fires(&warped(shape, amount, phase)),
                        fires(phase),
                        "shape {shape} at {amount}, {frames} frames"
                    );
                }
            }
        }
    }
}

/// Two Warps in a row with opposite amounts give the phase back, for Bend and
/// for S-curve.
#[test]
fn the_opposite_amount_undoes_it() {
    let phase = ramp(1_000, 1);
    for shape in [0.0, 1.0] {
        let there = warped(shape, 0.7, &phase);
        for (back, &p) in warped(shape, -0.7, &there).iter().zip(&phase) {
            assert!((back - p).abs() < 1e-6, "shape {shape} at {p}: {back}");
        }
    }
}

/// No output is 1, which is the same place as 0: not at the last values before
/// 1, where a curve can round up, nor at the mirror's top.
#[test]
fn no_output_reaches_one() {
    let mut last = LAST;
    let edge: Vec<f32> = (0..1_000)
        .map(|_| {
            last = last.next_down();
            last.next_up()
        })
        .collect();
    for shape in [0.0, 1.0, 2.0] {
        for amount in [-1.0, -0.5, 0.0, 0.5, 1.0] {
            let out = warped(shape, amount, &edge);
            assert!(out.iter().all(|x| (0.0..1.0).contains(x)), "shape {shape} at {amount}");
        }
    }
    assert_eq!(process(&MIRROR, &[], &[0.5, -0.5, 1.5]), [LAST; 3]);
}

/// Bad phases and amounts keep the output in range.
#[test]
fn bad_values_stay_in_range() {
    let bad = [f32::NAN, f32::INFINITY, -f32::INFINITY, f32::MAX, -f32::MAX, -0.25];
    for out in [warped(0.0, 0.5, &bad), process(&MIRROR, &[], &bad)] {
        assert_eq!(out[..3], [0.0; 3]);
        assert!(out.iter().all(|x| (0.0..1.0).contains(x)), "{out:?}");
    }
    assert_eq!(warped(0.0, f32::NAN, &[0.25]), [0.25]);
    assert_eq!(warped(f32::NAN, 0.5, &[0.25]), [warp::bend(0.25, 0.5)]);
}

/// The amount glides over 5 ms, so a turned knob does not jump the phase.
#[test]
fn the_amount_glides() {
    let mut module = PhaseWarp::new(&ModuleConfig {
        sample_rate: 48_000.0,
        max_block: 512,
    });
    module.reset();
    module.set_param(PhaseWarp::AMOUNT, 1.0);
    let phase = [0.5; 512];
    let mut out = [0.0; 512];
    run(&mut module, 48_000.0, &[&phase], &[true], &mut [&mut out], &[]);
    let step = out.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    assert!(step < 0.01, "a step of {step}");
    assert!((out[511] - warp::bend(0.5, 1.0)).abs() < 1e-3);
}

/// The readouts are the output at a quarter and three quarters, as it
/// played last, and the picture on the tile is the curve of the knobs.
#[test]
fn the_readouts_and_the_picture_show_the_curve() {
    let mut module = PhaseWarp::new(&ModuleConfig {
        sample_rate: 48_000.0,
        max_block: 512,
    });
    let mut shown = [9.0; 2];
    module.displays(&mut shown);
    assert_eq!(shown, [0.25, 0.75]);
    module.set_param(PhaseWarp::SHAPE, 2.0);
    module.set_param(PhaseWarp::AMOUNT, 1.0);
    module.reset();
    module.displays(&mut shown);
    assert_eq!(shown, [warp::skew(0.25, 1.0), warp::skew(0.75, 1.0)]);
    // Part way through a glide they show where it is, not where it goes.
    module.set_param(PhaseWarp::AMOUNT, -1.0);
    let mut out = [0.0; 48];
    run(&mut module, 48_000.0, &[&[0.25; 48]], &[true], &mut [&mut out], &[]);
    module.displays(&mut shown);
    assert_eq!(shown[0], out[47]);
    assert!(shown[0] > warp::skew(0.25, 1.0) && shown[0] < warp::skew(0.25, -1.0));
    assert_eq!(warp_preview(&[0.0, 0.5], 0.25), warp::bend(0.25, 0.5));
    assert!(
        warp_preview(&[0.0, 0.0], 1.0) > 0.99,
        "the right end is the end of the cycle"
    );
}

/// Mirror goes up in the first half of the cycle and back in the second.
#[test]
fn a_mirror_goes_up_and_back() {
    assert_eq!(
        process(&MIRROR, &[], &[0.0, 0.125, 0.25, 0.75, 0.875, 1.0, 1.25]),
        [0.0, 0.25, 0.5, 0.5, 0.25, 0.0, 0.5]
    );
}

/// A mirrored phase never wraps while its input moves smoothly, so Phase
/// Trigger fires on its first frame only, where it starts at 0. A jump of the
/// input is still a jump.
#[test]
fn a_mirror_does_not_wrap() {
    for frames in [17, 1_000] {
        assert_eq!(fires(&process(&MIRROR, &[], &ramp(frames, 3))), [0]);
    }
    let mut jumps = ramp(1_000, 1);
    jumps.truncate(450);
    jumps.extend(ramp(1_000, 1));
    assert_eq!(fires(&process(&MIRROR, &[], &jumps)), [0, 450]);
}
