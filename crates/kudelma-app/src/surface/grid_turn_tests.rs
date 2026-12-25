//! A turning crossing grid exposed on a surface: it reads its turn under
//! the surface's widget, draws it, and a click acts on the crossing drawn
//! where it lands (panel-widgets.md, Crossing grid, Rotation).

use super::app_tests::app_of;
use super::grid_tests::{GRID, matrix};
use crate::ui_test::Ui;
use kudelma_core::{display, param};
use kudelma_modules::route::MATRIX;
use kudelma_ui_core::Point;

/// A turning grid on a surface turns as on the Matrix's own tile: its three
/// reads are under the surface's widget, read the Matrix inside, and step
/// as a playing step does, and a turn read there draws on the surface's
/// cells (panel-widgets.md, Crossing grid, Rotation).
#[test]
fn a_grid_on_a_surface_turns_as_on_its_own_tile() {
    let mut ui = Ui::with_app(app_of(GRID));
    ui.resize(1400.0, 6000.0);
    let _ = ui.redraw();
    let inner = matrix(ui.app());
    let watched = ui.app().watched_lights().expect("lights on screen");
    let controller = &ui.app().session.controller;
    let reads = [
        display!(MATRIX, "rotation"),
        display!(MATRIX, "fading"),
        display!(MATRIX, "mix"),
    ];
    for (read, key) in reads.into_iter().enumerate() {
        let name = key.name();
        let entry = (watched.lights.iter())
            .find(|entry| entry.light == (1, 0, read))
            .unwrap_or_else(|| panic!("the {name} read"));
        let source = controller.display_source(inner, key.index());
        assert_eq!(Some(entry.source), source, "{name}");
        assert!(entry.playing, "{name} steps as a playing step does");
    }
    let lights = &mut ui.app_mut().session.lights;
    lights.insert((1, 0, 0), 2.0);
    lights.insert((1, 0, 1), 2.0);
    lights.insert((1, 0, 2), 1.0);
    ui.app_mut().fill_crossing_meters();
    let turn = (ui.app().session.values.get(1, 0))
        .and_then(|v| v.crossings.as_ref().map(|c| c.turn))
        .expect("the cells");
    assert_eq!((turn.rotation, turn.fading), (2, 2));
}

/// Turns the grid on tile `tile`'s widget 0 to `rotation`, with no fade,
/// as its reads would.
pub(super) fn turn(ui: &mut Ui, tile: u32, rotation: f32) {
    let lights = &mut ui.app_mut().session.lights;
    lights.insert((tile, 0, 0), rotation);
    lights.insert((tile, 0, 1), rotation);
    lights.insert((tile, 0, 2), 1.0);
    ui.app_mut().fill_crossing_meters();
    let _ = ui.redraw();
}

/// Where the cell at `row` and `column` of the grid on tile `tile`'s widget
/// 0 is drawn now, in the window.
pub(super) fn cell(ui: &mut Ui, tile: u32, (row, column): (usize, usize)) -> Point {
    ui.centre_on(tile);
    let scene = &ui.app().session.scene;
    let module = scene.module(tile).expect("the tile");
    let rect = module.widget_bounds(0).expect("the grid's bounds");
    let kudelma_canvas::WidgetViewKind::Crossings(view) = &module.panel.widgets[0].kind else {
        panic!("a crossing grid");
    };
    let at = view.cell(row, column);
    let rotation = (ui.app().session.values.get(tile, 0))
        .and_then(|value| value.crossings.as_ref())
        .map_or(0, |value| value.turn.rotation);
    let centre = kudelma_canvas::crossing_rect(rect, view, at, rotation, crate::canvas::canvas_style()).center();
    ui.canvas().to_window(centre)
}

/// At rotation 1 "In 1 to out 1" draws under Out 2 on the surface too, and
/// a click there mutes it on the Matrix inside: the pointer acts on the
/// crossing whose settings it shows.
#[test]
fn a_click_on_a_turned_cell_on_a_surface_mutes_the_crossing_drawn_there() {
    let mut ui = Ui::with_app(app_of(GRID));
    ui.resize(1400.0, 6000.0);
    let _ = ui.redraw();
    let unturned = cell(&mut ui, 1, (0, 1));
    turn(&mut ui, 1, 1.0);
    let at = cell(&mut ui, 1, (0, 0));
    assert_eq!(at, unturned, "In 1 to out 1 is drawn under Out 2");
    let _ = ui.move_to(at);
    let _ = ui.press();
    let _ = ui.release();
    let value = |ui: &Ui, key: kudelma_core::ParamKey| {
        let graph = ui.app().session.controller.graph();
        graph.node(matrix(ui.app())).expect("the Matrix").params[key.index()]
    };
    assert_eq!(value(&ui, param!(MATRIX, "mute_in1_to_out1")), 1.0);
    assert_eq!(value(&ui, param!(MATRIX, "mute_in1_to_out2")), 0.0);
}

/// The front panel reads a turning grid's turn as a tile's surface does:
/// under its own widget, from the Matrix.
#[test]
fn a_grid_on_the_front_panel_reads_its_turn() {
    let top = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Front grid"),
    modules: [
        PatchModule(id: 3, kind: "core.route.matrix@1", position: Some((0.0, 0.0))),
    ],
    exposed: [
        Exposed(name: "Routing", module: 3, control: "crossings"),
    ],
)"#;
    let mut ui = Ui::with_app(app_of(top));
    ui.resize(1400.0, 6000.0);
    let _ = ui.app_mut().send(crate::Message::TogglePane);
    let _ = ui.redraw();
    let front = kudelma_patch::FRONT_PANEL.0;
    let watched = ui.app().watched_lights().expect("lights on screen");
    let rotation = display!(MATRIX, "rotation").index();
    let entry = (watched.lights.iter())
        .find(|entry| entry.light == (front, 0, 0))
        .expect("the rotation read");
    let source = ui
        .app()
        .session
        .controller
        .display_source(kudelma_core::ModuleId(3), rotation);
    assert_eq!(Some(entry.source), source);
    turn(&mut ui, front, 3.0);
    let turn = (ui.app().session.values.get(front, 0))
        .and_then(|v| v.crossings.as_ref().map(|c| c.turn))
        .expect("the cells");
    assert_eq!(turn.rotation, 3);
}
