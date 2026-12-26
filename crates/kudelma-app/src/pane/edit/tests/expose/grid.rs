//! Expose by drag on a crossing grid (sub-patches.md, Exposing a whole
//! crossing grid).

use super::*;

/// The Matrix tile added to [`patch`]: its panel is one crossing grid.
const MATRIX: u32 = 8;

/// [`patch`] with a Matrix, whose panel is one crossing grid.
fn with_matrix() -> String {
    patch(false).replacen(
        r#"PatchModule(id: 4, "#,
        r#"PatchModule(id: 8, kind: "core.route.matrix@1", position: Some((-500.0, 400.0))),
        PatchModule(id: 4, "#,
        1,
    )
}

/// A crossing grid dragged with the shortcut key onto the pane exposes the
/// whole grid, one widget, in one step, and never one crossing alone
/// (sub-patches.md, Exposing a whole crossing grid).
#[test]
fn a_crossing_grid_dragged_onto_the_pane_exposes_the_whole_grid() {
    let mut ui = open(&with_matrix());
    let snapshot = ui.app().ui_snapshot();
    let tile = (snapshot.tiles.iter())
        .find(|tile| tile.id == MATRIX)
        .expect("the Matrix tile");
    let grid = (tile.widgets.iter())
        .find(|widget| widget.kind == "crossing_grid")
        .expect("the crossing grid");
    // The empty corner over the row headings, where no cell takes the press.
    let bounds = grid.bounds.expect("its bounds");
    let from = on_canvas(&mut ui, Point::new(bounds.x + 10.0, bounds.y + 10.0));
    assert!(ui.canvas().bounds.contains(from), "the grid is on the canvas");
    let steps_before = steps(&ui);
    let to = in_pane(&mut ui, (1.0, 1.0));
    key_drag(&mut ui, from, to);
    assert_eq!(on_panel(&ui, "In 1 to out 1"), None, "no crossing alone");
    assert!(on_panel(&ui, "Crossings").is_some(), "the grid's one widget");
    assert_eq!(steps(&ui), steps_before + 1);
    let front = ui
        .app()
        .session
        .hierarchy
        .surface_items(&kudelma_patch::ModulePath::root());
    assert_eq!(front.iter().filter(|e| e.grid.is_some()).count(), 32, "every part");
    assert!(
        status(&ui).starts_with("Crossings added to the panel"),
        "{}",
        status(&ui)
    );
}

/// A sub-patch whose surface exposes a Matrix's whole grid as Routing.
const ON_SURFACE: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Grid"),
    subpatches: {
        "voice": SubPatch(
            metadata: Metadata(name: "Voice"),
            modules: [
                PatchModule(id: 3, kind: "core.route.matrix@1", position: Some((0.0, 0.0))),
                PatchModule(id: 4, kind: "core.filter.multimode@2", position: Some((0.0, 400.0))),
            ],
            exposed: [
                Exposed(name: "Routing", module: 3, control: "crossings"),
                Exposed(name: "Cutoff", module: 4, param: "cutoff"),
            ],
        ),
    },
    modules: [
        PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("voice"), position: Some((0.0, 0.0))),
        PatchModule(id: 2, kind: "core.clock.transport@1", position: Some((0.0, 600.0))),
    ],
)"#;

/// The grid a sub-patch tile draws, dragged with the shortcut key onto the
/// front panel, exposes the whole grid again there, in one step: the file
/// has one grid entry at each level. The same drag from the knob beside it
/// exposes the knob.
#[test]
fn a_surface_grid_dragged_onto_the_pane_exposes_the_whole_grid_again() {
    let mut ui = open(ON_SURFACE);
    let snapshot = ui.app().ui_snapshot();
    let tile = snapshot.tiles.iter().find(|tile| tile.id == 1).expect("the Voice tile");
    let grid = (tile.widgets.iter())
        .find(|widget| widget.kind == "crossing_grid")
        .expect("the grid on the surface");
    let bounds = grid.bounds.expect("its bounds");
    let from = on_canvas(&mut ui, Point::new(bounds.x + 10.0, bounds.y + 10.0));
    let steps_before = steps(&ui);
    let to = in_pane(&mut ui, (1.0, 1.0));
    key_drag(&mut ui, from, to);
    assert_eq!(steps(&ui), steps_before + 1, "the grid is exposed");
    let front = ui
        .app()
        .session
        .hierarchy
        .surface_items(&kudelma_patch::ModulePath::root());
    assert_eq!(front.len(), 32, "every part");
    let saved = ui.app().current_patch().to_ron().expect("the patch saves");
    assert_eq!(saved.matches(r#"control: "crossings""#).count(), 1, "{saved}");
    assert_eq!(saved.matches(r#"control: "Routing""#).count(), 1, "{saved}");
    let snapshot = ui.app().ui_snapshot();
    let tile = snapshot.tiles.iter().find(|tile| tile.id == 1).expect("the Voice tile");
    let knob = (tile.widgets.iter())
        .find(|widget| widget.label == "Cutoff")
        .expect("the knob on the surface");
    let bounds = knob.bounds.expect("its bounds");
    let from = on_canvas(
        &mut ui,
        Point::new(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0),
    );
    let to = in_pane(&mut ui, (1.0, 1.0));
    key_drag(&mut ui, from, to);
    assert_eq!(steps(&ui), steps_before + 2, "the knob is exposed");
    let front = ui
        .app()
        .session
        .hierarchy
        .surface_items(&kudelma_patch::ModulePath::root());
    assert_eq!(front.len(), 33, "{front:?}");
}

/// On a front panel in Edit, the grid is one item, a crossing grid. Delete
/// takes the whole grid off, every part, in one step of Undo, and Undo puts
/// it back (panels.md, A crossing grid on a designed panel).
#[test]
fn delete_takes_the_whole_grid_off_in_one_step() {
    let mut ui = open(&crate::surface::grid_tests::front_grid());
    turn_on(&mut ui);
    assert_eq!(said(&ui), ["Routing, crossing grid"]);
    pick(&mut ui, "Routing, crossing grid");
    let before = steps(&ui);
    tap(&mut ui, Key::Delete, Modifiers::NONE);
    assert_eq!(status(&ui), "Removed from the panel: 1 control.");
    assert_eq!(steps(&ui), before + 1);
    let front = |ui: &Ui| {
        ui.app()
            .session
            .hierarchy
            .surface_items(&kudelma_patch::ModulePath::root())
            .len()
    };
    assert_eq!(front(&ui), 0, "every part went");
    ui.send(crate::Message::Undo);
    assert_eq!(front(&ui), 32, "Undo puts the grid back");
}

/// On a front panel in Edit, renaming the grid's widget renames the whole
/// grid, every part, in one step, and the widget stays selected under its
/// new name.
#[test]
fn renaming_the_grids_widget_renames_the_whole_grid() {
    let mut ui = open(&crate::surface::grid_tests::front_grid());
    turn_on(&mut ui);
    pick(&mut ui, "Routing, crossing grid");
    let before = steps(&ui);
    ui.app_mut().rename_widget("Routing", "Mix").expect("a free name");
    let _ = ui.redraw();
    assert_eq!(status(&ui), "Routing is now called Mix.");
    assert_eq!(steps(&ui), before + 1);
    let front = ui
        .app()
        .session
        .hierarchy
        .surface_items(&kudelma_patch::ModulePath::root());
    assert_eq!(front.len(), 32);
    assert!(front.iter().all(|e| e.name.starts_with("Mix ")), "{front:?}");
    assert_eq!(said(&ui), ["Mix, crossing grid"]);
}
