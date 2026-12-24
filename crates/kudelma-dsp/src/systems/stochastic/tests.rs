use super::*;

/// The mirror folds a value back off each barrier, as many times as it
/// takes, and a span of 0 gives the low end.
#[test]
fn the_mirror_folds_off_both_barriers() {
    assert_eq!(mirror(0.5, -1.0, 1.0), 0.5);
    assert!((mirror(1.5, -1.0, 1.0) - 0.5).abs() < 1e-12);
    // -3.2 folds off -1 to 1.2, then off 1 to 0.8.
    assert!((mirror(-3.2, -1.0, 1.0) - 0.8).abs() < 1e-12);
    assert_eq!(mirror(0.3, 0.0, 0.0), 0.0);
    assert_eq!(mirror(f64::NAN, -1.0, 1.0), -1.0);
}

/// The Cauchy draw is `tan(π(u − ½))`: 0 at the middle, 1 at three
/// quarters, and odd about the middle.
#[test]
fn a_cauchy_draw_is_the_tangent() {
    assert_eq!(cauchy(0.5), 0.0);
    assert!((cauchy(0.75) - 1.0).abs() < 1e-15);
    assert!((cauchy(0.25) + 1.0).abs() < 1e-15);
    assert!(cauchy(0.0).is_finite());
}

/// A wave read across many wraps never jumps: the last line of each cycle
/// ends on the next cycle's first corner. The read a quarter back does not
/// jump either, at the wrap or at its own quarter.
#[test]
fn the_wave_never_jumps() {
    let mut wave = Stochastic::new(3);
    for _ in 0..500 {
        let end = wave.read(1.0 - 1e-9, 0.0);
        let back_end = wave.read_back(1.0 - 1e-9, 0.0);
        let quarter = wave.read_back(0.25 - 1e-9, 0.0);
        let quarter_after = wave.read_back(0.25, 0.0);
        assert!((quarter - quarter_after).abs() < 1e-6);
        wave.wrap(1.0);
        assert!((end - wave.read(0.0, 0.0)).abs() < 1e-6);
        assert!((back_end - wave.read_back(0.0, 0.0)).abs() < 1e-6);
    }
}

/// The barriers hold: every corner stays in -1 to 1, so the wave does, and
/// the rounding adds little.
#[test]
fn the_wave_stays_in_its_span() {
    let mut wave = Stochastic::new(11);
    let mut most = 0.0f64;
    for _ in 0..2000 {
        wave.wrap(1.0);
        for i in 0..64 {
            let t = i as f64 / 64.0;
            assert!(wave.read(t, 0.0).abs() <= 1.0);
            most = most.max(wave.read(t, 0.02).abs());
        }
    }
    assert!(most <= 1.1, "{most}");
}

/// At Chaos 0 nothing walks: the wave keeps its seeded shape.
#[test]
fn chaos_0_keeps_the_shape() {
    let mut wave = Stochastic::new(5);
    let before: Vec<f64> = (0..32).map(|i| wave.read(i as f64 / 32.0, 0.0)).collect();
    for _ in 0..10 {
        wave.wrap(0.0);
    }
    let after: Vec<f64> = (0..32).map(|i| wave.read(i as f64 / 32.0, 0.0)).collect();
    assert_eq!(before, after);
}

/// The same seed gives the same wave, another seed another, and a reset
/// brings back the start.
#[test]
fn the_wave_is_seeded() {
    let run = |seed| {
        let mut wave = Stochastic::new(seed);
        (0..50)
            .map(|_| {
                wave.wrap(0.7);
                wave.read(0.4, 0.0)
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(run(9), run(9));
    assert_ne!(run(9), run(10));
    let mut wave = Stochastic::new(9);
    let start = wave.read(0.4, 0.0);
    wave.wrap(1.0);
    wave.reset();
    assert_eq!(wave.read(0.4, 0.0), start);
}

/// The rounding of the corners lowers the aliasing of a still wave (Chaos
/// 0, so it is periodic): the share of power off the harmonics falls by at
/// least 6 dB at a high note.
#[test]
fn rounding_the_corners_lowers_the_aliasing() {
    let share = |round: bool| {
        let wave = Stochastic::new(1);
        let dt = 3_520.0 / f64::from(crate::testing::RATE);
        crate::testing::alias_share(3_520, |t| wave.read(f64::from(t), if round { dt } else { 0.0 }) as f32)
    };
    let (plain, rounded) = (10.0 * share(false).log10(), 10.0 * share(true).log10());
    assert!(plain - rounded >= 6.0, "plain {plain:.1} dB, rounded {rounded:.1} dB");
}
