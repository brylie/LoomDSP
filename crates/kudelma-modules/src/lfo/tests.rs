use super::*;
use kudelma_core::testing::run_with_context;
use kudelma_core::{TimeSignature, TransportInfo, TransportSettings};

const RATE: f32 = 48_000.0;

/// The `rate_mode` values.
const HERTZ: f32 = 0.0;
const TIME: f32 = 1.0;
const NOTES: f32 = 2.0;

/// Runs the LFO with the given parameters (rate mode, rate, cycles, shape)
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
    let indices = [Lfo::RATE_MODE, Lfo::RATE, Lfo::CYCLES, Lfo::SHAPE];
    for (index, value) in indices.into_iter().zip(params) {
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
/// `phase`, in blocks of `block` frames. With no cable, `phase_in` is the
/// bar phase, still or an even ramp: a transport that moves as it does.
/// Returns every output: `out`, `out90`, `out180`, `out270`, and `phase`.
pub(super) fn play_all(
    m: &mut dyn Module,
    phase_in: &[f32],
    reset_in: &[f32],
    cabled: bool,
    block: usize,
) -> [Vec<f32>; 5] {
    let step = phase_in.get(1).map_or(0.0, |next| next - phase_in[0]);
    // At 240 quarter notes a minute a 4/4 bar is one second, so a sample
    // rate of `1 / step` moves the bar phase by `step` a frame.
    let settings = TransportSettings {
        tempo: 240.0,
        running: !cabled && step > 0.0,
        ..TransportSettings::default()
    };
    let bar = if cabled { 0.0 } else { f64::from(phase_in[0]) };
    let speed = if settings.running { 1.0 / step } else { RATE };
    let transport = TransportInfo::new(speed, settings, 4.0 * bar);
    play_on(m, transport, phase_in, reset_in, cabled, block)
}

/// Runs `m` as [`play_all`] does, on `transport`.
fn play_on(
    m: &mut dyn Module,
    transport: TransportInfo,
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
        let ctx = ProcessContext::new(RATE, end - start, &[]).with_transport(transport.later(start));
        run_with_context(
            m,
            &ctx,
            &[&phase_in[start..end], &reset_in[start..end]],
            &[cabled, true],
            &mut slices,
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
    let params = [HERTZ, 50.0, 1.0, 0.0];
    let ramp: Vec<f32> = (0..1_000).map(|i| i as f32 / 1_000.0).collect();
    let quiet = vec![0.0; 1_000];
    let [out, _, phase] = free(params, &ramp, 1_000);
    assert_eq!(phase[0], 0.0);
    assert_eq!(out[0], 0.0);
    let [other, _, _] = free(params, &quiet, 77);
    assert_eq!(out, other, "the bar phase changes nothing");
    assert_eq!(free(params, &quiet, 1)[0], out, "block size 1");
}

/// A cable in `phase` drives a free LFO as it drives one in Notes, cycles
/// included (ADR-0066).
#[test]
fn a_phase_cable_drives_a_free_lfo() {
    let ramp: Vec<f32> = (0..400).map(|i| i as f32 / 400.0).collect();
    let synced = lfo([NOTES, 50.0, 2.0, 0.0], &ramp, 77);
    let cabled = lfo([HERTZ, 50.0, 2.0, 0.0], &ramp, 77);
    assert_eq!(cabled, synced);
}

/// Pulling the cable from a free LFO runs on from the last phase it used,
/// with no jump, and so does switching from Notes to Hertz (ADR-0066).
#[test]
fn a_pulled_cable_runs_on_from_the_last_phase() {
    let mut m = made([HERTZ, 48.0, 1.0, 1.0], 16);
    let [_, _, phase] = play(m.as_mut(), &[0.25; 16], true, 16);
    assert_eq!(phase[15], 0.25);
    let [_, _, phase] = play(m.as_mut(), &[0.9; 2], false, 16);
    // 48 Hz at 48 kHz is a thousandth of a cycle a frame.
    assert_eq!(phase[0], 0.25, "it starts where the cable left it");
    assert!((phase[1] - 0.251).abs() < 1e-6, "{}", phase[1]);

    let mut m = made([NOTES, 48.0, 1.0, 1.0], 16);
    let [_, _, phase] = play(m.as_mut(), &[0.4; 16], false, 16);
    assert_eq!(phase[15], 0.4, "on the bar phase");
    m.set_param(Lfo::RATE_MODE, HERTZ);
    let [_, _, phase] = play(m.as_mut(), &[0.9; 2], false, 16);
    assert_eq!(phase[0], 0.4, "Hertz starts where Notes left it");
    assert!((phase[1] - 0.401).abs() < 1e-6, "{}", phase[1]);
}

/// 50 Hz is 960 frames a wave: check the rate of a free sine.
#[test]
fn free_rate_sets_the_wave_length() {
    let [out, _, _] = free([HERTZ, 50.0, 1.0, 0.0], &vec![0.0; 2_000], 512);
    // The sine peaks a quarter wave in and returns to 0 after a full wave.
    assert!((out[240] - 1.0).abs() < 1e-3, "{}", out[240]);
    assert!(out[960].abs() < 1e-3, "{}", out[960]);
}

/// A cable with `cycles` 2 gives two waves per input cycle, and out90 is
/// the same wave a quarter ahead: on a sine, a cosine.
#[test]
fn synced_cycles_and_quadrature() {
    let phase_in: Vec<f32> = (0..400).map(|i| (i % 400) as f32 / 400.0).collect();
    let [out, out90, phase] = lfo([NOTES, 1.0, 2.0, 0.0], &phase_in, 400);
    assert!(out[0].abs() < 1e-6 && (out90[0] - 1.0).abs() < 1e-6);
    // Two waves in 400 frames: the phase wraps back at 200.
    assert!(phase[199] > 0.98 && phase[200] == 0.0, "{} {}", phase[199], phase[200]);
    assert!(out[200].abs() < 1e-6);
}

/// Each shape is right at four points of the cycle.
#[test]
fn shapes() {
    let at = |shape: f32, p: f32| {
        let [out, _, _] = lfo([NOTES, 1.0, 1.0, shape], &[p], 1);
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
        let params = [NOTES, 1.0, 1.0, shape as f32];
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
    let params = [HERTZ, 48.0, 1.0, 2.0];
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
    let params = [HERTZ, 48.0, 1.0, 0.0];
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

/// A gate held high across a switch from Notes to Hertz, or across a pulled
/// phase cable, restarts the wave once, on its rise. It does not restart it
/// again at the change: the wave runs on from the last phase it used
/// (ADR-0066).
#[test]
fn a_held_reset_does_not_restart_at_a_change_of_source() {
    let frames = 200;
    let high = vec![1.0; frames];
    let ramp: Vec<f32> = (0..frames).map(|i| 0.25 + i as f32 / 1_024.0).collect();
    let last = (frames - 1) as f32 / 1_024.0;
    for (mode, cabled) in [(NOTES, false), (HERTZ, true)] {
        let mut m = made([mode, 48.0, 1.0, 0.0], 64);
        let [.., phase] = play_all(m.as_mut(), &ramp, &high, cabled, 64);
        assert_eq!(phase[0], 0.0, "the rise restarts it");
        assert_eq!(phase[frames - 1], last, "and it goes on at the source's speed");
        // Now it is in Hertz, with the gate still high.
        m.set_param(Lfo::RATE_MODE, HERTZ);
        let [.., phase] = play_all(m.as_mut(), &ramp, &high, false, 64);
        assert_eq!(phase[0], last, "no restart");
        assert!(phase[1] > phase[0]);
    }
}

/// While the LFO follows a phase, in Notes or by a cable, a rising
/// `reset` starts its wave at 0 on that frame. It goes on at the source's
/// speed, so it is at 0 again one input cycle later, whatever `cycles` is.
/// The four outputs read their quarters from the new start.
#[test]
fn reset_restarts_a_followed_phase() {
    // 512 frames a cycle, so every phase is exact in `f32`.
    let ramp: Vec<f32> = (0..2_048).map(|i| (i % 512) as f32 / 512.0).collect();
    let mut gate = vec![0.0; ramp.len()];
    gate[700] = 1.0;
    for (mode, cabled) in [(NOTES, false), (HERTZ, true), (TIME, true), (NOTES, true)] {
        for cycles in [1.0, 3.0, 16.0] {
            let params = [mode, 48.0, cycles, 2.0];
            let whole = play_all(made(params, 512).as_mut(), &ramp, &gate, cabled, 512);
            let [out, out90, out180, out270, phase] = &whole;
            for (i, &got) in phase.iter().enumerate() {
                // Before the reset it is in line with the source.
                let from = if i < 700 { 0 } else { 700 };
                let want = ((i - from) as f32 * cycles / 512.0).fract();
                assert_eq!(got, want, "mode {mode}, cycles {cycles}, frame {i}");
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
/// so does the bar phase when the cable goes out. Turning `rate_mode`
/// under a cable changes nothing, because the cable plays in every mode.
#[test]
fn a_new_source_is_followed_from_its_own_place() {
    let still = [0.25; 4];
    let mut m = made([NOTES, 48.0, 1.0, 0.0], 4);
    let mut phase_after = |mode: f32, reset: f32, cabled: bool| {
        m.set_param(Lfo::RATE_MODE, mode);
        let [.., phase] = play_all(m.as_mut(), &still, &[reset, 0.0, 0.0, 0.0], cabled, 4);
        phase[3]
    };
    assert_eq!(phase_after(NOTES, 1.0, false), 0.0, "reset on the bar");
    assert_eq!(phase_after(NOTES, 0.0, true), 0.25, "a cable goes in");
    assert_eq!(phase_after(NOTES, 1.0, true), 0.0, "reset on the cable");
    assert_eq!(phase_after(HERTZ, 0.0, true), 0.0, "Hertz, still cabled");
    assert_eq!(phase_after(NOTES, 0.0, false), 0.25, "the cable goes out");
}

/// A reset on a frame whose phase is not a number starts from the source's
/// own place, and the next good frame plays.
#[test]
fn a_reset_on_a_bad_phase_recovers() {
    let mut m = made([NOTES, 48.0, 1.0, 0.0], 4);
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
    let mut m = made([NOTES, 48.0, 1.0, 0.0], 4);
    let [.., phase] = play_all(m.as_mut(), &[1e30, 0.25, 0.5, 0.75], &[1.0, 0.0, 0.0, 0.0], true, 4);
    assert_eq!(phase, [0.0, 0.25, 0.5, 0.75]);
}

/// The place of the last reset goes to the new instance on a graph swap
/// (ADR-0022), so an LFO in Notes does not jump back in line.
#[test]
fn a_swap_keeps_the_restarted_place() {
    let params = [NOTES, 48.0, 1.0, 0.0];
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
    let mut m = made([HERTZ, 40.0, 1.0, 0.0], 64);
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
    let mut m = made([HERTZ, 40.0, 1.0, 0.0], 64);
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

/// In Notes the phase is the transport's over the note length, at every
/// length, in three metres and at every block size, and at 1 bar it is the
/// bar phase bit for bit.
#[test]
fn notes_follow_the_transport_at_every_length() {
    const FRAMES: usize = 3_000;
    let quiet = [0.0; FRAMES];
    for signature in [
        TimeSignature::new(4, 4),
        TimeSignature::new(3, 4),
        TimeSignature::new(7, 8),
    ] {
        let settings = TransportSettings {
            tempo: 300.0,
            time_signature: signature,
            running: true,
        };
        let transport = TransportInfo::new(RATE, settings, 5.3);
        for (note, name) in NOTE_LENGTHS.iter().enumerate() {
            for block in [1, 77, 512] {
                let mut m = made([NOTES, 1.0, 1.0, 2.0], block);
                m.set_param(Lfo::NOTE, note as f32);
                let [.., phase] = play_on(m.as_mut(), transport, &quiet, &quiet, false, block);
                let beats = rate_beats(note, signature.quarters_per_bar());
                for (i, &got) in phase.iter().enumerate() {
                    assert_eq!(got, transport.phase_at(i, beats), "{name} at {i}");
                    if note == ONE_BAR as usize {
                        assert_eq!(got.to_bits(), transport.bar_phase_at(i).to_bits(), "{i}");
                    }
                }
            }
        }
    }
}

/// A new note length is followed from its own place, also after a reset, so
/// the wave is in line with the bar again.
#[test]
fn a_new_note_length_is_in_line_with_the_bar() {
    let mut m = made([NOTES, 1.0, 1.0, 0.0], 4);
    let still = [0.375; 4];
    let [.., phase] = play_all(m.as_mut(), &still, &[1.0, 0.0, 0.0, 0.0], false, 4);
    assert_eq!(phase, [0.0; 4], "restarted");
    // 1/4: the bar's 0.375 is half way through its second quarter note.
    m.set_param(Lfo::NOTE, 12.0);
    let [.., phase] = play_all(m.as_mut(), &still, &[0.0; 4], false, 4);
    assert_eq!(phase, [0.5; 4]);
}

/// A bare LFO in Time at `rate` frames a second, whose wave lasts `seconds`
/// and already runs, at `phase`.
fn slow(rate: f32, seconds: f32, phase: f64) -> Lfo {
    let mut m = Lfo::new(&ModuleConfig {
        sample_rate: rate,
        max_block: 512,
    });
    m.set_param(Lfo::RATE_MODE, TIME);
    m.set_param(Lfo::TIME, seconds);
    m.reset();
    m.phasor.set(phase);
    m.played = Some(RateMode::Time);
    m
}

/// The phase of a very slow wave drifts less than an audio clock does. Over
/// millions of frames at 192 kHz, in the part of the cycle where an `f64`
/// is coarsest, its distance from the exact value, stretched to one whole
/// wave, is under 0.1 s for a day and 4 s for 7 days. A clock 50 parts per
/// million off is 4.3 s off after a day.
#[test]
fn a_very_slow_wave_keeps_its_time() {
    const FRAMES: usize = 2_000_000;
    const RATE: f32 = 192_000.0;
    for (seconds, allowed) in [(3_600.0, 1e-3), (86_400.0, 0.1), (604_800.0, 4.0)] {
        let mut m = slow(RATE, seconds, 0.75);
        let quiet = vec![0.0; 40_000];
        for _ in 0..FRAMES / quiet.len() {
            play_all(&mut m, &quiet, &quiet, false, quiet.len());
        }
        let wave = f64::from(seconds) * f64::from(RATE);
        let off = m.phasor.phase() - (0.75 + FRAMES as f64 / wave);
        let over_a_wave = off.abs() * (wave / FRAMES as f64) * f64::from(seconds);
        assert!(over_a_wave < allowed, "{seconds} s: {over_a_wave} s off");
    }
}

/// A wave of a day still moves: on the slope of a sine, Out takes hundreds
/// of steps a second, none larger than the least step an `f32` has there.
#[test]
fn a_wave_of_a_day_moves_in_tiny_steps() {
    let mut m = slow(RATE, 86_400.0, 0.1);
    let quiet = vec![0.0; 48_000];
    let [out, ..] = play_all(&mut m, &quiet, &quiet, false, 512);
    let steps: Vec<f32> = out
        .windows(2)
        .map(|w| w[1] - w[0])
        .filter(|step| *step != 0.0)
        .collect();
    assert!(steps.len() > 300, "{} steps", steps.len());
    assert!(steps.iter().all(|step| step.abs() < 2.5e-7), "a larger step");
    assert!(out[47_999] > out[0]);
}

/// The Phase output never reads 1, also where the nearest `f32` would be 1
/// for milliseconds, before a wave of a day wraps to 0.
#[test]
fn the_phase_of_a_wave_of_a_day_stays_below_one() {
    let step = time_hz(86_400.0) / f64::from(RATE);
    let mut m = slow(RATE, 86_400.0, 1.0 - 100.5 * step);
    let quiet = [0.0; 200];
    let [.., phase] = play_all(&mut m, &quiet, &quiet, false, 64);
    assert!(phase[..101].iter().all(|&p| p == LAST), "{:?}", &phase[..101]);
    assert!(phase[101..].iter().all(|&p| p < 1e-6));
}

/// Panic, which calls `reset`, leaves a wave in Time where it is. A new LFO
/// starts at 0, the Reset input restarts the wave, and in Hertz Panic does.
#[test]
fn panic_leaves_a_wave_in_time_where_it_is() {
    let quiet = [0.0; 480];
    let mut m = made([TIME, 48.0, 1.0, 0.0], 64);
    m.set_param(Lfo::TIME, 60.0);
    let [.., first] = play_all(m.as_mut(), &quiet, &quiet, false, 64);
    assert_eq!(first[0], 0.0, "a new one starts the wave");
    m.reset();
    let [.., after] = play_all(m.as_mut(), &quiet, &quiet, false, 64);
    assert!(after[0] > first[479], "it goes on: {} after {}", after[0], first[479]);
    assert!(after[0] - first[479] < 1e-6);
    let [.., restarted] = play_all(m.as_mut(), &quiet, &[1.0; 480], false, 64);
    assert_eq!(restarted[0], 0.0, "the Reset input restarts it");
    m.set_param(Lfo::RATE_MODE, HERTZ);
    play_all(m.as_mut(), &quiet, &quiet, false, 64);
    m.reset();
    let [.., hertz] = play_all(m.as_mut(), &quiet, &quiet, false, 64);
    assert_eq!(hertz[0], 0.0, "in Hertz it starts again");
}

/// Panic goes by the rate mode the wave last played in, not by the set one,
/// which modulation can differ from: Time keeps its place, and Hertz begins
/// again.
#[test]
fn panic_goes_by_the_rate_mode_that_plays() {
    let quiet = [0.0; 480];
    for (plays, set, goes_on) in [(TIME, HERTZ, true), (HERTZ, TIME, false)] {
        let mut m = made([plays, 48.0, 1.0, 0.0], 64);
        m.set_param(Lfo::TIME, 60.0);
        play_all(m.as_mut(), &quiet, &quiet, false, 64);
        m.set_param(Lfo::RATE_MODE, set);
        m.reset();
        let [.., after] = play_all(m.as_mut(), &quiet, &quiet, false, 64);
        assert_eq!(after[0] > 0.0, goes_on, "played in {plays}, set to {set}: {}", after[0]);
    }
}

/// Changing between Hertz and Time, or turning Time, goes on from where the
/// wave is.
#[test]
fn a_new_time_does_not_move_the_wave() {
    let quiet = [0.0; 100];
    let mut m = made([HERTZ, 48.0, 1.0, 0.0], 64);
    let [.., hertz] = play_all(m.as_mut(), &quiet, &quiet, false, 64);
    let mut last = hertz[99] + 0.001;
    for (index, value) in [(Lfo::RATE_MODE, TIME), (Lfo::TIME, 60.0), (Lfo::TIME, 604_800.0)] {
        m.set_param(index, value);
        let [.., phase] = play_all(m.as_mut(), &quiet, &quiet, false, 64);
        assert!((phase[0] - last).abs() < 1e-6, "{} after {last}", phase[0]);
        last = phase[99];
    }
}

/// A wave of its own begins at Start: on its first frame, at the Reset
/// input, and in Hertz after Panic, at every block size. Panic leaves a
/// wave in Time where it is.
#[test]
fn a_wave_of_its_own_begins_at_start() {
    let quiet = [0.0; 480];
    for block in [1, 77, 480] {
        for mode in [HERTZ, TIME] {
            let mut m = made([mode, 48.0, 1.0, 0.0], block);
            m.set_param(Lfo::START, 0.25);
            let [out, .., first] = play_all(m.as_mut(), &quiet, &quiet, false, block);
            assert_eq!(first[0], 0.25, "mode {mode}, block {block}");
            assert_eq!(out[0], 1.0, "the top of the sine");
            assert!(first[479] > 0.25, "it moves on");
            let mut reset = quiet;
            reset[100] = 1.0;
            let [.., again] = play_all(m.as_mut(), &quiet, &reset, false, block);
            assert_eq!(again[100], 0.25, "the Reset input, mode {mode}, block {block}");
            assert_ne!(again[99], 0.25);
            m.reset();
            let [.., after] = play_all(m.as_mut(), &quiet, &quiet, false, block);
            if mode == HERTZ {
                assert_eq!(after[0], 0.25, "Panic in Hertz, block {block}");
            } else {
                assert!((after[0] - again[479]).abs() < 1e-6, "Panic in Time, block {block}");
            }
        }
    }
}

/// Turning Start does not move a wave that runs.
#[test]
fn a_turn_of_start_does_not_move_the_wave() {
    let quiet = [0.0; 100];
    let mut plain = made([HERTZ, 48.0, 1.0, 0.0], 64);
    let mut turned = made([HERTZ, 48.0, 1.0, 0.0], 64);
    play_all(plain.as_mut(), &quiet, &quiet, false, 64);
    play_all(turned.as_mut(), &quiet, &quiet, false, 64);
    turned.set_param(Lfo::START, 0.6);
    assert_eq!(
        play_all(plain.as_mut(), &quiet, &quiet, false, 64),
        play_all(turned.as_mut(), &quiet, &quiet, false, 64)
    );
}

/// In Notes, and with a cable in the phase input, the place comes from
/// outside, so Start does nothing, at a reset too; and the wave goes on
/// from its place when it runs by itself again.
#[test]
fn start_does_nothing_while_the_wave_follows() {
    let ramp: Vec<f32> = (0..200).map(|n| n as f32 / 400.0).collect();
    let mut reset = vec![0.0; 200];
    reset[50] = 1.0;
    for (mode, cabled) in [(NOTES, false), (HERTZ, true), (TIME, true)] {
        let mut plain = made([mode, 1.0, 1.0, 0.0], 64);
        let mut set = made([mode, 1.0, 1.0, 0.0], 64);
        set.set_param(Lfo::START, 0.4);
        let expected = play_all(plain.as_mut(), &ramp, &reset, cabled, 64);
        let got = play_all(set.as_mut(), &ramp, &reset, cabled, 64);
        assert_eq!(got, expected, "mode {mode}, cabled {cabled}");
        let last = got[4][199];
        set.set_param(Lfo::RATE_MODE, HERTZ);
        let [.., after] = play_all(set.as_mut(), &[0.0; 10], &[0.0; 10], false, 64);
        assert!((after[0] - last).abs() < 0.01, "{} after {last}", after[0]);
    }
}

/// A schedule swap goes on exactly where the wave is, whatever Start says.
#[test]
fn a_swap_does_not_go_back_to_start() {
    let quiet = [0.0; 480];
    let mut old = made([HERTZ, 48.0, 1.0, 0.0], 64);
    old.set_param(Lfo::START, 0.25);
    play_all(old.as_mut(), &quiet, &quiet, false, 64);
    let mut new = made([HERTZ, 48.0, 1.0, 0.0], 64);
    new.set_param(Lfo::START, 0.25);
    assert!(new.copy_state_from(old.as_ref()));
    assert_eq!(
        play_all(new.as_mut(), &quiet, &quiet, false, 64),
        play_all(old.as_mut(), &quiet, &quiet, false, 64)
    );
}
