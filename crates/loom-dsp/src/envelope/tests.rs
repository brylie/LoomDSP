use super::*;
use crate::testing::RATE;

/// Straight stages of 10, 20, and 30 ms at a sustain of 0.5.
const ADSR: Settings = Settings {
    delay: 0.0,
    attack: 0.01,
    hold: 0.0,
    decay: 0.02,
    sustain: 0.5,
    release: 0.03,
    mode: Mode::Adsr,
    looping: false,
    power: 1.0,
};

/// Frames in `seconds`.
fn frames(seconds: f32) -> usize {
    (seconds * RATE) as usize
}

/// Each stage reaches its level at its time, within one frame.
#[test]
fn stages_take_their_set_times() {
    let mut env = Envelope::new(RATE);
    for _ in 0..frames(ADSR.attack) {
        env.tick(true, ADSR);
    }
    assert!((env.level() - 1.0).abs() < 1e-3);
    for _ in 0..frames(ADSR.decay) {
        env.tick(true, ADSR);
    }
    assert!((env.level() - ADSR.sustain).abs() < 1e-3);
    for _ in 0..frames(0.5) {
        assert_eq!(env.tick(true, ADSR), ADSR.sustain);
    }
    for _ in 0..frames(ADSR.release) {
        env.tick(false, ADSR);
    }
    assert!(env.level().abs() < 1e-3);
    env.tick(false, ADSR);
    assert_eq!(env.level(), 0.0);
}

/// An AD envelope runs to the end, even after the gate falls.
#[test]
fn ad_ignores_the_falling_gate() {
    let settings = Settings { mode: Mode::Ad, ..ADSR };
    let mut env = Envelope::new(RATE);
    env.tick(true, settings);
    let mut peak: f32 = 0.0;
    for _ in 0..frames(settings.attack + settings.decay) + 1 {
        peak = peak.max(env.tick(false, settings));
    }
    assert!((peak - 1.0).abs() < 1e-3);
    assert_eq!(env.tick(false, settings), 0.0);
}

/// A retrigger starts from the current level, so the output does not jump.
#[test]
fn retrigger_does_not_jump() {
    let mut env = Envelope::new(RATE);
    for _ in 0..frames(0.1) {
        env.tick(true, ADSR);
    }
    for _ in 0..frames(ADSR.release / 2.0) {
        env.tick(false, ADSR);
    }
    let before = env.level();
    let after = env.tick(true, ADSR);
    assert!(after > before && after - before < 0.02, "{before} to {after}");
}

/// The level never leaves 0 to 1, at any bend and with fast gates.
#[test]
fn level_stays_in_range() {
    for curve in [-1.0, -0.5, 0.0, 0.5, 1.0] {
        let settings = Settings {
            power: power(curve),
            ..ADSR
        };
        let mut env = Envelope::new(RATE);
        for i in 0..20_000 {
            let level = env.tick(i % 777 < 300, settings);
            assert!((0.0..=1.0).contains(&level), "curve {curve}, frame {i}: {level}");
        }
    }
}

/// The bend meets both ends of a stage at any power, and a power above 1
/// starts fast with a slow tail.
#[test]
fn fall_shape() {
    for k in [0.125, 1.0, 8.0] {
        assert_eq!(fall(0.0, k), 1.0);
        assert_eq!(fall(1.0, k), 0.0);
    }
    assert!(fall(0.5, power(1.0)) < 0.5);
    assert!(fall(0.5, power(-1.0)) > 0.5);
    assert_eq!(power(0.0), 1.0);
}

/// `reset` returns to idle, so a held gate counts as a new rising edge.
#[test]
fn reset_returns_to_idle() {
    let mut env = Envelope::new(RATE);
    for _ in 0..100 {
        env.tick(true, ADSR);
    }
    env.reset();
    assert_eq!(env.level(), 0.0);
    assert!(env.tick(true, ADSR) > 0.0);
}

/// A reset envelope equals a new one, whatever it was doing, and in AD too.
#[test]
fn reset_equals_new() {
    let ad = Settings { mode: Mode::Ad, ..ADSR };
    for settings in [ADSR, ad] {
        let mut env = Envelope::new(RATE);
        // Long enough to be in the decay, which remembers its mode.
        for _ in 0..frames(settings.attack) + 2 {
            env.tick(true, settings);
        }
        env.reset();
        assert_eq!(env, Envelope::new(RATE));
    }
}

/// `settings` with a delay and a hold of `frames` each.
fn with_frames(settings: Settings, delay: u32, hold: u32) -> Settings {
    Settings {
        delay: delay as f32 / RATE,
        hold: hold as f32 / RATE,
        ..settings
    }
}

/// The levels of `frames` ticks with the gate at `gate`.
fn run(env: &mut Envelope, gate: bool, settings: Settings, frames: usize) -> Vec<f32> {
    (0..frames).map(|_| env.tick(gate, settings)).collect()
}

/// The gate rises on frame r: the level holds on frames r to r + N - 1 and
/// the attack's first step lands on frame r + N. With N = 0 it lands on
/// frame r, as with no delay at all.
#[test]
fn a_delay_holds_whole_frames_before_the_attack() {
    for n in [0_usize, 1, 480] {
        let settings = with_frames(ADSR, n as u32, 0);
        let mut env = Envelope::new(RATE);
        let levels = run(&mut env, true, settings, n + 2);
        assert!(levels[..n].iter().all(|&v| v == 0.0), "delay {n}: {:?}", &levels[..n]);
        let mut plain = Envelope::new(RATE);
        assert_eq!(levels[n], plain.tick(true, ADSR), "delay {n}: the attack's first step");
    }
}

/// The attack reaches 1 on frame a: the level is 1 on frames a + 1 to
/// a + N and the decay's first step lands on frame a + N + 1. With N = 0 it
/// lands on frame a + 1, as with no hold at all.
#[test]
fn a_hold_stays_at_1_for_whole_frames_before_the_decay() {
    for n in [0_usize, 1, 480] {
        let settings = with_frames(ADSR, 0, n as u32);
        let mut env = Envelope::new(RATE);
        let levels = run(&mut env, true, settings, frames(ADSR.attack) + n + 4);
        let a = levels.iter().position(|&v| v == 1.0).unwrap();
        assert!(levels[a + 1..=a + n].iter().all(|&v| v == 1.0), "hold {n}");
        let mut plain = Envelope::new(RATE);
        let reference = run(&mut plain, true, ADSR, a + 2);
        assert_eq!(levels[a + n + 1], reference[a + 1], "hold {n}: the decay's first step");
    }
}

/// From a level that is not falling, a delay holds it: a retrigger during
/// the sustain waits at the sustain level.
#[test]
fn a_delay_from_the_sustain_holds_the_level() {
    let settings = with_frames(ADSR, 100, 0);
    let mut env = Envelope::new(RATE);
    run(&mut env, true, settings, 3_000);
    assert_eq!(env.level(), ADSR.sustain);
    run(&mut env, false, settings, 1);
    // The release's first frame, then a rise: the delay holds that level.
    let held = env.level();
    let levels = run(
        &mut env,
        true,
        Settings {
            release: 10.0,
            ..settings
        },
        1,
    );
    assert!(levels[0] < held, "the release goes on through the delay");
}

/// A gate that rises during a release with a delay set lets the release go
/// on falling, sample for sample as if the gate had not risen, until the
/// attack starts from that level. A gate that falls again during that delay
/// continues the same release.
#[test]
fn a_release_goes_on_through_a_delay() {
    let settings = with_frames(ADSR, 200, 0);
    let mut env = Envelope::new(RATE);
    run(&mut env, true, settings, 3_000);
    run(&mut env, false, settings, 100);
    let mut untouched = env.clone();
    let through_delay = run(&mut env, true, settings, 200);
    let release = run(&mut untouched, false, settings, 300);
    assert_eq!(through_delay, release[..200]);
    // Then the attack, from the release's level.
    let next = env.tick(true, settings);
    assert!(next > release[199]);

    // The gate falls again in the middle of the delay: the release does
    // not restart.
    let mut env = Envelope::new(RATE);
    run(&mut env, true, settings, 3_000);
    run(&mut env, false, settings, 100);
    let mut levels = run(&mut env, true, settings, 50);
    levels.extend(run(&mut env, false, settings, 250));
    assert_eq!(levels, release);
}

/// A rising edge during a delay starts the delay again.
#[test]
fn a_retrigger_during_the_delay_starts_it_again() {
    let settings = Settings {
        mode: Mode::Ad,
        ..with_frames(ADSR, 100, 0)
    };
    let mut env = Envelope::new(RATE);
    run(&mut env, true, settings, 1);
    run(&mut env, false, settings, 59);
    // AD ignores the falling gate; the rise on frame 60 restarts the wait.
    let levels = run(&mut env, true, settings, 101);
    assert!(levels[..100].iter().all(|&v| v == 0.0));
    assert!(levels[100] > 0.0);
}

/// In ADSR and AR, the gate falling during the delay releases from the
/// present level; in AD it changes nothing.
#[test]
fn the_gate_falling_during_the_delay() {
    for mode in [Mode::Adsr, Mode::Ar] {
        let settings = Settings {
            mode,
            ..with_frames(ADSR, 100, 0)
        };
        let mut env = Envelope::new(RATE);
        run(&mut env, true, settings, 10);
        let levels = run(&mut env, false, settings, 200);
        assert!(levels.iter().all(|&v| v == 0.0), "{mode:?}: released from 0");
    }
    let settings = Settings {
        mode: Mode::Ad,
        ..with_frames(ADSR, 100, 0)
    };
    let mut env = Envelope::new(RATE);
    run(&mut env, true, settings, 10);
    let levels = run(&mut env, false, settings, 200);
    assert!(levels[90] > 0.0, "AD attacks after its delay");
}

/// In ADSR, the gate falling during the hold releases from 1; in AD the
/// hold runs on.
#[test]
fn the_gate_falling_during_the_hold() {
    let settings = with_frames(ADSR, 0, 480);
    let mut env = Envelope::new(RATE);
    run(&mut env, true, settings, frames(ADSR.attack) + 10);
    assert_eq!(env.level(), 1.0);
    let levels = run(&mut env, false, settings, 2);
    assert!(levels[0] < 1.0 && levels[1] < levels[0], "ADSR releases");

    let ad = Settings {
        mode: Mode::Ad,
        ..settings
    };
    let mut env = Envelope::new(RATE);
    run(&mut env, true, ad, frames(ADSR.attack) + 10);
    let levels = run(&mut env, false, ad, 400);
    assert!(levels.iter().all(|&v| v == 1.0), "AD holds");
}

/// AR rises to 1 while the gate is high, holds 1 whatever `hold`, `decay`,
/// and `sustain` say, and releases when the gate falls.
#[test]
fn ar_rises_holds_1_and_releases() {
    let settings = Settings {
        mode: Mode::Ar,
        sustain: 0.2,
        looping: true,
        ..with_frames(ADSR, 0, 480)
    };
    let mut env = Envelope::new(RATE);
    let levels = run(&mut env, true, settings, frames(ADSR.attack) + 2_000);
    let a = levels.iter().position(|&v| v == 1.0).unwrap();
    assert!(a <= frames(ADSR.attack));
    assert!(levels[a..].iter().all(|&v| v == 1.0));
    let release = run(&mut env, false, settings, frames(ADSR.release) + 1);
    assert!(release.windows(2).all(|w| w[1] < w[0] || w[1] == 0.0));
    assert_eq!(*release.last().unwrap(), 0.0);
}

/// AD with loop cycles from 0 to 1 and back while the gate is high, the
/// hold repeating and the delay not; once the gate falls, the cycle running
/// finishes and the envelope stops at 0.
#[test]
fn ad_loops_while_the_gate_is_high() {
    let settings = Settings {
        mode: Mode::Ad,
        looping: true,
        ..with_frames(ADSR, 100, 50)
    };
    let mut env = Envelope::new(RATE);
    let levels = run(&mut env, true, settings, 4_000);
    // 100 frames of delay once, then cycles of attack, hold, and decay.
    assert!(levels[..100].iter().all(|&v| v == 0.0));
    let cycle = frames(ADSR.attack) + 50 + frames(ADSR.decay);
    let peaks = levels.windows(2).filter(|w| w[0] < 1.0 && w[1] == 1.0).count();
    assert!(peaks >= (4_000 - 100) / cycle, "{peaks} peaks");
    let lows = levels[100..].iter().filter(|&&v| v == 0.0).count();
    assert!(lows <= peaks + 1, "no delay between cycles: {lows} frames at 0");
    let tail = run(&mut env, false, settings, cycle + 10);
    assert_eq!(*tail.last().unwrap(), 0.0);
    assert!(tail[cycle..].iter().all(|&v| v == 0.0));
}

/// ADSR with loop cycles between the sustain level and 1 while the gate is
/// high, and the gate falling releases.
#[test]
fn adsr_loops_between_the_sustain_and_1() {
    let settings = Settings { looping: true, ..ADSR };
    let mut env = Envelope::new(RATE);
    let levels = run(&mut env, true, settings, 4_000);
    let after_first = &levels[frames(ADSR.attack) + frames(ADSR.decay) + 2..];
    let low = after_first.iter().copied().fold(1.0, f32::min);
    assert!((low - ADSR.sustain).abs() < 1e-3, "lowest {low}");
    assert!(after_first.contains(&1.0));
    let release = run(&mut env, false, settings, frames(ADSR.release) + 1);
    assert_eq!(*release.last().unwrap(), 0.0);
}

/// A modulated mode reads as the nearest choice, held to the list.
#[test]
fn a_mode_index_rounds_to_the_nearest_choice() {
    let cases = [
        (-1.0, Mode::Adsr),
        (0.49, Mode::Adsr),
        (0.5, Mode::Ad),
        (1.49, Mode::Ad),
        (1.5, Mode::Ar),
        (7.0, Mode::Ar),
        (f32::NAN, Mode::Adsr),
    ];
    for (value, mode) in cases {
        assert_eq!(Mode::from_index(value), mode, "{value}");
    }
}

/// The largest change between two frames of any stage, linear, at these
/// settings: a full-scale step over the shortest stage.
fn steepest(settings: Settings) -> f32 {
    let shortest = settings.attack.min(settings.decay).min(settings.release);
    1.0 / (shortest * RATE) * 1.001
}

/// Drives an envelope in `from` mode until it is in `stage` with the gate
/// at `gate`, or returns `None` if that cell cannot happen.
fn reach(stage: Stage, from: Mode, gate: bool) -> Option<Envelope> {
    let settings = Settings {
        mode: from,
        ..with_frames(ADSR, 120, 120)
    };
    let mut env = Envelope::new(RATE);
    match (stage, gate) {
        (Stage::Idle, _) => {
            run(&mut env, gate, settings, 1);
            run(&mut env, false, settings, 1);
            if gate {
                env.tick(true, settings);
                // Reaching Idle with a high gate: AD after its end.
                if from != Mode::Ad {
                    return None;
                }
                run(&mut env, true, settings, 3_000);
            }
        }
        (Stage::Delay, _) => {
            // From a release, so the delay carries it, then the gate as
            // asked (AD ignores the fall; ADSR and AR release, so their
            // low delay is not a cell).
            run(&mut env, true, settings, 3_000);
            run(&mut env, false, settings, 60);
            run(&mut env, true, settings, 30);
            if !gate {
                if from != Mode::Ad {
                    return None;
                }
                run(&mut env, false, settings, 1);
            }
        }
        (Stage::Attack | Stage::Hold | Stage::Decay, _) => {
            let up_to = match stage {
                Stage::Attack => 120 + frames(ADSR.attack) / 2,
                Stage::Hold => 120 + frames(ADSR.attack) + 60,
                _ => 120 + frames(ADSR.attack) + 120 + frames(ADSR.decay) / 2,
            };
            if from == Mode::Ar && stage != Stage::Attack {
                return None;
            }
            if gate {
                run(&mut env, true, settings, up_to);
            } else {
                // Only AD runs on with the gate low.
                if from != Mode::Ad {
                    return None;
                }
                run(&mut env, true, settings, 1);
                run(&mut env, false, settings, up_to - 1);
            }
        }
        (Stage::Sustain, true) if from != Mode::Ad => {
            run(&mut env, true, settings, 3_000);
        }
        (Stage::Release, false) if from != Mode::Ad => {
            run(&mut env, true, settings, 3_000);
            run(&mut env, false, settings, 60);
        }
        _ => return None,
    }
    (env.stage == stage).then_some(env)
}

/// Every cell of the mode-change table: each stage, each mode it can be
/// reached in, each gate, switched to each other mode. The switch never
/// moves the level more than one frame of the steepest stage does, and the
/// envelope then runs to its end with no larger step.
#[test]
fn every_mode_change_cell_is_click_free() {
    let stages = [
        Stage::Idle,
        Stage::Delay,
        Stage::Attack,
        Stage::Hold,
        Stage::Decay,
        Stage::Sustain,
        Stage::Release,
    ];
    let modes = [Mode::Adsr, Mode::Ad, Mode::Ar];
    let mut cells = 0;
    for stage in stages {
        for from in modes {
            for gate in [true, false] {
                for to in modes {
                    if to == from {
                        continue;
                    }
                    let Some(mut env) = reach(stage, from, gate) else {
                        continue;
                    };
                    cells += 1;
                    let settings = Settings {
                        mode: to,
                        ..with_frames(ADSR, 120, 120)
                    };
                    let limit = steepest(settings);
                    let mut last = env.level();
                    // The switch, then long enough to finish, with the gate
                    // falling half way if it was high.
                    for frame in 0..8_000 {
                        let level = env.tick(gate && frame < 4_000, settings);
                        assert!(
                            (level - last).abs() <= limit,
                            "{stage:?} {from:?} to {to:?}, gate {gate}: frame {frame}, {last} to {level}"
                        );
                        last = level;
                    }
                    assert_eq!(env.level(), 0.0, "{stage:?} {from:?} to {to:?}, gate {gate}: ends at 0");
                }
            }
        }
    }
    assert!(cells >= 40, "{cells} cells reached");
}
