use super::*;
use kudelma_core::TransportSettings;

/// A transport at position 0, running or stopped.
fn transport(running: bool) -> TransportInfo {
    TransportInfo::new(
        48_000.0,
        TransportSettings {
            running,
            ..TransportSettings::default()
        },
        0.0,
    )
}

/// The step entered, if any, on a running frame.
fn entered(frame: StepFrame) -> Option<u32> {
    match frame {
        StepFrame::Running { enter, .. } => enter,
        StepFrame::Stopped => panic!("stopped"),
    }
}

/// A patched phase enters each step once, at its boundary, and a wrap
/// enters step 0 again.
#[test]
fn a_phase_enters_each_step_once() {
    let mut follower = StepFollower::new();
    let t = transport(true);
    let source = StepSource::Phase { follows_bar: false };
    let phases = [0.0, 0.1, 0.25, 0.3, 0.5, 0.75, 0.9, 0.0];
    let steps: Vec<_> = phases
        .iter()
        .map(|&p| entered(follower.frame(p, 4, source, &t, 1)))
        .collect();
    assert_eq!(steps, [Some(0), None, Some(1), None, Some(2), Some(3), None, Some(0)]);
}

/// Clocks move one step each and wrap; a reset returns to the wait, and a
/// reset with a clock enters step 0.
#[test]
fn clocks_step_and_a_reset_waits() {
    let mut follower = StepFollower::new();
    let t = transport(true);
    let clock = |clock, reset| StepSource::Clock { clock, reset };
    let mut step = |clock_rose, reset| entered(follower.frame(0.0, 3, clock(clock_rose, reset), &t, 1));
    assert_eq!(step(true, false), Some(0));
    assert_eq!(step(true, false), Some(1));
    assert_eq!(step(true, false), Some(2));
    assert_eq!(step(true, false), Some(0));
    assert_eq!(step(false, true), None);
    assert_eq!(step(true, true), Some(0));
}

/// Following the bar while stopped gives nothing, and the first running
/// frame away from the start of a bar enters silently.
#[test]
fn the_bar_is_silent_when_stopped_and_mid_bar() {
    let mut follower = StepFollower::new();
    let source = StepSource::Phase { follows_bar: true };
    assert_eq!(follower.frame(0.3, 4, source, &transport(false), 0), StepFrame::Stopped);
    assert_eq!(
        follower.frame(0.3, 4, source, &transport(true), 1),
        StepFrame::Running {
            enter: Some(1),
            silent: true,
            cleared: false,
            wrapped: false
        }
    );
    let mut fresh = StepFollower::new();
    assert_eq!(
        fresh.frame(0.0, 4, source, &transport(true), 0),
        StepFrame::Running {
            enter: Some(0),
            silent: false,
            cleared: false,
            wrapped: false
        }
    );
}

/// Whether the playhead went round on a running frame.
fn went_round(frame: StepFrame) -> bool {
    match frame {
        StepFrame::Running { wrapped, .. } => wrapped,
        StepFrame::Stopped => panic!("stopped"),
    }
}

/// A phase that wraps, either way, goes round; the first entry does not.
#[test]
fn a_phase_wrap_goes_round_but_the_first_entry_does_not() {
    let mut follower = StepFollower::new();
    let t = transport(true);
    let source = StepSource::Phase { follows_bar: false };
    assert!(!went_round(follower.frame(0.0, 4, source, &t, 0)));
    assert!(!went_round(follower.frame(0.3, 4, source, &t, 1)));
    assert!(!went_round(follower.frame(0.6, 4, source, &t, 2)));
    assert!(!went_round(follower.frame(0.9, 4, source, &t, 3)));
    assert!(went_round(follower.frame(0.05, 4, source, &t, 4)));
    // Backward over the wrap.
    assert!(went_round(follower.frame(0.95, 4, source, &t, 5)));
}

/// A clock goes round from the last step to the first, and not on the first
/// clock, after a reset, or with one step only on its first clock.
#[test]
fn a_clock_goes_round_from_the_last_step() {
    let mut follower = StepFollower::new();
    let t = transport(true);
    let clock = StepSource::Clock {
        clock: true,
        reset: false,
    };
    let rounds: Vec<bool> = (0..5)
        .map(|i| went_round(follower.frame(0.0, 2, clock, &t, i)))
        .collect();
    assert_eq!(rounds, [false, false, true, false, true]);
    let reset_and_clock = StepSource::Clock {
        clock: true,
        reset: true,
    };
    assert!(!went_round(follower.frame(0.0, 2, reset_and_clock, &t, 5)));
    let mut one = StepFollower::new();
    assert!(!went_round(one.frame(0.0, 1, clock, &t, 0)));
    assert!(went_round(one.frame(0.0, 1, clock, &t, 1)));
}
