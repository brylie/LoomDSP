use super::*;
use crate::systems::flow::Stepper;

/// Runs `flow` from `x0` for `swings` slow swings, one step per call.
fn run(flow: &DoublePendulum, x0: [f64; 4], swings: f64) -> Stepper<4> {
    let mut stepper = Stepper::new(x0);
    for _ in 0..(swings * STEPS_PER_SWING) as usize {
        stepper.advance(flow, STEP, 1.0);
    }
    stepper
}

/// `G` makes the slow small swing last one unit: `w^2 = g (2 - sqrt 2)`
/// with `w = 2 π`.
#[test]
fn g_sets_the_slow_swing_to_one_unit() {
    let w = 2.0 * core::f64::consts::PI;
    assert!((G * (2.0 - 2f64.sqrt()) - w * w).abs() < 1e-12);
}

/// A small release in the slow shape (outer arm `sqrt 2` times the inner,
/// same side) comes back to its start after one unit of time.
#[test]
fn a_small_slow_swing_takes_one_unit() {
    let a = 1e-3;
    let x0 = [a, a * 2f64.sqrt(), 0.0, 0.0];
    let end = run(&DoublePendulum { friction: 0.0 }, x0, 1.0).state();
    assert!((end[0] - a).abs() < a * 1e-3, "{end:?}");
    assert!((end[1] - x0[1]).abs() < a * 1e-3, "{end:?}");
}

/// With no friction the energy holds: Runge-Kutta at 256 steps a swing
/// keeps it within a part in a thousand over a chaotic run.
#[test]
fn energy_holds_without_friction() {
    let x0 = release(0.8);
    let start = energy(&x0);
    let end = energy(&run(&DoublePendulum { friction: 0.0 }, x0, 20.0).state());
    assert!((end - start).abs() < 1e-3 * start.abs().max(G), "{start} to {end}");
}

/// Friction only takes energy away, and at 1 the pendulum comes nearly to
/// rest hanging down.
#[test]
fn friction_brings_it_to_rest_hanging_down() {
    let flow = DoublePendulum { friction: 1.0 };
    let mut stepper = Stepper::new(release(0.9));
    let mut last = energy(&stepper.state());
    for _ in 0..(8.0 * STEPS_PER_SWING) as usize {
        let e = energy(&stepper.advance(&flow, STEP, 1.0));
        assert!(e <= last + 1e-9, "{last} to {e}");
        last = e;
    }
    let (x, y) = tip(&stepper.state());
    assert!(x.abs() < 1e-3 && (y + 1.0).abs() < 1e-3, "{x}, {y}");
}

/// Released from straight up, the nudge tips it off: it does not balance
/// there, and it never stops being finite.
#[test]
fn a_release_from_the_top_falls() {
    let stepper = run(&DoublePendulum { friction: 0.0 }, release(1.0), 4.0);
    let state = stepper.state();
    assert!(state.iter().all(|v| v.is_finite()));
    let (_, y) = tip(&state);
    assert!(y < 0.9, "still near the top: {y}");
}

/// Two releases 2^-30 apart part ways in a chaotic run, but match while
/// the system is regular: the sign of chaos.
#[test]
fn close_releases_part_only_when_chaotic() {
    let flow = DoublePendulum { friction: 0.0 };
    let gap = |height: f64| {
        let mut other = release(height);
        other[0] += 1.0 / 1_073_741_824.0;
        let a = run(&flow, release(height), 30.0).state();
        let b = run(&flow, other, 30.0).state();
        (a[1] - b[1]).abs()
    };
    assert!(gap(0.1) < 1e-6, "low release parted: {}", gap(0.1));
    assert!(gap(0.9) > 1e-2, "high release stayed together: {}", gap(0.9));
}

/// The angles are never wrapped, so through a tumble the phase moves by a
/// small step each frame, measured round the circle: the straight-line read
/// never sweeps back across it.
#[test]
fn the_phase_moves_smoothly_through_a_tumble() {
    let flow = DoublePendulum { friction: 0.0 };
    let mut stepper = Stepper::new(release(0.95));
    let mut last = phase(stepper.state()[1]);
    let mut wrapped = 0;
    for _ in 0..(20.0 * STEPS_PER_SWING * 4.0) as usize {
        let p = phase(stepper.advance(&flow, STEP, 0.25)[1]);
        let step = (p - last).abs();
        let round = step.min(1.0 - step);
        assert!(round < 0.05, "jumped {round} from {last} to {p}");
        if step > 0.5 {
            wrapped += 1;
        }
        last = p;
    }
    assert!(wrapped > 0, "never tumbled over the top");
}

/// Phase: 0.5 hangs down, 0 and 1 meet at the top, and it stays below 1.
#[test]
fn phase_marks_down_as_a_half() {
    use core::f64::consts::PI;
    assert_eq!(phase(0.0), 0.5);
    assert!((phase(PI) - 0.0).abs() < 1e-15 || (phase(PI) - 1.0).abs() < 1e-15);
    assert!((phase(-PI / 2.0) - 0.25).abs() < 1e-15);
    assert!((phase(5.0 * PI / 2.0) - 0.75).abs() < 1e-15);
    for x in [-1e-17, -PI, 1e6, -1e6] {
        let p = phase(x);
        assert!((0.0..1.0).contains(&p), "{x}: {p}");
    }
}

/// The tip hangs at (0, -1) and stands at (0, 1).
#[test]
fn tip_ends() {
    assert_eq!(tip(&[0.0; 4]), (0.0, -1.0));
    let (x, y) = tip(&[core::f64::consts::PI, core::f64::consts::PI, 0.0, 0.0]);
    assert!(x.abs() < 1e-15 && (y - 1.0).abs() < 1e-15);
}

/// A height that is not finite or is out of range is held to 0 to 1.
#[test]
fn release_holds_its_height() {
    assert_eq!(release(f64::NAN), release(0.0));
    assert_eq!(release(-3.0), release(0.0));
    assert_eq!(release(7.0), release(1.0));
}

/// The same release gives the same bits each run.
#[test]
fn a_run_repeats_exactly() {
    let flow = DoublePendulum { friction: 0.1 };
    let a = run(&flow, release(0.7), 5.0).state();
    let b = run(&flow, release(0.7), 5.0).state();
    assert_eq!(a.map(f64::to_bits), b.map(f64::to_bits));
}
