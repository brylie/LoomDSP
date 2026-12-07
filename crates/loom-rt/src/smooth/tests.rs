use super::*;

#[test]
fn reaches_target() {
    let mut s = Smoothed::new(0.0, 48_000.0, 0.005);
    s.set_target(1.0);
    let mut value = 0.0;
    for _ in 0..2_000 {
        value = s.tick();
    }
    assert_eq!(value, 1.0);
}

#[test]
fn moves_gradually() {
    let mut s = Smoothed::new(0.0, 48_000.0, 0.005);
    s.set_target(1.0);
    let first = s.tick();
    assert!(first > 0.0 && first < 0.1);
}

/// A marker move of 479 samples at 48 kHz lands exactly on its whole target
/// within 2,600 samples, and has not landed at 2,500.
#[test]
fn smoothed64_lands_exactly_on_a_whole_target() {
    let mut s = Smoothed64::new(1_000.0, 48_000.0, 0.010);
    s.set_target(1_479.0);
    for _ in 0..2_500 {
        s.tick();
    }
    assert!(s.gliding().is_some());
    for _ in 2_500..2_600 {
        s.tick();
    }
    assert_eq!(s.gliding(), None);
    assert_eq!(s.current().to_bits(), 1_479.0_f64.to_bits());
}

/// 99% of the move in 10 ms, at 44.1, 48, and 192 kHz.
#[test]
fn smoothed64_moves_99_percent_in_its_time() {
    for rate in [44_100.0_f32, 48_000.0, 192_000.0] {
        let mut s = Smoothed64::new(0.0, rate, 0.010);
        s.set_target(1.0);
        let samples = (0.010 * f64::from(rate)).round() as usize;
        let mut value = 0.0;
        for _ in 0..samples {
            value = s.tick();
        }
        assert!((0.99..1.0).contains(&value), "{rate} Hz: {value}");
    }
}

/// A new target never steps the current value, beyond the rounding of
/// adding the distance back to the new target.
#[test]
fn smoothed64_set_target_does_not_step() {
    let mut s = Smoothed64::new(0.0, 48_000.0, 0.010);
    s.set_target(10.0);
    for _ in 0..30 {
        s.tick();
    }
    let before = s.current();
    s.set_target(-500.0);
    assert!(
        (s.current() - before).abs() <= 1e-12,
        "{} against {before}",
        s.current()
    );
    assert_eq!(s.target(), -500.0);
}

/// `reset` jumps, and `gliding` is `None` once landed.
#[test]
fn smoothed64_reset_jumps_and_gliding_ends() {
    let mut s = Smoothed64::new(0.0, 48_000.0, 0.010);
    s.set_target(2.0);
    assert_eq!(s.gliding(), Some(0.0));
    s.reset(7.0);
    assert_eq!(s.gliding(), None);
    assert_eq!(s.current(), 7.0);
}

/// `Smoothed64` follows `Smoothed` on the same move, within
/// 2e-6 of the move plus one `f32` step at the target.
#[test]
fn smoothed64_follows_smoothed() {
    let (from, to) = (0.25_f32, 0.75_f32);
    let mut narrow = Smoothed::new(from, 48_000.0, 0.010);
    let mut wide = Smoothed64::new(f64::from(from), 48_000.0, 0.010);
    narrow.set_target(to);
    wide.set_target(f64::from(to));
    let bound = 2e-6 * f64::from(to - from) + f64::from(to.next_up() - to);
    for k in 0..3_000 {
        let (a, b) = (narrow.tick(), wide.tick());
        assert!((f64::from(a) - b).abs() <= bound, "sample {k}: {a} against {b}");
    }
}
