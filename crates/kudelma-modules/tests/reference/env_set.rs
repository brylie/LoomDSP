//! Reference renders of the env set's modules.

use super::*;
use kudelma_core::{Curve, CurvePoint, SlotData, data, input, param};
use std::sync::Arc;

/// Reference render for `core.mod.envelope` in ADSR mode, with a bent
/// curve.
#[test]
fn envelope() {
    Harness::new(&env::ENVELOPE)
        .seconds(0.2)
        .input(input!(env::ENVELOPE, "gate"), Signal::gate(0.01, 0.12))
        .param(param!(env::ENVELOPE, "attack"), 0.02)
        .param(param!(env::ENVELOPE, "decay"), 0.03)
        .param(param!(env::ENVELOPE, "sustain"), 0.5)
        .param(param!(env::ENVELOPE, "release"), 0.05)
        .param(param!(env::ENVELOPE, "curve"), 0.5)
        .check(reference!("envelope"));
}

/// Reference render for `core.mod.envelope` in AD mode: three triggers, the
/// second in the middle of the attack and the third in the middle of the
/// decay (envelope.md, Retrigger).
#[test]
fn envelope_ad() {
    // Attack 20 ms, decay 40 ms, at 48 kHz. Triggers at 10 ms, at 20 ms (in
    // the attack, which then runs to 40 ms), and at 60 ms (in the decay from
    // 40 to 80 ms).
    let triggers = [480, 960, 2_880];
    Harness::new(&env::ENVELOPE)
        .seconds(0.15)
        .input(
            input!(env::ENVELOPE, "gate"),
            Signal::from_fn(move |frame| if triggers.contains(&frame) { 1.0 } else { 0.0 }),
        )
        .param(param!(env::ENVELOPE, "mode"), 1.0)
        .param(param!(env::ENVELOPE, "attack"), 0.02)
        .param(param!(env::ENVELOPE, "decay"), 0.04)
        .param(param!(env::ENVELOPE, "curve"), -0.3)
        .check(reference!("envelope_ad"));
}

/// Reference render for `core.mod.envelope` with all six stages: a delay of
/// 10 ms, a hold of 15 ms, and a bent curve, with a second note that rises
/// during the first note's release, so the release goes on falling through
/// the delay (envelope.md, Delay).
#[test]
fn envelope_dahdsr() {
    Harness::new(&env::ENVELOPE)
        .seconds(0.25)
        .input(
            input!(env::ENVELOPE, "gate"),
            Signal::from_fn(|frame| {
                let high = (480..5_280).contains(&frame) || (6_240..9_600).contains(&frame);
                if high { 1.0 } else { 0.0 }
            }),
        )
        .param(param!(env::ENVELOPE, "delay"), 0.01)
        .param(param!(env::ENVELOPE, "attack"), 0.02)
        .param(param!(env::ENVELOPE, "hold"), 0.015)
        .param(param!(env::ENVELOPE, "decay"), 0.03)
        .param(param!(env::ENVELOPE, "sustain"), 0.5)
        .param(param!(env::ENVELOPE, "release"), 0.05)
        .param(param!(env::ENVELOPE, "curve"), 0.4)
        .check(reference!("envelope_dahdsr"));
}

/// Reference render for `core.mod.envelope` in AR mode: a rise, a held 1,
/// a release, and a retrigger in the middle of the release.
#[test]
fn envelope_ar() {
    Harness::new(&env::ENVELOPE)
        .seconds(0.2)
        .input(
            input!(env::ENVELOPE, "gate"),
            Signal::from_fn(|frame| {
                let high = (480..3_360).contains(&frame) || (4_320..7_200).contains(&frame);
                if high { 1.0 } else { 0.0 }
            }),
        )
        .param(param!(env::ENVELOPE, "mode"), 2.0)
        .param(param!(env::ENVELOPE, "attack"), 0.02)
        .param(param!(env::ENVELOPE, "release"), 0.04)
        .param(param!(env::ENVELOPE, "curve"), -0.3)
        .check(reference!("envelope_ar"));
}

/// Reference render for `core.mod.envelope-follower`: a 220 Hz tone that
/// swells and falls, followed in RMS with the band-pass on, and its gate, which opens
/// on the swell and closes on the quiet tail.
#[test]
fn envelope_follower() {
    let tone = || {
        Signal::from_fn(|frame| {
            let t = frame as f32 / 48_000.0;
            let swell = (t * 10.0).min(1.0) * if t < 0.12 { 1.0 } else { 0.1 };
            swell * (std::f32::consts::TAU * 220.0 * t).sin()
        })
    };
    Harness::new(&env::ENVELOPE_FOLLOWER)
        .seconds(0.3)
        .stereo_input(input!(env::ENVELOPE_FOLLOWER, "in"), [tone(), tone()])
        .param(param!(env::ENVELOPE_FOLLOWER, "detect"), 1.0)
        .param(param!(env::ENVELOPE_FOLLOWER, "attack"), 0.005)
        .param(param!(env::ENVELOPE_FOLLOWER, "release"), 0.04)
        .param(param!(env::ENVELOPE_FOLLOWER, "filter"), 2.0)
        .param(param!(env::ENVELOPE_FOLLOWER, "cutoff"), 220.0)
        .param(param!(env::ENVELOPE_FOLLOWER, "threshold"), -12.0)
        .check(reference!("envelope_follower"));
}

/// Reference render for `core.mod.envelope-follower` in Peak with the
/// high-pass at 1 kHz: a loud 80 Hz tone all through, and a quiet 4 kHz
/// burst in the middle, which is all the follower reads.
#[test]
fn envelope_follower_peak_high_pass() {
    let mix = || {
        Signal::from_fn(|frame| {
            let t = frame as f32 / 48_000.0;
            let burst = if (0.08..0.16).contains(&t) { 0.3 } else { 0.0 };
            0.8 * (std::f32::consts::TAU * 80.0 * t).sin() + burst * (std::f32::consts::TAU * 4_000.0 * t).sin()
        })
    };
    Harness::new(&env::ENVELOPE_FOLLOWER)
        .seconds(0.25)
        .stereo_input(input!(env::ENVELOPE_FOLLOWER, "in"), [mix(), mix()])
        .param(param!(env::ENVELOPE_FOLLOWER, "attack"), 0.001)
        .param(param!(env::ENVELOPE_FOLLOWER, "release"), 0.03)
        .param(param!(env::ENVELOPE_FOLLOWER, "filter"), 3.0)
        .param(param!(env::ENVELOPE_FOLLOWER, "cutoff"), 1_000.0)
        .param(param!(env::ENVELOPE_FOLLOWER, "threshold"), -20.0)
        .check(reference!("envelope_follower_peak_high_pass"));
}

/// Reference render for `core.mod.function-generator` in Notes with Hold:
/// a 1/16 rise at 300 BPM, the tempo halved part way up, so the rest of the
/// rise takes twice as long, then the top held, and a second trigger at the
/// top that starts nothing new.
#[test]
fn function_generator_notes_hold() {
    Harness::new(&env::FUNCTION_GENERATOR)
        .seconds(0.25)
        .transport(TransportSettings {
            tempo: 300.0,
            ..TransportSettings::default()
        })
        .transport_at(
            0.035,
            TransportSettings {
                tempo: 150.0,
                ..TransportSettings::default()
            },
        )
        .input(
            input!(env::FUNCTION_GENERATOR, "trigger"),
            Signal::from_fn(|frame| {
                if (480..960).contains(&frame) || (7_200..7_680).contains(&frame) {
                    1.0
                } else {
                    0.0
                }
            }),
        )
        .param(param!(env::FUNCTION_GENERATOR, "time_mode"), 1.0)
        .param(param!(env::FUNCTION_GENERATOR, "after"), 1.0)
        .param(param!(env::FUNCTION_GENERATOR, "curve"), -0.3)
        .check(reference!("function_generator_notes_hold"));
}

/// Reference render for `core.mod.function-generator`: a trigger, a
/// retrigger in the middle of the fall, then Loop with `in` at 0.2, with a
/// bent curve.
#[test]
fn function_generator() {
    Harness::new(&env::FUNCTION_GENERATOR)
        .seconds(0.25)
        .input(
            input!(env::FUNCTION_GENERATOR, "trigger"),
            Signal::from_fn(|frame| {
                if (480..960).contains(&frame) || (2_400..2_880).contains(&frame) {
                    1.0
                } else {
                    0.0
                }
            }),
        )
        .input(input!(env::FUNCTION_GENERATOR, "in"), Signal::constant(0.2))
        .param(param!(env::FUNCTION_GENERATOR, "rise"), 0.01)
        .param(param!(env::FUNCTION_GENERATOR, "fall"), 0.03)
        .param(param!(env::FUNCTION_GENERATOR, "curve"), 0.4)
        .param(param!(env::FUNCTION_GENERATOR, "loop"), 1.0)
        .check(reference!("function_generator"));
}

/// Reference render for `core.mod.envelope` in AD mode with loop: cycles
/// while the gate is high, a retrigger during the delay, one during the
/// hold, and one in the middle of a looped cycle; the cycle running when the
/// gate falls finishes.
#[test]
fn envelope_loop() {
    // At 48 kHz: delay 5 ms (240 frames), attack 10 ms (480), hold 5 ms
    // (240), decay 15 ms (720). The gate rises at 480, falls at 560 and
    // rises again at 600, during the delay, which starts again: the attack
    // runs from 840 to 1_319 and the hold from 1_320 to 1_559. The gate
    // falls at 1_380 and rises at 1_420, during the hold, which waits a
    // delay at 1 before a new attack. It falls at 4_000 and rises at 4_100,
    // in a looped cycle, and falls for good at 7_200.
    let edges = [(480, 560), (600, 1_380), (1_420, 4_000), (4_100, 7_200)];
    Harness::new(&env::ENVELOPE)
        // Curve 0, the shape these references were made with; a new
        // envelope starts at 0.5.
        .param(param!(env::ENVELOPE, "curve"), 0.0)
        .seconds(0.25)
        .input(
            input!(env::ENVELOPE, "gate"),
            Signal::from_fn(move |frame| {
                let high = edges.iter().any(|&(on, off)| (on..off).contains(&frame));
                if high { 1.0 } else { 0.0 }
            }),
        )
        .param(param!(env::ENVELOPE, "mode"), 1.0)
        .param(param!(env::ENVELOPE, "loop"), 1.0)
        .param(param!(env::ENVELOPE, "delay"), 0.005)
        .param(param!(env::ENVELOPE, "attack"), 0.01)
        .param(param!(env::ENVELOPE, "hold"), 0.005)
        .param(param!(env::ENVELOPE, "decay"), 0.015)
        .check(reference!("envelope_loop"));
}

/// Reference render for `core.mod.slope`: a slow sine with a fast ripple, so
/// the rising, falling, and still gates each open, and the slope follows.
#[test]
fn slope_detector() {
    Harness::new(&env::SLOPE)
        .seconds(0.1)
        .param(param!(env::SLOPE, "threshold"), 1.0)
        .param(param!(env::SLOPE, "smoothing"), 0.002)
        .input(
            input!(env::SLOPE, "in"),
            Signal::from_fn(|frame| {
                let t = frame as f32 / 48_000.0;
                (t * 30.0).sin() * 0.1 + (frame as f32 * 0.3).sin() * 0.0005
            }),
        )
        .check(reference!("slope_detector"));
}

/// Reference render for `core.mod.curve`: a drawn shape with a bent rise, a
/// hold, a jump, and a fall, read by a phase that runs through it ten
/// times a second, so the render holds a cycle every 4,800 frames.
#[test]
fn curve() {
    let points = vec![
        CurvePoint {
            bend: 0.6,
            ..CurvePoint::new(0.0, 0.0)
        },
        CurvePoint::new(0.3, 1.0),
        CurvePoint::new(0.5, 1.0),
        CurvePoint::new(0.5, 0.4),
        CurvePoint::new(1.0, 0.0),
    ];
    let drawn = SlotData::Curve(std::sync::Arc::new(Curve::of_points(points, Vec::new())));
    Harness::new(&env::CURVE)
        .seconds(0.2)
        .data(data!(env::CURVE, "curve"), drawn)
        .input(
            input!(env::CURVE, "phase"),
            Signal::from_fn(|frame| (frame % 4_800) as f32 / 4_800.0),
        )
        .check(reference!("curve"));
}

/// Reference render for `core.mod.drawn-envelope` with its default shape:
/// a gate held past the hold point, released, then a retrigger in the
/// middle of the release.
#[test]
fn segment_envelope() {
    Harness::new(&env::SEGMENT_ENVELOPE)
        .seconds(0.25)
        .input(
            input!(env::SEGMENT_ENVELOPE, "gate"),
            Signal::from_fn(|frame| {
                if (480..4_800).contains(&frame) || (7_200..7_680).contains(&frame) {
                    1.0
                } else {
                    0.0
                }
            }),
        )
        .param(param!(env::SEGMENT_ENVELOPE, "length"), 0.1)
        .check(reference!("segment_envelope"));
}

/// Reference render for `core.mod.drawn-envelope` with a drawn loop and
/// bent segments: it cycles while the gate is high and releases from the
/// loop's end.
#[test]
fn segment_envelope_loop() {
    let points = vec![
        CurvePoint {
            x: 0.0,
            y: 0.0,
            bend: 0.5,
            smooth: false,
        },
        CurvePoint {
            x: 0.2,
            y: 0.8,
            bend: -0.4,
            smooth: false,
        },
        CurvePoint {
            x: 0.5,
            y: 0.3,
            bend: 0.4,
            smooth: false,
        },
        CurvePoint {
            x: 0.7,
            y: 0.8,
            bend: 0.0,
            smooth: false,
        },
        CurvePoint {
            x: 1.0,
            y: 0.0,
            bend: 0.0,
            smooth: false,
        },
    ];
    let markers = [("loop_start".to_string(), 1), ("loop_end".to_string(), 3)];
    let shape = SlotData::Curve(Arc::new(Curve::new(points, markers).0));
    Harness::new(&env::SEGMENT_ENVELOPE)
        .seconds(0.25)
        .input(input!(env::SEGMENT_ENVELOPE, "gate"), Signal::gate(0.01, 0.15))
        .param(param!(env::SEGMENT_ENVELOPE, "length"), 0.05)
        .data(data!(env::SEGMENT_ENVELOPE, "shape"), shape)
        .check(reference!("segment_envelope_loop"));
}
