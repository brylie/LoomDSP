//! The Multi-Lane Sequencer's face through the whole app: its panel beside
//! the outputs (panels.md, Beside the ports), the line-up readout, and its dimmed cells
//! (p2-modules.md, Multi-lane sequencer, Panel).

use super::*;
use kudelma_canvas::{Hit, PORT_HIT_RADIUS, PortRef};
use kudelma_core::{data_index, param};
use kudelma_modules::seq;

/// A patch of a sequencer and the transport, the sequencer centred at 100%
/// zoom, its rows at the lengths `lengths`, its steps one shared count of
/// 16 to a bar.
fn sequencer(lengths: [f32; 4]) -> (Ui, ModuleId) {
    let text = r#"Patch(version: 1, modules: [
        PatchModule(id: 1, kind: "core.seq.lanes@1"),
        PatchModule(id: 2, kind: "core.clock.transport@1"),
    ])"#;
    let mut ui = Ui::with_app(crate::tests::app_with_text(text));
    let id = ModuleId(1);
    let c = &mut ui.app_mut().session.controller;
    let rows = [
        param!(seq::LANES, "steps1"),
        param!(seq::LANES, "steps2"),
        param!(seq::LANES, "steps3"),
        param!(seq::LANES, "steps4"),
    ];
    for (row, length) in rows.into_iter().zip(lengths) {
        c.set_param(id, row.index(), length).unwrap();
    }
    c.set_param(id, param!(seq::LANES, "division").index(), 16.0).unwrap();
    ui.app_mut().commit();
    ui.centre_on(id.0);
    ui.zoom_canvas(1.0);
    (ui, id)
}

/// On the real tile, no widget meets the output column, and a press on an
/// output row finds the port. A press on the grid is in
/// `a_short_rows_dimmed_cells_edit_and_come_back`.
#[test]
fn the_face_stands_beside_the_outputs() {
    let (ui, id) = sequencer([16.0; 4]);
    let scene = &ui.app().session.scene;
    let tile = scene.module(id.0).expect("the tile");
    assert!(tile.panel.beside_ports);
    let column = tile.position.x + tile.width() - tile.output_column();
    for index in 0..tile.panel.widgets.len() {
        let bounds = tile.widget_bounds(index).expect("every widget is placed");
        assert!(
            bounds.x + bounds.width <= column,
            "widget {index} meets the output column"
        );
    }
    for output in [0, 5, 11] {
        assert_eq!(
            scene.hit(tile.output_position(output), PORT_HIT_RADIUS),
            Hit::Port(PortRef {
                module: id.0,
                output: true,
                index: output
            })
        );
    }
    // The outputs are grouped by row.
    let labels: Vec<_> = tile.outputs[..4].iter().map(|port| port.label.as_str()).collect();
    assert_eq!(labels, ["Row 1 gate", "Row 1 value", "Row 1 accent", "Row 2 gate"]);
}

/// Each row's Steps and Rate boxes stand level with its cells, under one
/// heading per column, and each keeps its own name (panels.md, Level with
/// a grid's rows).
#[test]
fn each_rows_length_and_rate_stand_level_with_its_cells() {
    let (mut ui, id) = sequencer([16.0; 4]);
    let tile = ui.app().session.scene.module(id.0).expect("the tile");
    let index = |name: &str| {
        seq::LANES
            .panel
            .widgets
            .iter()
            .position(|w| w.binds(name))
            .expect("the control")
    };
    let grid = seq::LANES
        .panel
        .widgets
        .iter()
        .position(|w| w.data_slot() == Some("pattern"))
        .expect("the grid");
    let rect = tile.widget_bounds(grid).expect("the grid is placed");
    let kudelma_canvas::WidgetViewKind::Grid(view) = &tile.panel.widgets[grid].kind else {
        panic!("the grid");
    };
    let place = kudelma_canvas::GridPlace::new(kudelma_ui_core::Point::new(rect.x, rect.y), 0);
    for (lane, (steps, rate)) in [
        ("steps1", "rate1"),
        ("steps2", "rate2"),
        ("steps3", "rate3"),
        ("steps4", "rate4"),
    ]
    .into_iter()
    .enumerate()
    {
        let cell = view.cell_rect(place, lane, 0).center().y;
        for name in [steps, rate] {
            let bounds = tile.widget_bounds(index(name)).expect("placed");
            // The box is alone in its cell, so it stands at its middle.
            let box_centre = bounds.center_y();
            assert!(
                (box_centre - cell).abs() <= 2.0,
                "{name}: box at {box_centre}, cells at {cell}"
            );
        }
    }
    let headings: Vec<_> = tile.panel.labels.iter().map(|label| label.text.as_str()).collect();
    assert_eq!(headings, ["Steps", "Rate"]);
    let tree = ui.a11y_tree();
    for name in ["Steps 1", "Steps 2", "Rate 1", "Rate 4"] {
        let _ = tree.node(name);
    }
}

/// On the sequencer's own grid, a row ends at its length: nothing is drawn
/// past it, a press there flips nothing and names no cell, and the tile
/// keeps its width. The steps past it keep their data, and come back
/// unchanged when the row lengthens (panel-widgets.md, Step grid, Cells).
#[test]
fn a_short_row_ends_at_its_length_and_keeps_its_steps() {
    let (mut ui, id) = sequencer([16.0, 16.0, 16.0, 16.0]);
    let grid = seq::LANES
        .panel
        .widgets
        .iter()
        .position(|w| w.data_slot() == Some("pattern"))
        .expect("the grid");
    let shown = |ui: &Ui| {
        ui.app()
            .session
            .data_widgets
            .views()
            .grid(id.0, grid)
            .cloned()
            .expect("the grid")
    };
    let width = |ui: &Ui| ui.app().session.scene.module(id.0).expect("the tile").bounds().width;
    let (full, wide) = (shown(&ui).lanes[1].clone(), width(&ui));
    let steps2 = param!(seq::LANES, "steps2").index();
    ui.set_value(id.0, steps2, 5.0);
    let data = shown(&ui);
    assert_eq!(data.drawn(1), 5);
    assert_eq!(data.drawn(0), 16, "the other rows keep their length");
    assert_eq!(width(&ui), wide, "the tile keeps its width");
    // A press where row 2's step 7 was lands on no cell.
    let at = {
        let tile = ui.app().session.scene.module(id.0).expect("the tile");
        let rect = tile.widget_bounds(grid).expect("the grid is placed");
        let kudelma_canvas::WidgetViewKind::Grid(view) = &tile.panel.widgets[grid].kind else {
            panic!("the grid");
        };
        let place = kudelma_canvas::GridPlace::new(kudelma_ui_core::Point::new(rect.x, rect.y), 0);
        view.cell_rect(place, 1, 6).center()
    };
    let at = ui.canvas().to_window(at);
    ui.move_to(at);
    ui.press();
    ui.release();
    let cell = crate::a11y::tree::tile_id(id.0)
        .with("grid")
        .with("pattern")
        .with("lane")
        .with(1u64);
    let snapshot = ui.app().ui_snapshot();
    let ids = ui.app().a11y_widget_ids(&snapshot);
    assert!(ids.find_piece(&cell.clone().with(4u64)).is_some());
    assert!(ids.find_piece(&cell.with(5u64)).is_none(), "no step past the length");
    // At its full length again, every step is as it was.
    ui.set_value(id.0, steps2, 16.0);
    assert_eq!(shown(&ui).lanes[1], full, "the steps come back unchanged");
}

/// The pattern with its attributes (accent, chance, repeat) saves and
/// reloads unchanged, and a cell edit is one undo step (p2-modules.md,
/// Multi-lane sequencer; module-data.md).
#[test]
fn the_pattern_saves_reloads_and_undoes_one_edit_at_a_time() {
    let mut ui = Ui::open("polymeter.ron");
    let id = ModuleId(2);
    let slot = data_index!(seq::LANES, "pattern");
    let pattern = |app: &crate::App| format!("{:?}", app.session.controller.graph().node(id).unwrap().data(slot));
    let before = pattern(ui.app());
    assert!(
        before.contains("accent") || before.contains("chance"),
        "the example has attributes"
    );
    let text = ui.app().current_patch().to_ron().expect("the patch saves");
    let reloaded = crate::tests::app_with_text(&text);
    assert_eq!(pattern(&reloaded), before, "it reloads unchanged");
    // A press on row 1's step 2 turns its gate on; one Undo takes it back.
    ui.centre_on(id.0);
    ui.zoom_canvas(1.0);
    let grid = seq::LANES
        .panel
        .widgets
        .iter()
        .position(|w| w.data_slot() == Some("pattern"))
        .expect("the grid");
    let at = {
        let tile = ui.app().session.scene.module(id.0).expect("the tile");
        let rect = tile.widget_bounds(grid).expect("the grid is placed");
        let kudelma_canvas::WidgetViewKind::Grid(view) = &tile.panel.widgets[grid].kind else {
            panic!("the grid");
        };
        let place = kudelma_canvas::GridPlace::new(kudelma_ui_core::Point::new(rect.x, rect.y), 0);
        view.cell_rect(place, 0, 1).center()
    };
    let at = ui.canvas().to_window(at);
    ui.move_to(at);
    ui.press();
    ui.release();
    assert_ne!(pattern(ui.app()), before, "the press edits the pattern");
    let _ = ui.app_mut().send(Message::Undo);
    assert_eq!(pattern(ui.app()), before, "one Undo takes the edit back");
}

/// Each output band's gate, value, and accent symbols have full names in
/// the accessibility tree, "Row 3 gate", never a bare symbol or number
/// (p2-modules.md, Multi-lane sequencer, Outputs).
#[test]
fn the_bands_symbols_have_full_names_in_the_tree() {
    let mut app = crate::tests::app();
    app.session.controller.add_module(&kudelma_modules::seq::LANES).unwrap();
    app.commit();
    let mut ui = crate::ui_test::Ui::with_app(app);
    let names = ui.a11y_tree().names();
    for row in 1..=4 {
        for part in ["gate", "value", "accent"] {
            let name = format!("Row {row} {part}");
            assert!(names.iter().any(|n| n.starts_with(&name)), "{name} in {names:?}");
        }
    }
}
