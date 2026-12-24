use super::*;

/// A gate opens at the first call and once per period after, at fixed
/// boundaries: a late call does not move the next boundary.
#[test]
fn a_gate_opens_once_per_period_at_fixed_boundaries() {
    let start = Instant::now();
    let at = |ms: u64| start + Duration::from_millis(ms);
    let mut gate = Gate::default();
    assert!(gate.open(at(0), STEP));
    assert!(!gate.open(at(100), STEP));
    assert!(!gate.open(at(249), STEP));
    // 10 ms late: open, and the next boundary is still at 500.
    assert!(gate.open(at(260), STEP));
    assert!(!gate.open(at(499), STEP));
    assert!(gate.open(at(500), STEP));
    // A long pause starts the boundaries again, with no burst after it.
    assert!(gate.open(at(5_000), STEP));
    assert!(!gate.open(at(5_100), STEP));
    assert!(gate.open(at(5_250), STEP));
}

/// A stepped value shows the reading at each boundary and holds it until
/// the next, so an LFO at 8 Hz moves it four times a second.
#[test]
fn a_stepped_value_moves_only_at_250_ms_boundaries() {
    let start = Instant::now();
    let mut stepped = Stepped::default();
    let mut changes = 0;
    let mut shown = f32::NAN;
    // One second of reads every 33 ms of a sine at 8 Hz.
    for frame in 0..30_u32 {
        let t = frame as f32 * 0.033;
        let reading = (std::f32::consts::TAU * 8.0 * t).sin();
        let now = start + Duration::from_millis(u64::from(frame) * 33);
        let value = stepped.held(reading, now);
        if value.to_bits() != shown.to_bits() {
            shown = value;
            changes += 1;
        }
    }
    assert_eq!(changes, 4, "one change at each of four boundaries in a second");
}
