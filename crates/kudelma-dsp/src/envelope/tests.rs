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

/// The bend meets both ends of a stage at any power, a power above 1
/// starts fast with a slow tail, and one below 1 starts slow. Its slope is
/// never steeper than `max(k, 1/k)` anywhere, the ends included, so no
/// stage ends with a jump (docs/design/envelope.md, Curve).
#[test]
fn fall_shape() {
    for k in [0.125, 0.5, 1.0, 2.0, 8.0] {
        assert_eq!(fall(0.0, k), 1.0);
        assert_eq!(fall(1.0, k), 0.0);
        let steepest = k.max(1.0 / k);
        let step = 1.0 / 4_096.0;
        for n in 0..4_096 {
            let x = n as f32 * step;
            let slope = (fall(x, k) - fall(x + step, k)) / step;
            assert!(slope <= steepest * 1.01, "k {k} at {x}: slope {slope}");
        }
    }
    assert!(fall(0.5, power(1.0)) < 0.5);
    assert!(fall(0.5, power(-1.0)) > 0.5);
    // Below 1, the mirror of the shape above it.
    assert!((fall(0.3, 0.125) - (1.0 - fall(0.7, 8.0))).abs() < 1e-6);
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

/// A reset envelope equals a new one, whatever it was doing: in a decay,
/// which remembers its mode, in AD too, in a delay that carries a fall, and
/// in AR's held 1.
#[test]
fn reset_equals_new() {
    let ad = Settings { mode: Mode::Ad, ..ADSR };
    for settings in [ADSR, ad] {
        let mut env = Envelope::new(RATE);
        // Long enough to be in the decay.
        for _ in 0..frames(settings.attack) + 2 {
            env.tick(true, settings);
        }
        env.reset();
        assert_eq!(env, Envelope::new(RATE));
    }
    let delayed = with_frames(ADSR, 100, 0);
    let mut env = Envelope::new(RATE);
    run(&mut env, true, delayed, 3_000);
    run(&mut env, false, delayed, 50);
    run(&mut env, true, delayed, 10);
    assert_eq!((env.stage, env.carry), (Stage::Delay, Carry::Release));
    env.reset();
    assert_eq!(env, Envelope::new(RATE));
    let ar = Settings { mode: Mode::Ar, ..ADSR };
    let mut env = Envelope::new(RATE);
    run(&mut env, true, ar, 3_000);
    assert_eq!((env.stage, env.held_mode, env.level()), (Stage::Sustain, Mode::Ar, 1.0));
    env.reset();
    assert_eq!(env, Envelope::new(RATE));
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

/// A retrigger one frame into a release, with a delay set, carries that
/// release on through the delay.
#[test]
fn a_retrigger_one_frame_into_a_release_carries_it() {
    let settings = with_frames(ADSR, 100, 0);
    let mut env = Envelope::new(RATE);
    run(&mut env, true, settings, 3_000);
    assert_eq!(env.level(), ADSR.sustain);
    run(&mut env, false, settings, 1);
    // The release's first frame, then a rise: the release goes on falling
    // through the delay.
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

/// From a level that is not falling, a delay holds it: a retrigger in the
/// middle of AD's attack waits at that level for the delay's frames, then
/// the attack's first step leaves from it. (In ADSR and AR a retrigger
/// needs the gate to fall first, which starts a release, so it carries a
/// fall.)
#[test]
fn a_delay_holds_a_level_that_is_not_falling() {
    let settings = Settings {
        mode: Mode::Ad,
        ..with_frames(ADSR, 100, 0)
    };
    let mut env = Envelope::new(RATE);
    run(&mut env, true, settings, 100 + frames(ADSR.attack) / 2);
    run(&mut env, false, settings, 1);
    assert_eq!(env.stage, Stage::Attack);
    let held = env.level();
    let mut at_once = env.clone();
    let levels = run(&mut env, true, settings, 101);
    assert!(levels[..100].iter().all(|&v| v == held), "the level holds at {held}");
    let first = at_once.tick(true, Settings { delay: 0.0, ..settings });
    assert_eq!(levels[100], first, "then the attack's first step from it");
}

/// A retrigger in the middle of AD's decay, with a delay set, lets the
/// decay go on falling through the delay, sample for sample as if the gate
/// had not risen, until the attack starts from the level it reached.
#[test]
fn a_delay_carries_a_decay() {
    let settings = Settings {
        mode: Mode::Ad,
        ..with_frames(ADSR, 100, 0)
    };
    let mut env = Envelope::new(RATE);
    run(
        &mut env,
        true,
        settings,
        100 + frames(ADSR.attack) + frames(ADSR.decay) / 3,
    );
    run(&mut env, false, settings, 1);
    assert_eq!(env.stage, Stage::Decay);
    let mut untouched = env.clone();
    let through_delay = run(&mut env, true, settings, 100);
    let decay = run(&mut untouched, false, settings, 100);
    assert_eq!(through_delay, decay);
    assert!(decay.windows(2).all(|w| w[1] < w[0]), "it falls");
    let next = env.tick(true, settings);
    assert!(next > decay[99], "then the attack, from the level reached");
}

/// An envelope in AD's decay, a third of the way down, with `settings`'
/// delay set: the next rising gate starts a delay that carries the decay.
fn in_ads_decay(settings: Settings) -> Envelope {
    let mut env = Envelope::new(RATE);
    let delay = (settings.delay * RATE).round() as usize;
    run(
        &mut env,
        true,
        settings,
        delay + frames(ADSR.attack) + frames(ADSR.decay) / 3,
    );
    run(&mut env, false, settings, 1);
    assert_eq!(env.stage, Stage::Decay);
    env
}

/// A decay carried through a delay keeps the end it started with when the
/// mode changes during the delay (envelope.md, Changing the mode): AD's
/// decay goes on falling to 0 after a switch to ADSR or to AR, frame for
/// frame as in AD. A delay longer than the rest of the decay holds 0 until
/// the attack.
#[test]
fn a_carried_decay_keeps_its_end_through_a_mode_change() {
    let ad = Settings {
        mode: Mode::Ad,
        ..with_frames(ADSR, 100, 0)
    };
    for mode in [Mode::Adsr, Mode::Ar] {
        let mut env = in_ads_decay(ad);
        let mut kept = env.clone();
        let switched = run(&mut env, true, Settings { mode, ..ad }, 100);
        let in_ad = run(&mut kept, true, ad, 100);
        assert_eq!(switched, in_ad, "{mode:?}: the decay keeps AD's end");
        assert!(in_ad.windows(2).all(|w| w[1] < w[0]), "{mode:?}: it falls");
    }

    // The delay outlasts the decay: the level reaches 0 and stays there,
    // also in ADSR, whose own decay would stop at the sustain level.
    let rest = frames(ADSR.decay);
    let long = Settings {
        mode: Mode::Ad,
        ..with_frames(ADSR, rest as u32, 0)
    };
    let mut env = in_ads_decay(long);
    let levels = run(
        &mut env,
        true,
        Settings {
            mode: Mode::Adsr,
            ..long
        },
        rest,
    );
    assert_eq!(levels[rest - 1], 0.0, "the decay reached 0");
    let zero = levels.iter().position(|&v| v == 0.0).unwrap();
    assert!(levels[zero..].iter().all(|&v| v == 0.0), "0 holds until the attack");
    assert!(
        env.tick(
            true,
            Settings {
                mode: Mode::Adsr,
                ..long
            }
        ) > 0.0,
        "then the attack"
    );
}

/// A retrigger during a delay that carries a fall keeps that fall: the delay
/// starts again, and the decay goes on falling through both delays
/// (envelope.md, Delay). Here the gate falls for one frame 30 frames into the
/// delay and rises again; all 131 frames equal the decay with no retrigger,
/// and the attack starts after the second delay's 100 frames.
#[test]
fn a_retrigger_during_a_carried_fall_keeps_it() {
    let ad = Settings {
        mode: Mode::Ad,
        ..with_frames(ADSR, 100, 0)
    };
    let mut env = in_ads_decay(ad);
    let mut untouched = env.clone();
    let mut levels = run(&mut env, true, ad, 30);
    levels.extend(run(&mut env, false, ad, 1));
    levels.extend(run(&mut env, true, ad, 100));
    let decay = run(&mut untouched, false, ad, 131);
    assert_eq!(levels, decay);
    assert!(env.tick(true, ad) > decay[130], "then the attack");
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

/// At 44.1 kHz a time is a whole number of frames only by chance: it is
/// rounded to the nearest, so 10.4 frames of delay or hold take 10 and 10.6
/// take 11.
#[test]
fn frame_counts_round_to_the_nearest() {
    let rate = 44_100.0;
    for (wanted, whole) in [(10.4, 10_usize), (10.6, 11)] {
        let seconds = wanted / rate;
        let delayed = Settings { delay: seconds, ..ADSR };
        let mut env = Envelope::new(rate);
        let levels: Vec<f32> = (0..whole + 1).map(|_| env.tick(true, delayed)).collect();
        assert!(levels[..whole].iter().all(|&v| v == 0.0), "delay {wanted}: {levels:?}");
        assert!(
            levels[whole] > 0.0,
            "delay {wanted}: the attack starts on frame {whole}"
        );

        let held = Settings { hold: seconds, ..ADSR };
        let mut env = Envelope::new(rate);
        let levels: Vec<f32> = (0..2_000).map(|_| env.tick(true, held)).collect();
        let a = levels.iter().position(|&v| v == 1.0).unwrap();
        assert!(levels[a + 1..=a + whole].iter().all(|&v| v == 1.0), "hold {wanted}");
        assert!(
            levels[a + whole + 1] < 1.0,
            "hold {wanted}: the decay starts after {whole}"
        );
    }
}

/// A delay or a hold set below the frames already spent ends the stage on
/// that frame: the next stage's first step lands there.
#[test]
fn a_time_set_below_the_frames_spent_ends_the_stage() {
    let long = with_frames(ADSR, 100, 0);
    let short = with_frames(ADSR, 20, 0);
    let mut env = Envelope::new(RATE);
    let waited = run(&mut env, true, long, 50);
    assert!(waited.iter().all(|&v| v == 0.0));
    let mut plain = Envelope::new(RATE);
    assert_eq!(env.tick(true, short), plain.tick(true, ADSR), "the attack starts now");

    let long = with_frames(ADSR, 0, 100);
    let short = with_frames(ADSR, 0, 20);
    let mut env = Envelope::new(RATE);
    run(&mut env, true, long, frames(ADSR.attack) + 50);
    assert_eq!((env.stage, env.level()), (Stage::Hold, 1.0));
    let first = env.tick(true, short);
    assert!(first < 1.0, "the decay starts now");
    assert_eq!(env.stage, Stage::Decay);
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
    // Every cycle holds 1 for the hold's 50 frames, then 1 more as the
    // attack ends on 1.
    let runs: Vec<usize> = levels
        .split(|&v| v != 1.0)
        .map(<[f32]>::len)
        .filter(|&n| n > 0)
        .collect();
    assert!(runs.len() >= (4_000 - 100) / cycle, "{} cycles", runs.len());
    let whole = &runs[..runs.len() - 1];
    assert!(whole.iter().all(|&n| n == 51), "a hold in every cycle: {runs:?}");
    let lows = levels[100..].iter().filter(|&&v| v == 0.0).count();
    assert!(lows <= runs.len() + 1, "no delay between cycles: {lows} frames at 0");

    // The gate falls during an attack: the cycle still reaches 1, holds,
    // and decays as a gate held high would, then stops at 0.
    let start = levels.iter().rposition(|&v| v == 0.0).unwrap();
    assert!(start + 20 < levels.len());
    let mut env = Envelope::new(RATE);
    run(&mut env, true, settings, start + 20);
    assert_eq!(env.stage, Stage::Attack);
    let mut high = env.clone();
    let tail = run(&mut env, false, settings, cycle + 100);
    let reference = run(&mut high, true, settings, cycle + 100);
    let end = reference.iter().position(|&v| v == 0.0).unwrap();
    assert!(tail.contains(&1.0), "the cycle reaches 1");
    assert_eq!(tail[..=end], reference[..=end], "and finishes as if held");
    assert!(tail[end..].iter().all(|&v| v == 0.0), "then stops at 0");
    assert!(
        reference[end + 1..].iter().any(|&v| v > 0.0),
        "where a held gate loops on"
    );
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

/// The stage a cell leads to right after the switch, and whether the stage
/// goes on as it was (docs/design/envelope.md, the mode-change table).
fn leads_to(stage: Stage, gate: bool, to: Mode) -> (Stage, bool) {
    match (stage, gate, to) {
        (Stage::Idle | Stage::Release, _, _) => (stage, true),
        (Stage::Delay | Stage::Attack | Stage::Hold, false, Mode::Ar) => (Stage::Release, false),
        (Stage::Delay | Stage::Attack | Stage::Hold, _, _) => (stage, true),
        (Stage::Decay, true, Mode::Ar) | (Stage::Sustain, true, Mode::Ar) => (Stage::Attack, false),
        (Stage::Decay | Stage::Sustain, true, _) => (Stage::Decay, false),
        (Stage::Decay, false, _) => (Stage::Release, false),
        (Stage::Sustain, false, _) => unreachable!("a sustain with the gate low"),
    }
}

/// Where the level settles while the gate stays high, in mode `to`.
fn settles_at(to: Mode, settings: Settings) -> f32 {
    match to {
        Mode::Adsr => settings.sustain,
        Mode::Ad => 0.0,
        Mode::Ar => 1.0,
    }
}

/// Every cell of the mode-change table: each stage, each mode it can be
/// reached in, each gate, switched to each other mode. Right after the
/// switch the envelope is in the stage the table gives; a stage that goes
/// on matches one left in the old mode up to its next stage; with the gate
/// high the level settles where the new mode holds. The switch never moves
/// the level more than one frame of the steepest stage does, and the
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
                    let cell = format!("{stage:?} {from:?} to {to:?}, gate {gate}");
                    let old = Settings {
                        mode: from,
                        ..with_frames(ADSR, 120, 120)
                    };
                    let settings = Settings { mode: to, ..old };
                    let mut kept = env.clone();
                    let limit = steepest(settings);
                    let mut last = env.level();
                    let (next, goes_on) = leads_to(stage, gate, to);
                    // The switch, then long enough to finish, with the gate
                    // falling half way if it was high.
                    for frame in 0..8_000 {
                        let high = gate && frame < 4_000;
                        let level = env.tick(high, settings);
                        if frame == 0 {
                            assert_eq!(env.stage, next, "{cell}: the stage after the switch");
                        }
                        if goes_on && kept.stage == stage {
                            let before = kept.tick(high, old);
                            if kept.stage == stage {
                                assert_eq!(level, before, "{cell}: frame {frame} goes on as it was");
                            }
                        }
                        if high && frame == 3_999 && !matches!(stage, Stage::Idle | Stage::Release) {
                            let end = settles_at(to, settings);
                            assert_eq!(level, end, "{cell}: settles at {end} while the gate is high");
                        }
                        assert!(
                            (level - last).abs() <= limit,
                            "{cell}: frame {frame}, {last} to {level}"
                        );
                        last = level;
                    }
                    assert_eq!(env.level(), 0.0, "{cell}: ends at 0");
                }
            }
        }
    }
    assert_eq!(cells, 44, "every cell of the table is reached");
}

/// No stage steps further in a frame than its curve's steepest slope
/// allows, at curve -1 and 1, in every mode, with loop on: a stage ends
/// without a jump, so a loop repeats no click (DSP review, #1073).
#[test]
fn the_curve_never_clicks_at_its_extremes() {
    for curve in [-1.0, 1.0] {
        let k = power(curve);
        for mode in [Mode::Adsr, Mode::Ad, Mode::Ar] {
            let settings = Settings {
                mode,
                looping: true,
                power: k,
                ..with_frames(ADSR, 30, 30)
            };
            let limit = steepest(settings) * k.max(1.0 / k);
            let mut env = Envelope::new(RATE);
            let mut last = 0.0;
            for frame in 0..12_000 {
                // Gates of every length, so retriggers land in every stage.
                let gate = (frame / 700) % 3 != 2 && frame % 1_300 > 40;
                let level = env.tick(gate, settings);
                assert!(
                    (level - last).abs() <= limit,
                    "curve {curve}, {mode:?}: frame {frame}, {last} to {level}"
                );
                last = level;
            }
        }
    }
}

/// The place runs through each stage's number in order and never reaches
/// the next one early: idle is 0, the attack 2.x, the decay 4.x, the
/// sustain 5, the release 6.x, and idle again after it.
#[test]
fn the_place_follows_the_stages() {
    let mut env = Envelope::new(RATE);
    assert_eq!(env.place(0.0, 0.0), 0.0);
    let mut seen = Vec::new();
    let held = frames(0.01) + frames(0.02) + 20;
    for frame in 0..held + frames(0.03) + 20 {
        env.tick(frame < held, ADSR);
        let place = env.place(ADSR.delay, ADSR.hold);
        let number = place.floor();
        assert!(
            seen.last().is_none_or(|&last| last <= number || number == 0.0),
            "{place}"
        );
        if seen.last() != Some(&number) {
            seen.push(number);
        }
    }
    assert_eq!(seen, [2.0, 4.0, 5.0, 6.0, 0.0]);
}

/// Halfway through the attack the place is 2.5, give or take a frame.
#[test]
fn the_place_counts_progress() {
    let mut env = Envelope::new(RATE);
    for _ in 0..frames(0.005) {
        env.tick(true, ADSR);
    }
    assert!((env.place(0.0, 0.0) - 2.5).abs() < 0.01, "{}", env.place(0.0, 0.0));
}
