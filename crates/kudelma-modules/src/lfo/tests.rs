use super::*;
use kudelma_core::param_index;
use kudelma_core::testing::run;

const RATE: f32 = 48_000.0;

/// Runs the LFO with the given parameters (sync, rate, cycles, shape)
/// over `phase_in`, cabled, in blocks of `block` frames. Returns the three
/// outputs.
fn lfo(params: [f32; 4], phase_in: &[f32], block: usize) -> [Vec<f32>; 3] {
    let mut m = made(params, block);
    play(m.as_mut(), phase_in, true, block)
}

/// An LFO with the given parameters, as the `Controller` starts one.
pub(super) fn made(params: [f32; 4], block: usize) -> Box<dyn Module> {
    let ModuleRole::Dsp(create) = LFO.role else {
        unreachable!()
    };
    let mut m = create(&ModuleConfig {
        sample_rate: RATE,
        max_block: block,
    });
    for (index, value) in params.into_iter().enumerate() {
        m.set_param(index, value);
    }
    m.reset();
    m
}

/// Runs `m` over `phase_in`, with or without a cable in `phase`, in blocks
/// of `block` frames. Returns `out`, `out90`, and `phase`.
fn play(m: &mut dyn Module, phase_in: &[f32], cabled: bool, block: usize) -> [Vec<f32>; 3] {
    let reset = vec![0.0; phase_in.len()];
    let [out, out90, _, _, phase] = play_all(m, phase_in, &reset, cabled, block);
    [out, out90, phase]
}

/// Runs `m` over `phase_in` and `reset_in`, with or without a cable in
/// `phase`, in blocks of `block` frames. Returns every output: `out`,
/// `out90`, `out180`, `out270`, and `phase`.
pub(super) fn play_all(
    m: &mut dyn Module,
    phase_in: &[f32],
    reset_in: &[f32],
    cabled: bool,
    block: usize,
) -> [Vec<f32>; 5] {
    let frames = phase_in.len();
    let mut outs: [Vec<f32>; 5] = std::array::from_fn(|_| vec![0.0; frames]);
    for start in (0..frames).step_by(block) {
        let end = (start + block).min(frames);
        let mut slices: Vec<&mut [f32]> = outs.iter_mut().map(|o| &mut o[start..end]).collect();
        run(
            m,
            RATE,
            &[&phase_in[start..end], &reset_in[start..end]],
            &[cabled, true],
            &mut slices,
            &[],
        );
    }
    outs
}

/// Runs a free LFO with no cable in `phase`.
fn free(params: [f32; 4], phase_in: &[f32], block: usize) -> [Vec<f32>; 3] {
    play(made(params, block).as_mut(), phase_in, false, block)
}

/// A free LFO starts at phase 0 and runs one wave per period, whatever its
/// unplugged phase input reads, and the output is the same at any block
/// size.
#[test]
fn free_lfo_ignores_an_unplugged_phase_and_block_size() {
    let params = [0.0, 50.0, 1.0, 0.0];
    let ramp: Vec<f32> = (0..1_000).map(|i| i as f32 / 1_000.0).collect();
    let quiet = vec![0.0; 1_000];
    let [out, _, phase] = free(params, &ramp, 1_000);
    assert_eq!(phase[0], 0.0);
    assert_eq!(out[0], 0.0);
    let [other, _, _] = free(params, &quiet, 77);
    assert_eq!(out, other, "the bar phase changes nothing");
    assert_eq!(free(params, &quiet, 1)[0], out, "block size 1");
}

/// A cable in `phase` drives a free LFO as it drives a synced one, cycles
/// included (ADR-0066).
#[test]
fn a_phase_cable_drives_a_free_lfo() {
    let ramp: Vec<f32> = (0..400).map(|i| i as f32 / 400.0).collect();
    let synced = lfo([1.0, 50.0, 2.0, 0.0], &ramp, 77);
    let cabled = lfo([0.0, 50.0, 2.0, 0.0], &ramp, 77);
    assert_eq!(cabled, synced);
}

/// Pulling the cable from a free LFO runs on from the last phase it used,
/// with no jump, and so does switching from Synced to Free (ADR-0066).
#[test]
fn a_pulled_cable_runs_on_from_the_last_phase() {
    let mut m = made([0.0, 48.0, 1.0, 1.0], 16);
    let [_, _, phase] = play(m.as_mut(), &[0.25; 16], true, 16);
    assert_eq!(phase[15], 0.25);
    let [_, _, phase] = play(m.as_mut(), &[0.9; 2], false, 16);
    // 48 Hz at 48 kHz is a thousandth of a cycle a frame.
    assert_eq!(phase[0], 0.25, "it starts where the cable left it");
    assert!((phase[1] - 0.251).abs() < 1e-6, "{}", phase[1]);

    let mut m = made([1.0, 48.0, 1.0, 1.0], 16);
    let [_, _, phase] = play(m.as_mut(), &[0.4; 16], false, 16);
    assert_eq!(phase[15], 0.4, "synced to the bar phase");
    m.set_param(param_index!(LFO, "sync"), 0.0);
    let [_, _, phase] = play(m.as_mut(), &[0.9; 2], false, 16);
    assert_eq!(phase[0], 0.4, "Free starts where Synced left it");
    assert!((phase[1] - 0.401).abs() < 1e-6, "{}", phase[1]);
}

/// 50 Hz is 960 frames a wave: check the rate of a free sine.
#[test]
fn free_rate_sets_the_wave_length() {
    let [out, _, _] = free([0.0, 50.0, 1.0, 0.0], &vec![0.0; 2_000], 512);
    // The sine peaks a quarter wave in and returns to 0 after a full wave.
    assert!((out[240] - 1.0).abs() < 1e-3, "{}", out[240]);
    assert!(out[960].abs() < 1e-3, "{}", out[960]);
}

/// Synced with `cycles` 2 gives two waves per input cycle, and out90 is
/// the same wave a quarter ahead: on a sine, a cosine.
#[test]
fn synced_cycles_and_quadrature() {
    let phase_in: Vec<f32> = (0..400).map(|i| (i % 400) as f32 / 400.0).collect();
    let [out, out90, phase] = lfo([1.0, 1.0, 2.0, 0.0], &phase_in, 400);
    assert!(out[0].abs() < 1e-6 && (out90[0] - 1.0).abs() < 1e-6);
    // Two waves in 400 frames: the phase wraps back at 200.
    assert!(phase[199] > 0.98 && phase[200] == 0.0, "{} {}", phase[199], phase[200]);
    assert!(out[200].abs() < 1e-6);
}

/// Each shape is right at four points of the cycle.
#[test]
fn shapes() {
    let at = |shape: f32, p: f32| {
        let [out, _, _] = lfo([1.0, 1.0, 1.0, shape], &[p], 1);
        out[0]
    };
    // Phase 0, a quarter, a half, and three quarters.
    let table: [(f32, [f32; 4]); 5] = [
        (0.0, [0.0, 1.0, 0.0, -1.0]),
        (1.0, [0.0, 1.0, 0.0, -1.0]),
        (2.0, [0.0, 0.5, -1.0, -0.5]),
        (3.0, [0.0, -0.5, 1.0, 0.5]),
        (4.0, [1.0, 1.0, -1.0, -1.0]),
    ];
    for (shape, expected) in table {
        for (p, want) in [0.0, 0.25, 0.5, 0.75].into_iter().zip(expected) {
            assert!(
                (at(shape, p) - want).abs() < 1e-5,
                "shape {shape} at {p}: {}",
                at(shape, p)
            );
        }
    }
}

/// `out180` and `out270` are `out` read at a phase moved by exactly a half
/// and three quarters of a cycle, and `out90` by a quarter, for every shape.
/// The shifted phases go in through a phase cable, so the expected values
/// come from the module's own `out`, not from a copy of the shapes.
#[test]
fn offset_outputs_are_the_wave_at_a_shifted_phase() {
    // Phases in steps of 1/256 and shifts in quarters are exact in `f32`
    // and `f64`, so the comparison can be bit for bit.
    let frames = 256;
    let at = |shift: f64| -> Vec<f32> {
        (0..frames)
            .map(|i| {
                let p = i as f64 / frames as f64 + shift;
                (p - p.floor()) as f32
            })
            .collect()
    };
    let quiet = vec![0.0; frames];
    for shape in 0..5 {
        let params = [1.0, 1.0, 1.0, shape as f32];
        let [out, out90, out180, out270, _] = play_all(made(params, 64).as_mut(), &at(0.0), &quiet, true, 64);
        for (shift, offset) in [(0.25, &out90), (0.5, &out180), (0.75, &out270)] {
            let [shifted, ..] = play_all(made(params, 64).as_mut(), &at(shift), &quiet, true, 64);
            assert_eq!(offset, &shifted, "shape {shape}, {shift} of a cycle");
        }
        // The sine, the triangle, and the square are inverted half a cycle on.
        if matches!(shape, 0 | 1 | 4) {
            for (a, b) in out.iter().zip(&out180) {
                assert!((a + b).abs() < 1e-5, "shape {shape}: {a} and {b}");
            }
        }
    }
}

/// A rising `reset` restarts a free LFO on that frame, at block sizes 1,
/// 77, and 512. A held gate restarts it once, every output reads its offset
/// from phase 0 on the reset frame, and the wave runs on from there. After
/// the gate falls, its next rise restarts the wave again, so the detector
/// re-arms.
#[test]
fn reset_restarts_a_free_lfo_on_its_frame() {
    // 48 Hz: a thousandth of a cycle a frame.
    let params = [0.0, 48.0, 1.0, 2.0];
    let frames = 2_000;
    let quiet = vec![0.0; frames];
    // High from frame 700 to 1500, and again from 1800: two rises.
    let gate: Vec<f32> = (0..frames)
        .map(|i| {
            if (700..1500).contains(&i) || i >= 1_800 {
                1.0
            } else {
                0.0
            }
        })
        .collect();
    let whole = play_all(made(params, 512).as_mut(), &quiet, &gate, false, 512);
    let [out, out90, out180, out270, phase] = &whole;
    assert!((phase[699] - 0.699).abs() < 1e-6, "{}", phase[699]);
    assert_eq!(phase[700], 0.0);
    assert!(
        (phase[1600] - 0.9).abs() < 1e-6,
        "held, not restarted again: {}",
        phase[1600]
    );
    assert!((phase[1200] - 0.5).abs() < 1e-6, "{}", phase[1200]);
    assert!((phase[1799] - 0.099).abs() < 1e-6, "{}", phase[1799]);
    assert_eq!(phase[1_800], 0.0, "the second rise restarts it again");
    // A ramp up at phase 0, a quarter, a half, and three quarters.
    assert_eq!(out[700], 0.0);
    assert_eq!(out90[700], 0.5);
    assert_eq!(out180[700], -1.0);
    assert_eq!(out270[700], -0.5);
    for block in [1, 77] {
        assert_eq!(
            play_all(made(params, block).as_mut(), &quiet, &gate, false, block),
            whole,
            "block {block}"
        );
    }
}

/// A gate high on the first frame of a call counts as a new edge. On a fresh
/// LFO this cannot be seen in the output, because a fresh phase is 0 anyway,
/// so that part only shows the wave starting from 0 under a high gate. After
/// a run, the restart is visible as a jump back to 0.
#[test]
fn a_high_first_frame_resets() {
    let params = [0.0, 48.0, 1.0, 0.0];
    let mut m = made(params, 64);
    play_all(m.as_mut(), &[0.0; 300], &[0.0; 300], false, 64);
    // A new detector counts as low: a fresh LFO fed a high gate resets on
    // its first frame, which reads phase 0 as it would anyway.
    let mut fresh = made(params, 64);
    let [.., phase] = play_all(fresh.as_mut(), &[0.0; 4], &[1.0; 4], false, 64);
    assert_eq!(phase[0], 0.0);
    assert!((phase[3] - 0.003).abs() < 1e-6);
    // After 300 frames, a gate high from the first frame of a call restarts.
    let [.., phase] = play_all(m.as_mut(), &[0.0; 4], &[1.0; 4], false, 64);
    assert_eq!(phase[0], 0.0);
}

/// A gate held high across a switch from Synced to Free, or across a pulled
/// phase cable, restarts the wave once, on its rise. It does not restart it
/// again at the change: the wave runs on from the last phase it used
/// (ADR-0066).
#[test]
fn a_held_reset_does_not_restart_at_a_change_of_source() {
    let frames = 200;
    let high = vec![1.0; frames];
    let ramp: Vec<f32> = (0..frames).map(|i| 0.25 + i as f32 / 1_024.0).collect();
    let last = (frames - 1) as f32 / 1_024.0;
    for (sync, cabled) in [(1.0, false), (0.0, true)] {
        let mut m = made([sync, 48.0, 1.0, 0.0], 64);
        let [.., phase] = play_all(m.as_mut(), &ramp, &high, cabled, 64);
        assert_eq!(phase[0], 0.0, "the rise restarts it");
        assert_eq!(phase[frames - 1], last, "and it goes on at the source's speed");
        // Now it is free, with the gate still high.
        m.set_param(Lfo::SYNC, 0.0);
        let [.., phase] = play_all(m.as_mut(), &ramp, &high, false, 64);
        assert_eq!(phase[0], last, "no restart");
        assert!(phase[1] > phase[0]);
    }
}

/// While the LFO follows a phase, in Synced mode or by a cable, a rising
/// `reset` starts its wave at 0 on that frame. It goes on at the source's
/// speed, so it is at 0 again one input cycle later, whatever `cycles` is.
/// The four outputs read their quarters from the new start.
#[test]
fn reset_restarts_a_followed_phase() {
    // 512 frames a cycle, so every phase is exact in `f32`.
    let ramp: Vec<f32> = (0..2_048).map(|i| (i % 512) as f32 / 512.0).collect();
    let mut gate = vec![0.0; ramp.len()];
    gate[700] = 1.0;
    for (sync, cabled) in [(1.0, false), (0.0, true), (1.0, true)] {
        for cycles in [1.0, 3.0, 16.0] {
            let params = [sync, 48.0, cycles, 2.0];
            let whole = play_all(made(params, 512).as_mut(), &ramp, &gate, cabled, 512);
            let [out, out90, out180, out270, phase] = &whole;
            for (i, &got) in phase.iter().enumerate() {
                // Before the reset it is in line with the source.
                let from = if i < 700 { 0 } else { 700 };
                let want = ((i - from) as f32 * cycles / 512.0).fract();
                assert_eq!(got, want, "sync {sync}, cycles {cycles}, frame {i}");
            }
            // A ramp up at phase 0, a quarter, a half, and three quarters.
            let quarters = [out[700], out90[700], out180[700], out270[700]];
            assert_eq!(quarters, [0.0, 0.5, -1.0, -0.5]);
            for block in [1, 77] {
                assert_eq!(
                    play_all(made(params, block).as_mut(), &ramp, &gate, cabled, block),
                    whole,
                    "block {block}"
                );
            }
        }
    }
}

/// A change of what the LFO follows puts it back in line with its source: a
/// cable that goes in plays from its own place after an earlier reset, and
/// so does the bar phase when the cable goes out. Turning `sync` under a
/// cable changes nothing, because the cable plays in both modes.
#[test]
fn a_new_source_is_followed_from_its_own_place() {
    let still = [0.25; 4];
    let mut m = made([1.0, 48.0, 1.0, 0.0], 4);
    let mut phase_after = |sync: f32, reset: f32, cabled: bool| {
        m.set_param(Lfo::SYNC, sync);
        let [.., phase] = play_all(m.as_mut(), &still, &[reset, 0.0, 0.0, 0.0], cabled, 4);
        phase[3]
    };
    assert_eq!(phase_after(1.0, 1.0, false), 0.0, "reset on the bar");
    assert_eq!(phase_after(1.0, 0.0, true), 0.25, "a cable goes in");
    assert_eq!(phase_after(1.0, 1.0, true), 0.0, "reset on the cable");
    assert_eq!(phase_after(0.0, 0.0, true), 0.0, "Free, still cabled");
    assert_eq!(phase_after(1.0, 0.0, false), 0.25, "the cable goes out");
}

/// A reset on a frame whose phase is not a number starts from the source's
/// own place, and the next good frame plays.
#[test]
fn a_reset_on_a_bad_phase_recovers() {
    let mut m = made([1.0, 48.0, 1.0, 0.0], 4);
    let [.., phase] = play_all(
        m.as_mut(),
        &[0.5, f32::NAN, 0.5, f32::INFINITY],
        &[0.0, 1.0, 0.0, 0.0],
        true,
        4,
    );
    assert_eq!(phase, [0.5, 0.0, 0.5, 0.0]);
}

/// A reset on a huge phase does not swallow the phases after it: the wave
/// moves again as soon as the source is back to normal.
#[test]
fn a_reset_on_a_huge_phase_recovers() {
    let mut m = made([1.0, 48.0, 1.0, 0.0], 4);
    let [.., phase] = play_all(m.as_mut(), &[1e30, 0.25, 0.5, 0.75], &[1.0, 0.0, 0.0, 0.0], true, 4);
    assert_eq!(phase, [0.0, 0.25, 0.5, 0.75]);
}

/// The place of the last reset goes to the new instance on a graph swap
/// (ADR-0022), so a synced LFO does not jump back in line.
#[test]
fn a_swap_keeps_the_restarted_place() {
    let params = [1.0, 48.0, 1.0, 0.0];
    let mut old = made(params, 4);
    play_all(old.as_mut(), &[0.25; 4], &[1.0, 0.0, 0.0, 0.0], false, 4);
    let mut new = made(params, 4);
    assert!(new.copy_state_from(old.as_ref()));
    let [.., phase] = play_all(new.as_mut(), &[0.5; 4], &[0.0; 4], false, 4);
    assert_eq!(phase, [0.25; 4]);
}

/// A free sine at 40 Hz with `amount` and `offset` set as the `Controller`
/// sets them, before `reset()`, so no glide is left. Returns every output
/// over 0.05 s.
fn leveled(amount: f32, offset: f32) -> [Vec<f32>; 5] {
    let mut m = made([0.0, 40.0, 1.0, 0.0], 64);
    m.set_param(Lfo::AMOUNT, amount);
    m.set_param(Lfo::OFFSET, offset);
    m.reset();
    let silence = vec![0.0; 2_400];
    play_all(m.as_mut(), &silence, &silence, false, 64)
}

/// At the defaults each wave output gives the same values as the wave
/// itself, so patches made before Amount and Offset play as they did. The
/// phase output is rounded to `f32`, so the wave read from it can differ in
/// the last bit, and the test allows that.
#[test]
fn the_defaults_give_the_wave() {
    let outs = leveled(1.0, 0.0);
    for (output, offset) in outs[..4].iter().zip(Lfo::OFFSETS) {
        for (value, phase) in output.iter().zip(&outs[4]) {
            let ahead = f64::from(*phase) + offset;
            let wave = Lfo::wave(0, ahead - ahead.floor(), 0.5);
            assert!((value - wave).abs() < 1e-6, "{value} {wave}");
        }
    }
}

/// Amount 0.5 and Offset 0.5 give a wave from 0 to 1 on all four wave
/// outputs, and the phase output does not change.
#[test]
fn half_and_half_gives_zero_to_one() {
    let plain = leveled(1.0, 0.0);
    let outs = leveled(0.5, 0.5);
    for (leveled, wave) in outs[..4].iter().zip(&plain[..4]) {
        for (value, wave) in leveled.iter().zip(wave) {
            assert_eq!(*value, 0.5 * wave + 0.5);
            assert!((0.0..=1.0).contains(value), "{value}");
        }
        let top = leveled.iter().copied().fold(f32::MIN, f32::max);
        let bottom = leveled.iter().copied().fold(f32::MAX, f32::min);
        assert!(top > 0.999 && bottom < 0.001, "{bottom} to {top}");
    }
    assert_eq!(outs[4], plain[4], "the phase output is unchanged");
}

/// A negative Amount turns every wave output upside down, and 0 leaves a
/// flat line at Offset.
#[test]
fn negative_amount_inverts_and_zero_is_flat() {
    let plain = leveled(1.0, 0.0);
    let inverted = leveled(-1.0, 0.0);
    for (inverted, wave) in inverted[..4].iter().zip(&plain[..4]) {
        for (value, wave) in inverted.iter().zip(wave) {
            assert_eq!(*value, -wave);
        }
    }
    let flat = leveled(0.0, 0.25);
    assert!(flat[..4].iter().flatten().all(|&value| value == 0.25));
    assert_eq!(flat[4], plain[4], "the phase output is unchanged");
}

/// Nothing is clamped: an Offset that pushes the wave past 1 leaves it
/// there (ADR-0007).
#[test]
fn an_offset_past_one_is_not_clipped() {
    let outs = leveled(1.0, 1.0);
    let top = outs[0].iter().copied().fold(f32::MIN, f32::max);
    assert!(top > 1.999, "{top}");
}

/// A turn of Amount glides over about 5 ms with no step, and the module
/// reports the glide (ADR-0022). Each knob turns on its own, so the output
/// itself shows the glide: with no smoothing it would step.
#[test]
fn amount_and_offset_glide() {
    let mut m = made([0.0, 40.0, 1.0, 0.0], 64);
    let one = vec![0.0; 1];
    let settle = vec![0.0; 2_400];
    // A quarter cycle in, the sine is at its top, 1.
    let quarter = vec![0.0; 300];
    play_all(m.as_mut(), &quarter, &quarter, false, 64);
    m.set_param(Lfo::AMOUNT, 0.0);
    let [out, ..] = play_all(m.as_mut(), &one, &one, false, 1);
    // A step would give 0 at once.
    assert!(out[0] > 0.9, "{}", out[0]);
    assert!(m.param_glide(Lfo::AMOUNT).is_some_and(|amount| amount > 0.9));
    let [out, ..] = play_all(m.as_mut(), &settle, &settle, false, 64);
    assert_eq!(out[2_399], 0.0);
    assert_eq!(m.param_glide(Lfo::AMOUNT), None);
    // With Amount at 0 the output is Offset alone.
    m.set_param(Lfo::OFFSET, 1.0);
    let [out, ..] = play_all(m.as_mut(), &one, &one, false, 1);
    // A step would give 1 at once.
    assert!(out[0] > 0.0 && out[0] < 0.1, "{}", out[0]);
    assert!(m.param_glide(Lfo::OFFSET).is_some_and(|offset| offset < 0.1));
    let [out, ..] = play_all(m.as_mut(), &settle, &settle, false, 64);
    assert_eq!(out[2_399], 1.0);
    assert_eq!(m.param_glide(Lfo::OFFSET), None);
}
