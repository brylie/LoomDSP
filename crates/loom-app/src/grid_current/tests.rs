//! Tests for the step grids' current cells: kept per grid, with a
//! generation that moves on every move.

use super::*;

/// A grid has no current cell until one moves there; each grid keeps its
/// own, and every move, back to the same cell too, moves the generation.
#[test]
fn each_grid_keeps_its_cell_and_every_move_counts() {
    let mut cells = GridCells::default();
    assert_eq!(cells.get(1, 1), None);
    cells.moved(1, 1, 0, 3);
    let first = cells.get(1, 1).expect("a cell");
    assert_eq!((first.lane, first.step), (0, 3));
    cells.moved(1, 2, 1, 0);
    assert_eq!(cells.get(1, 1), Some(first), "another grid's move leaves it");
    cells.moved(1, 1, 0, 3);
    let again = cells.get(1, 1).unwrap();
    assert_eq!((again.lane, again.step), (0, 3));
    assert!(again.generation > first.generation, "a move to the same cell is a move");
}

/// The UI ID of cell `step` of lane `lane` of `test.sequence`'s pattern
/// grid, on module 1.
fn cell(lane: u64, step: u64) -> loom_ui_core::UiId {
    crate::a11y::tree::tile_id(1)
        .with("grid")
        .with("pattern")
        .with("lane")
        .with(lane)
        .with(step)
}

/// A window on one `test.sequence`, module 1, at 100% zoom with its tile
/// in view, and the widget index of its pattern grid.
fn sequence() -> (crate::ui_test::Ui, usize) {
    let text = r#"Patch(version: 1, modules: [PatchModule(id: 1, kind: "test.sequence@1")])"#;
    let mut ui = crate::ui_test::Ui::with_app(crate::tests::app_with_text(text));
    ui.centre_on(1);
    ui.zoom_canvas(1.0);
    let _ = ui.redraw();
    let widgets = loom_modules::test_modules::SEQUENCE.panel.widgets;
    let grid = widgets.iter().position(|w| w.data_slot() == Some("pattern")).unwrap();
    (ui, grid)
}

/// A screen reader's Focus on a cell and a key that moves the keys each
/// move the grid's current cell, and a press on a chord cell, which edits
/// nothing, makes it current too (panel-widgets.md, Step grid, The current
/// cell).
#[test]
fn a_focus_a_key_and_a_press_move_the_current_cell() {
    use loom_ui_core::{Key, Modifiers};
    let (mut ui, grid) = sequence();
    let current = |ui: &crate::ui_test::Ui| ui.app().session.grid_cell(1, grid);
    assert_eq!(current(&ui), None, "no cell is current yet");
    ui.a11y_action(&cell(1, 2), accesskit::Action::Focus);
    let _ = ui.redraw();
    let focused = current(&ui).expect("the focused cell");
    assert_eq!((focused.lane, focused.step), (1, 2));
    ui.tap(Key::Right, Modifiers::NONE);
    let _ = ui.redraw();
    let moved = current(&ui).expect("the next cell");
    assert_eq!((moved.lane, moved.step), (1, 3));
    assert!(moved.generation > focused.generation);
    // A press on lane 3, the chords, at step 5.
    let at = {
        let tile = ui.app().session.scene.module(1).expect("the tile");
        let rect = tile.widget_bounds(grid).expect("the grid");
        let loom_canvas::WidgetViewKind::Grid(view) = &tile.panel.widgets[grid].kind else {
            panic!("the pattern's grid");
        };
        view.cell_rect(loom_canvas::GridPlace::new(rect.position(), 0), 3, 5)
            .center()
    };
    let at = ui.canvas().to_window(at);
    let _ = ui.move_to(at);
    let _ = ui.press();
    let _ = ui.release();
    let pressed = current(&ui).expect("the pressed cell");
    assert_eq!((pressed.lane, pressed.step), (3, 5));
    assert!(pressed.generation > moved.generation);
    ui.send(crate::Message::File(crate::FileAction::New));
    assert_eq!(current(&ui), None, "New forgets it");
}
