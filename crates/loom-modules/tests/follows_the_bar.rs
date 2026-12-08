//! Modules that follow the bar while their phase input has no cable: they
//! hold still while the transport is stopped and start again from bar 1 on a
//! transport reset, as Phase Trigger does (module audit A-13 and A-25,
//! `docs/research/2026-12-06-module-audit.md`).

use crate::common;

use common::*;
use loom_core::{EngineConfig, OutputSafety, TimeSignature, TransportSettings};
use loom_test::Harness;

/// Frames in one bar at 120 BPM in 4/4 and 48 kHz.
const BAR: usize = 96_000;

/// An unpatched Euclidean Rhythm in Phase mode fires nothing while the
/// transport is stopped, and its first hit on the frame the transport starts.
#[test]
fn an_unpatched_euclidean_rhythm_waits_for_the_transport() {
    let start = 24_000;
    let render = Harness::new(&loom_modules::gate::EUCLID)
        .frames(start + 100)
        .transport_at(0.5, TransportSettings::default())
        .render();
    let trigger = render.output("trigger");
    let fired: Vec<usize> = (0..trigger.len()).filter(|&i| trigger[i] > 0.5).collect();
    assert_eq!(fired, [start], "no hit while stopped, the first on the start frame");
}

/// Frames in one step of the default pattern: 16 steps to the bar.
const STEP: usize = BAR / 16;

/// Renders an unpatched Euclidean Rhythm in Phase mode, with the default
/// pattern (a hit on each beat), and gives its `port` output. `change` runs
/// at the start of each block of 64 frames, with the Transport module's ID.
fn euclid(
    port: &str,
    frames: usize,
    mut change: impl FnMut(usize, &mut loom_core::Controller, loom_core::ModuleId),
) -> Vec<f32> {
    let config = EngineConfig {
        max_block: 64,
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(48_000.0)
    };
    let mut parts = loom_core::create_engine(loom_modules::registry(), config);
    let c = &mut parts.controller;
    let transport = c.add_module("loom.clock.transport").unwrap();
    let euclid = c.add_module("loom.gate.euclidean").unwrap();
    let out = c.add_module("loom.io.audio-out").unwrap();
    c.connect_named(euclid, port, out, "in").unwrap();
    c.commit().unwrap();
    render_with(&mut parts, frames, 64, &[], |frame, parts| {
        change(frame, &mut parts.controller, transport);
    })
    .0
}

/// The frames where a trigger output is high, after the first.
fn fired(trigger: &[f32]) -> Vec<usize> {
    (1..trigger.len()).filter(|&i| trigger[i] > 0.5).collect()
}

/// A stop in the middle of a hit step drops the gate while stopped. On Run
/// the step it stopped in plays on silently, and the next hit fires on its
/// own boundary, not on the start frame.
#[test]
fn a_stop_mid_hit_drops_the_gate_and_waits_for_the_next_boundary() {
    // Beat 2's hit step runs from 24 000 to 30 000; stop halfway through it.
    let (stop, run) = (27_008, 40_000);
    let change = |frame: usize, c: &mut loom_core::Controller, transport| match frame {
        f if f == stop => drop(c.set_param_named(transport, "run", 0.0)),
        f if f == run => drop(c.set_param_named(transport, "run", 1.0)),
        _ => {}
    };
    let gate = euclid("gate", 80_000, change);
    assert!(gate[stop - 1000] > 0.5, "the hit step's gate before the stop");
    assert!(gate[(stop + run) / 2] < 0.5, "the gate is low while stopped");
    assert!(gate[run + 100] < 0.5, "the step it stopped in plays on silently");
    let fires = fired(&euclid("trigger", 80_000, change));
    let after: Vec<_> = fires.iter().copied().filter(|&f| f > stop).collect();
    // The next hit is beat 3, at bar phase 0.5: 48 000 frames into the
    // transport, which lost the frames it was stopped for.
    let next = 48_000 + (run - stop);
    assert!(
        after.first().is_some_and(|&f| f.abs_diff(next) <= 64),
        "no fire on Run, then the next hit near {next}: {after:?}"
    );
}

/// 4/4 to 3/4 while running moves the bar grid under the pattern. It is a
/// jump, so nothing fires mid-step: a change at 1.6 beats lands halfway
/// through step 8 of the 3/4 bar, a hit, and stays silent until the next
/// hit's boundary.
#[test]
fn a_time_signature_change_fires_no_hit_mid_step() {
    let at = 38_400;
    let change = |frame: usize, c: &mut loom_core::Controller, transport| {
        if frame == at {
            c.set_param_named(transport, "numerator", 3.0).unwrap();
        }
    };
    let fires = fired(&euclid("trigger", 70_000, change));
    let around: Vec<_> = fires.iter().copied().filter(|&f| f > 24_000 && f < 54_000).collect();
    assert!(around.is_empty(), "no fire between beat 2 and the next hit: {around:?}");
    // The next hit is step 12 of the 3/4 bar, at 2.25 beats.
    assert!(
        fires.iter().any(|&f| f.abs_diff(54_000) <= 64),
        "the pattern goes on in 3/4: {fires:?}"
    );
}

/// A Reset while running starts the bar again, and bar phase 0 is a hit
/// step: it fires once, on the reset frame.
#[test]
fn a_reset_while_running_fires_once_on_the_reset_frame() {
    let reset = 2 * BAR + 3 * BAR / 4 + STEP / 2;
    let reset = reset - reset % 64;
    let change = |frame: usize, c: &mut loom_core::Controller, transport| match frame {
        f if f == reset => drop(c.set_param_named(transport, "reset", 1.0)),
        f if f == reset + 1024 => drop(c.set_param_named(transport, "reset", 0.0)),
        _ => {}
    };
    let fires = fired(&euclid("trigger", reset + STEP, change));
    let near: Vec<_> = fires.iter().copied().filter(|&f| f >= reset).collect();
    assert_eq!(near, [reset], "one fire, on the reset frame");
}

/// The transport at `tempo` in `numerator`/4, running.
fn running(tempo: f64, numerator: u32) -> TransportSettings {
    TransportSettings {
        tempo,
        time_signature: TimeSignature::new(numerator, 4),
        running: true,
    }
}

/// The frames where the `trigger` output of a render is high.
fn hits(render: &loom_test::Render) -> Vec<usize> {
    let trigger = render.output("trigger");
    (0..trigger.len()).filter(|&i| trigger[i] > 0.5).collect()
}

/// A jump one frame before a bar starts keeps the jump frame's phase, so the
/// wrap on the next frame fires. At 110 BPM, bar 3 of 4/4 starts at frame
/// 209 454.5; a change to 2/4 at 209 454 leaves bar phase just under 1, and
/// the bar starts again on the next frame, where the one step fires.
#[test]
fn a_jump_just_before_a_bar_keeps_the_hit_on_the_bar() {
    let jump = 209_454;
    let render = Harness::new(&loom_modules::gate::EUCLID)
        .param("steps", 1.0)
        .param("hits", 1.0)
        .frames(jump + 100)
        .transport(running(110.0, 4))
        .transport_at(jump as f64 / 48_000.0, running(110.0, 2))
        .check_block_sizes();
    let near: Vec<_> = hits(&render).into_iter().filter(|&f| f >= jump - 100).collect();
    assert_eq!(near, [jump + 1], "the bar that starts after the jump fires");
}

/// A jump is judged on the jump frame alone: the frames after it in the same
/// block step on as usual. Every step is a hit; 4/4 to 3/4 at frame 22 450
/// lands just before the boundary at 0.9375 quarter notes, frame 22 500,
/// which fires at every block size.
#[test]
fn only_the_jump_frame_is_judged_as_a_jump() {
    let jump = 22_450;
    let render = Harness::new(&loom_modules::gate::EUCLID)
        .param("steps", 16.0)
        .param("hits", 16.0)
        .frames(23_000)
        .transport(running(120.0, 4))
        .transport_at(jump as f64 / 48_000.0, running(120.0, 3))
        .check_block_sizes();
    let after: Vec<_> = hits(&render).into_iter().filter(|&f| f >= jump).collect();
    assert_eq!(after, [22_500], "the first boundary after the jump fires");
}

/// An unpatched Phase Scale with Divide 4 starts its four-bar cycle again
/// on a transport reset: right after the reset it reads 0, and one bar later
/// a quarter.
#[test]
fn an_unpatched_phase_scale_restarts_on_a_transport_reset() {
    let config = EngineConfig {
        max_block: 64,
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(48_000.0)
    };
    let mut parts = loom_core::create_engine(loom_modules::registry(), config);
    let c = &mut parts.controller;
    let transport = c.add_module("loom.clock.transport").unwrap();
    let scale = c.add_module("loom.phase.ratio").unwrap();
    c.set_param_named(scale, "divide", 4.0).unwrap();
    let out = c.add_module("loom.io.audio-out").unwrap();
    c.connect_named(scale, "phase", out, "in").unwrap();
    c.commit().unwrap();
    // Late in bar 3, so the jump back to 0 is more than half a cycle.
    let reset = 2 * BAR + 3 * BAR / 4;
    let (left, _) = render_with(&mut parts, reset + BAR + 1, 64, &[], |frame, parts| {
        let c = &mut parts.controller;
        match frame {
            f if f == reset => drop(c.set_param_named(transport, "reset", 1.0)),
            f if f == reset + 1024 => drop(c.set_param_named(transport, "reset", 0.0)),
            _ => {}
        }
    });
    assert!(left[reset] < 1e-3, "right after the reset: {}", left[reset]);
    assert!(
        (left[reset + BAR] - 0.25).abs() < 1e-3,
        "one bar later: {}",
        left[reset + BAR]
    );
}

/// An unpatched Phase Scale with Divide 4, added in the middle of bar 7,
/// reads the same as a Clock of 4 bars: its count of bars starts from the
/// song position, not from 0. The two are compared through a subtraction,
/// so a difference of 1 at a wrap counts as none.
#[test]
fn an_unpatched_phase_scale_added_mid_song_lines_up_with_the_clock() {
    let config = EngineConfig {
        max_block: 64,
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(48_000.0)
    };
    let mut parts = loom_core::create_engine(loom_modules::registry(), config);
    let c = &mut parts.controller;
    let clock = c.add_module("loom.clock.clock").unwrap();
    c.set_param_named(clock, "rate", 0.0).unwrap();
    let difference = c.add_module("loom.math.subtract").unwrap();
    c.connect_named(clock, "phase", difference, "a").unwrap();
    let out = c.add_module("loom.io.audio-out").unwrap();
    c.connect_named(difference, "out", out, "in").unwrap();
    c.commit().unwrap();
    let added = 6 * BAR + BAR / 2;
    let (left, _) = render_with(&mut parts, added + 2 * BAR, 64, &[], |frame, parts| {
        if frame == added {
            let c = &mut parts.controller;
            let scale = c.add_module("loom.phase.ratio").unwrap();
            c.set_param_named(scale, "divide", 4.0).unwrap();
            c.connect_named(scale, "phase", difference, "b").unwrap();
            c.commit().unwrap();
        }
    });
    // After the 5 ms fade a new cable takes (live-patching.md, rule 5).
    for frame in (added + 480..added + 2 * BAR).step_by(997) {
        let d = left[frame].abs();
        assert!(
            d.min(1.0 - d) < 1e-3,
            "frame {frame}: the two differ by {}",
            left[frame]
        );
    }
}

/// An unpatched Phase Scale with Divide 4 whose bar-phase cable comes from a
/// 2-bar Clock: pulling the cable at bar 6.5 hands it to the bar, and it
/// counts from the song position, so it reads the same as a Clock of 4 bars
/// from then on. The two are compared through a subtraction, so a
/// difference of 1 at a wrap counts as none.
#[test]
fn a_pulled_cable_hands_phase_scale_to_the_bar() {
    let config = EngineConfig {
        max_block: 64,
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(48_000.0)
    };
    let mut parts = loom_core::create_engine(loom_modules::registry(), config);
    let c = &mut parts.controller;
    // Rate 0 is "4 bars" and rate 3 "2 bars".
    let clock = |c: &mut loom_core::Controller, rate: f32| {
        let clock = c.add_module("loom.clock.clock").unwrap();
        c.set_param_named(clock, "rate", rate).unwrap();
        clock
    };
    let four = clock(c, 0.0);
    let two = clock(c, 3.0);
    let scale = c.add_module("loom.phase.ratio").unwrap();
    c.set_param_named(scale, "divide", 4.0).unwrap();
    c.connect_named(two, "phase", scale, "phase").unwrap();
    let difference = c.add_module("loom.math.subtract").unwrap();
    c.connect_named(four, "phase", difference, "a").unwrap();
    c.connect_named(scale, "phase", difference, "b").unwrap();
    let out = c.add_module("loom.io.audio-out").unwrap();
    c.connect_named(difference, "out", out, "in").unwrap();
    c.commit().unwrap();
    let pulled = 6 * BAR + BAR / 2;
    let (left, _) = render_with(&mut parts, pulled + 2 * BAR, 64, &[], |frame, parts| {
        if frame == pulled {
            let c = &mut parts.controller;
            let input = c.input_ref(scale, "phase").unwrap();
            c.disconnect(input).unwrap();
            c.commit().unwrap();
        }
    });
    // After the 5 ms fade a pulled cable takes (live-patching.md, rule 5).
    for frame in (pulled + 480..pulled + 2 * BAR).step_by(997) {
        let d = left[frame].abs();
        assert!(
            d.min(1.0 - d) < 1e-3,
            "frame {frame}: the two differ by {}",
            left[frame]
        );
    }
}
