//! Tests for Expose by drag: a control dragged from a tile with the
//! shortcut key onto the Panel pane (panels.md, Expose by drag).

use super::*;
use crate::pane::edit::expose::{CANCELLED, DropMarks, EXPOSE_TIP, NOT_ADDED, OPEN_THE_PANEL};
use crate::ui_test::announced::Listener;
use kudelma_core::{ModuleId, WidgetKind};
use kudelma_modules::transport;
use kudelma_patch::ModulePath;
use kudelma_patch::arrange::PanelPart;
use kudelma_ui::paint::testing::Painted;
use kudelma_ui_core::Cursor;

mod grid;

/// The Multimode Filter tile on the canvas: its Cutoff and Resonance are exposed.
const SVF: u32 = 2;
/// The Transport tile on the canvas: nothing on it is exposed.
const TRANSPORT: u32 = 4;

/// A number on the Transport's tile that is not exposed: where it is in the
/// window, and its label.
fn free_control(ui: &mut Ui) -> (Point, String) {
    let snapshot = ui.app().ui_snapshot();
    let tile = (snapshot.tiles.iter())
        .find(|tile| tile.id == TRANSPORT)
        .expect("the Transport tile");
    let knob = (tile.widgets.iter())
        .find(|widget| widget.label == "Time" && !widget.exposed && widget.bounds.is_some())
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
            panic!("no number that is not exposed: {shown:?}")
        });
    let bounds = knob.bounds.expect("its bounds");
    let world = Point::new(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0);
    // The tile shows a caption, as "Time" over the beats; the panel exposes
    // the full label, as "Beats per bar" (panels.md, principle 10).
    let transport = &transport::TRANSPORT;
    let full = (transport.panel.widgets.iter())
        .find(|widget| widget.caption == Some(knob.label.as_str()))
        .and_then(|widget| transport.params.iter().find(|spec| widget.binds(spec.name)))
        .map_or_else(|| knob.label.clone(), |spec| spec.label.to_string());
    (on_canvas(ui, world), full)
}

/// Where the exposed knob `label` of Multimode Filter's tile is in the window.
fn exposed_knob(ui: &mut Ui, label: &str) -> Point {
    let snapshot = ui.app().ui_snapshot();
    let tile = snapshot
        .tiles
        .iter()
        .find(|tile| tile.id == SVF)
        .expect("the Multimode Filter tile");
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
        origin.x + cell.0 * kudelma_canvas::GRID,
        origin.y + cell.1 * kudelma_canvas::GRID,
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
    let (knob, label) = free_control(&mut ui);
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
    let (knob, label) = free_control(&mut ui);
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

/// At a zoom of 2 the knob still lands with its middle within half a cell
/// of where it is dropped.
#[test]
fn a_knob_lands_where_it_is_dropped_at_twice_the_zoom() {
    let mut ui = open(&with_panel(&patch(false), PANEL));
    // A large window, so the Transport's tile is still on the canvas.
    ui.resize(4000.0, 1800.0);
    ui.zoom_canvas(2.0);
    let zoom = ui.pane().expect("the pane").camera.zoom;
    assert!((zoom - 2.0).abs() < 1e-3, "the pane is at {zoom}");
    let (knob, label) = free_control(&mut ui);
    assert!(ui.canvas().bounds.contains(knob), "the knob is on the canvas");
    let cell = (16.5, 4.5);
    let to = in_pane(&mut ui, cell);
    assert!(
        ui.pane().expect("the pane").bounds.contains(to),
        "{to:?} is in the pane"
    );
    key_drag(&mut ui, knob, to);
    let (x, y, w, h) = on_panel(&ui, &label).expect("exposed");
    let middle = (x as f32 + w as f32 / 2.0, y as f32 + h as f32 / 2.0);
    assert!(
        (middle.0 - cell.0).abs() <= 0.5 && (middle.1 - cell.1).abs() <= 0.5,
        "{middle:?} is at {cell:?}"
    );
}

/// In Edit the new widget is selected, and the line ends with its place.
#[test]
fn in_edit_the_new_widget_is_selected_and_its_place_said() {
    let mut ui = open(&with_panel(&patch(false), PANEL));
    turn_on(&mut ui);
    let (knob, label) = free_control(&mut ui);
    let to = in_pane(&mut ui, (23.5, 9.5));
    key_drag(&mut ui, knob, to);
    let said = format!("{label}, number");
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
    let (knob, label) = free_control(&mut ui);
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
    let mut listener = Listener::starts(&mut ui);
    let (knob, label) = free_control(&mut ui);
    let away = Point::new(knob.x + 200.0, knob.y);
    key_drag(&mut ui, knob, away);
    assert_eq!(on_panel(&ui, &label), None);
    assert_eq!(status(&ui), OPEN_THE_PANEL);
    let heard = listener.hears(&mut ui);
    assert_eq!(
        heard.iter().filter(|said| *said == OPEN_THE_PANEL).count(),
        1,
        "{heard:?}"
    );
}

/// Escape cancels the drag once it has begun, and a screen reader hears it
/// once. The release after it drops nothing.
#[test]
fn escape_cancels_the_drag() {
    let mut ui = open(&patch(false));
    let mut listener = Listener::starts(&mut ui);
    let (knob, label) = free_control(&mut ui);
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
    let heard = listener.hears(&mut ui);
    assert_eq!(heard.iter().filter(|said| *said == CANCELLED).count(), 1, "{heard:?}");
}

/// Escape before the pointer moves ends no drag, so nothing is said.
#[test]
fn escape_before_the_drag_begins_says_nothing() {
    let mut ui = open(&patch(false));
    let mut listener = Listener::starts(&mut ui);
    let (knob, _) = free_control(&mut ui);
    let _ = ui.hold(Modifiers::platform_shortcut());
    ui.move_to(knob);
    ui.press();
    let _ = ui.tap(Key::Escape, Modifiers::platform_shortcut());
    ui.release();
    let _ = ui.hold(Modifiers::NONE);
    let heard = listener.hears(&mut ui);
    assert!(!heard.iter().any(|said| said == CANCELLED), "{heard:?}");
    assert_ne!(status(&ui), CANCELLED);
}

/// A window that loses the focus during the drag ends it with no word: only
/// Escape says "Expose cancelled". The release after it adds nothing.
#[test]
fn a_lost_window_focus_ends_the_drag_with_no_word() {
    let mut ui = open(&patch(false));
    let mut listener = Listener::starts(&mut ui);
    let (knob, label) = free_control(&mut ui);
    let to = in_pane(&mut ui, (1.0, 1.0));
    begin_drag(&mut ui, knob, to);
    let _ = ui.window_event(kudelma_ui::WindowEvent::Focused(false));
    let _ = ui.window_event(kudelma_ui::WindowEvent::Focused(true));
    drop_at(&mut ui, to);
    assert_eq!(on_panel(&ui, &label), None);
    assert_ne!(status(&ui), CANCELLED);
    let heard = listener.hears(&mut ui);
    assert!(!heard.iter().any(|said| said == CANCELLED), "{heard:?}");
}

/// A pane that closes during the drag ends it: a drop after it opens again
/// exposes nothing.
#[test]
fn closing_the_pane_ends_the_drag() {
    let mut ui = open(&patch(false));
    let (knob, label) = free_control(&mut ui);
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

/// The line said when an item that is exposed already is dropped.
const ALREADY: &str = "Cutoff is on the panel already";

/// An item that is exposed already is not added again and does not move.
/// In Play its control in the pane gets the keys, and a screen reader
/// hears once that it is there, each time. The key help comes back with
/// the next control.
#[test]
fn an_exposed_knob_is_not_added_again() {
    let mut ui = open(&patch(false));
    let mut listener = Listener::starts(&mut ui);
    let knob = exposed_knob(&mut ui, "Cutoff");
    let (place, steps_before) = (on_panel(&ui, "Cutoff"), steps(&ui));
    let to = in_pane(&mut ui, (1.0, 1.0));
    key_drag(&mut ui, knob, to);
    assert_eq!(on_panel(&ui, "Cutoff"), place);
    assert_eq!(steps(&ui), steps_before);
    assert!(ui.app().view_has_focus(View::Pane), "the pane has the keys");
    assert_eq!(focused(&mut ui), "Cutoff");
    assert_eq!(status(&ui), ALREADY);
    let heard = listener.hears(&mut ui);
    assert_eq!(heard.iter().filter(|said| *said == ALREADY).count(), 1, "{heard:?}");
    // Dropped again while its control has the keys: said once more.
    key_drag(&mut ui, knob, to);
    assert_eq!(focused(&mut ui), "Cutoff");
    assert_eq!(status(&ui), ALREADY);
    let heard = listener.hears(&mut ui);
    assert_eq!(heard.iter().filter(|said| *said == ALREADY).count(), 1, "{heard:?}");
    // The next control has the key help again.
    let _ = ui.tap(Key::Tab, Modifiers::NONE);
    assert_ne!(focused(&mut ui), "Cutoff");
    assert_eq!(status(&ui), "Arrows change, Enter types a value, Escape leaves");
}

/// In Edit an item that is exposed already is selected and focused, not
/// added, and a screen reader hears once that it is there.
#[test]
fn in_edit_an_exposed_knob_is_selected_and_said() {
    let mut ui = open(&with_panel(&patch(false), PANEL));
    turn_on(&mut ui);
    let mut listener = Listener::starts(&mut ui);
    let knob = exposed_knob(&mut ui, "Cutoff");
    let (place, steps_before) = (on_panel(&ui, "Cutoff"), steps(&ui));
    let to = in_pane(&mut ui, (23.5, 9.5));
    key_drag(&mut ui, knob, to);
    assert_eq!(on_panel(&ui, "Cutoff"), place);
    assert_eq!(steps(&ui), steps_before);
    assert_eq!(selected(&ui), ["Cutoff, knob".to_string()]);
    assert_eq!(focused(&mut ui), "Cutoff, knob");
    assert_eq!(status(&ui), ALREADY);
    let heard = listener.hears(&mut ui);
    assert_eq!(heard.iter().filter(|said| *said == ALREADY).count(), 1, "{heard:?}");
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
    let (knob, label) = free_control(&mut ui);
    assert!(ui.canvas().bounds.contains(knob), "the knob is on the canvas");
    let steps_before = steps(&ui);
    let panel = ui.app().session.hierarchy.panel_at(&ModulePath::root()).cloned();
    let to = in_pane(&mut ui, (2.0, 2.0));
    key_drag(&mut ui, knob, to);
    assert_eq!(on_panel(&ui, &label), None, "{label} is not exposed");
    assert_eq!(steps(&ui), steps_before);
    let after = ui.app().session.hierarchy.panel_at(&ModulePath::root()).cloned();
    assert_eq!(after, panel, "the panel did not change");
    assert!(status(&ui).contains(kudelma_patch::PANEL_FULL), "{}", status(&ui));
}

/// The Random tile added to [`patch`]: its range widget holds two values.
const RANDOM: u32 = 7;

/// [`patch`] with a Random module, whose Range widget shows two values.
fn with_random() -> String {
    patch(false).replacen(
        r#"PatchModule(id: 4, "#,
        r#"PatchModule(id: 7, kind: "core.mod.random@1", position: Some((-500.0, 400.0))),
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

/// Presses on `from` with the shortcut key held and moves to `to`, so an
/// expose drag has begun and is held there.
fn begin_drag(ui: &mut Ui, from: Point, to: Point) {
    let _ = ui.hold(Modifiers::platform_shortcut());
    ui.move_to(from);
    ui.press();
    ui.move_to(to);
}

/// Moves to `to` again and lets go there, then lets go of the key.
fn drop_at(ui: &mut Ui, to: Point) {
    ui.move_to(to);
    ui.release();
    let _ = ui.hold(Modifiers::NONE);
    let _ = ui.redraw();
}

/// Letting go of the key during the drag cancels nothing: the drop still
/// exposes the knob.
#[test]
fn letting_go_of_the_key_during_the_drag_cancels_nothing() {
    let mut ui = open(&patch(false));
    let (knob, label) = free_control(&mut ui);
    let to = in_pane(&mut ui, (1.0, 1.0));
    begin_drag(&mut ui, knob, to);
    let _ = ui.hold(Modifiers::NONE);
    let _ = ui.redraw();
    assert!(ui.app().drop_marks().place.is_some(), "the drag goes on");
    drop_at(&mut ui, to);
    assert!(on_panel(&ui, &label).is_some(), "{}", status(&ui));
}

/// The first drop on an empty front panel follows the rule. An empty
/// panel is 10 by 2, so the place asked for is moved inside it first: the
/// knob keeps its column under the pointer and goes to the top row. Then
/// the panel grows to hold it.
#[test]
fn the_first_drop_on_an_empty_panel_lands_where_it_is_dropped() {
    let mut ui = open(&patch(true));
    let (knob, label) = free_control(&mut ui);
    let cell = (3.5, 1.0);
    let to = in_pane(&mut ui, cell);
    key_drag(&mut ui, knob, to);
    let (x, y, w, h) = on_panel(&ui, &label).expect("exposed");
    assert!(h > 2, "the knob is taller than the empty panel");
    assert!(
        (x as f32 + w as f32 / 2.0 - cell.0).abs() <= 0.5,
        "its column is under the pointer"
    );
    assert_eq!(y, 0, "moved inside the panel");
    let panel = ui
        .app()
        .session
        .hierarchy
        .panel_at(&ModulePath::root())
        .expect("a panel");
    assert_eq!(panel.size.1, h, "the panel grows only as far as the knob needs");
}

/// Inside a sub-patch, a knob dragged onto the pane is exposed on its
/// surface, and its tile in the parent shows it.
#[test]
fn an_inner_knob_dropped_on_the_pane_shows_on_the_tile_outside() {
    let mut ui = open(&patch(false));
    ui.app_mut().show_level(&ModulePath::top(1));
    let _ = ui.redraw();
    let snapshot = ui.app().ui_snapshot();
    let envelope = (snapshot.tiles.iter())
        .find(|tile| tile.widgets.iter().any(|widget| widget.label == "Sustain"))
        .unwrap_or_else(|| {
            let tiles: Vec<_> = snapshot.tiles.iter().map(|tile| (tile.id, &tile.title)).collect();
            panic!("no tile with a Sustain knob: {tiles:?}")
        });
    let sustain = (envelope.widgets.iter())
        .find(|widget| widget.label == "Sustain" && !widget.exposed)
        .expect("a free Sustain knob");
    let bounds = sustain.bounds.expect("its bounds");
    let knob = on_canvas(
        &mut ui,
        Point::new(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0),
    );
    let to = in_pane(&mut ui, (1.0, 1.0));
    key_drag(&mut ui, knob, to);
    let names = |ui: &Ui| -> Vec<String> {
        let items = ui.app().session.hierarchy.surface_items(&ModulePath::top(1));
        items.iter().map(|item| item.name.clone()).collect()
    };
    assert!(names(&ui).contains(&"Sustain".to_string()), "{:?}", names(&ui));
    ui.app_mut().show_level(&ModulePath::root());
    let _ = ui.redraw();
    let snapshot = ui.app().ui_snapshot();
    let voice = snapshot.tiles.iter().find(|tile| tile.id == 1).expect("the Voice tile");
    let shown: Vec<&str> = voice.widgets.iter().map(|widget| widget.label.as_str()).collect();
    assert!(shown.contains(&"Sustain"), "{shown:?}");
}

/// A patch opened during the drag ends it, even one whose tiles have the
/// same IDs: the canvas goes on to its drop, and that exposes nothing.
#[test]
fn a_patch_opened_during_the_drag_ends_it() {
    let mut ui = open(&patch(false));
    let (knob, label) = free_control(&mut ui);
    let to = in_pane(&mut ui, (1.0, 1.0));
    begin_drag(&mut ui, knob, to);
    let same = kudelma_patch::Patch::from_ron(&patch(false)).expect("the patch");
    assert!(ui.app_mut().replace(crate::Source::Recovered(Box::new(same))));
    let _ = ui.redraw();
    drop_at(&mut ui, to);
    assert_eq!(on_panel(&ui, &label), None, "{}", status(&ui));
    assert_eq!(steps(&ui), 0, "the opened patch has no step");
}

/// Cmd+Z during the drag undoes the last step and ends the drag: the
/// release after it exposes nothing (event.rs, ExposeDrag).
#[test]
fn undo_during_the_drag_ends_it() {
    let mut ui = open(&patch(false));
    let (knob, label) = free_control(&mut ui);
    let to = in_pane(&mut ui, (1.0, 1.0));
    key_drag(&mut ui, knob, to);
    assert!(on_panel(&ui, &label).is_some());
    ui.send(Message::Undo);
    let _ = ui.redraw();
    let steps_before = steps(&ui);
    begin_drag(&mut ui, knob, to);
    ui.send(Message::Redo);
    let _ = ui.tap(Key::Character('z'), Modifiers::platform_shortcut());
    drop_at(&mut ui, to);
    assert_eq!(on_panel(&ui, &label), None);
    assert_eq!(steps(&ui), steps_before);
}

/// Another level during the drag ends it, even after the player comes
/// back: the drop exposes nothing.
#[test]
fn another_level_during_the_drag_ends_it() {
    let mut ui = open(&patch(false));
    let (knob, label) = free_control(&mut ui);
    let to = in_pane(&mut ui, (1.0, 1.0));
    begin_drag(&mut ui, knob, to);
    ui.app_mut().show_level(&ModulePath::top(1));
    ui.app_mut().show_level(&ModulePath::root());
    let _ = ui.redraw();
    drop_at(&mut ui, to);
    assert_eq!(on_panel(&ui, &label), None, "{}", status(&ui));
}

/// A value that moves during the drag, here a knob turned by its arrow
/// keys, is no change to the patch: the drop still exposes.
#[test]
fn a_value_turned_during_the_drag_does_not_end_it() {
    let mut ui = open(&patch(false));
    let (knob, label) = free_control(&mut ui);
    let to = in_pane(&mut ui, (1.0, 1.0));
    let resonance = (ui.app().session.controller.graph().node(ModuleId(SVF)))
        .and_then(|node| node.descriptor.panel.widgets.iter().position(|w| w.binds("resonance")))
        .expect("the Resonance knob");
    let _ = ui.hold(Modifiers::platform_shortcut());
    ui.move_to(knob);
    ui.press();
    ui.move_to(to);
    let at = std::time::Instant::now();
    ui.send(Message::Canvas(CanvasEvent::ArrowStep { at }));
    ui.send(Message::Canvas(CanvasEvent::SetControl {
        module: SVF,
        widget: resonance,
        position: 0.9,
        part: kudelma_canvas::ControlPart::Main,
    }));
    ui.send(Message::Canvas(CanvasEvent::ArrowReleased { at }));
    rest(&mut ui);
    let turned = ui
        .app()
        .session
        .controller
        .graph()
        .node(ModuleId(SVF))
        .map(|node| node.params[1]);
    assert_eq!(turned, Some(0.9), "the knob turned");
    ui.move_to(to);
    ui.release();
    let _ = ui.hold(Modifiers::NONE);
    assert!(on_panel(&ui, &label).is_some(), "{label} is exposed: {}", status(&ui));
}

/// The front panel's size, in grid units.
fn panel_size(ui: &Ui) -> (i64, i64) {
    let session = &ui.app().session;
    let arranging = (session
        .hierarchy
        .arranging(session.controller.graph(), &ModulePath::root()))
    .expect("the front panel");
    arranging.panel().size
}

/// The index of the widget of tile `module` that shows parameter `param`.
fn widget_of(ui: &Ui, module: u32, param: &str) -> usize {
    (ui.app().session.controller.graph().node(ModuleId(module)))
        .and_then(|node| node.descriptor.panel.widgets.iter().position(|w| w.binds(param)))
        .expect("the widget")
}

/// Sends what the canvas sends for a drag of `widgets` of tile `module`
/// that is let go at `at`.
fn canvas_drop(ui: &mut Ui, module: u32, widgets: &[usize], at: Point) {
    let widgets = widgets.to_vec();
    let drag = CanvasEvent::ExposeDrag {
        module,
        widgets: widgets.clone(),
        at: Some(at),
    };
    ui.send(Message::Canvas(drag));
    ui.send(Message::Canvas(CanvasEvent::ExposeDrop {
        module,
        widgets,
        at: Some(at),
    }));
    let _ = ui.redraw();
}

/// A wide widget dropped on the panel's corner is moved inside the panel
/// first: the panel keeps its size, and both values lie inside it.
#[test]
fn a_wide_widget_dropped_on_the_corner_is_moved_inside() {
    let mut ui = open(&with_panel(&with_random(), PANEL));
    let size = panel_size(&ui);
    let from = range_widget(&mut ui);
    let corner = in_pane(&mut ui, (size.0 as f32 - 0.2, size.1 as f32 - 0.2));
    key_drag(&mut ui, from, corner);
    assert_eq!(panel_size(&ui), size, "the panel did not grow");
    for name in ["Low", "High"] {
        let (x, y, w, h) = on_panel(&ui, name).expect("exposed");
        assert!(
            x + w <= size.0 && y + h <= size.1,
            "{name} at {:?} in {size:?}",
            (x, y, w, h)
        );
    }
}

/// A drop on the pane's header, above its panel, adds nothing and says
/// so, as a drop outside the pane does.
#[test]
fn a_drop_on_the_panes_header_adds_nothing() {
    let mut ui = open(&patch(false));
    let (knob, label) = free_control(&mut ui);
    let bounds = ui.pane().expect("the pane is open").bounds;
    let header = Point::new(bounds.x + bounds.width / 2.0, bounds.y - 8.0);
    key_drag(&mut ui, knob, header);
    assert_eq!(on_panel(&ui, &label), None);
    assert_eq!(status(&ui), NOT_ADDED);
}

/// A face handle's two twins go in as one block, side by side, in one
/// step, as a widget of two values does.
#[test]
fn a_handles_twins_go_in_side_by_side_in_one_step() {
    let mut ui = open(&patch(true));
    let twins = [widget_of(&ui, SVF, "cutoff"), widget_of(&ui, SVF, "resonance")];
    let steps_before = steps(&ui);
    let to = in_pane(&mut ui, (6.0, 3.0));
    canvas_drop(&mut ui, SVF, &twins, to);
    assert_eq!(steps(&ui), steps_before + 1);
    let cutoff = on_panel(&ui, "Cutoff").expect("Cutoff is exposed");
    let resonance = on_panel(&ui, "Resonance").expect("Resonance is exposed");
    assert_eq!(cutoff.1, resonance.1, "on one row");
    assert_eq!(cutoff.0 + cutoff.2, resonance.0, "side by side");
}

/// Where one twin is exposed already, only the other is added, and the
/// first does not move.
#[test]
fn where_one_twin_is_exposed_only_the_other_is_added() {
    let text = patch(false).replace(
        "        Exposed(name: \"Resonance\", module: 2, param: \"resonance\"),\n",
        "",
    );
    let mut ui = open(&text);
    let twins = [widget_of(&ui, SVF, "cutoff"), widget_of(&ui, SVF, "resonance")];
    let cutoff = on_panel(&ui, "Cutoff");
    assert!(cutoff.is_some() && on_panel(&ui, "Resonance").is_none());
    let to = in_pane(&mut ui, (6.0, 3.0));
    canvas_drop(&mut ui, SVF, &twins, to);
    assert_eq!(on_panel(&ui, "Cutoff"), cutoff, "Cutoff stays");
    assert!(on_panel(&ui, "Resonance").is_some(), "{}", status(&ui));
    assert!(
        status(&ui).starts_with("Resonance added to the panel"),
        "{}",
        status(&ui)
    );
}

/// A value a screen reader sets during the drag is no change to the
/// patch: the drop still exposes.
#[test]
fn a_value_set_by_a_screen_reader_during_the_drag_does_not_end_it() {
    let mut ui = open(&patch(false));
    let (knob, label) = free_control(&mut ui);
    let to = in_pane(&mut ui, (1.0, 1.0));
    begin_drag(&mut ui, knob, to);
    let resonance = crate::a11y::tree::tile_id(SVF).with("param").with("resonance");
    ui.a11y_set_value(&resonance, 0.7);
    let _ = ui.redraw();
    let set = ui
        .app()
        .session
        .controller
        .graph()
        .node(ModuleId(SVF))
        .map(|node| node.params[1]);
    assert_eq!(set, Some(0.7), "the value was set");
    drop_at(&mut ui, to);
    assert!(on_panel(&ui, &label).is_some(), "{label} is exposed: {}", status(&ui));
}

/// A value MIDI moves during the drag is no change to the patch: the drop
/// still exposes.
#[test]
fn a_value_moved_by_midi_during_the_drag_does_not_end_it() {
    let text = patch(false).replacen(
        "    exposed: [\n        Exposed(name: \"Cutoff\"",
        "    midi: [PatchMidiMapping(target: (2, \"resonance\"), channel: 0, controller: 71)],\n    exposed: [\n        Exposed(name: \"Cutoff\"",
        1,
    );
    let mut ui = open(&text);
    let (knob, label) = free_control(&mut ui);
    let to = in_pane(&mut ui, (1.0, 1.0));
    let before = ui
        .app()
        .session
        .controller
        .graph()
        .node(ModuleId(SVF))
        .map(|node| node.params[1]);
    begin_drag(&mut ui, knob, to);
    let midi = ui.app().rig.midi.input.clone().expect("the idle engine's MIDI input");
    let cc = kudelma_core::MidiEvent::from_bytes(0, &[0xB0, 71, 120]);
    assert!(kudelma_host_desktop::send_midi(&midi, cc));
    ui.app_mut().process(128);
    ui.send(Message::Midi);
    let _ = ui.redraw();
    let after = ui
        .app()
        .session
        .controller
        .graph()
        .node(ModuleId(SVF))
        .map(|node| node.params[1]);
    assert_ne!(after, before, "MIDI moved the value");
    drop_at(&mut ui, to);
    assert!(on_panel(&ui, &label).is_some(), "{label} is exposed: {}", status(&ui));
}

/// A drop on a panel with no free place grows it only as far as the new
/// widget needs: beside the scope, the panel is as tall as before and just
/// wide enough.
#[test]
fn a_drop_on_a_filled_panel_grows_it_no_more_than_it_needs() {
    let filled = r#"panel: Some(Panel(
        size: (10, 6),
        widgets: [Widget(kind: Scope, at: (0, 0), bind: "Wave", size: Some((10, 6)))],
    )),
)"#;
    let mut ui = open(&with_panel(&patch(false), filled));
    // The other exposed controls sit in a row below the scope.
    let before = panel_size(&ui);
    assert_eq!(before.1, 9, "{before:?}");
    let (knob, label) = free_control(&mut ui);
    let to = in_pane(&mut ui, (9.8, 0.2));
    key_drag(&mut ui, knob, to);
    let (x, y, w, h) = on_panel(&ui, &label).expect("exposed");
    assert_eq!((x, y), (10, 0), "beside the scope");
    assert_eq!(panel_size(&ui), (before.0.max(x + w), before.1.max(y + h)));
}

/// The UI ID of the Transport tile's widget called `label`, on the canvas:
/// its caption, or its parameter's full label where the tile shows a
/// caption in its place.
fn tile_control_id(ui: &Ui, label: &str) -> UiId {
    let snapshot = ui.app().ui_snapshot();
    let tile = (snapshot.tiles.iter())
        .find(|tile| tile.id == TRANSPORT)
        .expect("the Transport tile");
    let transport = &transport::TRANSPORT;
    let full = |widget: &str| {
        (transport.panel.widgets.iter())
            .find(|w| w.caption == Some(widget))
            .and_then(|w| transport.params.iter().find(|spec| w.binds(spec.name)))
            .is_some_and(|spec| spec.label == label)
    };
    let widget = (tile.widgets.iter())
        .position(|widget| widget.label == label || full(&widget.label))
        .expect("the widget");
    let ids = ui.app().a11y_widget_ids(&snapshot);
    ids.get(TRANSPORT, widget).expect("a UI ID").clone()
}

/// A press with the shortcut key and no drag changes no value. Like any
/// press, it focuses the control under the pointer: the keys never lose
/// their place.
#[test]
fn a_shortcut_click_with_no_drag_focuses_the_control_and_changes_nothing() {
    let mut ui = open(&patch(false));
    let (knob, label) = free_control(&mut ui);
    let before = values(&ui);
    let _ = ui.hold(Modifiers::platform_shortcut());
    ui.move_to(knob);
    ui.press();
    ui.release();
    let _ = ui.hold(Modifiers::NONE);
    let _ = ui.redraw();
    assert_eq!(ui.a11y_tree().focused().ui_id(), Some(&tile_control_id(&ui, &label)));
    assert_eq!(values(&ui), before, "no value changed");
    assert_eq!(on_panel(&ui, &label), None);
}

/// In Play a new item is added, and the focus stays on the control that
/// was dragged.
#[test]
fn a_play_drop_leaves_the_focus_on_the_dragged_control() {
    let mut ui = open(&patch(false));
    let (knob, label) = free_control(&mut ui);
    let to = in_pane(&mut ui, (1.0, 1.0));
    key_drag(&mut ui, knob, to);
    assert!(on_panel(&ui, &label).is_some(), "{label} is exposed");
    assert_eq!(ui.a11y_tree().focused().ui_id(), Some(&tile_control_id(&ui, &label)));
}

/// The outline the drag shows, in panel units: column, row, width, and
/// height. `None` while there is none.
fn outlined(ui: &mut Ui) -> Option<(f32, f32, f32, f32)> {
    let place = ui.app().drop_marks().place?;
    let corner = in_pane(ui, (0.0, 0.0));
    let unit = kudelma_canvas::GRID * ui.pane().expect("the pane").camera.zoom;
    Some((
        (place.rect.x - corner.x) / unit,
        (place.rect.y - corner.y) / unit,
        place.rect.width / unit,
        place.rect.height / unit,
    ))
}

/// `outlined`, rounded to whole units, after checking that each number is
/// a whole unit already.
fn whole(outline: (f32, f32, f32, f32)) -> (i64, i64, i64, i64) {
    let (x, y, w, h) = outline;
    for n in [x, y, w, h] {
        assert!((n - n.round()).abs() < 1e-3, "{outline:?} is on whole units");
    }
    (x.round() as i64, y.round() as i64, w.round() as i64, h.round() as i64)
}

/// While a knob is dragged over the pane, the outline is on whole units
/// and the ghost is at the pointer. After the drop the knob is exactly
/// where the outline was, and nothing of the drag shows.
#[test]
fn the_outline_is_where_the_drop_lands() {
    let mut ui = open(&with_panel(&patch(false), PANEL));
    let (knob, label) = free_control(&mut ui);
    let to = in_pane(&mut ui, (23.5, 9.5));
    begin_drag(&mut ui, knob, to);
    let outline = whole(outlined(&mut ui).expect("an outline"));
    let ghost = ui.app().drop_marks().ghost.expect("a ghost");
    let middle = Point::new(
        ghost.rect.x + ghost.rect.width / 2.0,
        ghost.rect.y + ghost.rect.height / 2.0,
    );
    assert!(middle.distance(to) < 1e-3, "the ghost is at the pointer");
    assert_eq!(ghost.label, label);
    drop_at(&mut ui, to);
    assert_eq!(on_panel(&ui, &label), Some(outline));
    assert_eq!(ui.app().drop_marks(), DropMarks::default());
}

/// Two moves inside one cell give the same outline, and each move still
/// asks for a frame, since the ghost follows the pointer. Time passing
/// with no move changes nothing: no mark of the drag animates.
#[test]
fn the_outline_moves_in_whole_units_and_nothing_animates() {
    let mut ui = open(&with_panel(&patch(false), PANEL));
    let (knob, _) = free_control(&mut ui);
    let to = in_pane(&mut ui, (23.5, 9.5));
    begin_drag(&mut ui, knob, to);
    let unit = kudelma_canvas::GRID * ui.pane().expect("the pane").camera.zoom;
    let ghost = ui.app().drop_marks().ghost.expect("a ghost").rect;
    let size = (ghost.width / unit, ghost.height / unit);
    // Both ask for the corner (20, 5).
    let first = in_pane(&mut ui, (20.0 + size.0 / 2.0, 5.0 + size.1 / 2.0));
    let second = in_pane(&mut ui, (20.3 + size.0 / 2.0, 5.3 + size.1 / 2.0));
    ui.move_to(first);
    let before = ui.app().drop_marks();
    let redraws = ui.runtime().counts().redraws;
    ui.move_to(second);
    let after = ui.app().drop_marks();
    assert!(before.place.is_some(), "the cell has an outline");
    assert_eq!(after.place, before.place, "one cell, one outline");
    assert_ne!(after.ghost, before.ghost, "the ghost follows the pointer");
    assert!(ui.runtime().counts().redraws > redraws, "the move asks for a frame");
    ui.wait(std::time::Duration::from_secs(1));
    let _ = ui.redraw();
    assert_eq!(ui.app().drop_marks(), after, "nothing moves with time");
    drop_at(&mut ui, second);
}

/// The ghost is the widget's size at the pane's zoom, and the outline's
/// width is the same 2 pixels on screen at zoom 1 and zoom 2.
#[test]
fn the_ghost_follows_the_zoom_and_the_outline_does_not() {
    let mut ui = open(&with_panel(&patch(false), PANEL));
    // A large window, so the Transport's tile is still on the canvas.
    ui.resize(4000.0, 1800.0);
    let _ = ui.redraw();
    let mut ghosts = Vec::new();
    for zoom in [1.0, 2.0] {
        ui.zoom_canvas(zoom);
        let pane = ui.pane().expect("the pane").camera.zoom;
        assert!((pane - zoom).abs() < 1e-3, "the pane is at {pane}");
        let (knob, _) = free_control(&mut ui);
        let to = in_pane(&mut ui, (16.5, 4.5));
        begin_drag(&mut ui, knob, to);
        let marks = ui.app().drop_marks();
        let mut recorder = kudelma_ui::paint::testing::Recorder::default();
        crate::pane::edit::expose::paint_drop(&marks, &mut recorder);
        // The outline is the edged quad in `control_edge`; its ring under it
        // is in the panel's fill.
        let edge = crate::canvas::canvas_style().surfaces.control_edge;
        let outline = (recorder.painted.iter())
            .find_map(|painted| match painted {
                Painted::Quad(quad) if quad.border_width > 0.0 && quad.border == edge => Some(quad.border_width),
                _ => None,
            })
            .expect("the outline");
        assert!((outline - 2.0).abs() <= 0.1, "{outline} px at zoom {zoom}");
        ghosts.push(marks.ghost.expect("a ghost").rect.size());
        let _ = ui.tap(Key::Escape, Modifiers::platform_shortcut());
        ui.release();
        let _ = ui.hold(Modifiers::NONE);
        let _ = ui.redraw();
    }
    assert!((ghosts[1].width - 2.0 * ghosts[0].width).abs() < 1e-3, "{ghosts:?}");
    assert!((ghosts[1].height - 2.0 * ghosts[0].height).abs() < 1e-3, "{ghosts:?}");
}

/// The ghost is painted first and the outline over it, so the ghost
/// never hides the outline, and the arrow sits on the outline's top-left
/// corner, outside it, on a ring in the panel's fill.
#[test]
fn the_outline_and_its_arrow_are_painted_over_the_ghost() {
    let mut ui = open(&with_panel(&patch(false), PANEL));
    let (knob, label) = free_control(&mut ui);
    // The ghost over its own place: the pointer in the place's middle.
    let to = in_pane(&mut ui, (23.5, 9.5));
    begin_drag(&mut ui, knob, to);
    let marks = ui.app().drop_marks();
    let place = marks.place.as_ref().expect("an outline").rect;
    let mut recorder = kudelma_ui::paint::testing::Recorder::default();
    crate::pane::edit::expose::paint_drop(&marks, &mut recorder);
    let at = |find: &dyn Fn(&Painted) -> bool| recorder.painted.iter().position(find).expect("painted");
    let label_at = at(&|painted| painted.as_text() == Some(label.as_str()));
    let edged: Vec<usize> = (recorder.painted.iter().enumerate())
        .filter(|(_, painted)| matches!(painted, Painted::Quad(quad) if quad.border_width > 0.0))
        .map(|(at, _)| at)
        .collect();
    let [outline_ring_at, outline_at] = edged[..] else {
        panic!("a ring and an outline: {:?}", recorder.painted)
    };
    let icons: Vec<usize> = (recorder.painted.iter().enumerate())
        .filter(|(_, painted)| matches!(painted, Painted::Icon(_)))
        .map(|(at, _)| at)
        .collect();
    let [ring_at, arrow_at] = icons[..] else {
        panic!("a ring and an arrow: {:?}", recorder.painted)
    };
    assert!(
        label_at < outline_ring_at && outline_ring_at < outline_at && outline_at < ring_at && ring_at < arrow_at,
        "{:?}",
        recorder.painted
    );
    let (Painted::Icon(ring), Painted::Icon(arrow)) = (&recorder.painted[ring_at], &recorder.painted[arrow_at]) else {
        unreachable!("found as icons")
    };
    assert_eq!(
        (arrow.rect.x + arrow.rect.width, arrow.rect.y + arrow.rect.height),
        (place.x, place.y),
        "the arrow's point is on the corner"
    );
    // The ring is the arrow's own shape in the panel's fill, with a line on
    // its edge, so the ghost's dashes never touch the arrow.
    let style = crate::canvas::canvas_style();
    assert_eq!(ring.rect, arrow.rect);
    assert_eq!(ring.colour, style.surfaces.tile);
    assert_eq!(ring.stroke, style.canvas.panel_edit.drop_ring);
    assert_eq!((ring.icon.stroke, ring.icon.fill), (arrow.icon.fill, arrow.icon.fill));
    assert_ne!(ring.icon.fill, "", "the arrow is a filled shape");
    // The outline's ring is in the panel's fill too, and shows half its
    // width on each side of the outline: outside it and inside it.
    let (Painted::Quad(outline_ring), Painted::Quad(outline)) =
        (&recorder.painted[outline_ring_at], &recorder.painted[outline_at])
    else {
        unreachable!("found as quads")
    };
    assert_eq!(outline_ring.border, style.surfaces.tile);
    assert_eq!(outline.rect, place);
    let half = style.canvas.panel_edit.drop_ring / 2.0;
    let outside = outline.rect.x - outline_ring.rect.x;
    let inner = |quad: &kudelma_ui::paint::Quad| quad.rect.x + quad.border_width;
    let inside = inner(outline_ring) - inner(outline);
    assert_eq!((outside, inside), (half, half), "the ring shows on both sides");
    assert_eq!(outline_ring.rect, outline.rect.expand(half));
    drop_at(&mut ui, to);
}

/// Where nothing fits there is no outline, and over the pane the pointer
/// is the not-allowed one. Off the pane it is the canvas's again.
#[test]
fn where_nothing_fits_there_is_no_outline_and_the_pointer_says_so() {
    let full = r#"panel: Some(Panel(
        size: (64, 64),
        widgets: [Widget(kind: Scope, at: (0, 0), bind: "Wave", size: Some((64, 64)))],
    )),
)"#;
    let mut ui = open(&with_panel(&patch(false), full));
    ui.resize(3200.0, 900.0);
    let _ = ui.redraw();
    let (knob, _) = free_control(&mut ui);
    let to = in_pane(&mut ui, (2.0, 2.0));
    begin_drag(&mut ui, knob, to);
    assert_eq!(ui.app().drop_marks().place, None);
    assert_eq!(ui.runtime().cursor(), Some(Cursor::NotAllowed));
    ui.move_to(knob);
    assert_ne!(ui.runtime().cursor(), Some(Cursor::NotAllowed));
    drop_at(&mut ui, knob);
}

/// Over a knob that is exposed already, the outline is round its widget,
/// where the drop puts the focus, and the pointer is not the not-allowed
/// one. The outline sits `drop_clear` outside the widget, so it never lands
/// on the widget's selected edge.
#[test]
fn over_an_exposed_knob_the_outline_is_round_its_widget() {
    let mut ui = open(&patch(false));
    let knob = exposed_knob(&mut ui, "Cutoff");
    let to = in_pane(&mut ui, (1.0, 1.0));
    begin_drag(&mut ui, knob, to);
    let (x, y, w, h) = on_panel(&ui, "Cutoff").expect("its widget");
    let corner = in_pane(&mut ui, (x as f32, y as f32));
    let unit = kudelma_canvas::GRID * ui.pane().expect("the pane").camera.zoom;
    let widget = kudelma_ui_core::Rect::new(corner, kudelma_ui_core::Size::new(w as f32 * unit, h as f32 * unit));
    let clear = crate::canvas::canvas_style().canvas.panel_edit.drop_clear;
    let place = ui.app().drop_marks().place.expect("an outline").rect;
    let want = widget.expand(clear);
    for (got, want) in [
        (place.x, want.x),
        (place.y, want.y),
        (place.width, want.width),
        (place.height, want.height),
    ] {
        assert!((got - want).abs() < 1e-3, "{place:?} is {want:?}");
    }
    assert_ne!(ui.runtime().cursor(), Some(Cursor::NotAllowed));
    drop_at(&mut ui, to);
}

/// An Undo during the drag ends it: the outline and the ghost go at once,
/// since the drop would place nothing.
#[test]
fn after_an_undo_during_the_drag_nothing_shows() {
    let mut ui = open(&patch(false));
    let (knob, label) = free_control(&mut ui);
    let to = in_pane(&mut ui, (1.0, 1.0));
    key_drag(&mut ui, knob, to);
    assert!(on_panel(&ui, &label).is_some());
    ui.send(Message::Undo);
    let _ = ui.redraw();
    begin_drag(&mut ui, knob, to);
    assert!(ui.app().drop_marks().place.is_some(), "an outline before the undo");
    ui.send(Message::Redo);
    let _ = ui.redraw();
    assert_eq!(ui.app().drop_marks(), DropMarks::default());
    drop_at(&mut ui, to);
}

/// The zoom key pressed during the drag (the shortcut key is held already)
/// zooms the canvas, and the pane with it. The pointer is still, but it is
/// over another cell of the panel now, so the outline is worked out again
/// for that cell, and a release with no move lands where the outline is.
/// A wheel turn cannot move the pane during the drag: the canvas the drag
/// began on holds the pointer, and it is not over it.
#[test]
fn the_outline_follows_the_pane_when_it_zooms_during_the_drag() {
    zoom_during_the_drag(false);
}

/// The same in Edit, which takes only some of the pane's events: the
/// camera's is one of them.
#[test]
fn in_edit_the_outline_follows_the_pane_when_it_zooms_during_the_drag() {
    zoom_during_the_drag(true);
}

/// Zooms during an expose drag, in Edit when `edit`, and lets go with no
/// move: the outline is on the cells now under the pointer, and the drop
/// lands on it.
fn zoom_during_the_drag(edit: bool) {
    let mut ui = open(&with_panel(&patch(false), PANEL));
    if edit {
        turn_on(&mut ui);
    }
    // A large window, so the Transport's tile is still on the canvas.
    ui.resize(4000.0, 1800.0);
    // At 100%, so one step in zooms the pane too: it holds at 100% while
    // the canvas is further out.
    ui.zoom_canvas(1.0);
    let (knob, label) = free_control(&mut ui);
    let to = in_pane(&mut ui, (23.5, 9.5));
    begin_drag(&mut ui, knob, to);
    let zoom = ui.pane().expect("the pane").camera.zoom;
    let cells = whole(outlined(&mut ui).expect("an outline"));
    let _ = ui.tap(Key::Character('='), Modifiers::platform_shortcut());
    let _ = ui.redraw();
    let zoomed = ui.pane().expect("the pane").camera.zoom;
    assert!(zoomed > zoom, "the pane zoomed: {zoom} to {zoomed}");
    let now = whole(outlined(&mut ui).expect("an outline"));
    assert_ne!(now, cells, "the pointer is over other cells now");
    // Let go where the pointer is, with no move first.
    ui.release();
    let _ = ui.hold(Modifiers::NONE);
    let _ = ui.redraw();
    assert_eq!(on_panel(&ui, &label), Some(now), "the drop lands on the outline");
}

/// Holds the shortcut key with the pointer on `at` until the hint is due,
/// with no move, as the window's timer wakes the app (panels.md, Expose by
/// drag, How a player finds it).
fn hold_for_hint(ui: &mut Ui, at: Point) {
    let _ = ui.move_to(at);
    let _ = ui.hold(Modifiers::platform_shortcut());
    let _ = ui.wake_after(kudelma_canvas::HINT_DELAY);
}

/// With the pane open, the key held half a second over a knob that is not
/// exposed shows the grab hand and says how to expose it. Before that and
/// after the key is let go, neither shows. A screen reader hears nothing
/// of it.
#[test]
fn the_held_key_says_how_to_expose_a_knob() {
    let mut ui = open(&patch(false));
    let mut listener = Listener::starts(&mut ui);
    let (knob, label) = free_control(&mut ui);
    let _ = ui.move_to(knob);
    let before = status(&ui);
    let _ = ui.hold(Modifiers::platform_shortcut());
    let _ = ui.wake_after(kudelma_canvas::HINT_DELAY / 2);
    assert_eq!(status(&ui), before, "the hint waits half a second");
    assert_ne!(ui.runtime().cursor(), Some(Cursor::Grab));
    let _ = ui.wake_after(kudelma_canvas::HINT_DELAY / 2);
    let hint = format!("Drag to the panel to expose {label}");
    assert_eq!(status(&ui), hint);
    assert_eq!(ui.runtime().cursor(), Some(Cursor::Grab));
    let heard = listener.hears(&mut ui);
    assert!(!heard.contains(&hint), "{heard:?}");
    let _ = ui.hold(Modifiers::NONE);
    assert_eq!(status(&ui), before);
    assert_ne!(ui.runtime().cursor(), Some(Cursor::Grab));
}

/// Over a knob that is exposed already, the hint says so.
#[test]
fn over_an_exposed_knob_the_hint_says_it_is_there() {
    let mut ui = open(&patch(false));
    let knob = exposed_knob(&mut ui, "Cutoff");
    hold_for_hint(&mut ui, knob);
    assert_eq!(status(&ui), ALREADY);
    assert_eq!(ui.runtime().cursor(), Some(Cursor::Grab));
}

/// With the pane closed the held key gives no hint.
#[test]
fn with_the_pane_closed_the_held_key_gives_no_hint() {
    let mut ui = Ui::with_app(app_of(&patch(false)));
    ui.resize(1800.0, 900.0);
    let _ = ui.redraw();
    let (knob, _) = free_control(&mut ui);
    let _ = ui.move_to(knob);
    let before = status(&ui);
    let _ = ui.hold(Modifiers::platform_shortcut());
    let _ = ui.wake_after(kudelma_canvas::HINT_DELAY);
    assert_eq!(ui.app().session.pane.hint, None, "the canvas reports none");
    assert_eq!(status(&ui), before);
    assert_ne!(ui.runtime().cursor(), Some(Cursor::Grab));
}

/// The hint never replaces a warning.
#[test]
fn the_hint_never_replaces_a_warning() {
    let mut ui = open(&patch(false));
    let (knob, _) = free_control(&mut ui);
    ui.app_mut().alerts.warn("The device stopped");
    hold_for_hint(&mut ui, knob);
    assert!(ui.app().alerts.expose_hint.is_some(), "the hint is there");
    assert_eq!(status(&ui), "The device stopped");
}

/// A result that is spoken while the key is held, such as a save the
/// player waited for, takes the line from the hint, and a screen reader
/// hears it there (panels.md, Expose by drag, How a player finds it).
#[test]
fn a_spoken_result_takes_the_line_from_the_hint() {
    let mut ui = open(&patch(false));
    let (knob, label) = free_control(&mut ui);
    hold_for_hint(&mut ui, knob);
    assert_eq!(status(&ui), format!("Drag to the panel to expose {label}"));
    let mut listener = Listener::starts(&mut ui);
    let _ = listener.hears(&mut ui);
    // What a save the player waited for says.
    ui.app_mut().alerts.announce("Saved");
    let _ = ui.redraw();
    assert_eq!(status(&ui), "Saved", "on the line");
    assert_eq!(listener.hears(&mut ui), ["Saved"], "in the node, spoken");
    assert_eq!(ui.runtime().cursor(), Some(Cursor::Grab), "the key is still held");
}

/// After a spoken result, the hint comes back when the pointer is held over
/// another control, whose hint has new words.
#[test]
fn new_words_bring_the_hint_back() {
    let mut ui = open(&patch(false));
    let (knob, _) = free_control(&mut ui);
    hold_for_hint(&mut ui, knob);
    ui.app_mut().alerts.announce("Saved");
    // The end of the update the result came in.
    ui.app_mut().refresh_expose_hint();
    let _ = ui.redraw();
    assert_eq!(status(&ui), "Saved");
    let other = exposed_knob(&mut ui, "Cutoff");
    hold_for_hint(&mut ui, other);
    assert_eq!(status(&ui), ALREADY, "the new words show");
}

/// After a spoken result, the same words do not bring the hint back: a
/// move on the same control, and time passing, leave the result. Holding
/// the key anew does.
#[test]
fn the_same_words_do_not_bring_the_hint_back() {
    let mut ui = open(&patch(false));
    let (knob, label) = free_control(&mut ui);
    hold_for_hint(&mut ui, knob);
    ui.app_mut().alerts.announce("Saved");
    let _ = ui.redraw();
    let _ = ui.move_to(Point::new(knob.x + 1.0, knob.y));
    let _ = ui.wake_after(kudelma_canvas::HINT_DELAY);
    // The words are worked out again after every update: the same ones.
    ui.app_mut().refresh_expose_hint();
    assert!(ui.app().alerts.expose_hint.is_some(), "the key is still held there");
    assert_eq!(status(&ui), "Saved", "the same words stay under the result");
    let _ = ui.hold(Modifiers::NONE);
    hold_for_hint(&mut ui, Point::new(knob.x + 1.0, knob.y));
    assert_eq!(
        status(&ui),
        format!("Drag to the panel to expose {label}"),
        "a new hold brings it back"
    );
}

/// The words follow the patch while the key stays held: after a drop the
/// knob is on the panel already. An Undo with the key held keeps the line
/// for its own words, which a screen reader hears, and a later move to
/// another control brings the hint back (panels.md, Expose by drag, How a
/// player finds it).
#[test]
fn the_hint_follows_an_undo_while_the_key_is_held() {
    let mut ui = open(&patch(false));
    let (knob, label) = free_control(&mut ui);
    hold_for_hint(&mut ui, knob);
    assert_eq!(status(&ui), format!("Drag to the panel to expose {label}"));
    // Dropped on the pane with the key still held, then back on the knob.
    let cell = in_pane(&mut ui, (1.0, 1.0));
    let _ = ui.drag(knob, cell, 8);
    let _ = ui.redraw();
    assert!(on_panel(&ui, &label).is_some(), "it is exposed");
    let _ = ui.move_to(knob);
    assert_eq!(status(&ui), format!("{label} is on the panel already"));
    let mut listener = Listener::starts(&mut ui);
    let _ = listener.hears(&mut ui);
    let _ = ui.tap(Key::Character('z'), Modifiers::platform_shortcut());
    assert_eq!(on_panel(&ui, &label), None, "the Undo took it back");
    let undone = status(&ui);
    assert!(undone.starts_with("Undo"), "the Undo's words keep the line: {undone}");
    assert_eq!(listener.hears(&mut ui), [undone], "and are spoken");
    let other = exposed_knob(&mut ui, "Cutoff");
    let _ = ui.move_to(other);
    assert_eq!(status(&ui), ALREADY, "a later move brings the hint back");
}

/// A control that cannot be exposed gets no hint: its drag says why once
/// it begins. A tile that is not there stands in for one here, since the
/// test patch has no such control.
#[test]
fn a_control_that_cannot_be_exposed_gets_no_hint() {
    let mut ui = open(&patch(false));
    ui.app_mut().session.pane.hint = Some((999, vec![0]));
    ui.app_mut().refresh_expose_hint();
    assert_eq!(ui.app().alerts.expose_hint, None);
    assert_ne!(ui.runtime().cursor(), Some(Cursor::Grab));
}

/// A spectrum on the canvas: its widget is a face, which a drag with the
/// key does not take.
const SPECTRUM: u32 = 7;
/// An XY scope on the canvas: a drag with the key takes it, but it cannot
/// be exposed.
const XY: u32 = 8;

/// [`patch`] with a spectrum and an XY scope on the canvas, as modules
/// [`SPECTRUM`] and [`XY`].
fn with_displays() -> String {
    patch(false).replacen(
        r#"PatchModule(id: 2, kind: "core.filter.multimode@2","#,
        r#"PatchModule(id: 7, kind: "core.display.spectrum@1", position: Some((900.0, 300.0))),
        PatchModule(id: 8, kind: "core.display.xy@1", position: Some((900.0, 600.0))),
        PatchModule(id: 2, kind: "core.filter.multimode@2","#,
        1,
    )
}

/// The index of the first widget of tile `module` that `is` picks.
fn widget_where(ui: &Ui, module: u32, is: impl Fn(&WidgetKind) -> bool) -> usize {
    (ui.app().session.controller.graph().node(ModuleId(module)))
        .and_then(|node| (node.descriptor.panel.widgets.iter()).position(|widget| is(&widget.kind)))
        .expect("the widget")
}

/// The hover text's expose tip, as the app's canvas would show it on
/// widget `widget` of tile `module`.
fn tip_on(ui: &Ui, module: u32, widget: usize) -> Option<String> {
    let model = ui.app().canvas_model();
    model
        .expose_tip_for(kudelma_canvas::HoverTarget::Control(module, widget))
        .map(str::to_owned)
}

/// While the pane is open, the hover text ends with the expose tip only
/// where a drag with the key would expose something new: on a knob that is
/// not exposed. A spectrum, an XY scope, which cannot be exposed, and a
/// knob exposed already have none. With the pane closed nothing has it
/// (panels.md, Expose by drag, How a player finds it).
#[test]
fn the_expose_tip_shows_only_where_a_drag_exposes_something_new() {
    let mut ui = open(&with_displays());
    let knob = widget_where(&ui, TRANSPORT, |kind| matches!(kind, WidgetKind::Number { .. }));
    assert!(
        !ui.app()
            .ui_snapshot()
            .tiles
            .iter()
            .any(|tile| tile.id == TRANSPORT && tile.widgets.get(knob).is_some_and(|widget| widget.exposed))
    );
    let spectrum = widget_where(&ui, SPECTRUM, |_| true);
    let xy = widget_where(&ui, XY, |kind| matches!(kind, WidgetKind::XyScope { .. }));
    let cutoff = widget_of(&ui, SVF, "cutoff");
    assert_eq!(tip_on(&ui, TRANSPORT, knob).as_deref(), Some(EXPOSE_TIP), "a free knob");
    assert_eq!(tip_on(&ui, SPECTRUM, spectrum), None, "a spectrum");
    assert_eq!(tip_on(&ui, XY, xy), None, "an XY scope");
    assert_eq!(tip_on(&ui, SVF, cutoff), None, "an exposed knob");
    let note = (ui.app().session.scene.module(SVF))
        .and_then(|tile| tile.panel.widgets.get(cutoff))
        .and_then(|widget| widget.hover.note.clone());
    assert_eq!(note.as_deref(), Some("Exposed as Cutoff"), "it keeps its note");
    crate::pane::tests::toggle(&mut ui);
    assert!(!ui.app().pane_open);
    assert_eq!(tip_on(&ui, TRANSPORT, knob), None, "the pane is closed");
}

/// The tip names the shortcut key of the system: Cmd on macOS, Ctrl where
/// the key is Ctrl.
#[test]
fn the_tip_names_the_shortcut_key_of_the_system() {
    let key = if Modifiers::platform_shortcut().meta {
        "Cmd"
    } else {
        "Ctrl"
    };
    assert_eq!(EXPOSE_TIP, format!("{key}-drag to the panel to expose it."));
}

/// The point in the window of the Transport tile's widget of kind `kind`
/// captioned `caption`.
fn transport_box(ui: &mut Ui, kind: &str, caption: &str) -> Point {
    let snapshot = ui.app().ui_snapshot();
    let tile = (snapshot.tiles.iter())
        .find(|tile| tile.id == TRANSPORT)
        .expect("the Transport tile");
    let widget = (tile.widgets.iter())
        .find(|widget| widget.kind == kind && widget.label == caption)
        .unwrap_or_else(|| panic!("no {kind} captioned {caption:?}"));
    let bounds = widget.bounds.expect("its bounds");
    on_canvas(
        ui,
        Point::new(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0),
    )
}

/// The beats and the beat unit, joined on the Transport's tile under
/// "Time", each take their own full name when exposed one at a time: the
/// shared caption and the "/" stay on the tile, where the pair stands
/// together (panel-widgets.md, Joined boxes).
#[test]
fn a_joined_box_exposed_alone_takes_its_own_name() {
    let mut ui = open(&patch(false));
    let beats = transport_box(&mut ui, "number", "Time");
    let to = in_pane(&mut ui, (1.0, 1.0));
    key_drag(&mut ui, beats, to);
    let unit = transport_box(&mut ui, "select", "");
    let to = in_pane(&mut ui, (1.0, 5.0));
    key_drag(&mut ui, unit, to);
    assert!(on_panel(&ui, "Beats per bar").is_some(), "the beats are exposed");
    assert!(on_panel(&ui, "Beat unit").is_some(), "the unit is exposed");
    assert_eq!(on_panel(&ui, "Time"), None);
    let pane = &ui.app().session.pane.scene;
    let panel = &pane.modules().first().expect("the panel's tile").panel;
    let labels: Vec<&str> = panel.widgets.iter().map(|w| w.label.as_str()).collect();
    assert!(
        labels.contains(&"Beats per bar") && labels.contains(&"Beat unit"),
        "{labels:?}"
    );
    assert!(!labels.contains(&"Time"), "{labels:?}");
    assert!(panel.widgets.iter().all(|w| w.joined.is_none()), "no mark on the panel");
}
