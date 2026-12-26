//! Memory's jacks are named by its mode in every view
//! (port-and-parameter-text.md, A label that follows a mode).

use crate::ui_test::Ui;
use crate::{App, Message, inspector};
use kudelma_core::{ModuleId, input, output, param};
use kudelma_modules::{logic, ui};

/// The modes in order, each with the labels of Memory's two jacks.
const MODES: [[&str; 2]; 3] = [["Set", "Reset"], ["Toggle", "Reset"], ["Data", "Clock"]];

/// A window with a Button into Memory's first jack, and their IDs.
fn button_into_memory() -> (Ui, ModuleId, ModuleId) {
    let mut ui = Ui::with_app(crate::tests::app());
    let app = ui.app_mut();
    let controller = &mut app.session.controller;
    let button = controller.add_module(&ui::BUTTON).unwrap();
    let memory = controller.add_module(&logic::MEMORY).unwrap();
    controller
        .connect_ports(button, output!(ui::BUTTON, "gate"), memory, input!(logic::MEMORY, "a"))
        .unwrap();
    assert!(app.commit());
    ui.redraw();
    (ui, button, memory)
}

/// The labels the inspector gives the module's inputs, and what each port
/// of the module connects to.
fn inspected(app: &mut App, module: ModuleId) -> (Vec<&'static str>, Vec<String>) {
    let _ = app.send(Message::Inspector(inspector::Message::SelectModule(module.0)));
    let inspector::Inspector::Module(rows) = app.ui_snapshot().inspector else {
        panic!("one module is selected");
    };
    let inputs = rows.ports.iter().filter(|p| p.direction == "Input");
    (
        inputs.map(|p| p.label).collect(),
        rows.ports.iter().map(|p| p.connects.clone()).collect(),
    )
}

/// Asserts that every view names Memory's jacks with `labels`.
fn assert_named(ui: &mut Ui, button: ModuleId, memory: ModuleId, labels: [&str; 2]) {
    let _ = ui.redraw();
    let tree = ui.a11y_tree();
    let tile = ui.app().session.scene.module(memory.0).unwrap().clone();
    for (port, (name, label)) in ["a", "b"].into_iter().zip(labels).enumerate() {
        let view = &tile.inputs[port];
        assert_eq!(view.label, label, "the tile");
        assert_eq!(view.hover.name.as_deref(), Some(name), "the saved name stays");
        let node = tree.node_by_id(&crate::a11y::tree::tile_id(memory.0).with("input").with(name));
        assert_eq!(node.name(), Some(format!("{label}, gate input").as_str()));
    }
    let app = ui.app_mut();
    assert_eq!(inspected(app, memory).0, labels, "the inspector");
    let (_, connects) = inspected(app, button);
    let to = format!("To Memory {}", labels[0]);
    assert!(
        connects.iter().any(|text| text.contains(&to)),
        "the other end of the cable: {connects:?}"
    );
}

/// Each view names the jacks by the mode, the cable stays in its jack, and
/// the tile keeps its size. One undo brings the last names back.
#[test]
fn every_view_names_the_jacks_by_the_mode() {
    let (mut ui, button, memory) = button_into_memory();
    let mode = param!(logic::MEMORY, "mode").index();
    let size = |ui: &Ui| ui.app().session.scene.module(memory.0).unwrap().bounds();
    let first = size(&ui);
    assert_named(&mut ui, button, memory, MODES[0]);
    for (choice, labels) in MODES.into_iter().enumerate().skip(1) {
        let _ = ui.app_mut().send(Message::Inspector(inspector::Message::ParamValue {
            module: memory.0,
            index: mode,
            value: choice as f32,
        }));
        let _ = ui.app_mut().send(Message::SliderReleased);
        assert_named(&mut ui, button, memory, labels);
        assert_eq!(size(&ui), first, "the tile's size");
        let cables = ui.app().session.controller.graph().cables().count();
        assert_eq!(cables, 1, "the cable stays");
    }
    let _ = ui.app_mut().send(Message::Undo);
    assert_named(&mut ui, button, memory, MODES[1]);
}

/// A modulated Mode changes what the jacks do, and not their labels, which
/// follow the stored choice.
#[test]
fn modulation_of_the_mode_leaves_the_labels() {
    let (mut ui, button, memory) = button_into_memory();
    let controller = &mut ui.app_mut().session.controller;
    controller
        .assign(
            button,
            output!(ui::BUTTON, "gate"),
            memory,
            param!(logic::MEMORY, "mode"),
            1.0,
        )
        .unwrap();
    assert!(ui.app_mut().commit());
    assert_named(&mut ui, button, memory, MODES[0]);
}

/// The module browser finds Memory by each label its jacks can have.
#[test]
fn the_browser_finds_memory_by_each_label() {
    for label in MODES.as_flattened() {
        let found = crate::browser::search(kudelma_modules::ALL, label);
        assert!(found.iter().any(|d| d.id == logic::MEMORY.id), "{label}");
    }
}
