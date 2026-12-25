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

/// A crossing grid dragged with the shortcut key onto the pane exposes
/// nothing, not even the first level the grid is bound to, and the status
/// line says why and what works instead. Before this, the drag exposed In
/// 1 to out 1 alone (sub-patches.md, Exposing a whole crossing grid).
#[test]
fn a_crossing_grid_dragged_onto_the_pane_exposes_nothing() {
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
    assert_eq!(on_panel(&ui, "In 1 to out 1"), None, "no crossing is exposed");
    assert_eq!(steps(&ui), steps_before);
    assert_eq!(
        status(&ui),
        crate::inspector::exposure::GRID_NOT_YET,
        "it says why, and what works"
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
                Exposed(name: "Routing", module: 3, grid: "crossings"),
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
/// front panel, exposes nothing until exposing a whole grid outward is
/// built: no part goes alone, and the file keeps its one grid entry. The
/// same drag from the knob beside it exposes the knob, so the drag lands.
#[test]
fn a_surface_grid_dragged_onto_the_pane_exposes_no_part() {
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
    assert_eq!(steps(&ui), steps_before, "nothing is exposed");
    assert_eq!(
        ui.app()
            .session
            .hierarchy
            .surface_items(&kudelma_patch::ModulePath::root())
            .len(),
        0
    );
    let saved = ui.app().current_patch().to_ron().expect("the patch saves");
    assert_eq!(saved.matches(r#"grid: "crossings""#).count(), 1, "{saved}");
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
    assert_eq!(steps(&ui), steps_before + 1, "the knob is exposed");
    let front = ui
        .app()
        .session
        .hierarchy
        .surface_items(&kudelma_patch::ModulePath::root());
    assert_eq!(front.len(), 1, "{front:?}");
}

/// On a front panel in Edit, the grid is one item, a crossing grid. Delete
/// leaves it on the panel and says why, in no step of Undo (panels.md, A
/// crossing grid on a designed panel).
#[test]
fn delete_leaves_a_grid_on_the_panel_and_says_why() {
    let mut ui = open(&crate::surface::grid_tests::front_grid());
    turn_on(&mut ui);
    assert_eq!(said(&ui), ["Routing, crossing grid"]);
    pick(&mut ui, "Routing, crossing grid");
    let before = steps(&ui);
    tap(&mut ui, Key::Delete, Modifiers::NONE);
    assert_eq!(status(&ui), crate::pane::edit::remove::GRID_STAYS);
    assert_eq!(steps(&ui), before);
    assert_eq!(said(&ui), ["Routing, crossing grid"]);
}
