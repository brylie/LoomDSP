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
