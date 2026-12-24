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
