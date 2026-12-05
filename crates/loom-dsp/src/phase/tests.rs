use super::*;
use crate::testing::RATE;

/// After ten minutes the phase is still where exact arithmetic puts it, so the
/// pitch does not drift.
#[test]
fn the_rate_stays_accurate_over_a_long_run() {
    let step = Phasor::step_for(440.0, RATE);
    let frames: u64 = 48_000 * 600;
    let mut phasor = Phasor::new();
    for _ in 0..frames {
        phasor.advance(step);
    }
    // 440 cycles a second for a whole number of seconds ends where it began.
    let error = phasor.phase().min(1.0 - phasor.phase());
    assert!(error < 1e-6, "{error}");
}

/// The step is limited on both sides of Nyquist, and an overflow to infinity
/// gives the limit, not NaN.
#[test]
fn the_step_is_limited() {
    assert_eq!(Phasor::step_for(100_000.0, RATE), MAX_STEP);
    assert_eq!(Phasor::step_for(-100_000.0, RATE), -MAX_STEP);
    assert_eq!(Phasor::step_for(f32::INFINITY, RATE), MAX_STEP);
    assert_eq!(Phasor::step_for(f32::NEG_INFINITY, RATE), -MAX_STEP);
    assert_eq!(Phasor::step_for(480.0, RATE), 0.01);
}

/// NaN stops the phase, and the phase stays usable.
#[test]
fn nan_stops_the_phase() {
    let mut phasor = Phasor::new();
    phasor.advance(0.25);
    assert_eq!(Phasor::step_for(f32::NAN, RATE), 0.0);
    phasor.advance(Phasor::step_for(f32::NAN, RATE));
    assert_eq!(phasor.phase(), 0.25);
}

/// A negative step runs backward and wraps to the top of the range.
#[test]
fn a_negative_step_runs_backward() {
    let mut phasor = Phasor::new();
    phasor.advance(-0.25);
    assert_eq!(phasor.phase(), 0.75);
    phasor.advance(-0.25);
    assert_eq!(phasor.phase(), 0.5);
}

/// `tick` gives the phase before the step, starts at exactly 0, and wraps. The
/// values are exact, because 1/4 is exact in binary.
#[test]
fn tick_returns_the_phase_then_moves_on() {
    let mut phasor = Phasor::new();
    let values: Vec<f32> = (0..6).map(|_| phasor.tick(0.25)).collect();
    assert_eq!(values, [0.0, 0.25, 0.5, 0.75, 0.0, 0.25]);
}

/// The result depends on how many samples ran, not on how a caller groups them
/// into blocks.
#[test]
fn block_size_does_not_change_the_phase() {
    let step = Phasor::step_for(1_234.5, RATE);
    let mut whole = Phasor::new();
    let one_block: Vec<f32> = (0..1_000).map(|_| whole.tick(step)).collect();
    for size in [1, 77, 512] {
        let mut phasor = Phasor::new();
        let mut blocks = Vec::new();
        for chunk in one_block.chunks(size) {
            blocks.extend(chunk.iter().map(|_| phasor.tick(step)));
        }
        assert_eq!(blocks, one_block, "block size {size}");
    }
}

/// `reset` returns to phase 0, equal to a new phasor.
#[test]
fn reset_returns_to_zero() {
    let mut phasor = Phasor::new();
    phasor.advance(0.3);
    phasor.reset();
    assert_eq!(phasor, Phasor::new());
}

/// At the limit a wrap is still a jump of over half a cycle, which is how
/// anything watching the ramp tells it from a step. At exactly half a cycle the
/// phase would read 0, 0.5, 0, 0.5, and no jump would show.
#[test]
fn a_wrap_stays_visible_at_the_limit() {
    let step = Phasor::step_for(1e9, RATE);
    let mut phasor = Phasor::new();
    let phases: Vec<f32> = (0..200).map(|_| phasor.tick(step)).collect();
    assert!(phases.windows(2).any(|w| (w[1] - w[0]).abs() > 0.5));
}

/// Any value comes to its place in the cycle, including below 0.
#[test]
fn wrap_finds_the_place_in_the_cycle() {
    for (x, expected) in [
        (-0.25, 0.75),
        (0.0, 0.0),
        (0.25, 0.25),
        (1.0, 0.0),
        (1.25, 0.25),
        (-1.0, 0.0),
    ] {
        assert_eq!(wrap(x), expected, "{x}");
    }
}

/// A tiny negative value rounds up to exactly 1 unless it is caught, and the
/// result is always below 1, also for the largest values.
#[test]
fn wrap_stays_below_one() {
    assert_eq!(-1e-9f32 - (-1e-9f32).floor(), 1.0, "this is the case the guard is for");
    assert_eq!(wrap(-1e-9), 0.0);
    assert_eq!(wrap(f32::MAX), 0.0);
    assert_eq!(wrap(-f32::MAX), 0.0);
}

/// A non-finite value gives NaN, as the docs say, for a caller to check.
#[test]
fn wrap_gives_nan_for_a_non_finite_value() {
    for x in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert!(wrap(x).is_nan(), "{x}");
    }
}

/// Every step of every count up to 64, read in as many steps, is the step it
/// came from, and the next `f32` down is not. So it is the smallest value that
/// reads right.
#[test]
fn a_fraction_reads_back_as_its_count() {
    for of in 1..=64u64 {
        for count in 0..of {
            let phase = fraction(count, of);
            let back = f64::from(phase) * of as f64;
            assert!(back >= count as f64, "{count} of {of}");
            if count > 0 {
                let below = f64::from(phase.next_down()) * of as f64;
                assert!(below < count as f64, "{count} of {of} is not the smallest");
            }
        }
    }
}

/// The same for long cycles, up to the size where it stops being exact.
#[test]
fn a_fraction_is_rounded_up_in_a_long_cycle() {
    for of in [1_000u64, 24_000, 999_983, (1 << 29) - 1] {
        for count in (1..of).step_by((of / 5_000).max(1) as usize) {
            let phase = fraction(count, of);
            let exact = |x: f32| f64::from(x) * of as f64;
            assert!(phase < 1.0);
            // At the top of the cycle the place just below 1 is the closest
            // there is.
            assert!(exact(phase) >= count as f64 || phase == LAST, "{count} of {of}");
            assert!(exact(phase.next_down()) < count as f64, "{count} of {of}");
        }
    }
}

/// A fraction never reaches 1, also past its end, and no steps give 0.
#[test]
fn a_fraction_stays_below_one() {
    assert_eq!(LAST.next_up(), 1.0);
    assert_eq!(fraction(4, 4), LAST);
    assert_eq!(fraction(u64::MAX, 1), LAST);
    assert_eq!(fraction(u64::MAX - 1, u64::MAX), LAST);
    assert_eq!(fraction(3, 0), 0.0);
    assert_eq!(fraction(0, 5), 0.0);
}

/// `set` wraps into 0 to 1, never holds 1 or a bad value, and the phase
/// moves on from where it was set.
#[test]
fn set_wraps_and_moves_on_from_there() {
    let mut phasor = Phasor::new();
    for (to, want) in [
        (0.25, 0.25),
        (1.75, 0.75),
        (-0.25, 0.75),
        (-1e-20, 0.0),
        (f64::NAN, 0.0),
        (f64::INFINITY, 0.0),
    ] {
        phasor.set(to);
        assert_eq!(phasor.phase(), want, "set({to})");
    }
    phasor.set(0.5);
    phasor.advance(0.125);
    assert_eq!(phasor.phase(), 0.625);
}

/// The step is the shorter way round: forward, backward, and across the wrap.
#[test]
fn shortest_step_takes_the_shorter_way_round() {
    assert_eq!(shortest_step(0.25, 0.0), 0.25);
    assert_eq!(shortest_step(0.0, 0.25), 0.25);
    assert!((shortest_step(0.05, 0.95) - 0.1).abs() < 1e-6);
    assert!((shortest_step(0.95, 0.05) - 0.1).abs() < 1e-6);
    assert_eq!(shortest_step(0.5, 0.0), 0.5);
    assert_eq!(shortest_step(0.3, 0.3), 0.0);
    // Far apart, the difference would overflow to infinity.
    assert_eq!(shortest_step(f32::MAX, -f32::MAX), 0.0);
    assert_eq!(shortest_step(1e30, -1e30), 0.0);
}
