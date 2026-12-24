use super::*;

/// The soft limit is exact up to the knee, never passes the ceiling, keeps
/// the sign, and has no corner at the knee.
#[test]
fn the_soft_limit_is_exact_below_the_knee_and_bounded_above() {
    for x in [0.0, 0.1, -0.3, 0.5, -0.5, 0.99, 1.0, -1.0] {
        assert_eq!(soft_limit(x), x);
    }
    for x in [1.1_f32, 1.5, 3.0, 1e6, f32::MAX] {
        let y = soft_limit(x);
        assert!(y > KNEE && y <= CEILING, "{x} -> {y}");
        assert_eq!(soft_limit(-x), -y);
    }
    // The slope just above the knee is 1, as just below.
    let above = (soft_limit(1.0 + 1e-3) - 1.0) / 1e-3;
    assert!((above - 1.0).abs() < 1e-3, "slope {above}");
    // It rises the whole way.
    let mut last = 0.0;
    for i in 0..1000 {
        let y = soft_limit(i as f32 * 0.01);
        assert!(y >= last);
        last = y;
    }
}

/// `bend` with the soft limit's knee and ceiling is the soft limit, and with
/// a lower ceiling it is exact up to its knee, rises the whole way, and never
/// passes the ceiling.
#[test]
fn bend_is_the_soft_limit_for_any_ceiling() {
    for i in -4000..4000 {
        let x = i as f32 * 0.001;
        assert_eq!(bend(x, KNEE, CEILING).to_bits(), soft_limit(x).to_bits());
    }
    let mut last = -2.0;
    for i in -40_000..40_000 {
        let x = i as f32 * 1e-4;
        let y = bend(x, 1.0, 1.5);
        if x.abs() <= 1.0 {
            assert_eq!(y, x);
        }
        assert!(y.abs() <= 1.5 && y >= last, "{x} -> {y}");
        last = y;
    }
    assert_eq!(bend(f32::NAN, 1.0, 1.5), 0.0);
}

/// The wow and the flutter apart add up to the whole offset.
#[test]
fn the_wobble_parts_add_up() {
    let (mut whole, mut parts) = (Wobble::new(7, 0.25, 48_000.0), Wobble::new(7, 0.25, 48_000.0));
    for _ in 0..100_000 {
        let (wow, flutter) = parts.tick_parts();
        assert_eq!(whole.tick(), wow + flutter);
        assert!(wow.abs() <= 0.003 && flutter.abs() <= 0.000_05);
    }
}

/// A sample that is not finite is written as 0, so it cannot circulate
/// (delay-effect.md, rule 16).
#[test]
fn the_soft_limit_writes_a_non_finite_sample_as_zero() {
    for x in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(soft_limit(x), 0.0, "{x}");
    }
}

/// In Fade, a target 1 sample or more away starts a 30 ms raised-cosine
/// crossfade whose two levels sum to 1, and the head rests on the target
/// after it.
#[test]
fn a_fade_crossfades_with_a_raised_cosine() {
    for rate in [44_100.0, 48_000.0] {
        let mut heads = Heads::new(100.0, rate);
        let length = heads.fade_length();
        assert_eq!(length, (0.030 * f64::from(rate)).round() as u32);
        // At rest on the target: nothing moves.
        assert_eq!(heads.tick(Target::one(100.0), Move::Fade).level, 0.0);
        let first = heads.tick(Target::one(250.0), Move::Fade);
        assert_eq!((first.old.last(), first.new.last(), first.level), (100.0, 250.0, 0.0));
        for n in 1..=length {
            // A new target waits until the fade ends.
            let now = heads.tick(Target::one(900.0), Move::Fade);
            let expected = 0.5 - 0.5 * (PI * f64::from(n) / f64::from(length)).cos();
            assert!((f64::from(now.level) - expected).abs() < 1e-6);
            assert_eq!((now.old.last(), now.new.last()), (100.0, 250.0));
        }
        assert!(!heads.is_fading());
        assert_eq!(heads.delay(), 250.0);
        // The waiting target starts the next fade.
        assert_eq!(heads.tick(Target::one(900.0), Move::Fade).new.last(), 900.0);
    }
}

/// A head left between samples by a glide fades to the whole target, so a
/// settled head reads the buffer exactly.
#[test]
fn a_head_between_samples_fades_to_the_target() {
    let mut heads = Heads::new(100.4, 48_000.0);
    let now = heads.tick(Target::one(100.0), Move::Fade);
    assert!(heads.is_fading());
    assert_eq!(now.new.last(), 100.0);
}

/// A glide follows a one-pole smoother with the given time constant and
/// snaps to the target within 0.001 samples.
#[test]
fn a_glide_follows_a_one_pole_smoother() {
    let rate = 48_000.0;
    for seconds in [0.1, 0.25] {
        let mut heads = Heads::new(0.0, rate);
        let frames = (seconds * f64::from(rate)) as usize;
        let mut last = 0.0;
        for _ in 0..frames {
            let now = heads.tick(Target::one(1000.0), Move::Glide(seconds));
            assert_eq!(now.level, 0.0);
            last = now.old.last();
        }
        // After one time constant, 1 - 1/e of the way.
        let expected = 1000.0 * (1.0 - (-1.0_f64).exp());
        assert!((last - expected).abs() < 0.1, "{last} vs {expected}");
        for _ in 0..frames * 20 {
            heads.tick(Target::one(1000.0), Move::Glide(seconds));
        }
        assert_eq!(heads.delay(), 1000.0);
    }
}

/// A long glide moves the delay at most half a sample per sample, so the
/// read never stops or runs backward, and it still arrives.
#[test]
fn a_glide_moves_at_most_half_a_sample_per_sample() {
    let rate = 48_000.0;
    let target = 8.0 * f64::from(rate);
    let mut heads = Heads::new(0.375 * f64::from(rate), rate);
    let mut last = heads.delay();
    let mut frames = 0;
    while heads.delay() != target {
        let now = heads.tick(Target::one(target), Move::Glide(0.1));
        let moved = now.old.last() - last;
        assert!(moved > 0.0 && moved <= MOST_GLIDE, "frame {frames}: moved {moved}");
        last = now.old.last();
        frames += 1;
        assert!(frames < 20 * 48_000, "never arrived");
    }
    // 7.625 s of delay at half a sample per sample takes at least 15.25 s.
    assert!(frames as f64 >= (target - 0.375 * f64::from(rate)) / MOST_GLIDE);
    // And back down: the read never moves faster than 1.5 times.
    while heads.delay() != 100.0 {
        let now = heads.tick(Target::one(100.0), Move::Glide(0.1));
        assert!(last - now.old.last() <= MOST_GLIDE);
        last = now.old.last();
    }
}

/// `taps` taps of time `time` and no shift.
fn taps(time: f64, taps: usize) -> Target {
    Target { time, taps, shift: 0.0 }
}

/// Tap k of N sits on `round(k × T / N)`, less the shift, and the last tap
/// on T itself (delay-effect.md, rule 26).
#[test]
fn taps_sit_on_whole_samples_at_their_share_of_the_time() {
    let mut heads = Heads::new(0.0, 48_000.0);
    heads.settle(taps(1000.0, 3));
    assert_eq!(heads.moving_to().used(), &[333.0, 667.0, 1000.0]);
    heads.settle(Target {
        time: 1000.0,
        taps: 4,
        shift: 10.0,
    });
    assert_eq!(heads.moving_to().used(), &[240.0, 490.0, 740.0, 990.0]);
    // Out of range counts are held between 1 and 4.
    heads.settle(taps(1000.0, 9));
    assert_eq!(heads.moving_to().count, MOST_TAPS);
    heads.settle(taps(1000.0, 0));
    assert_eq!(heads.moving_to().used(), &[1000.0]);
}

/// A new number of taps always starts a fade, in Glide too, and every tap
/// of both sets shares it. A count that changes while it runs waits for its
/// end, as a new time does (rule 26).
#[test]
fn a_new_number_of_taps_fades_and_waits() {
    for how in [Move::Fade, Move::Glide(0.1)] {
        let mut heads = Heads::new(1200.0, 48_000.0);
        let first = heads.tick(taps(1200.0, 4), how);
        assert!(heads.is_fading());
        assert_eq!(first.old.used(), &[1200.0]);
        assert_eq!(first.new.used(), &[300.0, 600.0, 900.0, 1200.0]);
        for _ in 0..heads.fade_length() {
            let now = heads.tick(taps(1200.0, 2), how);
            assert_eq!(now.new.count, 4);
        }
        assert!(!heads.is_fading());
        let next = heads.tick(taps(1200.0, 2), how);
        assert_eq!(next.new.used(), &[600.0, 1200.0]);
        assert_eq!(next.old.count, 4);
    }
}

/// A new shift, such as Diffuse's shorter read, starts a fade in Glide too
/// (rule 28).
#[test]
fn a_new_shift_fades_in_glide_too() {
    let mut heads = Heads::new(1200.0, 48_000.0);
    let now = heads.tick(
        Target {
            time: 1200.0,
            taps: 1,
            shift: 50.0,
        },
        Move::Glide(0.25),
    );
    assert!(heads.is_fading());
    assert_eq!(now.new.used(), &[1150.0]);
}

/// A capped glide of 4 taps moves no tap more than half a sample a frame,
/// and keeps every tap at its share of the last on every frame, to 1e-9.
/// Where it ends, inner taps between samples fade to their whole samples.
#[test]
fn a_capped_glide_of_four_taps_keeps_their_ratios() {
    let rate = 48_000.0;
    let mut heads = Heads::new(0.0, rate);
    heads.settle(taps(4000.0, 4));
    // 100000.5, 200001, and 300001.5 are between samples at the end.
    let target = taps(400_002.0, 4);
    let mut last = heads.moving_to();
    let mut frames = 0;
    loop {
        let now = heads.tick(target, Move::Glide(0.1));
        if heads.is_fading() {
            break;
        }
        for k in 0..4 {
            let moved = now.old.delays[k] - last.delays[k];
            assert!(
                (0.0..=MOST_GLIDE).contains(&moved),
                "frame {frames}, tap {k}: moved {moved}"
            );
            let ratio = now.old.delays[k] / now.old.last();
            assert!(
                (ratio - (k + 1) as f64 / 4.0).abs() < 1e-9,
                "frame {frames}, tap {k}: {ratio}"
            );
        }
        last = now.old;
        frames += 1;
        assert!(frames < 60 * 48_000, "never arrived");
    }
    assert!(heads.is_fading(), "the inner taps fade to whole samples");
    for _ in 0..=heads.fade_length() {
        heads.tick(target, Move::Glide(0.1));
    }
    assert!(!heads.is_fading());
    assert_eq!(heads.moving_to().used(), &[100_001.0, 200_001.0, 300_002.0, 400_002.0]);
    // At rest on whole samples, nothing moves.
    let now = heads.tick(target, Move::Glide(0.1));
    assert_eq!(now.level, 0.0);
    assert!(!heads.is_fading());
}

/// Taps moved off their ratios, as when a wobble stops, glide back to them
/// with no tap moving more than half a sample a frame.
#[test]
fn moved_taps_glide_back_to_their_ratios() {
    let mut heads = Heads::new(0.0, 48_000.0);
    heads.settle(taps(4000.0, 4));
    heads.move_by(|_| 37.3);
    assert_eq!(heads.moving_to().used(), &[1037.3, 2037.3, 3037.3, 4037.3]);
    let mut last = heads.moving_to();
    for _ in 0..96_000 {
        let now = heads.tick(taps(4000.0, 4), Move::Glide(0.1));
        assert!(!heads.is_fading());
        for k in 0..4 {
            assert!((now.old.delays[k] - last.delays[k]).abs() <= MOST_GLIDE);
        }
        last = now.old;
    }
    assert_eq!(heads.moving_to().used(), &[1000.0, 2000.0, 3000.0, 4000.0]);
}

/// Moving the taps while a fade runs moves each set by its own offset and
/// lets the fade go on, so the fade does not step (rule 26).
#[test]
fn moving_taps_mid_fade_keeps_the_fade() {
    let mut heads = Heads::new(0.0, 48_000.0);
    heads.settle(taps(1200.0, 2));
    let first = heads.tick(taps(1200.0, 3), Move::Glide(0.25));
    assert!(heads.is_fading());
    heads.move_by(|t| if t.count() == 2 { 5.0 } else { 3.0 });
    assert!(heads.is_fading());
    let now = heads.tick(taps(1200.0, 3), Move::Glide(0.25));
    assert_eq!(now.old.used(), &[605.0, 1205.0]);
    assert_eq!(now.new.used(), &[403.0, 803.0, 1203.0]);
    assert!(now.level > first.level, "the fade goes on");
    // With no fade the two sets are one, and move alike.
    let mut heads = Heads::new(0.0, 48_000.0);
    heads.settle(taps(1200.0, 2));
    heads.move_by(|t| t.last() / 400.0);
    assert_eq!(heads.moving_to().used(), &[603.0, 1203.0]);
}

/// From a time that taps do not divide, the inner taps rest on rounded
/// samples, off their ratios by up to half a sample. A glide from there
/// moves no tap more than half a sample a frame, and each tap's distance
/// from its share of the last tap never grows: the taps converge to their
/// ratios and keep them (rule 26).
#[test]
fn a_glide_from_rounded_taps_converges_to_their_ratios() {
    let mut heads = Heads::new(0.0, 48_000.0);
    heads.settle(taps(1000.0, 3));
    assert_eq!(heads.moving_to().used(), &[333.0, 667.0, 1000.0]);
    let error = |t: &Taps| {
        let last = t.last();
        [t.delays[0] - last / 3.0, t.delays[1] - 2.0 * last / 3.0].map(f64::abs)
    };
    let mut last = heads.moving_to();
    let mut was = error(&last);
    for _ in 0..48_000 {
        let now = heads.tick(taps(1600.0, 3), Move::Glide(0.05));
        if heads.is_fading() {
            break;
        }
        for k in 0..3 {
            assert!((now.old.delays[k] - last.delays[k]).abs() <= MOST_GLIDE);
        }
        let is = error(&now.old);
        for k in 0..2 {
            assert!(is[k] <= was[k] + 1e-9, "tap {k}: {} after {}", is[k], was[k]);
        }
        (last, was) = (now.old, is);
    }
    assert!(was.iter().all(|e| *e < 1e-6), "{was:?}");
}

/// The wobble's offset stays within 3.05 ms, and its slope, the pitch change,
/// within 1.1%, over minutes of random values (delay-effect.md, rule 20).
#[test]
fn the_wobble_is_bounded_in_reach_and_in_slope() {
    for (seed, start) in [(1, 0.0), (2, 0.25), (0xDEAD_BEEF, 0.0)] {
        let rate = 48_000.0;
        let mut wobble = Wobble::new(seed, start, rate);
        let mut last = wobble.tick();
        let mut most: f64 = 0.0;
        let mut steepest: f64 = 0.0;
        for _ in 0..(rate as usize * 120) {
            let now = wobble.tick();
            most = most.max(now.abs());
            steepest = steepest.max((now - last).abs() * f64::from(rate));
            last = now;
        }
        assert!(most <= WOBBLE_MOST, "reach {most}");
        assert!(steepest <= 0.011, "slope {steepest}");
        // It does move: a wobble that never moves would pass the bounds too.
        assert!(most > 0.001 && steepest > 0.003, "{most} {steepest}");
    }
}

/// The same seed gives the same wobble after a reset, and another seed or
/// start gives another.
#[test]
fn the_wobble_is_seeded() {
    let rate = 48_000.0;
    let run = |wobble: &mut Wobble| (0..10_000).map(|_| wobble.tick()).collect::<Vec<_>>();
    let mut a = Wobble::new(7, 0.0, rate);
    let first = run(&mut a);
    a.reset();
    assert_eq!(run(&mut a), first);
    assert_ne!(run(&mut Wobble::new(8, 0.0, rate)), first);
    assert_ne!(run(&mut Wobble::new(7, 0.25, rate)), first);
}

/// The nearest prime, the lower one on a tie.
#[test]
fn nearest_primes() {
    assert_eq!(nearest_prime(0), 2);
    assert_eq!(nearest_prime(9), 7);
    assert_eq!(nearest_prime(12), 11);
    assert_eq!(nearest_prime(91), 89);
    assert_eq!(nearest_prime(97), 97);
    assert_eq!(nearest_prime(293), 293);
}

/// The roughness rises over every input: `bend` keeps any input inside the
/// range where its polynomial rises, so a louder input never comes out
/// quieter, from -2 to 2 in steps of 10⁻⁴ and out to ±10 and ±1000
/// (delay-effect.md, rule 21).
#[test]
fn the_roughness_rises_everywhere() {
    let inputs = [-1000.0, -10.0]
        .into_iter()
        .chain((-20_000..=20_000).map(|i| i as f32 * 1e-4))
        .chain([10.0, 1000.0]);
    let mut last = f32::NEG_INFINITY;
    for x in inputs {
        let y = roughness(x);
        assert!(y >= last, "at {x}: {y} below {last}");
        last = y;
    }
}

/// A full-scale sine through the roughness alone gets 4% distortion, within
/// 0.2%, split evenly between the second and third harmonics.
#[test]
fn the_roughness_gives_4_percent_on_a_full_scale_sine() {
    const N: usize = 4096;
    let y: Vec<f64> = (0..N)
        .map(|n| f64::from(roughness((core::f64::consts::TAU * n as f64 / N as f64).sin() as f32)))
        .collect();
    let harmonic = |k: usize| {
        let (mut re, mut im) = (0.0, 0.0);
        for (n, &v) in y.iter().enumerate() {
            let phase = core::f64::consts::TAU * (k * n) as f64 / N as f64;
            re += v * phase.cos();
            im += v * phase.sin();
        }
        2.0 * (re * re + im * im).sqrt() / N as f64
    };
    let fundamental = harmonic(1);
    let (second, third) = (harmonic(2) / fundamental, harmonic(3) / fundamental);
    let thd = (2..10).map(|k| (harmonic(k) / fundamental).powi(2)).sum::<f64>().sqrt();
    assert!((thd - 0.04).abs() < 0.002, "THD {thd}");
    assert!((second - third).abs() < 0.001, "second {second}, third {third}");
}

/// Plays a Reverser for `frames` frames with the window `window(frame)`, and
/// checks every frame: the levels sum to 1, each delay is a whole number of
/// samples within `[2, 2 + 2(H_old + H_new)]`, and a head's delay grows by
/// exactly 2 a frame except where it restarts at 2 (rule 22).
fn check_reverser(window: impl Fn(usize) -> f64, frames: usize) {
    let mut reverser = Reverser::new(window(0));
    // The halves the falling and the rising head were born in. On entry the
    // falling head counts as born in a half of the same length.
    let mut halves = [reverser.half(); 2];
    let mut last: Option<ReverserNow> = None;
    for frame in 0..frames {
        // The half this frame belongs to.
        let current = reverser.half();
        let now = reverser.tick(window(frame));
        if frame > 0 && now.delays.contains(&REVERSE_START) {
            halves = [halves[1], current];
        }
        let sum = now.levels[0] + now.levels[1];
        assert!((sum - 1.0).abs() <= f32::EPSILON, "frame {frame}: levels sum to {sum}");
        assert!(now.levels.iter().all(|l| (0.0..=1.0).contains(l)));
        let most = REVERSE_START + 2.0 * f64::from(halves[0] + halves[1]);
        for (head, &delay) in now.delays.iter().enumerate() {
            assert_eq!(delay, delay.round(), "frame {frame}: head {head} between samples");
            assert!(
                (REVERSE_START..most).contains(&delay),
                "frame {frame}: head {head} at {delay}, past {most}"
            );
            if let Some(last) = last {
                let step = delay - last.delays[head];
                assert!(
                    step == 2.0 || delay == REVERSE_START,
                    "frame {frame}: head {head} stepped by {step}"
                );
            }
        }
        last = Some(now);
    }
}

/// The levels sum to 1 on every frame and the heads stay within the buffer,
/// with a steady window and with a window that changes at every point of a
/// half, longer and shorter (rule 22).
#[test]
fn the_reverser_levels_sum_to_1_and_its_heads_stay_inside() {
    check_reverser(|_| 960.0, 10_000);
    check_reverser(|_| 7.0, 1_000);
    check_reverser(|frame| if (frame / 37) % 2 == 0 { 200.0 } else { 1_300.0 }, 20_000);
    check_reverser(|frame| 50.0 + (frame % 997) as f64, 20_000);
    // A window of less than 2 samples still gives a half of 1.
    check_reverser(|frame| (frame % 3) as f64, 100);
}

/// A new window waits for the next half: the half length changes only on a
/// frame where a head restarts (rule 22).
#[test]
fn a_new_window_waits_for_the_next_half() {
    let mut reverser = Reverser::new(100.0);
    assert_eq!(reverser.half(), 50);
    for _ in 0..10 {
        reverser.tick(100.0);
    }
    // Asked for 40 frames into the half: the half is still 50 until it ends.
    for frame in 10..50 {
        let now = reverser.tick(400.0);
        assert_eq!(reverser.half(), if frame < 49 { 50 } else { 200 }, "frame {frame}");
        assert!(now.delays.iter().all(|&d| d != REVERSE_START) || frame == 0);
    }
    // The next frame is a restart.
    let now = reverser.tick(400.0);
    assert!(now.delays.contains(&REVERSE_START));
    assert_eq!(
        now.levels[now.delays.iter().position(|&d| d == REVERSE_START).unwrap()],
        0.0
    );
}

/// On start, the rising head is at 2 samples with level 0 and the falling
/// one at `2 + 2H` with level 1, as if it had lived one half (rule 22).
#[test]
fn a_started_reverser_reads_at_full_level() {
    for window in [2.0, 9.0, 480.0, 192_000.0] {
        let mut reverser = Reverser::new(1.0);
        reverser.start(window);
        let half = (window / 2.0).round();
        let now = reverser.tick(window);
        assert_eq!(now.delays, [REVERSE_START, REVERSE_START + 2.0 * half], "{window}");
        assert_eq!(now.levels, [0.0, 1.0], "{window}");
    }
}

/// With a steady window, each head's level over its life of two halves is a
/// Hann window, `sin²(π k / 2H)`, the raised-cosine splice (Dattorro 1997,
/// Part 2, section 6.2.12).
#[test]
fn a_reversed_head_lives_inside_a_hann_window() {
    let half = 24_u32;
    let mut reverser = Reverser::new(f64::from(2 * half));
    // Skip the entry's first half, so head 0 is followed from its birth.
    let levels: Vec<f32> = (0..4 * half)
        .map(|_| reverser.tick(f64::from(2 * half)).levels[0])
        .collect();
    for k in 0..2 * half {
        let hann = (core::f64::consts::PI * f64::from(k) / f64::from(2 * half))
            .sin()
            .powi(2);
        let level = f64::from(levels[(2 * half + k) as usize]);
        assert!(
            (level - hann).abs() < 1e-6,
            "frame {k} of its life: {level}, Hann {hann}"
        );
    }
}

/// The wobble as it was before its random part became [`crate::random::Drift`],
/// copied here unchanged as an oracle: the refactor must not move one bit of
/// the Delay's wobble, on any machine (B5a, M1). Compared on the same machine,
/// so a difference in the platform's sine cannot hide a change.
mod oracle {
    use crate::random::Rng;
    use core::f64::consts::{PI, TAU};

    const WOW_HZ: f64 = 0.4;
    const WOW_SECONDS: f64 = 0.0015;
    const FLUTTER_HZ: f64 = 6.0;
    const FLUTTER_SECONDS: f64 = 0.000_05;

    /// The old `Wobble`, field for field.
    #[derive(Clone, Copy)]
    pub struct OldWobble {
        wow: f64,
        flutter: f64,
        along: f64,
        from: f64,
        to: f64,
        rng: Rng,
        seed: u32,
        start: f64,
        step: f64,
    }

    impl OldWobble {
        /// As the old `Wobble::new`.
        pub fn new(seed: u32, start: f64, sample_rate: f32) -> Self {
            let mut wobble = Self {
                wow: 0.0,
                flutter: 0.0,
                along: 0.0,
                from: 0.0,
                to: 0.0,
                rng: Rng::new(seed),
                seed,
                start,
                step: 1.0 / f64::from(sample_rate),
            };
            wobble.reset();
            wobble
        }

        /// As the old `Wobble::reset`.
        pub fn reset(&mut self) {
            self.rng = Rng::new(self.seed);
            self.wow = (1.0 - self.start).rem_euclid(1.0);
            self.flutter = self.wow;
            self.along = 0.0;
            self.from = self.draw();
            self.to = self.draw();
        }

        fn draw(&mut self) -> f64 {
            f64::from(self.rng.draw()) * 2.0 - 1.0
        }

        /// As the old `Wobble::tick`.
        pub fn tick(&mut self) -> f64 {
            let (wow, flutter) = self.tick_parts();
            wow + flutter
        }

        /// As the old `Wobble::tick_parts`.
        pub fn tick_parts(&mut self) -> (f64, f64) {
            let joined = self.from + (self.to - self.from) * (1.0 - (PI * self.along).cos()) / 2.0;
            let wow = WOW_SECONDS * (TAU * self.wow).sin() + WOW_SECONDS * joined;
            let flutter = FLUTTER_SECONDS * (TAU * self.flutter).sin();
            self.wow = wrap(self.wow + WOW_HZ * self.step);
            self.flutter = wrap(self.flutter + FLUTTER_HZ * self.step);
            self.along += self.step;
            if self.along >= 1.0 {
                self.along -= 1.0;
                self.from = self.to;
                self.to = self.draw();
            }
            (wow, flutter)
        }
    }

    fn wrap(cycles: f64) -> f64 {
        if cycles >= 1.0 { cycles - 1.0 } else { cycles }
    }
}

/// The Delay's two wobbles, its seeds and starting phases, play bit for bit
/// as the oracle for 5 s, from `tick` and from `tick_parts`, through a reset
/// at 2.5 s, and a copy made at 3.3 s plays on as the original's copy does.
#[test]
fn the_wobble_plays_exactly_as_the_oracle() {
    use oracle::OldWobble;
    let bits = |(wow, flutter): (f64, f64)| (wow.to_bits(), flutter.to_bits());
    for rate in [48_000.0f32, 44_100.0] {
        let frames = (5.0 * rate) as usize;
        let (reset_at, copy_at) = ((2.5 * rate) as usize, (3.3 * rate) as usize);
        for (seed, start) in [(0x0DE1_A7ED, 0.0), (0x0DE1_A7EE, 0.25)] {
            let (mut new, mut old) = (Wobble::new(seed, start, rate), OldWobble::new(seed, start, rate));
            let (mut new_parts, mut old_parts) = (new, old);
            let mut copies: Option<(Wobble, OldWobble)> = None;
            for n in 0..frames {
                if n == reset_at {
                    new.reset();
                    old.reset();
                    new_parts.reset();
                    old_parts.reset();
                }
                if n == copy_at {
                    copies = Some((new, old));
                }
                assert_eq!(
                    new.tick().to_bits(),
                    old.tick().to_bits(),
                    "{rate} Hz, seed {seed:#x}, frame {n}"
                );
                assert_eq!(
                    bits(new_parts.tick_parts()),
                    bits(old_parts.tick_parts()),
                    "{rate} Hz, seed {seed:#x}, frame {n}"
                );
                if let Some((copy, old_copy)) = &mut copies {
                    assert_eq!(copy.tick().to_bits(), old_copy.tick().to_bits(), "copy, frame {n}");
                }
            }
            assert!(copies.is_some());
        }
    }
}
