//! The clock mark of an input that follows the transport (panels.md).

use super::*;

/// panels.md, acceptance: a transport-following input shows the clock
/// mark with no cable, loses it when a cable is connected, and has it
/// back when the cable is removed. Cables are made and pulled out by
/// pointer, through the canvas.
#[test]
fn a_clock_mark_shows_only_while_the_input_follows_the_transport() {
    // The example patch with Phase Shift in the LFO's place, since its phase
    // input defaults to the bar phase, and its other ports, and the
    // filter's inputs, follow nothing.
    let path = example_copy("modulation.ron");
    let text = std::fs::read_to_string(&path).expect("the copy");
    let lfo = r#"kind: "core.mod.lfo@1", params: {"rate": 2.0, "shape": "Sine"}"#;
    let source = r#"source: (5, "out")"#;
    assert!(text.contains(lfo) && text.contains(source), "the patch changed");
    let text = text
        .replace(lfo, r#"kind: "core.phase.shift@1""#)
        .replace(source, r#"source: (5, "phase")"#);
    std::fs::write(&path, text).expect("the changed copy");
    let mut ui = Ui::with_app(app_at(path));
    let mark = |ui: &Ui| {
        let snapshot = ui.app().ui_snapshot();
        let shift = snapshot.tiles.iter().find(|t| t.id == 5).expect("Phase Shift");
        shift.inputs[0].follows_transport
    };
    let canvas_mark = |ui: &Ui| ui.app().session.scene.module(5).and_then(|m| m.clock_mark_centre(0));
    assert_eq!(mark(&ui), Some("bar_phase"));
    assert!(canvas_mark(&ui).is_some());
    let filter = ui.app().ui_snapshot();
    let filter = filter.tiles.iter().find(|t| t.id == 4).expect("the filter");
    assert!(filter.inputs.iter().all(|p| p.follows_transport.is_none()));

    let from = ui.output(3, "out");
    let to = ui.input(5, "phase");
    ui.drag(from, to, 12);
    assert!(connected(&ui, (3, 0), (5, 0)), "the drag made a cable");
    assert_eq!(mark(&ui), None);
    assert_eq!(canvas_mark(&ui), None);

    // Pull the cable out of the input and drop it on empty canvas.
    let away = Point::new(to.x - 60.0, to.y - 80.0);
    ui.drag(to, away, 12);
    assert!(!connected(&ui, (3, 0), (5, 0)), "the cable is gone");
    assert_eq!(mark(&ui), Some("bar_phase"));
    assert!(canvas_mark(&ui).is_some());
}
