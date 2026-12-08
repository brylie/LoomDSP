use super::*;
use crate::random::Rng;

/// `f` rises from 0 to 1, curves downward, and `phase_of` undoes it.
#[test]
fn the_state_curve_follows_the_paper() {
    assert_eq!(state(0.0), 0.0);
    assert_eq!(state(1.0), 1.0);
    let mut last = 0.0;
    for i in 1..=100 {
        let p = f64::from(i) / 100.0;
        let x = state(p);
        assert!(x > last, "f must rise");
        // Below the straight line from (0, 0) to (1, 1): curved downward.
        assert!(x >= p);
        assert!((phase_of(x) - p).abs() < 1e-12);
        last = x;
    }
}

/// With no pull, each phase runs at its own rate exactly: it fires once per
/// `1 / step` ticks, and none disturbs another.
#[test]
fn with_no_pull_each_runs_alone() {
    let steps = [1.0 / 64.0, 1.0 / 32.0, 1.0 / 16.0, 1.0 / 8.0];
    let mut phases = PulseCoupled::new([0.0; 4]);
    let mut counts = [0usize; 4];
    for _ in 0..1_024 {
        let fired = phases.tick(&steps, 0.0);
        for (count, f) in counts.iter_mut().zip(fired) {
            *count += usize::from(f);
        }
    }
    assert_eq!(counts, [16, 32, 64, 128]);
}

/// At a pull of 0 each phase runs bit for bit as a free phase would, on steps
/// that are not exact in binary and from starts that differ: a firing moves
/// no other phase at all.
#[test]
fn with_no_pull_each_runs_bit_for_bit_alone() {
    let steps = [0.0013, 0.0017, 0.0019, 0.0023];
    let starts = [0.1, 0.37, 0.61, 0.999_999_99];
    let mut phases = PulseCoupled::new(starts);
    let mut free = starts;
    for _ in 0..200_000 {
        let fired = phases.tick(&steps, 0.0);
        let mut wrapped = [false; 4];
        for i in 0..4 {
            free[i] += steps[i];
            if free[i] >= 1.0 {
                free[i] -= free[i].floor();
                wrapped[i] = true;
            }
        }
        assert_eq!(fired, wrapped);
        assert_eq!(phases.phases().map(f64::to_bits), free.map(f64::to_bits));
    }
}

/// A late phase is pulled further than an early one by the same firing.
#[test]
fn a_late_phase_moves_more() {
    let mut phases = PulseCoupled::new([0.999, 0.2, 0.7, 0.0]);
    let before = phases.phases();
    phases.tick(&[0.002, 0.0, 0.0, 0.0], 0.05);
    let after = phases.phases();
    assert!(after[2] - before[2] > after[1] - before[1]);
}

/// A phase pulled to the top fires in the same tick, and from then on the
/// two fire together (absorption).
#[test]
fn a_phase_pulled_over_fires_with_it_and_stays() {
    let steps = [0.001; 2];
    let mut phases = PulseCoupled::new([0.9995, 0.98]);
    let fired = phases.tick(&steps, 0.1);
    assert_eq!(fired, [true, true]);
    for _ in 0..10_000 {
        let fired = phases.tick(&steps, 0.1);
        assert_eq!(fired[0], fired[1]);
    }
}

/// From random starts, with some pull, identical phases all end up firing
/// together (Mirollo and Strogatz, theorems 3.1 and 3.2), for every start in
/// a sample of 20.
#[test]
fn identical_phases_fall_into_step() {
    let mut rng = Rng::new(12);
    for _ in 0..20 {
        let starts = core::array::from_fn(|_| f64::from(rng.draw()));
        let mut phases = PulseCoupled::new(starts);
        let together = (0..200_000).any(|_| phases.tick(&[0.001; 4], 0.1).iter().all(|&f| f));
        assert!(together, "never in step from {starts:?}");
    }
}

/// Phases at slightly different rates lock with enough pull: after a while,
/// every firing is by all four at once.
#[test]
fn different_rates_lock_with_enough_pull() {
    let steps = [0.001, 0.00102, 0.00098, 0.00101];
    let mut phases = PulseCoupled::new([0.0, 0.25, 0.5, 0.75]);
    for _ in 0..200_000 {
        phases.tick(&steps, 0.2);
    }
    for _ in 0..20_000 {
        let fired = phases.tick(&steps, 0.2);
        assert!(fired.iter().all(|&f| f) || !fired.contains(&true), "{fired:?}");
    }
}

/// Phases stay from 0 to 1, whatever the steps and pull, even ones that are
/// not numbers.
#[test]
fn phases_stay_in_range() {
    let mut phases = PulseCoupled::new([0.1, 0.4, f64::NAN, 7.5]);
    let steps = [0.3, f64::INFINITY, 1.7, f64::NAN];
    for pull in [0.0, 0.5, 1.0, f64::NAN, 9.0] {
        for _ in 0..1_000 {
            phases.tick(&steps, pull);
            assert!(
                phases.phases().iter().all(|p| (0.0..1.0).contains(p)),
                "{:?}",
                phases.phases()
            );
        }
    }
}
