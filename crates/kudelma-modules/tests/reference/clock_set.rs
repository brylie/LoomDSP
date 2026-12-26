//! Reference renders of the clock set's modules.

use super::*;
use kudelma_core::{input, param};

/// Reference render for `core.clock.quantise`: triggers at odd times held
/// to the beat of the bar phase (4 steps), across a tempo change from 300 to
/// 200 BPM, a stop and a start, and a change to 3/4. At 16 kHz, so the file
/// stays small.
#[test]
fn quantise() {
    let running = TransportSettings {
        tempo: 300.0,
        ..TransportSettings::default()
    };
    let steady = Harness::new(&clock::QUANTISE)
        .sample_rate(16_000.0)
        .seconds(2.0)
        .transport(running)
        .param(param!(clock::QUANTISE, "source"), 1.0)
        .param(param!(clock::QUANTISE, "steps"), 4.0)
        .input(
            input!(clock::QUANTISE, "trigger"),
            // No pulses from 0.3 to 0.6 s, so the gate falls on the grid.
            Signal::from_fn(|frame| {
                let gap = (4_800..9_600).contains(&frame);
                if !gap && frame % 2_777 < 400 { 1.0 } else { 0.0 }
            }),
        );
    // A reset or a copy cannot replay a schedule of changes, so they are
    // checked on the steady tempo.
    steady.check_reset();
    assert!(steady.check_copy_state(5_000));
    let slower = TransportSettings {
        tempo: 200.0,
        ..running
    };
    steady
        .transport_at(0.6, slower)
        .transport_at(
            0.9,
            TransportSettings {
                running: false,
                ..slower
            },
        )
        .transport_at(1.2, slower)
        .transport_at(
            1.5,
            TransportSettings {
                time_signature: kudelma_core::TimeSignature::new(3, 4),
                ..slower
            },
        )
        .check(reference!("quantise"));
}

/// Reference render for `core.clock.start-reset` with no cables: a wait of
/// 0.1 s, then the transport's play gate and reset through its normals, a
/// stop, a start, a reset, and a tempo change. At 16 kHz, so the file stays
/// small.
#[test]
fn start_reset() {
    let running = TransportSettings {
        tempo: 300.0,
        ..TransportSettings::default()
    };
    let cabled = Harness::new(&clock::START_RESET)
        .sample_rate(16_000.0)
        .seconds(1.0)
        .transport(running)
        .param(param!(clock::START_RESET, "delay"), 0.1)
        .input(
            input!(clock::START_RESET, "run"),
            Signal::from_fn(|frame| if (4_000..6_000).contains(&frame) { 0.0 } else { 1.0 }),
        )
        .input(
            input!(clock::START_RESET, "reset"),
            Signal::from_fn(|frame| if (9_000..9_100).contains(&frame) { 1.0 } else { 0.0 }),
        );
    // A reset or a copy cannot replay a schedule of changes, so they are
    // checked on cables and a steady tempo.
    cabled.check_reset();
    assert!(cabled.check_copy_state(5_000));
    cabled.check_block_sizes();
    // With no cables, `run` follows the play gate and `reset` the transport
    // reset (ADR-0043): a stop, a start, a reset, and a tempo change.
    let stopped = TransportSettings {
        running: false,
        ..running
    };
    Harness::new(&clock::START_RESET)
        .sample_rate(16_000.0)
        .seconds(1.0)
        .transport(running)
        .param(param!(clock::START_RESET, "delay"), 0.1)
        .transport_at(0.25, stopped)
        .transport_at(0.375, running)
        .transport_reset_at(0.5)
        .transport_at(
            0.625,
            TransportSettings {
                tempo: 200.0,
                ..running
            },
        )
        .check(reference!("start_reset"));
}

/// Reference render for `core.clock.clock`: dotted 1/16 at 300 BPM from bar
/// 1, with a gate width of 25 percent.
#[test]
fn clock() {
    Harness::new(&clock::CLOCK)
        .seconds(0.25)
        .transport(TransportSettings {
            tempo: 300.0,
            ..TransportSettings::default()
        })
        .param(param!(clock::CLOCK, "note"), 19.0)
        .param(param!(clock::CLOCK, "width"), 0.25)
        .check(reference!("clock"));
}

/// Reference render for `core.clock.clock` with swing: eighths at 300 BPM
/// swung to two thirds, and the swing turned at a quarter of a second, so
/// the next pair takes the new value (clock.md, Swing).
#[test]
fn clock_swing() {
    Harness::new(&clock::CLOCK)
        .seconds(0.6)
        .transport(TransportSettings {
            tempo: 300.0,
            ..TransportSettings::default()
        })
        .param(param!(clock::CLOCK, "note"), 15.0)
        .param(param!(clock::CLOCK, "swing"), 0.667)
        .param_at(0.25, param!(clock::CLOCK, "swing"), 0.55)
        .check(reference!("clock_swing"));
}
