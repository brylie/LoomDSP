//! Tests of the captured cycle.

use super::*;

/// Feeds pairs `from` to `to` of a steady stream of `wave` to a cutter,
/// `per_cycle` pairs a cycle, as a probe reads them.
fn feed(cutter: &mut CycleCutter, wave: impl Fn(f32) -> f32, per_cycle: usize, (from, to): (usize, usize)) {
    for i in from..to {
        let phase = (i % per_cycle) as f32 / per_cycle as f32;
        cutter.push(phase, wave(phase));
    }
}

/// Nothing is done before a whole cycle, from one wrap to the next, has
/// gone by: the part before the first wrap does not count.
#[test]
fn a_cycle_runs_from_wrap_to_wrap() {
    let mut cutter = CycleCutter::default();
    // Part way into a cycle, through its wrap, and on: no whole cycle yet.
    feed(&mut cutter, |p| p, 1000, (333, 1500));
    assert!(cutter.latest().is_none());
    // The first wrap started a cycle, the second ends it.
    feed(&mut cutter, |p| p, 1000, (1500, 2001));
    let cycle = cutter.latest().expect("a cycle");
    assert_eq!(cycle.len(), COLUMNS);
    assert!(cycle[0] < 0.01 && cycle[COLUMNS - 1] > 0.99, "{cycle:?}");
}

/// A phase that runs backwards, as a falling cable drives, wraps upward:
/// each wrap ends a cycle as a rising wrap does, and the cycle holds each
/// column's value.
#[test]
fn a_falling_phase_captures_its_cycle() {
    let mut cutter = CycleCutter::default();
    for i in 0..2500 {
        let phase = 1.0 - (i % 1000) as f32 / 1000.0;
        cutter.push(phase, phase);
    }
    let cycle = cutter.latest().expect("a cycle");
    assert!(cycle[1] < 0.01 && cycle[COLUMNS - 1] > 0.99, "{cycle:?}");
}

/// With fewer pairs than columns, as at a fast rate, each empty column
/// holds the value before it, so the cycle has no gap.
#[test]
fn empty_columns_take_the_value_before() {
    let mut cutter = CycleCutter::default();
    feed(&mut cutter, |p| if p < 0.5 { 1.0 } else { -1.0 }, 40, (10, 120));
    let cycle = cutter.latest().expect("a cycle");
    assert!(cycle.iter().all(|v| v.is_finite()));
    assert_eq!(cycle[COLUMNS / 4], 1.0);
    assert_eq!(cycle[COLUMNS * 3 / 4], -1.0);
}

/// A pair that is not a number is skipped and breaks nothing.
#[test]
fn a_value_that_is_not_a_number_is_skipped() {
    let mut cutter = CycleCutter::default();
    cutter.push(f32::NAN, 1.0);
    cutter.push(0.5, f32::INFINITY);
    feed(&mut cutter, |p| p * 2.0 - 1.0, 500, (100, 1500));
    assert!(cutter.latest().expect("a cycle").iter().all(|v| v.is_finite()));
}

/// Two cycles within a thousandth draw the same, so a steady wave sends
/// nothing new.
#[test]
fn a_steady_wave_is_the_same_cycle() {
    let a = vec![0.5; COLUMNS];
    let mut b = a.clone();
    b[10] += 0.000_5;
    assert!(same_cycle(&a, &b));
    b[10] += 0.01;
    assert!(!same_cycle(&a, &b));
}

/// A cycle's columns spread across the face, and their values sit on the
/// face's axis.
#[test]
fn the_face_points_span_the_axis() {
    let points = face_points(&[-1.0, 0.0, 1.0], [-1.0, 1.0]);
    assert_eq!(points, [[0.0, 0.0], [0.5, 0.5], [1.0, 1.0]]);
}
