//! What a screen reader and the keys meet on a step grid in the ring
//! layout: the same lane groups, cells, and edits as on rows
//! (panel-widgets.md, Step grid, Layouts).

use crate::ui_test::Ui;
use accesskit::{Action, Role, Toggled};
use kudelma_ui_core::{Key, UiId};

/// The UI ID of `test.rings`'s grid on module 1.
fn grid() -> UiId {
    crate::a11y::tree::tile_id(1).with("grid").with("pattern")
}

/// The UI ID of cell `step` of lane `lane` on `test.rings`'s grid.
fn cell(lane: usize, step: usize) -> UiId {
    grid().with("lane").with(lane as u64).with(step as u64)
}

/// A window with a `test.rings` module, at 100% zoom.
fn rings() -> Ui {
    let text = r#"Patch(version: 1, modules: [PatchModule(id: 1, kind: "test.rings@1")])"#;
    let mut ui = Ui::with_app(crate::tests::app_with_text(text));
    ui.centre_on(1);
    ui.zoom_canvas(1.0);
    let _ = ui.redraw();
    ui
}

/// Presses and lets go of `key`.
fn tap(ui: &mut Ui, key: Key) {
    let _ = ui.key_down(key, false);
    let _ = ui.key_up(key);
}

/// A ring grid meets a screen reader as rows do: a group of lane groups,
/// named in full, each holding a switch for every step it plays, and each
/// lane's group covers its ring, so a reader's box goes round the cells it
/// holds. Snare plays 12, so it has 12 nodes and none past them, and its group
/// tells a reader its length: a set of 12, "of 12" in its description.
#[test]
fn a_ring_is_a_group_of_lanes_and_cells() {
    let mut ui = rings();
    let tree = ui.a11y_tree();
    let grid_node = tree.node_by_id(&grid());
    assert_eq!(grid_node.role(), Role::Group);
    let lanes: Vec<_> = grid_node.children().iter().map(|lane| lane.name()).collect();
    assert_eq!(lanes, [Some("Kick"), Some("Snare"), Some("Hat"), Some("Larger view")]);
    for (lane, steps) in [(0, 16), (1, 12), (2, 16)] {
        let group = tree.node_by_id(&grid().with("lane").with(lane as u64));
        assert_eq!(group.children().len(), steps, "lane {lane}: a node per step");
        assert_eq!(
            group.size_of_set(),
            Some(steps),
            "lane {lane}: its length is the set's size"
        );
        let said = group.description().unwrap_or_default();
        assert!(
            said.contains(&format!("of {steps}")),
            "lane {lane} says its length: {said}"
        );
        let ring = group.bounds().unwrap();
        for step in 0..steps {
            let cell = tree.node_by_id(&cell(lane, step));
            assert_eq!(cell.role(), Role::Switch);
            let bounds = cell.bounds().unwrap();
            let inside = bounds.x0 >= ring.x0 - 0.5
                && bounds.y0 >= ring.y0 - 0.5
                && bounds.x1 <= ring.x1 + 0.5
                && bounds.y1 <= ring.y1 + 0.5;
            assert!(inside, "lane {lane} step {step} inside its ring's box");
        }
    }
    let snare = tree.node_by_id(&cell(1, 11));
    assert_eq!(snare.name(), Some("Snare, step 12 of 12"));
}

/// A reader's Click and the keys flip a ring's gate as they do on rows: the
/// same cell, the same edit.
#[test]
fn a_ring_s_gates_flip_from_a_reader_and_the_keys() {
    let mut ui = rings();
    ui.a11y_action(&cell(0, 4), Action::Click);
    let _ = ui.redraw();
    assert_eq!(ui.a11y_tree().node_by_id(&cell(0, 4)).toggled(), Some(Toggled::True));
    ui.a11y_action(&cell(2, 0), Action::Focus);
    let _ = ui.redraw();
    tap(&mut ui, Key::Right);
    tap(&mut ui, Key::Space);
    let _ = ui.redraw();
    assert_eq!(ui.a11y_tree().node_by_id(&cell(2, 1)).toggled(), Some(Toggled::True));
}

/// The canvas sizes a ring grid as kudelma-core does, so the panel's room for
/// it and its picture agree.
#[test]
fn the_canvas_sizes_a_ring_as_the_registry_does() {
    let ui = rings();
    let tile = ui.app().session.scene.module(1).unwrap();
    let widget = tile
        .panel
        .widgets
        .iter()
        .find_map(|widget| match &widget.kind {
            kudelma_canvas::WidgetViewKind::Grid(view) => Some(view),
            _ => None,
        })
        .unwrap();
    assert_eq!(widget.layout, kudelma_canvas::GridLayout::Ring);
    let d = &kudelma_modules::test_modules::RINGS;
    let core = d.widget_size(&d.panel.widgets[0]);
    assert_eq!(widget.size(), core);
    for lane in 0..3 {
        let kudelma_core::WidgetKind::Grid { spec } = d.panel.widgets[0].kind else {
            unreachable!()
        };
        assert_eq!(widget.ring_inner(lane), spec.ring_inner(lane));
    }
}
