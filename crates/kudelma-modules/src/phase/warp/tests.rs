use super::*;
use crate::phase::test_support::{backward, outputs, ramp, wraps};
use kudelma_core::testing::run;
use kudelma_dsp::phase::LAST;

/// The first output of `descriptor` over `phase`, with its parameters at
/// `params`.
fn process(descriptor: &'static ModuleDescriptor, params: &[(usize, f32)], phase: &[f32]) -> Vec<f32> {
    outputs(descriptor, params, &[(0, phase)]).swap_remove(0)
}

/// Phase Warp over `phase`.
fn warped(shape: f32, amount: f32, phase: &[f32]) -> Vec<f32> {
    process(&WARP, &[(PhaseWarp::SHAPE, shape), (PhaseWarp::AMOUNT, amount)], phase)
}

/// Each choice plays its own curve, by the theory of kudelma-dsp.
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
        let falling = backward(&rising);
        for phase in [&rising, &falling] {
            for shape in [0.0, 1.0, 2.0] {
                for amount in [-1.0, -0.5, 0.5, 1.0] {
                    assert_eq!(
                        wraps(&warped(shape, amount, phase)),
                        wraps(phase),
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
    let mut fired = [0.0; 512];
    run(
        &mut module,
        48_000.0,
        &[&phase],
        &[true],
        &mut [&mut out, &mut fired],
        &[],
    );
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
    let mut shown = [9.0; 3];
    module.displays(&mut shown);
    assert_eq!(shown, [0.25, 0.75, 0.0]);
    module.set_param(PhaseWarp::SHAPE, 2.0);
    module.set_param(PhaseWarp::AMOUNT, 1.0);
    module.reset();
    module.displays(&mut shown);
    assert_eq!(shown[..2], [warp::skew(0.25, 1.0), warp::skew(0.75, 1.0)]);
    // Part way through a glide they show where it is, not where it goes.
    module.set_param(PhaseWarp::AMOUNT, -1.0);
    let mut out = [0.0; 48];
    let mut fired = [0.0; 48];
    run(
        &mut module,
        48_000.0,
        &[&[0.25; 48]],
        &[true],
        &mut [&mut out, &mut fired],
        &[],
    );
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

/// A mirrored phase never wraps while its input moves smoothly, so a wrap
/// detector fires on its first frame only, where it starts at 0. A jump of the
/// input is still a jump.
#[test]
fn a_mirror_does_not_wrap() {
    for frames in [17, 1_000] {
        assert_eq!(wraps(&process(&MIRROR, &[], &ramp(frames, 3))), [0]);
    }
    let mut jumps = ramp(1_000, 1);
    jumps.truncate(450);
    jumps.extend(ramp(1_000, 1));
    assert_eq!(wraps(&process(&MIRROR, &[], &jumps)), [0, 450]);
}

/// Turn at 100% passes the wrapped phase and at 0% runs it backward, bit for
/// bit, and at the default it is the plain mirror.
#[test]
fn the_ends_of_turn_are_exact() {
    let mut phase = ramp(977, 2);
    phase.extend([1.25, -0.25, 1000.75, f32::NAN, f32::INFINITY, -1e-9]);
    let clean: Vec<f32> = phase
        .iter()
        .map(|&p| if p.is_finite() { wrap(p) } else { 0.0 })
        .collect();
    let turned = |turn| process(&MIRROR, &[(PhaseMirror::TURN, turn)], &phase);
    assert_eq!(turned(1.0), clean);
    assert_eq!(turned(0.0), backward(&clean));
    let mirrored: Vec<f32> = phase.iter().map(|&p| warp::mirror(p)).collect();
    assert_eq!(turned(0.5), mirrored);
    assert_eq!(process(&MIRROR, &[], &phase), mirrored);
}

/// A Turn that sweeps while the phase runs keeps the output inside the cycle,
/// and it glides, so a turned knob does not jump the phase.
#[test]
fn turn_glides_inside_the_cycle() {
    let mut player = crate::phase::test_support::Player::new(&MIRROR, &[], 64);
    let still = [0.3; 1_024];
    player.play(&[(0, &still[..64])]);
    player.set(PhaseMirror::TURN, 1.0);
    player.play(&[(0, &still)]);
    let out = &player.outputs[0];
    let step = out.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    assert!(step < 0.02, "a step of {step}");
    assert!((out[1_087] - 0.3).abs() < 1e-3);
    for (turn, phase) in (0..=100).zip(ramp(101, 1)) {
        for p in ramp(97, 1).into_iter().chain([phase, LAST]) {
            let out = warp::turn(p, turn as f32 / 100.0);
            assert!((0.0..1.0).contains(&out), "turn {turn}, phase {p}: {out}");
        }
        if turn > 0 {
            assert!(
                warp::turn((turn as f32 / 100.0).min(LAST), turn as f32 / 100.0) > 0.999,
                "turn {turn}"
            );
        }
    }
}

/// The face reads the last finite phase of a block and the output there, so
/// it reads the same in one block as frame by frame, and a block with no
/// finite phase leaves it as it was.
#[test]
fn the_mirrors_face_reads_the_last_finite_phase() {
    let phase = [0.1, 0.25, f32::NAN];
    let shown = |blocks: &[&[f32]]| {
        let ModuleRole::Dsp(create) = MIRROR.role else {
            unreachable!()
        };
        let mut m = create(&kudelma_core::ModuleConfig {
            sample_rate: 48_000.0,
            max_block: 3,
        });
        for block in blocks {
            let mut outs = vec![vec![0.0; block.len()]; MIRROR.outputs.len()];
            let mut refs: Vec<&mut [f32]> = outs.iter_mut().map(Vec::as_mut_slice).collect();
            run(m.as_mut(), 48_000.0, &[block], &[true], &mut refs, &[]);
        }
        let mut values = [0.0; 3];
        m.displays(&mut values);
        [values[0], values[1]]
    };
    assert_eq!(shown(&[&phase]), [0.25, 0.5]);
    assert_eq!(shown(&[&phase[..1], &phase[1..2], &phase[2..]]), [0.25, 0.5]);
}
