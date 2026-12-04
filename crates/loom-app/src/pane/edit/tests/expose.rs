//! Tests for Expose by drag: a control dragged from a tile with the
//! shortcut key onto the Panel pane (panels.md, Expose by drag).

use super::*;
use crate::pane::edit::expose::{CANCELLED, NOT_ADDED, OPEN_THE_PANEL};
use loom_core::ModuleId;
use loom_patch::ModulePath;
use loom_patch::arrange::PanelPart;

/// The SVF tile on the canvas: its Cutoff and Resonance are exposed.
const SVF: u32 = 2;
/// The Transport tile on the canvas: nothing on it is exposed.
const TRANSPORT: u32 = 4;

/// A knob on the Transport's tile that is not exposed: where it is in the
/// window, and its label.
fn free_knob(ui: &mut Ui) -> (Point, String) {
    let snapshot = ui.app().ui_snapshot();
    let tile = (snapshot.tiles.iter())
        .find(|tile| tile.id == TRANSPORT)
        .expect("the Transport tile");
    let knob = (tile.widgets.iter())
        .find(|widget| widget.kind == "knob" && !widget.exposed && widget.bounds.is_some())
        .unwrap_or_else(|| {
            let shown: Vec<_> = (tile.widgets.iter())
                .map(|widget| {
                    (
                        widget.label.as_str(),
                        widget.kind,
                        widget.exposed,
                        widget.bounds.is_some(),
                    )
                })
                .collect();
            panic!("no knob that is not exposed: {shown:?}")
        });
    let bounds = knob.bounds.expect("its bounds");
    let world = Point::new(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0);
    (on_canvas(ui, world), knob.label.clone())
}

/// Where the exposed knob `label` of SVF's tile is in the window.
fn exposed_knob(ui: &mut Ui, label: &str) -> Point {
    let snapshot = ui.app().ui_snapshot();
    let tile = snapshot.tiles.iter().find(|tile| tile.id == SVF).expect("the SVF tile");
    let knob = (tile.widgets.iter())
        .find(|widget| widget.label == label && widget.exposed)
        .expect("the exposed knob");
    let bounds = knob.bounds.expect("its bounds");
    on_canvas(
        ui,
        Point::new(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0),
    )
}

/// The window point of the canvas's world point `world`.
fn on_canvas(ui: &mut Ui, world: Point) -> Point {
    let view = ui.canvas();
    let at = view.camera.to_screen(world);
    Point::new(view.bounds.x + at.x, view.bounds.y + at.y)
}

/// The window point of the front panel's cell `cell`, in grid units, in
/// the pane.
fn in_pane(ui: &mut Ui, cell: (f32, f32)) -> Point {
    let origin = (ui.app().session.pane.scene.modules().first())
        .expect("the panel's tile")
        .panel_origin();
    let view = ui.pane().expect("the pane is open");
    let world = Point::new(
        origin.x + cell.0 * loom_canvas::GRID,
        origin.y + cell.1 * loom_canvas::GRID,
    );
    let at = view.camera.to_screen(world);
    Point::new(view.bounds.x + at.x, view.bounds.y + at.y)
}

/// Where the item `name` is on the front panel: column, row, width, and
/// height. `None` while it is not exposed.
fn on_panel(ui: &Ui, name: &str) -> Option<(i64, i64, i64, i64)> {
    let session = &ui.app().session;
    let arranging = session
        .hierarchy
        .arranging(session.controller.graph(), &ModulePath::root())?;
    let part = PanelPart::Widget(name.to_string());
    let area = arranging.panel().area_of(&part, arranging.items())?;
    Some((area.x, area.y, area.w, area.h))
}

/// True while the front panel is arranged by hand.
fn by_hand(ui: &Ui) -> bool {
    ui.app().session.hierarchy.panel_at(&ModulePath::root()).is_some()
}

/// Every value of the Transport's tile.
fn values(ui: &Ui) -> Vec<f32> {
    let graph = ui.app().session.controller.graph();
    graph.node(ModuleId(TRANSPORT)).expect("the Transport").params.clone()
}

/// Drags from `from` to `to` with the shortcut key held, and lets go of the
/// key after the release.
fn key_drag(ui: &mut Ui, from: Point, to: Point) {
    let _ = ui.hold(Modifiers::platform_shortcut());
    let _ = ui.drag(from, to, 8);
    let _ = ui.hold(Modifiers::NONE);
    let _ = ui.redraw();
}

/// A knob dropped on an automatic panel is exposed, and the panel is now
/// arranged by hand, as one step of Undo. One message says both, and the
/// value is never touched. Undo takes both back.
#[test]
fn a_knob_dropped_on_the_pane_is_exposed_in_one_step() {
    let mut ui = open(&patch(false));
    let (knob, label) = free_knob(&mut ui);
    let (before, steps_before) = (values(&ui), steps(&ui));
    assert_eq!(on_panel(&ui, &label), None);
    assert!(!by_hand(&ui));
    let to = in_pane(&mut ui, (1.0, 1.0));
    key_drag(&mut ui, knob, to);
    assert!(on_panel(&ui, &label).is_some(), "{label} is exposed");
    assert!(by_hand(&ui));
    assert_eq!(steps(&ui), steps_before + 1);
    assert_eq!(values(&ui), before, "no value changed");
    assert_eq!(
        status(&ui),
        format!("{label} added to the panel. Panel is now arranged by hand.")
    );
    ui.send(Message::Undo);
    let _ = ui.redraw();
    assert_eq!(on_panel(&ui, &label), None);
    assert!(!by_hand(&ui));
}

/// On a panel arranged by hand, the knob lands with its middle at the cell
/// it is dropped on, where that place is free.
#[test]
fn a_knob_lands_where_it_is_dropped() {
    let mut ui = open(&with_panel(&patch(false), PANEL));
    let (knob, label) = free_knob(&mut ui);
    let cell = (23.5, 9.5);
    let to = in_pane(&mut ui, cell);
    key_drag(&mut ui, knob, to);
    let (x, y, w, h) = on_panel(&ui, &label).expect("exposed");
    let middle = (x as f32 + w as f32 / 2.0, y as f32 + h as f32 / 2.0);
    assert!(
        (middle.0 - cell.0).abs() <= 0.5 && (middle.1 - cell.1).abs() <= 0.5,
        "{middle:?} is at {cell:?}"
    );
    assert_eq!(status(&ui), format!("{label} added to the panel"));
}

/// In Edit the new widget is selected, and the line ends with its place.
#[test]
fn in_edit_the_new_widget_is_selected_and_its_place_said() {
    let mut ui = open(&with_panel(&patch(false), PANEL));
    turn_on(&mut ui);
    let (knob, label) = free_knob(&mut ui);
    let to = in_pane(&mut ui, (23.5, 9.5));
    key_drag(&mut ui, knob, to);
    let said = format!("{label}, knob");
    assert_eq!(selected(&ui), std::slice::from_ref(&said));
    let (x, y, _, _) = area(&ui, &said);
    let line = status(&ui);
    assert!(
        line.starts_with(&format!(
            "{label} added to the panel. {label}, column {}, row {}",
            x + 1,
            y + 1
        )),
        "{line}"
    );
}

/// A drop outside the pane, here back on the canvas, exposes nothing and
/// says so.
#[test]
fn a_drop_outside_the_pane_adds_nothing() {
    let mut ui = open(&patch(false));
    let (knob, label) = free_knob(&mut ui);
    let steps_before = steps(&ui);
    let away = Point::new(knob.x + 40.0, knob.y + 40.0);
    key_drag(&mut ui, knob, away);
    assert_eq!(on_panel(&ui, &label), None);
    assert_eq!(steps(&ui), steps_before);
    assert_eq!(status(&ui), NOT_ADDED);
}

/// With the pane closed no drag starts: the line says to open it, and a
/// drop exposes nothing.
#[test]
fn with_the_pane_closed_the_line_says_to_open_it() {
    let mut ui = Ui::with_app(app_of(&patch(false)));
    ui.resize(1800.0, 900.0);
    let _ = ui.redraw();
    let (knob, label) = free_knob(&mut ui);
    let away = Point::new(knob.x + 200.0, knob.y);
    key_drag(&mut ui, knob, away);
    assert_eq!(on_panel(&ui, &label), None);
    assert_eq!(status(&ui), OPEN_THE_PANEL);
}

/// Escape cancels the drag once it has begun, and says so. The release
/// after it drops nothing.
#[test]
fn escape_cancels_the_drag() {
    let mut ui = open(&patch(false));
    let (knob, label) = free_knob(&mut ui);
    let to = in_pane(&mut ui, (1.0, 1.0));
    let _ = ui.hold(Modifiers::platform_shortcut());
    ui.move_to(knob);
    ui.press();
    ui.move_to(Point::new((knob.x + to.x) / 2.0, (knob.y + to.y) / 2.0));
    ui.move_to(to);
    let _ = ui.tap(Key::Escape, Modifiers::platform_shortcut());
    ui.release();
    let _ = ui.hold(Modifiers::NONE);
    let _ = ui.redraw();
    assert_eq!(on_panel(&ui, &label), None);
    assert_eq!(status(&ui), CANCELLED);
}

/// A pane that closes during the drag ends it: a drop after it opens again
/// exposes nothing.
#[test]
fn closing_the_pane_ends_the_drag() {
    let mut ui = open(&patch(false));
    let (knob, label) = free_knob(&mut ui);
    let to = in_pane(&mut ui, (1.0, 1.0));
    let _ = ui.hold(Modifiers::platform_shortcut());
    ui.move_to(knob);
    ui.press();
    ui.move_to(to);
    ui.send(Message::TogglePane);
    ui.send(Message::TogglePane);
    let _ = ui.redraw();
    ui.move_to(to);
    ui.release();
    let _ = ui.hold(Modifiers::NONE);
    assert_eq!(on_panel(&ui, &label), None);
}

/// An item that is exposed already is not added again and does not move.
/// In Play its control in the pane gets the keys.
#[test]
fn an_exposed_knob_is_not_added_again() {
    let mut ui = open(&patch(false));
    let knob = exposed_knob(&mut ui, "Cutoff");
    let (place, steps_before) = (on_panel(&ui, "Cutoff"), steps(&ui));
    let to = in_pane(&mut ui, (1.0, 1.0));
    key_drag(&mut ui, knob, to);
    assert_eq!(on_panel(&ui, "Cutoff"), place);
    assert_eq!(steps(&ui), steps_before);
    assert!(ui.app().view_has_focus(View::Pane), "the pane has the keys");
    assert_eq!(focused(&mut ui), "Cutoff");
}

/// A panel at its largest, with every cell taken, has no room: the drop is
/// refused with why, and nothing in the patch changes.
#[test]
fn a_drop_on_a_full_panel_is_refused_and_changes_nothing() {
    let full = r#"panel: Some(Panel(
        size: (64, 64),
        widgets: [Widget(kind: Scope, at: (0, 0), bind: "Wave", size: Some((64, 64)))],
    )),
)"#;
    let mut ui = open(&with_panel(&patch(false), full));
    // A wide window, so the pane, as wide as half of it, leaves the canvas
    // room for the Transport's tile.
    ui.resize(3200.0, 900.0);
    let _ = ui.redraw();
    let (knob, label) = free_knob(&mut ui);
    assert!(ui.canvas().bounds.contains(knob), "the knob is on the canvas");
    let steps_before = steps(&ui);
    let panel = ui.app().session.hierarchy.panel_at(&ModulePath::root()).cloned();
    let to = in_pane(&mut ui, (2.0, 2.0));
    key_drag(&mut ui, knob, to);
    assert_eq!(on_panel(&ui, &label), None, "{label} is not exposed");
    assert_eq!(steps(&ui), steps_before);
    let after = ui.app().session.hierarchy.panel_at(&ModulePath::root()).cloned();
    assert_eq!(after, panel, "the panel did not change");
    assert!(status(&ui).contains(loom_patch::PANEL_FULL), "{}", status(&ui));
}

/// The Random tile added to [`patch`]: its range widget holds two values.
const RANDOM: u32 = 7;

/// [`patch`] with a Random module, whose Range widget shows two values.
fn with_random() -> String {
    patch(false).replacen(
        r#"PatchModule(id: 4, "#,
        r#"PatchModule(id: 7, kind: "loom.rand.random@1", position: Some((600.0, 400.0))),
        PatchModule(id: 4, "#,
        1,
    )
}

/// Where the Random's range widget is in the window.
fn range_widget(ui: &mut Ui) -> Point {
    let snapshot = ui.app().ui_snapshot();
    let tile = (snapshot.tiles.iter())
        .find(|tile| tile.id == RANDOM)
        .expect("the Random tile");
    let range = (tile.widgets.iter())
        .find(|widget| widget.kind == "range")
        .expect("the range widget");
    let bounds = range.bounds.expect("its bounds");
    on_canvas(
        ui,
        Point::new(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0),
    )
}

/// A widget of two values exposes both, side by side, in one step.
#[test]
fn a_range_dropped_on_the_pane_exposes_both_values_in_one_step() {
    let mut ui = open(&with_panel(&with_random(), PANEL));
    let from = range_widget(&mut ui);
    let steps_before = steps(&ui);
    let to = in_pane(&mut ui, (23.5, 9.5));
    key_drag(&mut ui, from, to);
    assert_eq!(steps(&ui), steps_before + 1, "{}", status(&ui));
    let (low, high) = (on_panel(&ui, "Low"), on_panel(&ui, "High"));
    let (low, high) = (low.expect("Low is exposed"), high.expect("High is exposed"));
    assert_eq!(low.1, high.1, "on one row");
    assert_eq!(low.0 + low.2, high.0, "High right after Low");
    assert_eq!(status(&ui), "Low and High added to the panel");
    ui.send(Message::Undo);
    let _ = ui.redraw();
    assert_eq!((on_panel(&ui, "Low"), on_panel(&ui, "High")), (None, None));
}

/// A new patch during the drag ends it: the drop exposes nothing.
#[test]
fn a_new_patch_during_the_drag_ends_it() {
    let mut ui = open(&patch(false));
    let (knob, label) = free_knob(&mut ui);
    let to = in_pane(&mut ui, (1.0, 1.0));
    let _ = ui.hold(Modifiers::platform_shortcut());
    ui.move_to(knob);
    ui.press();
    ui.move_to(to);
    assert!(ui.app_mut().replace(crate::Source::Empty));
    let _ = ui.redraw();
    ui.move_to(to);
    ui.release();
    let _ = ui.hold(Modifiers::NONE);
    assert_eq!(on_panel(&ui, &label), None);
    assert_eq!(steps(&ui), 0, "the new patch has no step");
    assert!(ui.app().session.pane.expose.is_none(), "no drag is kept");
}

/// An edit during the drag, here an Undo, ends it: the drop exposes
/// nothing, since the panel it was worked out for is gone.
#[test]
fn an_edit_during_the_drag_ends_it() {
    let mut ui = open(&patch(false));
    let (knob, label) = free_knob(&mut ui);
    let to = in_pane(&mut ui, (1.0, 1.0));
    key_drag(&mut ui, knob, to);
    assert!(on_panel(&ui, &label).is_some());
    ui.send(Message::Undo);
    let _ = ui.redraw();
    let steps_before = steps(&ui);
    let _ = ui.hold(Modifiers::platform_shortcut());
    ui.move_to(knob);
    ui.press();
    ui.move_to(to);
    ui.send(Message::Redo);
    ui.send(Message::Undo);
    let _ = ui.redraw();
    ui.move_to(to);
    ui.release();
    let _ = ui.hold(Modifiers::NONE);
    assert_eq!(on_panel(&ui, &label), None);
    assert_eq!(steps(&ui), steps_before);
}
