//! Reference renders of the phase set's modules.
//!
//! Most files hold the phase outputs only: they were made before the modules
//! had a trigger, so they prove that it changed no phase. The tests in
//! `src/phase/cycle/tests.rs` check the triggers.

use super::*;
use kudelma_core::{input, output, param};

#[test]
fn phase() {
    Harness::new(&phase::PHASE)
        .seconds(0.1)
        // Middle C, a fifth up, gliding up an octave.
        .input(
            input!(phase::PHASE, "pitch"),
            Signal::from_fn(|frame| frame as f32 / 4_800.0 * 0.1),
        )
        .input(input!(phase::PHASE, "reset"), Signal::gate(0.05, 0.06))
        .param(param!(phase::PHASE, "tune"), 7.0)
        .reference_outputs(&[output!(phase::PHASE, "phase")])
        .check(reference!("phase"));
}

/// A 40 Hz phase from a bar line fires on frame 0 and then every 1200 frames.
#[test]
fn phase_trigger() {
    let render = Harness::new(&phase::PHASE)
        .seconds(0.1)
        .input(input!(phase::PHASE, "phase"), Signal::phase(40.0))
        .check_block_sizes();
    let fired: Vec<usize> = render
        .output(output!(phase::PHASE, "trigger"))
        .iter()
        .enumerate()
        .filter(|&(_, &value)| value == 1.0)
        .map(|(frame, _)| frame)
        .collect();
    assert_eq!(fired, [0, 1_200, 2_400, 3_600]);
}

/// Reference render for `core.phase.generator` with a cable: a 40 Hz phase
/// restarted twice.
/// The reset lands on the same sample at every block size (the harness
/// compares them), and the output is 0 there.
#[test]
fn phase_reset() {
    const RESETS: [usize; 2] = [500, 1700];
    let render = Harness::new(&phase::PHASE)
        .seconds(0.1)
        .input(input!(phase::PHASE, "phase"), Signal::phase(40.0))
        .input(
            input!(phase::PHASE, "reset"),
            Signal::from_fn(|frame| if RESETS.contains(&frame) { 1.0 } else { 0.0 }),
        )
        .reference_outputs(&[output!(phase::PHASE, "phase")])
        .tolerance(0.0)
        .check(reference!("phase_reset"));
    for frame in RESETS {
        assert_eq!(
            render.output(output!(phase::PHASE, "phase"))[frame],
            0.0,
            "frame {frame}"
        );
    }
}

/// Reference render for `core.phase.shift`: a phase moved by the knob and by a
/// slow wave on the offset input.
#[test]
fn phase_shift() {
    Harness::new(&phase::SHIFT)
        .seconds(0.1)
        .param(param!(phase::SHIFT, "offset"), 0.25)
        .input(input!(phase::SHIFT, "phase"), Signal::phase(40.0))
        .input(
            input!(phase::SHIFT, "offset"),
            Signal::from_fn(|frame| 0.1 * (frame as f32 * std::f32::consts::TAU * 15.0 / 48_000.0).sin()),
        )
        .reference_outputs(&[output!(phase::SHIFT, "phase")])
        .check(reference!("phase_shift"));
}

/// Reference render for `core.phase.mirror` at a Turn of 0%: a phase run
/// backward.
#[test]
fn phase_reverse() {
    Harness::new(&phase::MIRROR)
        .seconds(0.1)
        .param(param!(phase::MIRROR, "turn"), 0.0)
        .input(input!(phase::MIRROR, "phase"), Signal::phase(40.0))
        .reference_outputs(&[output!(phase::MIRROR, "phase")])
        .tolerance(0.0)
        .check(reference!("phase_reverse"));
}

/// Reference render for `core.phase.mirror` that turns back at three quarters
/// of the cycle.
#[test]
fn phase_mirror_late_turn() {
    Harness::new(&phase::MIRROR)
        .seconds(0.1)
        .param(param!(phase::MIRROR, "turn"), 0.75)
        .input(input!(phase::MIRROR, "phase"), Signal::phase(40.0))
        .check(reference!("phase_mirror_late_turn"));
}

/// Reference render for `core.phase.warp` with a bend.
#[test]
fn phase_warp() {
    Harness::new(&phase::WARP)
        .seconds(0.1)
        .param(param!(phase::WARP, "amount"), 0.6)
        .input(input!(phase::WARP, "phase"), Signal::phase(40.0))
        .reference_outputs(&[output!(phase::WARP, "phase")])
        .check(reference!("phase_warp"));
}

/// Reference render for `core.phase.warp` with the S-curve.
#[test]
fn phase_warp_s_curve() {
    Harness::new(&phase::WARP)
        .seconds(0.1)
        .param(param!(phase::WARP, "shape"), 1.0)
        .param(param!(phase::WARP, "amount"), -0.8)
        .input(input!(phase::WARP, "phase"), Signal::phase(40.0))
        .reference_outputs(&[output!(phase::WARP, "phase")])
        .check(reference!("phase_warp_s_curve"));
}

/// Reference render for `core.phase.warp` with the skew.
#[test]
fn phase_warp_skew() {
    Harness::new(&phase::WARP)
        .seconds(0.1)
        .param(param!(phase::WARP, "shape"), 2.0)
        .param(param!(phase::WARP, "amount"), 0.3)
        .input(input!(phase::WARP, "phase"), Signal::phase(40.0))
        .reference_outputs(&[output!(phase::WARP, "phase")])
        .check(reference!("phase_warp_skew"));
}

/// Reference render for `core.phase.mirror`: a phase run up and back.
#[test]
fn phase_mirror() {
    Harness::new(&phase::MIRROR)
        .seconds(0.1)
        .input(input!(phase::MIRROR, "phase"), Signal::phase(40.0))
        .reference_outputs(&[output!(phase::MIRROR, "phase")])
        .check(reference!("phase_mirror"));
}

/// Reference render for `core.phase.from-clock`: a clock that starts, slows
/// down, stops, and starts again.
#[test]
fn from_clock() {
    const TICKS: [usize; 9] = [100, 1_100, 2_100, 3_100, 4_600, 6_100, 12_000, 12_700, 13_400];
    Harness::new(&phase::FROM_CLOCK)
        .frames(14_400)
        .input(
            input!(phase::FROM_CLOCK, "clock"),
            Signal::from_fn(|frame| trigger(TICKS.iter().any(|&t| (t..t + 50).contains(&frame)))),
        )
        .reference_outputs(&[
            output!(phase::FROM_CLOCK, "phase"),
            output!(phase::FROM_CLOCK, "running"),
        ])
        .check(reference!("from_clock"));
}

/// Reference render for `core.phase.split`: a 20 Hz phase in 5 parts. Each
/// part's phase lands on the same samples at every block size.
#[test]
fn phase_split() {
    let harness = Harness::new(&phase::SPLIT)
        .seconds(0.1)
        .param(param!(phase::SPLIT, "parts"), 5.0)
        .input(input!(phase::SPLIT, "phase"), Signal::phase(20.0));
    harness.check_reset();
    assert!(harness.check_copy_state(1_000));
    harness
        .reference_outputs(&[
            output!(phase::SPLIT, "part_phase"),
            output!(phase::SPLIT, "part_number"),
            output!(phase::SPLIT, "phase1"),
            output!(phase::SPLIT, "phase2"),
            output!(phase::SPLIT, "phase3"),
            output!(phase::SPLIT, "phase4"),
            output!(phase::SPLIT, "phase5"),
            output!(phase::SPLIT, "phase6"),
            output!(phase::SPLIT, "phase7"),
            output!(phase::SPLIT, "phase8"),
        ])
        .check(reference!("phase_split"));
}

/// Reference render for `core.phase.span` in Once: runs of 1 bar at 300 BPM
/// from triggers in the middle of a bar, one during a run and one after it.
#[test]
fn span_once() {
    let harness = Harness::new(&phase::SPAN)
        .sample_rate(16_000.0)
        .seconds(3.0)
        .transport(TransportSettings {
            tempo: 300.0,
            ..TransportSettings::default()
        })
        .param(param!(phase::SPAN, "mode"), 1.0)
        .param(param!(phase::SPAN, "bars"), 1.0)
        .input(
            input!(phase::SPAN, "start"),
            Signal::from_fn(|frame| {
                if [1_000, 9_000, 30_000].contains(&frame) {
                    1.0
                } else {
                    0.0
                }
            }),
        );
    harness.check_reset();
    assert!(harness.check_copy_state(12_000));
    harness.check(reference!("span_once"));
}

/// Reference render for `core.phase.span`: spans of 1 bar at 300 BPM, a
/// tempo change to 240, a stop and a start, and a change to 3/4, which is a
/// jump. At 16 kHz, so the file stays small.
#[test]
fn span_phase() {
    let running = TransportSettings {
        tempo: 300.0,
        ..TransportSettings::default()
    };
    let steady = Harness::new(&phase::SPAN)
        .sample_rate(16_000.0)
        .seconds(3.0)
        .transport(running)
        .param(param!(phase::SPAN, "bars"), 1.0)
        // The file is from before the End jack, whose own tests are in
        // `phase/span/tests.rs`.
        .reference_outputs(&[
            output!(phase::SPAN, "phase"),
            output!(phase::SPAN, "trigger"),
            output!(phase::SPAN, "bar_number"),
        ]);
    // A reset or a copy cannot replay a schedule of changes, so they are
    // checked on the steady transport.
    steady.check_reset();
    assert!(steady.check_copy_state(5_000));
    steady
        .transport_at(
            0.9,
            TransportSettings {
                tempo: 240.0,
                ..running
            },
        )
        .transport_at(
            1.6,
            TransportSettings {
                running: false,
                tempo: 240.0,
                ..running
            },
        )
        .transport_at(
            1.8,
            TransportSettings {
                tempo: 240.0,
                ..running
            },
        )
        .transport_at(
            2.3,
            TransportSettings {
                tempo: 240.0,
                time_signature: kudelma_core::TimeSignature::new(3, 4),
                ..running
            },
        )
        .check(reference!("span_phase"));
}

/// Reference render for `core.phase.wrap`: a ramp from -1 to 3 wrapped.
#[test]
fn phase_wrap() {
    Harness::new(&phase::WRAP)
        .seconds(0.02)
        .input(
            input!(phase::WRAP, "in"),
            Signal::from_fn(|frame| frame as f32 / 240.0 - 1.0),
        )
        .reference_outputs(&[output!(phase::WRAP, "out")])
        .check(reference!("phase_wrap"));
}

/// Reference render for `core.phase.wrap` in fold mode.
#[test]
fn phase_fold() {
    Harness::new(&phase::WRAP)
        .seconds(0.02)
        .input(
            input!(phase::WRAP, "in"),
            Signal::from_fn(|frame| frame as f32 / 240.0 - 1.0),
        )
        .param(param!(phase::WRAP, "mode"), 1.0)
        .reference_outputs(&[output!(phase::WRAP, "out")])
        .check(reference!("phase_fold"));
}

/// Reference render for `core.phase.ratio`: three against two on a 100 Hz phase.
#[test]
fn phase_scale() {
    Harness::new(&phase::SCALE)
        .seconds(0.05)
        .input(input!(phase::SCALE, "phase"), Signal::phase(100.0))
        .param(param!(phase::SCALE, "multiply"), 3.0)
        .param(param!(phase::SCALE, "divide"), 2.0)
        .reference_outputs(&[output!(phase::SCALE, "phase")])
        .check(reference!("phase_scale"));
}

/// Reference render for `core.phase.coupled`: four phases near 15 Hz that
/// pull one another into step. Exact arithmetic only, so every platform
/// gives the same bits.
#[test]
fn coupled_phases() {
    Harness::new(&phase::COUPLED)
        .seconds(0.1)
        .param(param!(phase::COUPLED, "rate"), 15.0)
        .param(param!(phase::COUPLED, "spread"), 0.3)
        .param(param!(phase::COUPLED, "pull"), 0.3)
        .tolerance(0.0)
        .check(reference!("coupled_phases"));
}
