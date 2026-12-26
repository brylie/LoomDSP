//! The words of a face that counts, while modulation raises its count over
//! the set one: the pulse, the step, or the turn stands alone, with no "of 4"
//! that is not true (module-faces.md, Counting steps).

use super::*;
use kudelma_core::ParamKey;
use kudelma_modules::{logic, math, phase};

/// The lines a module's face says while a modulation holds `count` a share
/// of `depth` of its range over its set value, with a wave at 20 Hz in its
/// input `driven` from the LFO, through the engine.
fn lines(
    module: &'static ModuleDescriptor,
    driven: kudelma_core::InputKey,
    set: &[(ParamKey, f32)],
    (count, depth): (ParamKey, f32),
) -> Vec<String> {
    let mut app = crate::tests::app();
    let c = &mut app.session.controller;
    let id = c.add_module(module).unwrap();
    for &(key, value) in set {
        c.set(id, key, value).unwrap();
    }
    let lfo = c.add_module(&lfo::LFO).unwrap();
    c.set(lfo, param!(lfo::LFO, "rate"), 20.0).unwrap();
    let wave = if [phase::SCALE.id, phase::SPLIT.id].contains(&module.id) {
        output!(lfo::LFO, "phase")
    } else {
        output!(lfo::LFO, "out")
    };
    c.connect_ports(lfo, wave, id, driven).unwrap();
    // 0 dB is a level of 1, so the depth is the whole move.
    let one = c.add_module(&math::CONSTANT).unwrap();
    c.set(one, param!(math::CONSTANT, "value"), 1.0).unwrap();
    c.assign(one, output!(math::CONSTANT, "out"), id, count, depth).unwrap();
    app.commit();
    let widget = module.face().unwrap().0;
    let visible = kudelma_canvas::CanvasEvent::VisibleDisplays(vec![id.0]);
    let _ = app.send(crate::Message::Canvas(visible));
    (0..80)
        .map(|_| {
            app.process(1_200);
            // What the watchers send while the engine plays: the display
            // values, and the levels of the outputs a face probes.
            let lights = app.watched_lights().expect("the face reads a display").read();
            let _ = app.send(crate::Message::Lights(lights));
            let levels = app.session.engine.monitor.read();
            let _ = app.send(crate::Message::Meters(levels));
            app.face_line(id.0, widget).expect("a face line")
        })
        .collect()
}

/// True when any of `lines` has `words` in it.
fn says(lines: &[String], words: &str) -> bool {
    lines.iter().any(|line| line.contains(words))
}

/// Clock Divide set to 4 and modulated to 8 says "Pulse 3 of 4." and then
/// "Pulse 7." alone.
#[test]
fn a_pulse_past_the_set_division_stands_alone() {
    let division = param!(logic::DIVIDE, "division");
    let spec = &logic::DIVIDE.params[division.index()];
    let said = lines(
        &logic::DIVIDE,
        input!(logic::DIVIDE, "clock"),
        &[(division, 4.0)],
        (division, 4.0 / (spec.max - spec.min)),
    );
    assert!(says(&said, "Pulse 3 of 4."), "{said:?}");
    assert!(says(&said, "Pulse 7."), "{said:?}");
    assert!(!says(&said, "Pulse 7 of"), "{said:?}");
}

/// Counter set to 4 and modulated to 8 says "Step 7." alone.
#[test]
fn a_step_past_the_set_steps_stands_alone() {
    let steps = param!(logic::COUNTER, "steps");
    let spec = &logic::COUNTER.params[steps.index()];
    let said = lines(
        &logic::COUNTER,
        input!(logic::COUNTER, "trigger"),
        &[(steps, 4.0)],
        (steps, 4.0 / (spec.max - spec.min)),
    );
    assert!(says(&said, "Step 7."), "{said:?}");
    assert!(!says(&said, "Step 7 of"), "{said:?}");
}

/// Phase Ratio set to 3 over 2 and modulated to 3 over 5 says "turn 2 of 2"
/// and then "turn 4" alone.
#[test]
fn a_turn_past_the_set_ratio_stands_alone() {
    let divide = param!(phase::SCALE, "divide");
    let spec = &phase::SCALE.params[divide.index()];
    let said = lines(
        &phase::SCALE,
        input!(phase::SCALE, "phase"),
        &[(param!(phase::SCALE, "multiply"), 3.0), (divide, 2.0)],
        (divide, 3.0 / (spec.max - spec.min)),
    );
    assert!(says(&said, "turn 2 of 2."), "{said:?}");
    assert!(says(&said, "turn 4."), "{said:?}");
    assert!(!says(&said, "turn 4 of"), "{said:?}");
}

/// Phase Split set to 4 parts and modulated to 8 says the part that plays,
/// up to the eighth, and of how many, and still says its 4 set parts.
#[test]
fn a_part_past_the_set_parts_is_the_one_that_plays() {
    let parts = param!(phase::SPLIT, "parts");
    let spec = &phase::SPLIT.params[parts.index()];
    let said = lines(
        &phase::SPLIT,
        input!(phase::SPLIT, "phase"),
        &[(parts, 4.0)],
        (parts, 4.0 / (spec.max - spec.min)),
    );
    assert!(says(&said, "4 parts."), "{said:?}");
    assert!(says(&said, "part 8 of 8 plays."), "{said:?}");
}
