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
        assert_eq!(heads.tick(100.0, Move::Fade).level, 0.0);
        let first = heads.tick(250.0, Move::Fade);
        assert_eq!((first.old, first.new, first.level), (100.0, 250.0, 0.0));
        for n in 1..=length {
            // A new target waits until the fade ends.
            let now = heads.tick(900.0, Move::Fade);
            let expected = 0.5 - 0.5 * (PI * f64::from(n) / f64::from(length)).cos();
            assert!((f64::from(now.level) - expected).abs() < 1e-6);
            assert_eq!((now.old, now.new), (100.0, 250.0));
        }
        assert!(!heads.is_fading());
        assert_eq!(heads.delay(), 250.0);
        // The waiting target starts the next fade.
        assert_eq!(heads.tick(900.0, Move::Fade).new, 900.0);
    }
}

/// A head left between samples by a glide fades to the whole target, so a
/// settled head reads the buffer exactly.
#[test]
fn a_head_between_samples_fades_to_the_target() {
    let mut heads = Heads::new(100.4, 48_000.0);
    let now = heads.tick(100.0, Move::Fade);
    assert!(heads.is_fading());
    assert_eq!(now.new, 100.0);
}

/// A glide follows a one-pole smoother with the given time constant and
/// snaps to the target within 0.001 samples.
#[test]
fn a_glide_follows_a_one_pole_smoother() {
    let rate = 48_000.0;
    for seconds in [0.1, 0.25] {
        let mut heads = Heads::new(0.0, rate);
        let frames = (seconds * f64::from(rate)) as usize;
        let mut last = HeadsNow {
            old: 0.0,
            new: 0.0,
            level: 0.0,
        };
        for _ in 0..frames {
            last = heads.tick(1000.0, Move::Glide(seconds));
            assert_eq!(last.level, 0.0);
        }
        // After one time constant, 1 - 1/e of the way.
        let expected = 1000.0 * (1.0 - (-1.0_f64).exp());
        assert!((last.old - expected).abs() < 0.1, "{} vs {expected}", last.old);
        for _ in 0..frames * 20 {
            heads.tick(1000.0, Move::Glide(seconds));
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
        let now = heads.tick(target, Move::Glide(0.1));
        let moved = now.old - last;
        assert!(moved > 0.0 && moved <= MOST_GLIDE, "frame {frames}: moved {moved}");
        last = now.old;
        frames += 1;
        assert!(frames < 20 * 48_000, "never arrived");
    }
    // 7.625 s of delay at half a sample per sample takes at least 15.25 s.
    assert!(frames as f64 >= (target - 0.375 * f64::from(rate)) / MOST_GLIDE);
    // And back down: the read never moves faster than 1.5 times.
    while heads.delay() != 100.0 {
        let now = heads.tick(100.0, Move::Glide(0.1));
        assert!(last - now.old <= MOST_GLIDE);
        last = now.old;
    }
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
