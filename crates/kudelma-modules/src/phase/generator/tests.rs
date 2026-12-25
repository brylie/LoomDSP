use super::*;
use crate::phase::test_support::{Player, RATE, backward, fires, outputs, ramp, sources, wraps};
use kudelma_core::{input_index, output_index};

const PITCH_IN: usize = input_index!(PHASE, "pitch");
const RESET_IN: usize = input_index!(PHASE, "reset");
const PHASE_OUT: usize = output_index!(PHASE, "phase");
const TRIGGER_OUT: usize = output_index!(PHASE, "trigger");

/// What a phase restarted by `reset` gives, in plain `f32` sums: the source
/// less its place at the last reset. A bad frame gives 0 and is not kept.
fn restarted(phase: &[f32], reset: &[f32]) -> Vec<f32> {
    let mut edge = EdgeDetector::new();
    let mut offset = 0.0;
    phase
        .iter()
        .zip(reset)
        .map(|(&p, &r)| {
            let rises = edge.rising(r);
            if !p.is_finite() {
                return 0.0;
            }
            let p = wrap(p);
            if rises {
                offset = p;
            }
            wrap(p - offset)
        })
        .collect()
}

/// A gate that is high on the frames in `at`.
fn gate(frames: usize, at: &[usize]) -> Vec<f32> {
    (0..frames).map(|i| if at.contains(&i) { 1.0 } else { 0.0 }).collect()
}

/// With every setting at 0, the output is the source counted from the last
/// reset, bit for bit: with resets on the first frame and on many others, on
/// a source that rises, falls, jumps, is far outside 0 to 1, or is bad for a
/// while.
#[test]
fn a_followed_phase_restarts_bit_for_bit() {
    let mut bad = ramp(97, 9);
    for (i, value) in [(0, f32::NAN), (50, f32::INFINITY), (51, f32::NAN), (300, -f32::MAX)] {
        bad[i] = value;
    }
    let far: Vec<f32> = ramp(97, 9).iter().map(|p| p + 1000.75).collect();
    let extra = [("bad", bad), ("far outside", far)];
    for (name, phase) in sources().into_iter().chain(extra) {
        for resets in [&[][..], &[0], &[0, 50, 51, 53], &[30, 96, 97, 98, 200, 300, 301]] {
            let reset = gate(phase.len(), resets);
            let want = restarted(&phase, &reset);
            for block in [1, 77, 512] {
                let mut player = Player::new(&PHASE, &[], block);
                player.play(&[(Phase::PHASE_IN, &phase), (RESET_IN, &reset)]);
                assert_eq!(
                    player.outputs[PHASE_OUT], want,
                    "{name}, resets {resets:?}, block {block}"
                );
            }
        }
    }
}

/// A held reset restarts once.
#[test]
fn a_held_reset_restarts_once() {
    let out = outputs(
        &PHASE,
        &[],
        &[(Phase::PHASE_IN, &[0.25, 0.5, 0.75]), (RESET_IN, &[0.0, 1.0, 1.0])],
    );
    assert_eq!(out[PHASE_OUT], [0.25, 0.0, 0.25]);
    assert_eq!(fires(&out[TRIGGER_OUT]), [1]);
}

/// The trigger fires on the output's own wraps, with a cable and with none.
#[test]
fn it_fires_on_each_wrap() {
    for (name, phase) in sources() {
        let out = outputs(&PHASE, &[], &[(Phase::PHASE_IN, &phase)]);
        assert_eq!(fires(&out[TRIGGER_OUT]), wraps(&phase), "{name}");
    }
    let out = outputs(&PHASE, &[], &[(PITCH_IN, &[0.0; 4_800])]);
    assert_eq!(fires(&out[TRIGGER_OUT]), wraps(&out[PHASE_OUT]));
    assert!(fires(&out[TRIGGER_OUT]).len() > 20);
}

/// The highest pitch still ends each cycle in a jump the trigger sees: 100
/// frames at 0.49 of a cycle are frame 0 and then 48 wraps.
#[test]
fn it_fires_at_the_highest_pitch() {
    let out = outputs(&PHASE, &[], &[(PITCH_IN, &[20.0; 100])]);
    assert_eq!(fires(&out[TRIGGER_OUT]).len(), 49);
}

/// A reset starts a cycle, so it fires, also where the phase jumps by less
/// than half a cycle.
#[test]
fn a_reset_fires() {
    let reset = gate(400, &[30, 250]);
    let followed = outputs(&PHASE, &[], &[(Phase::PHASE_IN, &ramp(200, 2)), (RESET_IN, &reset)]);
    assert_eq!(fires(&followed[TRIGGER_OUT]), [0, 30, 230, 250]);
    let own = outputs(&PHASE, &[], &[(RESET_IN, &reset)]);
    assert!(fires(&own[TRIGGER_OUT]).contains(&30));
    assert_eq!(own[PHASE_OUT][30], 0.0);
}

/// Pitch 20 overflows the frequency to infinity (#121). The phase stays in
/// range and moves again when the pitch comes back.
#[test]
fn extreme_pitch_never_leaves_the_phase_stuck() {
    let pitch_in = [20.0, 20.0, f32::INFINITY, f32::NAN, 0.0, 0.0, 0.0, 0.0];
    let own = &outputs(&PHASE, &[], &[(PITCH_IN, &pitch_in)])[PHASE_OUT];
    assert!(own.iter().all(|p| (0.0..1.0).contains(p)), "{own:?}");
    let step = own[7] - own[6];
    assert!((step - pitch::to_hz(0.0) / RATE).abs() < 1e-6, "{own:?}");

    let source = ramp(1_000, 1);
    let out = &outputs(&PHASE, &[], &[(PITCH_IN, &pitch_in), (Phase::PHASE_IN, &source[..8])])[PHASE_OUT];
    assert!(out.iter().all(|p| (0.0..1.0).contains(p)), "{out:?}");
    assert!((out[7] - out[6] - 0.001).abs() < 1e-6, "{out:?}");
}

/// Turned up by whole octaves, it is at 0 on each frame where its source is,
/// however long it plays.
#[test]
fn octaves_stay_locked() {
    for octave in 1..=10 {
        assert!(
            Speed::of(0.0, 0.0, octave as f32) == Speed::Locked(2f64.powi(octave)),
            "octave {octave} is exact"
        );
    }
    for (octave, times) in [(1.0, 2.0), (2.0, 4.0)] {
        // 7 frames per cycle, so no other frame is near 0.
        let phase = ramp(7, 10_001);
        let out = &outputs(&PHASE, &[(Phase::OCTAVE, octave)], &[(Phase::PHASE_IN, &phase)])[PHASE_OUT];
        assert!(out.iter().step_by(7).all(|&p| p == 0.0), "octave {octave}");
        assert_eq!(out[1], (times / 7.0) as f32 % 1.0);
    }
}

/// Any other speed is that many times the source's speed: a fifth by Tune, an
/// octave by the pitch, and an octave down, forward and backward.
#[test]
fn it_runs_at_the_speed_of_its_pitch() {
    let phase = ramp(1_000, 3);
    for (params, pitch_in, speed) in [
        (vec![(Phase::TUNE, 7.0)], 0.0, 2f64.powf(7.0 / 12.0)),
        (vec![], 0.1, 2.0),
        (vec![(Phase::OCTAVE, -1.0)], 0.0, 0.5),
        (vec![(Phase::OCTAVE, 1.0), (Phase::TUNE, 12.0)], -0.1, 2.0),
    ] {
        for (source, way) in [(phase.clone(), 1.0), (backward(&phase), -1.0)] {
            let pitch_in = vec![pitch_in; source.len()];
            let out = &outputs(&PHASE, &params, &[(PITCH_IN, &pitch_in), (Phase::PHASE_IN, &source)])[PHASE_OUT];
            for (i, &got) in out.iter().enumerate() {
                let off = f64::from(got) - way * speed * i as f64 / 1_000.0;
                assert!((off - off.round()).abs() < 1e-3, "{speed} {way}, frame {i}: {got}");
            }
        }
    }
}

/// A turned knob moves the output by no more than one step of the new speed,
/// and fires nothing.
#[test]
fn a_change_of_speed_makes_no_jump() {
    let phase = ramp(1_000, 1);
    let mut player = Player::new(&PHASE, &[], 64);
    let turns = [
        (Phase::OCTAVE, 1.0),
        (Phase::OCTAVE, 3.0),
        (Phase::TUNE, 5.0),
        (Phase::OCTAVE, -2.0),
        (Phase::TUNE, 0.0),
        (Phase::OCTAVE, 0.0),
    ];
    player.play(&[(Phase::PHASE_IN, &phase[..100])]);
    for (turn, (param, value)) in turns.into_iter().enumerate() {
        player.set(param, value);
        let from = 100 + 7 * turn;
        player.play(&[(Phase::PHASE_IN, &phase[from..from + 7])]);
    }
    let out = &player.outputs[PHASE_OUT];
    for (i, pair) in out.windows(2).enumerate() {
        let step = f64::from(pair[1] - pair[0]);
        let step = (step - step.round()).abs();
        // At most three octaves and a fourth up.
        assert!(step <= 0.0108, "frame {}: {step}", i + 1);
    }
    assert_eq!(fires(&player.outputs[TRIGGER_OUT]), wraps(out));
}

/// A cable takes over at its own place and fires nothing by that, and a
/// pulled one leaves the phase to run on from where it is.
#[test]
fn plugging_and_pulling_fire_nothing() {
    let mut player = Player::new(&PHASE, &[], 512);
    let silent = [0.0; 20];
    player.play(&[(PITCH_IN, &silent)]);
    let source: Vec<f32> = (0..20).map(|i| 0.7 + i as f32 / 1_000.0).collect();
    player.play(&[(Phase::PHASE_IN, &source)]);
    player.play(&[(PITCH_IN, &silent)]);
    let out = &player.outputs[PHASE_OUT];
    assert_eq!(out[20..40], source);
    let step = pitch::to_hz(0.0) / RATE;
    assert!((out[40] - out[39] - step).abs() < 1e-6, "{} {}", out[39], out[40]);
    assert_eq!(fires(&player.outputs[TRIGGER_OUT]), [0], "only its own first frame");
    // A source at exactly 0 is at the start of its cycle.
    let mut player = Player::new(&PHASE, &[], 512);
    player.play(&[(PITCH_IN, &silent)]);
    player.play(&[(Phase::PHASE_IN, &ramp(100, 1))]);
    assert_eq!(fires(&player.outputs[TRIGGER_OUT]), [0, 20]);
}

/// A new instance after a graph swap goes on in the middle of a cycle.
#[test]
fn a_swap_goes_on() {
    let phase = ramp(200, 3);
    let reset = gate(phase.len(), &[130]);
    let params = [(Phase::OCTAVE, 1.0)];
    let whole = outputs(&PHASE, &params, &[(Phase::PHASE_IN, &phase), (RESET_IN, &reset)]);
    let mut player = Player::new(&PHASE, &params, 64);
    player.play(&[(Phase::PHASE_IN, &phase[..333]), (RESET_IN, &reset[..333])]);
    player.swap(&params);
    player.play(&[(Phase::PHASE_IN, &phase[333..]), (RESET_IN, &reset[333..])]);
    assert_eq!(player.outputs, whole);
}
