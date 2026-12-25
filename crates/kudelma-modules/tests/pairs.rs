//! Paired probes through a real engine (`docs/design/telemetry.md`, Paired
//! probes): both values of a frame come from the same engine frame, whether
//! the queue is drained or full.

use crate::common;

use common::*;
use kudelma_core::{
    EngineConfig, EngineParts, KudelmaError, ModuleId, OutputRef, PairChunk, ProbeKind, Telemetry, input, output, param,
};
use kudelma_modules::{display, env, math, mix, osc, phase};
use std::sync::atomic::Ordering;

/// An engine with two free-running oscillators at different pitches, and
/// nothing connected to the output.
fn two_oscillators(config: EngineConfig) -> (EngineParts, OutputRef, OutputRef) {
    let mut parts = kudelma_core::create_engine(kudelma_modules::registry(), config);
    let c = &mut parts.controller;
    let phase = c.add_module(&phase::PHASE).unwrap();
    let saw = c.add_module(&osc::OSCILLATOR).unwrap();
    c.set(saw, param!(osc::OSCILLATOR, "shape"), 2.0).unwrap(); // Saw
    let sine = c.add_module(&osc::OSCILLATOR).unwrap();
    c.connect_ports(
        phase,
        output!(phase::PHASE, "phase"),
        saw,
        input!(osc::OSCILLATOR, "phase"),
    )
    .unwrap();
    c.connect_ports(
        phase,
        output!(phase::PHASE, "phase"),
        sine,
        input!(osc::OSCILLATOR, "phase"),
    )
    .unwrap();
    let (x, y) = (
        c.output(saw, output!(osc::OSCILLATOR, "out")).unwrap(),
        c.output(sine, output!(osc::OSCILLATOR, "out")).unwrap(),
    );
    (parts, x, y)
}

/// Plays `frames` frames in blocks of 77, draining with `drain` after each.
fn play(parts: &mut EngineParts, frames: usize, mut drain: impl FnMut(&mut Telemetry)) -> Vec<f32> {
    let (mut left, mut right) = ([0.0; 77], [0.0; 77]);
    let mut out = Vec::new();
    for _ in 0..frames / 77 {
        parts.engine.process(&mut left, &mut right);
        out.extend_from_slice(&left);
        drain(&mut parts.telemetry);
    }
    out
}

/// Every pair holds the `x` and `y` of the same engine frame, as two scope
/// probes on the same outputs show, with the frame stamps in order.
#[test]
fn every_pair_holds_the_same_frame_of_both_signals() {
    let (mut parts, x, y) = two_oscillators(EngineConfig {
        scope_capacity: 16_384,
        ..EngineConfig::with_sample_rate(SAMPLE_RATE)
    });
    let pair = parts.controller.add_probe_pair(x, y, None).unwrap();
    let x_scope = parts.controller.add_probe(x, ProbeKind::Scope).unwrap();
    let y_scope = parts.controller.add_probe(y, ProbeKind::Scope).unwrap();
    parts.controller.commit().unwrap();
    let (mut pairs, mut xs, mut ys) = (Vec::new(), Vec::new(), Vec::new());
    let mut next = 0;
    play(&mut parts, 4800, |telemetry| {
        for chunk in telemetry.pairs() {
            assert_eq!(chunk.probe, pair);
            assert_eq!(chunk.frame, next, "no gap");
            next += u64::from(chunk.len);
            pairs.extend(chunk.pairs());
        }
        for chunk in telemetry.scope() {
            let side = if chunk.probe == x_scope { &mut xs } else { &mut ys };
            assert!(chunk.probe == x_scope || chunk.probe == y_scope);
            side.extend_from_slice(chunk.samples());
        }
    });
    assert!(pairs.len() > 4000);
    assert_eq!(pairs.len(), xs.len());
    for (i, pair) in pairs.iter().enumerate() {
        assert_eq!(*pair, [xs[i], ys[i]], "frame {i}");
    }
    assert_ne!(xs, ys, "the two signals differ, so this can see a swap");
    assert_eq!(parts.controller.stats().dropped_pairs.load(Ordering::Relaxed), 0);
}

/// With a full queue the newest chunks are dropped and counted, audio goes on,
/// and the chunks that remain still hold matched frames, in order.
#[test]
fn a_full_queue_drops_whole_chunks() {
    let (mut parts, x, y) = two_oscillators(EngineConfig {
        pair_capacity: 4,
        ..EngineConfig::with_sample_rate(SAMPLE_RATE)
    });
    parts.controller.add_probe_pair(x, y, None).unwrap();
    parts.controller.commit().unwrap();
    play(&mut parts, 770, |_| {});
    let stats = parts.controller.stats();
    assert!(stats.dropped_pairs.load(Ordering::Relaxed) > 0);
    let chunks: Vec<PairChunk> = parts.telemetry.pairs().collect();
    assert_eq!(chunks.len(), 4);
    assert_eq!(chunks[0].frame, 0, "the oldest are kept");
    assert!(chunks.windows(2).all(|c| c[0].frame < c[1].frame));
}

/// A pair never changes the sound.
#[test]
fn a_pair_does_not_change_the_output() {
    let reference = render(&mut load("sine.ron"), 9_600, 128, &one_note());
    let mut parts = load("sine.ron");
    // sine.ron's module 3 is its Sine, and module 4 its Envelope.
    let port = parts
        .controller
        .output(ModuleId(3), output!(osc::OSCILLATOR, "out"))
        .unwrap();
    let other = parts
        .controller
        .output(ModuleId(4), output!(env::ENVELOPE, "out"))
        .unwrap();
    parts.controller.add_probe_pair(port, other, None).unwrap();
    parts.controller.commit().unwrap();
    assert_eq!(render(&mut parts, 9_600, 128, &one_note()), reference);
}

/// An XY module with no path to the output still runs, because a pair keeps
/// its module scheduled, and it passes its inputs to the pair.
#[test]
fn an_xy_module_off_the_output_still_sends_pairs() {
    let mut parts =
        kudelma_core::create_engine(kudelma_modules::registry(), EngineConfig::with_sample_rate(SAMPLE_RATE));
    let c = &mut parts.controller;
    let (a, b) = (
        c.add_module(&math::CONSTANT).unwrap(),
        c.add_module(&math::CONSTANT).unwrap(),
    );
    let xy = c.add_module(&display::XY).unwrap();
    let value = param!(math::CONSTANT, "value").index();
    c.set_param(a, value, 0.25).unwrap();
    c.set_param(b, value, -0.5).unwrap();
    c.connect_ports(a, output!(math::CONSTANT, "out"), xy, input!(display::XY, "x"))
        .unwrap();
    c.connect_ports(b, output!(math::CONSTANT, "out"), xy, input!(display::XY, "y"))
        .unwrap();
    let (x, y) = (
        c.output(xy, output!(display::XY, "x")).unwrap(),
        c.output(xy, output!(display::XY, "y")).unwrap(),
    );
    let input = c.input(xy, input!(display::XY, "y")).unwrap();
    c.add_probe_pair(x, y, Some(input)).unwrap();
    c.commit().unwrap();
    play(&mut parts, 770, |_| {});
    let last = parts
        .telemetry
        .pairs()
        .last()
        .expect("pairs arrive")
        .pairs()
        .last()
        .unwrap();
    assert_eq!(last, [0.25, -0.5]);
}

/// A patch with a stereo signal on an XY module's `x`, left at 0.25 and right
/// at 0.75, with or without a cable in `y`.
fn stereo_x(with_y: bool) -> [f32; 2] {
    let mut parts =
        kudelma_core::create_engine(kudelma_modules::registry(), EngineConfig::with_sample_rate(SAMPLE_RATE));
    let c = &mut parts.controller;
    let (a, b, d) = (
        c.add_module(&math::CONSTANT).unwrap(),
        c.add_module(&math::CONSTANT).unwrap(),
        c.add_module(&math::CONSTANT).unwrap(),
    );
    let join = c.add_module(&mix::JOIN).unwrap();
    let xy = c.add_module(&display::XY).unwrap();
    let value = param!(math::CONSTANT, "value").index();
    c.set_param(a, value, 0.25).unwrap();
    c.set_param(b, value, 0.75).unwrap();
    c.set_param(d, value, -0.5).unwrap();
    c.connect_ports(a, output!(math::CONSTANT, "out"), join, input!(mix::JOIN, "left"))
        .unwrap();
    c.connect_ports(b, output!(math::CONSTANT, "out"), join, input!(mix::JOIN, "right"))
        .unwrap();
    c.connect_ports(join, output!(mix::JOIN, "out"), xy, input!(display::XY, "x"))
        .unwrap();
    if with_y {
        c.connect_ports(d, output!(math::CONSTANT, "out"), xy, input!(display::XY, "y"))
            .unwrap();
    }
    let (x, y) = (
        c.output(xy, output!(display::XY, "x")).unwrap(),
        c.output(xy, output!(display::XY, "y")).unwrap(),
    );
    let input = c.input(xy, input!(display::XY, "y")).unwrap();
    c.add_probe_pair(x, y, Some(input)).unwrap();
    c.commit().unwrap();
    play(&mut parts, 770, |_| {});
    parts
        .telemetry
        .pairs()
        .last()
        .expect("pairs arrive")
        .pairs()
        .last()
        .unwrap()
}

/// A stereo `x` reads as its mean when `y` has a cable.
#[test]
fn a_stereo_x_with_a_cable_in_y_reads_its_mean() {
    assert_eq!(stereo_x(true), [0.5, -0.5]);
}

/// A stereo `x` alone draws its left side across and its right side up.
#[test]
fn a_stereo_x_alone_draws_left_against_right() {
    assert_eq!(stereo_x(false), [0.25, 0.75]);
}

/// Removing the module removes its pair, and removing a pair stops it.
#[test]
fn a_pair_goes_with_its_module() {
    let (mut parts, x, y) = two_oscillators(EngineConfig::with_sample_rate(SAMPLE_RATE));
    let pair = parts.controller.add_probe_pair(x, y, None).unwrap();
    assert!(parts.controller.has_probe_pair(pair));
    parts.controller.remove_probe(pair).unwrap();
    assert!(!parts.controller.has_probe_pair(pair));
    let pair = parts.controller.add_probe_pair(x, y, None).unwrap();
    parts.controller.remove_module(y.module).unwrap();
    assert!(!parts.controller.has_probe_pair(pair));
}

/// The controller refuses an input that does not exist, or one on another
/// module, because either would read as having no cable and silently change
/// what the pair draws.
#[test]
fn a_pair_refuses_a_wrong_input() {
    let (mut parts, x, y) = two_oscillators(EngineConfig::with_sample_rate(SAMPLE_RATE));
    let c = &mut parts.controller;
    let missing = kudelma_core::InputRef {
        module: y.module,
        port: 99,
    };
    assert!(matches!(
        c.add_probe_pair(x, y, Some(missing)),
        Err(KudelmaError::NoSuchPort { .. })
    ));
    let elsewhere = c.input(x.module, input!(osc::OSCILLATOR, "phase")).unwrap();
    assert!(matches!(
        c.add_probe_pair(x, y, Some(elsewhere)),
        Err(KudelmaError::NoSuchPort { .. })
    ));
    let own = c.input(y.module, input!(osc::OSCILLATOR, "phase")).unwrap();
    assert!(c.add_probe_pair(x, y, Some(own)).is_ok());
    assert_eq!(c.probes().count(), 0, "a pair is not a port probe");
}

/// Plays the Chaotic Source's default for `frames` frames in blocks of 77,
/// with a scope probe on Out and, if `state`, a state probe. Gives Out's
/// samples and the state points.
fn chaotic_source(state: bool, frames: usize) -> (Vec<f32>, Vec<[f32; 2]>) {
    let mut parts = kudelma_core::create_engine(
        kudelma_modules::registry(),
        EngineConfig {
            scope_capacity: 16_384,
            ..EngineConfig::with_sample_rate(SAMPLE_RATE)
        },
    );
    let c = &mut parts.controller;
    let source = c.add_module(&kudelma_modules::chaos::CHAOTIC_SOURCE).unwrap();
    let out = c
        .output(source, output!(kudelma_modules::chaos::CHAOTIC_SOURCE, "out"))
        .unwrap();
    c.add_probe(out, ProbeKind::Scope).unwrap();
    if state {
        c.add_state_probe(source).unwrap();
    }
    c.commit().unwrap();
    let (mut samples, mut points) = (Vec::new(), Vec::new());
    play(&mut parts, frames, |telemetry| {
        for chunk in telemetry.scope() {
            samples.extend_from_slice(chunk.samples());
        }
        for chunk in telemetry.pairs() {
            assert!(matches!(chunk.kind, kudelma_core::PairKind::State { .. }));
            points.extend(chunk.pairs());
        }
    });
    (samples, points)
}

/// The Chaotic Source's scope reads the system, not its shaped outputs: at
/// the default the logistic map is in its cycle of 2, so the state is two
/// points, where the band-limited, DC-blocked outputs would draw a line
/// (oscillators.md, Chaotic source). Reading it changes no bit of the sound.
#[test]
fn the_chaotic_source_scope_reads_its_state() {
    let (plain, none) = chaotic_source(false, 9_625);
    assert!(none.is_empty());
    let (probed, points) = chaotic_source(true, 9_625);
    assert_eq!(probed, plain, "a state probe changes no bit");
    // About two steps a cycle of middle C over 0.2 s.
    assert!((100..=110).contains(&points.len()), "{}", points.len());
    // Two dots: the map still settles by about 1e-7 a step, far under a
    // pixel, so the points fall in two clusters.
    let (a, b) = (points[30], points[31]);
    assert!((a[0] - b[0]).abs() > 0.5, "the two values of the cycle");
    let near = |p: [f32; 2], q: [f32; 2]| (p[0] - q[0]).abs() < 1e-4 && (p[1] - q[1]).abs() < 1e-4;
    assert!(points[30..].iter().all(|&p| near(p, a) || near(p, b)));
    // The return map: each point's y is the other's x.
    assert!((a[1] - b[0]).abs() < 1e-4);
}
