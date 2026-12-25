use super::*;
use kudelma_core::param_index;
use kudelma_core::testing::run;

/// Sample rate for these tests: 1 kHz, so one frame is 1 ms.
const RATE: f32 = 1_000.0;

/// An envelope at 1 kHz with its defaults, but a straight curve, and then
/// `params` set. These tests count the stages' times on straight lines; a
/// new envelope starts at curve 0.5.
fn make(params: &[(&str, f32)]) -> Box<dyn Module> {
    let ModuleRole::Dsp(create) = ENVELOPE.role else {
        unreachable!()
    };
    let mut env = create(&ModuleConfig {
        sample_rate: RATE,
        max_block: 4_000,
    });
    for (i, p) in ENVELOPE.params.iter().enumerate() {
        env.set_param(i, if p.name == "curve" { 0.0 } else { p.default });
    }
    for &(name, value) in params {
        let index = ENVELOPE.params.iter().position(|p| p.name == name).unwrap();
        env.set_param(index, value);
    }
    env.reset();
    env
}

/// Runs `env` over `gate` and returns its level.
fn play(env: &mut dyn Module, gate: &[f32]) -> Vec<f32> {
    play_both(env, gate).0
}

/// Runs `env` over `gate` and returns its level and its `end`.
fn play_both(env: &mut dyn Module, gate: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let (mut out, mut end) = (vec![0.0; gate.len()], vec![0.0; gate.len()]);
    run(env, RATE, &[gate], &[true], &mut [&mut out, &mut end], &[]);
    (out, end)
}

/// The frames `end` is high on, for an envelope with `params` over `gate`,
/// the same at block sizes 1, 77, and 512. Every pulse is a whole 1.
fn ends(params: &[(&str, f32)], gate: &[f32]) -> Vec<usize> {
    let at = |block: usize| -> Vec<usize> {
        let mut env = make(params);
        let end: Vec<f32> = gate
            .chunks(block)
            .flat_map(|chunk| play_both(env.as_mut(), chunk).1)
            .collect();
        assert!(end.iter().all(|&v| v == 0.0 || v == 1.0));
        (0..end.len()).filter(|&i| end[i] == 1.0).collect()
    };
    let one = at(1);
    for block in [77, 512] {
        assert_eq!(at(block), one, "block {block}");
    }
    one
}

/// A gate of `frames` frames that is high in each of `highs`, from its
/// first frame to the one before its second.
fn gate_of(frames: usize, highs: &[(usize, usize)]) -> Vec<f32> {
    let high = |i: usize| highs.iter().any(|&(from, to)| (from..to).contains(&i));
    (0..frames).map(|i| f32::from(u8::from(high(i)))).collect()
}

#[test]
fn follows_gate() {
    let mut env = make(&[]);
    let mut gate = vec![1.0; 2_000];
    gate[1_000..].fill(0.0);
    let out = play(env.as_mut(), &gate);
    assert!((out[999] - 0.7).abs() < 1e-6, "sustain level, got {}", out[999]);
    assert_eq!(out[1_999], 0.0, "released");
    assert!(out[5] > 0.0 && out[5] < 1.0, "attack ramps");
}

/// In ADSR mode with curve 0, every stage is a straight line that takes
/// its knob's time: 10 frames up, 20 down to sustain, 30 down to 0.
#[test]
fn adsr_stages_take_their_times() {
    let mut env = make(&[("attack", 0.01), ("decay", 0.02), ("sustain", 0.5), ("release", 0.03)]);
    let mut gate = vec![1.0; 100];
    gate[50..].fill(0.0);
    let out = play(env.as_mut(), &gate);
    // Frame 0 is the first step of the attack.
    assert!((out[0] - 0.1).abs() < 1e-6, "{}", out[0]);
    assert!((out[4] - 0.5).abs() < 1e-6, "{}", out[4]);
    assert_eq!(out[9], 1.0, "the attack ends after 10 frames");
    assert!((out[19] - 0.75).abs() < 1e-6, "half way down: {}", out[19]);
    assert_eq!(out[29], 0.5, "the decay ends after 20 frames");
    assert_eq!(out[49], 0.5, "sustain");
    assert!((out[64] - 0.25).abs() < 1e-6, "half way released: {}", out[64]);
    assert_eq!(out[79], 0.0, "the release ends after 30 frames");
}

/// AD mode measures its attack and decay times, ignores the gate going
/// low, and runs from a one-frame trigger.
#[test]
fn ad_mode_runs_once_from_a_trigger() {
    let mut env = make(&[("mode", 1.0), ("attack", 0.01), ("decay", 0.04), ("sustain", 0.8)]);
    let mut gate = vec![0.0; 100];
    gate[0] = 1.0;
    let out = play(env.as_mut(), &gate);
    assert_eq!(out[9], 1.0, "the attack ends after 10 frames");
    assert!((out[29] - 0.5).abs() < 1e-6, "half way down: {}", out[29]);
    assert_eq!(out[49], 0.0, "the decay ends at 0, not at sustain");
    assert!(out[50..].iter().all(|&v| v == 0.0));

    // A held gate changes nothing: the decay still falls to 0.
    let mut env = make(&[("mode", 1.0), ("attack", 0.01), ("decay", 0.04)]);
    let out = play(env.as_mut(), &[1.0; 100]);
    assert_eq!(out[49], 0.0);
    assert_eq!(out[99], 0.0);
}

/// A rising gate in the attack or in the decay starts a new attack from
/// the current level, so the output never jumps. The new attack takes
/// the full attack time.
#[test]
fn retrigger_starts_from_the_current_level() {
    for mode in [0.0, 1.0] {
        let mut env = make(&[("mode", mode), ("attack", 0.02), ("decay", 0.04), ("curve", 0.5)]);
        let mut gate = vec![0.0; 200];
        // In the attack at frame 10, and in the decay at frame 60.
        gate[0..5].fill(1.0);
        gate[10..15].fill(1.0);
        gate[60..65].fill(1.0);
        if mode == 0.0 {
            // ADSR: keep the gate high so the low edges do not release.
            gate[0..100].fill(1.0);
            gate[9] = 0.0;
            gate[59] = 0.0;
        }
        let out = play(env.as_mut(), &gate);
        let biggest = out.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
        // A full attack of 20 frames moves at most about 1/20 per
        // frame at the start of a fast curve (k = 2.83).
        assert!(biggest < 0.2, "mode {mode}: step {biggest}");
        assert_eq!(out[79], 1.0, "mode {mode}: the retriggered attack takes 20 frames");
        assert!(out[78] < 1.0, "mode {mode}");
    }
}

/// Curve 0 is a straight line. Positive curve rises fast and falls fast
/// at first; negative curve starts slowly.
#[test]
fn curve_bends_the_stages() {
    let half = |curve: f32| {
        let mut env = make(&[("mode", 1.0), ("attack", 0.01), ("decay", 0.01), ("curve", curve)]);
        let mut gate = vec![0.0; 30];
        gate[0] = 1.0;
        let out = play(env.as_mut(), &gate);
        (out[4], out[14])
    };
    let (rise, fall) = half(0.0);
    assert!((rise - 0.5).abs() < 1e-6 && (fall - 0.5).abs() < 1e-6);
    let (rise, fall) = half(1.0);
    // k = 8: 1 - 0.5^8 and 0.5^8.
    assert!((rise - (1.0 - 0.5f32.powi(8))).abs() < 1e-5, "{rise}");
    assert!((fall - 0.5f32.powi(8)).abs() < 1e-5, "{fall}");
    let (rise, fall) = half(-1.0);
    assert!(rise < 0.2 && fall > 0.8, "{rise} {fall}");
}

/// Switching to AD while the ADSR holds its sustain falls to 0 over
/// the decay time, without a jump.
#[test]
fn switching_to_ad_while_holding_decays() {
    let mut env = make(&[("attack", 0.01), ("decay", 0.01), ("sustain", 0.6)]);
    let out = play(env.as_mut(), &[1.0; 50]);
    assert_eq!(out[49], 0.6);
    env.set_param(4, 1.0);
    let out = play(env.as_mut(), &[1.0; 20]);
    assert!((out[0] - 0.54).abs() < 1e-6, "{}", out[0]);
    assert_eq!(out[9], 0.0);
}

/// Switching the mode partway through a decay restarts it from the
/// current level, so the output does not jump (#411 review). With the
/// gate high, ADSR falls on to the sustain level; with it low, ADSR
/// releases to 0.
#[test]
fn switching_mode_mid_decay_does_not_jump() {
    for (gate, after) in [(1.0, 0.5), (0.0, 0.0)] {
        let mut env = make(&[
            ("mode", 1.0),
            ("attack", 0.01),
            ("decay", 0.02),
            ("sustain", 0.5),
            ("release", 0.02),
        ]);
        let mut gates = [gate; 15];
        gates[0] = 1.0;
        let before = play(env.as_mut(), &gates);
        env.set_param(4, 0.0);
        let out = play(env.as_mut(), &[gate; 100]);
        let last = before[14];
        assert!(last > 0.5 && last < 1.0, "mid-decay, got {last}");
        assert!((out[0] - last).abs() < 0.06, "jump from {last} to {}", out[0]);
        let steps = out.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
        assert!(steps < 0.06, "largest step {steps}");
        assert_eq!(out[99], after, "gate {gate}");
    }
    // From ADSR to AD mid-decay, the fall goes on to 0 without a jump.
    let mut env = make(&[("attack", 0.01), ("decay", 0.02), ("sustain", 0.5)]);
    let before = play(env.as_mut(), &[1.0; 15]);
    env.set_param(4, 1.0);
    let out = play(env.as_mut(), &[1.0; 100]);
    assert!(
        (out[0] - before[14]).abs() < 0.06,
        "jump from {} to {}",
        before[14],
        out[0]
    );
    assert_eq!(out[99], 0.0);
}

/// A trigger in AD mode, then a switch to ADSR during the attack, does
/// not hold the sustain with the gate low: the decay ends in the
/// release (#411 review).
#[test]
fn switching_to_adsr_after_a_trigger_releases() {
    let mut env = make(&[("mode", 1.0), ("attack", 0.01), ("decay", 0.01), ("release", 0.01)]);
    let mut gates = [0.0; 5];
    gates[0] = 1.0;
    play(env.as_mut(), &gates);
    env.set_param(4, 0.0);
    let out = play(env.as_mut(), &[0.0; 100]);
    assert_eq!(out[99], 0.0, "no stuck sustain");
}

/// The `level` display value is the output's last sample after the
/// attack, and 0 once the release has ended (#106).
#[test]
fn display_follows_the_level() {
    let mut env = make(&[]);
    let mut display = [f32::NAN; 2];

    // The default attack is 10 ms, 10 frames at 1 kHz.
    let out = play(env.as_mut(), &[1.0; 50]);
    env.displays(&mut display);
    assert!(out[49] > 0.0, "past the attack, got {}", out[49]);
    assert_eq!(display[0], out[49]);

    let out = play(env.as_mut(), &[0.0; 2_000]);
    env.displays(&mut display);
    assert_eq!(out[1_999], 0.0, "released");
    assert_eq!(display[0], 0.0);
}

/// Plays `gate` in blocks of `block` frames, with `mode` set to `to` at
/// frame `switch`, which always falls on a block boundary.
fn play_switching(params: &[(&str, f32)], gate: &[f32], switch: usize, to: f32, block: usize) -> Vec<f32> {
    let mut env = make(params);
    let mode = param_index!(ENVELOPE, "mode");
    let mut out = Vec::with_capacity(gate.len());
    for (from, until) in [(0, switch), (switch, gate.len())] {
        if from == switch {
            env.set_param(mode, to);
        }
        for chunk in gate[from..until].chunks(block) {
            out.extend(play(env.as_mut(), chunk));
        }
    }
    out
}

/// Switching between ADSR, AD, and AR in every stage (delay, attack, hold,
/// decay, sustain, release), gives the same output at block sizes 1, 77,
/// and 512 and never steps more than one frame of the steepest stage
/// (envelope.md, Changing the mode). A gate held for 300 frames reaches
/// every stage with the gate high; a one-frame gate in AD reaches the
/// delay, attack, hold, and decay with the gate low.
#[test]
fn every_mode_change_is_click_free_at_every_block_size() {
    // 1 kHz: delay 20, attack 40, hold 20, decay 40, release 40 frames. The
    // held gate is high for 300 frames, so the sustain lasts from 120 to 300.
    let params = [
        ("delay", 0.02),
        ("attack", 0.04),
        ("hold", 0.02),
        ("decay", 0.04),
        ("sustain", 0.5),
        ("release", 0.04),
    ];
    let held: Vec<f32> = (0..600).map(|i| if i < 300 { 1.0 } else { 0.0 }).collect();
    let trigger: Vec<f32> = (0..600).map(|i| if i == 0 { 1.0 } else { 0.0 }).collect();
    let steepest = 1.0 / 40.0 + 1e-6;
    // A frame in each stage: delay, attack, hold, decay, sustain, release,
    // and idle.
    let switches = [10, 40, 70, 100, 200, 320, 500];
    for gate in [&held, &trigger] {
        for from in [0.0, 1.0, 2.0] {
            for to in [0.0, 1.0, 2.0] {
                if from == to {
                    continue;
                }
                let mut settings = params.to_vec();
                settings.push(("mode", from));
                for switch in switches {
                    let one = play_switching(&settings, gate, switch, to, 1);
                    for block in [77, 512] {
                        assert_eq!(
                            play_switching(&settings, gate, switch, to, block),
                            one,
                            "mode {from} to {to} at frame {switch}, block {block}"
                        );
                    }
                    for (frame, pair) in one.windows(2).enumerate() {
                        assert!(
                            (pair[1] - pair[0]).abs() <= steepest,
                            "mode {from} to {to} at frame {switch}: {} to {} on frame {}",
                            pair[0],
                            pair[1],
                            frame + 1
                        );
                    }
                }
            }
        }
    }
}

/// AR holds 1 while the gate is high, then releases; its hidden decay,
/// sustain, hold, and loop change nothing.
#[test]
fn ar_holds_1_while_the_gate_is_high() {
    let gate: Vec<f32> = (0..300).map(|i| if i < 200 { 1.0 } else { 0.0 }).collect();
    let mut env = make(&[("mode", 2.0), ("attack", 0.01), ("release", 0.05)]);
    let out = play(env.as_mut(), &gate);
    assert!(out[20..200].iter().all(|&v| v == 1.0));
    assert!(out[199] > out[230] && out[230] > 0.0);
    assert_eq!(out[299], 0.0);
    let mut other = make(&[
        ("mode", 2.0),
        ("attack", 0.01),
        ("release", 0.05),
        ("decay", 1.0),
        ("sustain", 0.1),
        ("hold", 0.5),
        ("loop", 1.0),
    ]);
    assert_eq!(play(other.as_mut(), &gate), out);
}

/// The place display runs through the stages as the face reads them: a
/// held gate reaches the sustain, 5, a closed one the release, 6 and a
/// part, and the end of the release idle, 0 (module-faces.md, The contour
/// form).
#[test]
fn the_place_display_follows_the_gate() {
    let mut env = make(&[]);
    let mut display = [f32::NAN; 2];
    play(env.as_mut(), &[1.0; 500]);
    env.displays(&mut display);
    assert_eq!(display[1], 5.0);
    play(env.as_mut(), &[0.0; 100]);
    env.displays(&mut display);
    assert!((6.0..7.0).contains(&display[1]), "{}", display[1]);
    play(env.as_mut(), &[0.0; 1_000]);
    env.displays(&mut display);
    assert_eq!(display[1], 0.0);
}

/// In AD, `end` fires once, on the frame the decay reaches 0: 10 frames up
/// and 100 down end on frame 109 (envelope.md, End). A gate that stays high
/// changes nothing.
#[test]
fn end_fires_once_when_an_ad_reaches_0() {
    let ad = [("mode", 1.0), ("attack", 0.01), ("decay", 0.1)];
    for high in [1, 300] {
        assert_eq!(ends(&ad, &gate_of(400, &[(0, high)])), [109], "high for {high} frames");
    }
}

/// In ADSR and AR, `end` fires at the end of the release, not when the gate
/// falls, and not when a decay to a sustain of 0 gets there.
#[test]
fn end_fires_after_the_release() {
    for (mode, sustain) in [(0.0, 0.7), (0.0, 0.0), (2.0, 0.7)] {
        let params = [
            ("mode", mode),
            ("sustain", sustain),
            ("attack", 0.01),
            ("decay", 0.02),
            ("release", 0.05),
        ];
        assert_eq!(
            ends(&params, &gate_of(400, &[(0, 100)])),
            [149],
            "mode {mode}, sustain {sustain}"
        );
    }
}

/// A gate that rises again before the level reaches 0 cancels that end,
/// with a delay that the old release falls to 0 in, too. Only the last note
/// ends. At rest, and before the first note, nothing fires.
#[test]
fn a_retrigger_cancels_the_end() {
    let gate = gate_of(600, &[(50, 100), (120, 200)]);
    let params = [("attack", 0.01), ("decay", 0.01), ("release", 0.05)];
    assert_eq!(ends(&params, &gate), [249]);
    let delayed = [params[0], params[1], params[2], ("delay", 0.06)];
    assert_eq!(ends(&delayed, &gate), [249]);
    assert!(ends(&params, &gate_of(600, &[])).is_empty());
}

/// With Loop on, each pass that falls to 0 fires once: every one in AD, and
/// in ADSR only with a sustain of 0, before the release's own end.
#[test]
fn a_loop_fires_end_at_each_pass_that_reaches_0() {
    let gate = gate_of(200, &[(0, 75)]);
    let with = |mode: f32, sustain: f32| {
        [
            ("mode", mode),
            ("sustain", sustain),
            ("loop", 1.0),
            ("attack", 0.01),
            ("decay", 0.02),
            ("release", 0.05),
        ]
    };
    assert_eq!(ends(&with(1.0, 0.7), &gate), [29, 59, 89]);
    assert_eq!(ends(&with(0.0, 0.0), &gate), [29, 59, 124]);
    assert_eq!(ends(&with(0.0, 0.5), &gate), [124]);
}

/// A state handover between the last two frames keeps the end, and a reset
/// drops it.
#[test]
fn a_handover_keeps_the_end() {
    let ad = [("mode", 1.0), ("attack", 0.01), ("decay", 0.01)];
    let start = |env: &mut dyn Module| play_both(env, &gate_of(19, &[(0, 1)]));
    let mut env = make(&ad);
    start(env.as_mut());
    let mut next = make(&ad);
    assert!(next.copy_state_from(env.as_ref()), "the state goes over");
    assert_eq!(play_both(next.as_mut(), &[0.0; 5]).1, [1.0, 0.0, 0.0, 0.0, 0.0]);
    env.reset();
    assert_eq!(play_both(env.as_mut(), &[0.0; 5]).1, [0.0; 5]);
}
