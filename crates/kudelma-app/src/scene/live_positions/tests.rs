//! Tests for the live positions held between 250 ms boundaries.

use super::*;
use crate::motion::STEP;
use kudelma_core::{EngineConfig, EngineParts, output, param};
use kudelma_modules::osc::NOISE;
use kudelma_modules::{filter, math};

/// An engine with a Constant on a Multimode Filter's resonance, run once, with the
/// Constant, the Multimode Filter, and the parameter.
fn modulated() -> (EngineParts, ModuleId, ModuleId, usize) {
    let mut parts = kudelma_core::create_engine(kudelma_modules::registry(), EngineConfig::default());
    let c = &mut parts.controller;
    let source = c.add_module(&math::CONSTANT).unwrap();
    let svf = c.add_module(&filter::SVF).unwrap();
    c.assign(
        source,
        output!(math::CONSTANT, "out"),
        svf,
        param!(filter::SVF, "resonance"),
        0.5,
    )
    .unwrap();
    let param = param!(filter::SVF, "resonance").index();
    c.commit().unwrap();
    run(&mut parts);
    (parts, source, svf, param)
}

/// Plays a tenth of a second, so a changed Constant has arrived.
fn run(parts: &mut EngineParts) {
    let (mut left, mut right) = ([0.0; 480], [0.0; 480]);
    for _ in 0..10 {
        parts.engine.process(&mut left, &mut right);
    }
}

/// Sets the Constant, plays, and gives the position the engine then has.
fn moved_to(parts: &mut EngineParts, source: ModuleId, svf: ModuleId, param: usize, value: f32) -> f32 {
    parts
        .controller
        .set(source, param!(math::CONSTANT, "value"), value)
        .unwrap();
    run(parts);
    parts.controller.modulated(svf, param).unwrap()
}

/// In full motion every read is the engine's, and nothing is kept.
#[test]
fn full_motion_reads_the_engine() {
    let (mut parts, source, svf, param) = modulated();
    let mut held = HeldPositions::default();
    let now = Instant::now();
    for value in [0.2, 0.6] {
        let position = moved_to(&mut parts, source, svf, param, value);
        let mut live = held.source(&parts.controller, false, 1, now);
        assert_eq!(live.position(&parts.controller, svf, param), Some(position));
    }
    assert!(held.positions.is_empty());
}

/// A parameter with choices is held to the boundary in full motion too, so
/// a mark that jumps between them never flickers; one without is not
/// (module-faces.md, A live choice).
#[test]
fn full_motion_holds_a_choice() {
    let (mut parts, source, svf, resonance) = modulated();
    let c = &mut parts.controller;
    let noise = c.add_module(&NOISE).unwrap();
    let colour = param!(NOISE, "colour");
    c.assign(source, output!(math::CONSTANT, "out"), noise, colour, 0.5)
        .unwrap();
    c.commit().unwrap();
    let mut held = HeldPositions::default();
    let now = Instant::now();
    let read = |held: &mut HeldPositions, parts: &EngineParts, (module, param), at: Instant| {
        held.source(&parts.controller, false, 1, at)
            .position(&parts.controller, module, param)
    };
    let choice = (noise, colour.index());
    let first = moved_to(&mut parts, source, noise, choice.1, 0.2);
    assert_eq!(read(&mut held, &parts, choice, now), Some(first));
    let second = moved_to(&mut parts, source, noise, choice.1, 0.6);
    assert_ne!(first, second);
    let just_before = now + STEP - std::time::Duration::from_millis(1);
    assert_eq!(read(&mut held, &parts, choice, just_before), Some(first));
    let sliding = parts.controller.modulated(svf, resonance);
    assert_eq!(read(&mut held, &parts, (svf, resonance), just_before), sliding);
    assert_eq!(read(&mut held, &parts, choice, now + STEP), Some(second));
}

/// With reduced motion a position stays until the next boundary, and then
/// is the engine's again.
#[test]
fn reduced_motion_holds_a_position_to_the_boundary() {
    let (mut parts, source, svf, param) = modulated();
    let mut held = HeldPositions::default();
    let now = Instant::now();
    let read = |held: &mut HeldPositions, parts: &EngineParts, at: Instant| {
        held.source(&parts.controller, true, 1, at)
            .position(&parts.controller, svf, param)
    };
    let first = moved_to(&mut parts, source, svf, param, 0.2);
    assert_eq!(read(&mut held, &parts, now), Some(first));
    let second = moved_to(&mut parts, source, svf, param, 0.6);
    assert_ne!(first, second);
    let just_before = now + STEP - std::time::Duration::from_millis(1);
    assert_eq!(read(&mut held, &parts, just_before), Some(first));
    assert_eq!(read(&mut held, &parts, now + STEP), Some(second));
}

/// A position never taken is read once, and held from then.
#[test]
fn a_missing_position_is_read_once() {
    let (mut parts, source, svf, param) = modulated();
    let mut held = HeldPositions::default();
    let now = Instant::now();
    let id = parts.controller.graph().assignments().next().unwrap().0;
    parts.controller.set_assignment_enabled(id, false).unwrap();
    let _ = held.source(&parts.controller, true, 1, now);
    parts.controller.set_assignment_enabled(id, true).unwrap();
    parts.controller.commit().unwrap();
    let first = moved_to(&mut parts, source, svf, param, 0.2);
    for value in [0.2, 0.6] {
        let _ = moved_to(&mut parts, source, svf, param, value);
        let mut live = held.source(&parts.controller, true, 1, now);
        assert_eq!(live.position(&parts.controller, svf, param), Some(first));
    }
}

/// A parameter whose live value the engine no longer has shows none at
/// once, not at the next boundary.
#[test]
fn a_position_the_engine_dropped_is_dropped_at_once() {
    let (mut parts, _, svf, param) = modulated();
    let mut held = HeldPositions::default();
    let now = Instant::now();
    let mut live = held.source(&parts.controller, true, 1, now);
    assert!(live.position(&parts.controller, svf, param).is_some());
    parts.controller.remove_module(svf).unwrap();
    parts.controller.commit().unwrap();
    let mut live = held.source(&parts.controller, true, 1, now);
    assert_eq!(live.position(&parts.controller, svf, param), None);
    assert!(held.positions.is_empty());
}

/// Positions read from one engine never show for another.
#[test]
fn another_engine_starts_afresh() {
    let (mut parts, source, svf, param) = modulated();
    let mut held = HeldPositions::default();
    let now = Instant::now();
    let first = moved_to(&mut parts, source, svf, param, 0.2);
    let mut live = held.source(&parts.controller, true, 1, now);
    assert_eq!(live.position(&parts.controller, svf, param), Some(first));
    let second = moved_to(&mut parts, source, svf, param, 0.6);
    let mut live = held.source(&parts.controller, true, 2, now);
    assert_eq!(live.position(&parts.controller, svf, param), Some(second));
}
