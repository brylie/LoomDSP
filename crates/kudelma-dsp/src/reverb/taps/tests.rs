use super::*;

/// Each tap lies inside its own slot, so the taps cover the span in order,
/// and the same seed gives the same taps.
#[test]
fn taps_are_stratified_and_seeded() {
    let taps = Taps::stratified(7, 12, 0.008, 0.080);
    assert_eq!(taps.count(), 12);
    let slot = (0.080 - 0.008) / 12.0;
    for i in 0..12 {
        let from = 0.008 + i as f64 * slot;
        assert!(taps.seconds(i) >= from && taps.seconds(i) < from + slot, "tap {i}");
        assert!(taps.sign(i) == 1.0 || taps.sign(i) == -1.0);
    }
    assert_eq!(taps, Taps::stratified(7, 12, 0.008, 0.080));
    assert_ne!(taps, Taps::stratified(8, 12, 0.008, 0.080));
    assert_eq!(Taps::stratified(1, 99, 0.0, 1.0).count(), MOST_TAPS);
}

/// The level is 1 at 0 and halves at 20 ms.
#[test]
fn levels_fall_with_time() {
    assert_eq!(tap_level(0.0), 1.0);
    assert!((tap_level(0.020) - 0.5).abs() < 1e-7);
    assert!((tap_level(0.060) - 0.25).abs() < 1e-7);
}

/// An impulse in the line comes out of each tap at its delay, with its sign
/// and level, after the given offset.
#[test]
fn reflections_read_each_tap() {
    let rate = 48_000.0;
    let taps = Taps::stratified(3, 4, 0.002, 0.010);
    let early = EarlyReflections::new(taps, 0.5, rate);
    let mut line = DelayLine::new(0.1, 48_000.0);
    let mut out = Vec::new();
    for n in 0..2000 {
        line.write(if n == 0 { 1.0 } else { 0.0 });
        out.push(early.read(&line, 1.0 + 100.0));
    }
    for i in 0..4 {
        let seconds = taps.seconds(i) * 0.5;
        let at = 100.0 + seconds * rate;
        let level = taps.sign(i) * tap_level(seconds);
        // The 4-point read spreads a tap between samples over its neighbours,
        // and their sum is the tap's level.
        let around: f32 = out[at.floor() as usize - 1..=at.floor() as usize + 2].iter().sum();
        assert!((around - level).abs() < 1e-5, "tap {i}: {around} against {level}");
    }
    assert_eq!(early.taps(), &taps);
}
