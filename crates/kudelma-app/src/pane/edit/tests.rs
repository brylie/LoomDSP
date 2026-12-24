//! Tests for Edit, the mode of the pane that arranges its panel (panels.md,
//! Edit; Arranging).

use super::{NO_VALUES, OFF, ON, edit_id};
use crate::canvas::View;
use crate::pane::tests::{focused, into_panel, patch, status, tap, toggle};
use crate::surface::app_tests::app_of;
use crate::ui_test::Ui;
use crate::{CanvasEvent, Message};
use accesskit::{Action, Role, Toggled};
use kudelma_ui_core::{Key, Modifiers, Point, Rect, UiId};

mod choices;
mod expose;
mod expose_row;
mod focus;
mod header;
mod inspector;
mod keys;
mod menus;
mod panels;
mod pointer;
mod reader;
mod rename;
mod rows;
mod values;
mod work;

/// The Alt key held.
const ALT: Modifiers = Modifiers {
    alt: true,
    ..Modifiers::NONE
};

/// A panel that was arranged by hand: two knobs in a frame, a button, a
/// scope, which can grow, and a label.
const PANEL: &str = r#"panel: Some(Panel(
        size: (30, 12),
        widgets: [
            Widget(kind: Knob, at: (1, 2), bind: "Cutoff"),
            Widget(kind: Knob, at: (5, 2), bind: "Resonance"),
            Widget(kind: Button, at: (12, 0), bind: "Gate"),
            Widget(kind: Scope, at: (19, 0), bind: "Wave", size: Some((8, 6))),
        ],
        frames: [Frame(at: (0, 0), size: (10, 6), title: Some("Filter"))],
        labels: [Label(at: (12, 8), text: "Voice one")],
    )),
)"#;

/// The front panel of `text`, which says `panel`.
fn with_panel(text: &str, panel: &str) -> String {
    let text = text
        .replacen(
            r#"PatchModule(id: 2, kind: "core.filter.multimode@2","#,
            r#"PatchModule(id: 6, kind: "core.display.scope@1", position: Some((600.0, 300.0))),
            PatchModule(id: 2, kind: "core.filter.multimode@2","#,
            1,
        )
        .replace(
            r#"Exposed(name: "Gate", module: 3, param: "on"),"#,
            r#"Exposed(name: "Gate", module: 3, param: "on"),
            Exposed(name: "Wave", module: 6, output: "out"),"#,
        );
    format!("{}{panel}", text.strip_suffix(')').expect("the end"))
}

/// A window wide enough for the whole pane, with it open in Play.
fn open(text: &str) -> Ui {
    let mut ui = Ui::with_app(app_of(text));
    ui.resize(1800.0, 900.0);
    let _ = ui.redraw();
    toggle(&mut ui);
    ui
}

/// Turns Edit on by its button, which keeps the focus.
fn turn_on(ui: &mut Ui) {
    click_on(ui, &edit_id());
    assert!(ui.app().panel_edited());
}

/// A press and a release of the pointer on the element `id`.
fn click_on(ui: &mut Ui, id: &UiId) {
    let at = ui.field(id);
    click(ui, at);
}

/// A press and a release of the pointer at `at`.
fn click(ui: &mut Ui, at: Point) {
    ui.move_to(at);
    ui.press();
    ui.release();
    let _ = ui.redraw();
}

/// The pane in Edit on [`PANEL`].
fn arranged() -> Ui {
    let mut ui = open(&with_panel(&patch(false), PANEL));
    turn_on(&mut ui);
    ui
}

/// The pane in Edit on a panel that is derived.
fn derived() -> Ui {
    let mut ui = open(&patch(false));
    turn_on(&mut ui);
    ui
}

/// What the status line shows of an item: its place on the grid.
fn area(ui: &Ui, said: &str) -> (i64, i64, i64, i64) {
    items(ui)
        .into_iter()
        .find(|item| item.said == said)
        .unwrap_or_else(|| panic!("no item {said}"))
        .area
}

/// The items Edit shows.
fn items(ui: &Ui) -> Vec<crate::snapshot::EditItemShown> {
    let pane = ui.app().ui_snapshot().pane.expect("the pane");
    pane.edit.expect("Edit is on").items
}

/// What the items are called, in reading order.
fn said(ui: &Ui) -> Vec<String> {
    items(ui).into_iter().map(|item| item.said).collect()
}

/// What is selected.
fn selected(ui: &Ui) -> Vec<String> {
    let items = items(ui).into_iter().filter(|item| item.selected);
    items.map(|item| item.said).collect()
}

/// The UI ID of the item `said`.
fn id_of(ui: &Ui, said: &str) -> UiId {
    let item = items(ui).into_iter().find(|item| item.said == said);
    item.unwrap_or_else(|| panic!("no item {said}")).id
}

/// Where the item `said` is in the window.
fn place(ui: &mut Ui, said: &str) -> Rect {
    let edit = &ui.app().session.pane.edit;
    let item = edit.items.iter().find(|item| item.said() == said);
    let bounds = item.unwrap_or_else(|| panic!("no item {said}")).bounds;
    ui.pane().expect("the pane").rect_to_window(bounds)
}

/// One grid unit in the window, in pixels.
fn unit(ui: &mut Ui) -> f32 {
    kudelma_canvas::GRID * ui.pane().expect("the pane").camera.zoom
}

/// Where to take hold of a part: the middle of a widget or a label, and the
/// left border of a frame.
fn hold(ui: &mut Ui, said: &str) -> Point {
    let bounds = place(ui, said);
    if said.ends_with("frame") {
        Point::new(bounds.x + 1.0, bounds.y + bounds.height * 0.75)
    } else {
        bounds.center()
    }
}

/// Clicks the item `said`.
fn pick(ui: &mut Ui, said: &str) {
    let at = hold(ui, said);
    click(ui, at);
}

/// Adds the item `said` to the selection with Shift and a click.
fn add(ui: &mut Ui, said: &str) {
    let _ = ui.hold(Modifiers::SHIFT);
    pick(ui, said);
    let _ = ui.hold(Modifiers::NONE);
}

/// Drags the item `said` by `by` grid units.
fn drag(ui: &mut Ui, said: &str, by: (f32, f32)) {
    let from = hold(ui, said);
    let unit = unit(ui);
    let to = Point::new(from.x + by.0 * unit, from.y + by.1 * unit);
    ui.drag(from, to, 6);
    let _ = ui.redraw();
}

/// How many steps Undo has.
fn steps(ui: &Ui) -> usize {
    ui.app().session.edits.history.len()
}

/// Waits until quick presses of an arrow are a step.
fn rest(ui: &mut Ui) {
    let _ = ui.wake_after(std::time::Duration::from_millis(510));
    let _ = ui.redraw();
}

/// Presses `key` as a step of its own.
fn step(ui: &mut Ui, key: Key, modifiers: Modifiers) {
    tap(ui, key, modifiers);
    rest(ui);
}

/// The name of the step that Undo takes back.
fn step_name(ui: &Ui) -> String {
    let history = &ui.app().session.edits.history;
    history.undo_step().expect("a step").name().to_string()
}

/// Presses the keys of a command: Cmd, or Ctrl, and `key`.
fn shortcut(ui: &mut Ui, key: char) {
    tap(ui, Key::Character(key), Modifiers::platform_shortcut());
}

/// Goes by Tab to the item `said`, from the pane's first item.
fn tab_to(ui: &mut Ui, said: &str) {
    into_panel(ui);
    for _ in 0..40 {
        if focused(ui) == said {
            return;
        }
        tap(ui, Key::Tab, Modifiers::NONE);
    }
    panic!("Tab never reached {said}");
}

/// The toggle turns Edit on and off and keeps the focus, what it says is
/// said, and the header shows it: the title's end, a pressed button, and a
/// second row.
#[test]
fn the_toggle_turns_edit_on_and_off() {
    let mut ui = open(&with_panel(&patch(false), PANEL));
    let shows = |ui: &mut Ui, text: &str| ui.text(text).is_some();
    let toggle_node = |ui: &mut Ui| {
        let tree = ui.a11y_tree();
        let node = tree.node_by_id(&edit_id());
        assert_eq!((node.role(), node.name()), (Role::Button, Some("Edit panel")));
        node.toggled()
    };
    assert_eq!(toggle_node(&mut ui), Some(Toggled::False));
    assert!(!shows(&mut ui, "Arrange"));
    turn_on(&mut ui);
    assert_eq!(status(&ui), ON);
    assert_eq!(ui.runtime().focused(), Some(&edit_id()));
    assert_eq!(toggle_node(&mut ui), Some(Toggled::True));
    assert!(shows(&mut ui, "Panel: Untitled (editing)"));
    for button in ["Arrange", "Label", "Frame"] {
        assert!(shows(&mut ui, button), "{button}");
    }
    tap(&mut ui, Key::Space, Modifiers::NONE);
    assert!(!ui.app().panel_edited());
    assert_eq!(status(&ui), OFF);
    assert_eq!(ui.runtime().focused(), Some(&edit_id()));
    assert_eq!(toggle_node(&mut ui), Some(Toggled::False));
    assert!(!shows(&mut ui, "Arrange"));
    assert!(shows(&mut ui, "Panel: Untitled"));
}

/// Edit is turned off by a closed pane, another level, New, and Open. New and
/// Open put another session in place, which starts in Play.
#[test]
fn edit_ends_with_the_pane_the_level_and_the_patch() {
    type End = fn(&mut Ui);
    let ends: [(&str, End); 4] = [
        ("level", |ui| {
            ui.send(Message::OpenLevel(kudelma_patch::ModulePath::top(1)));
        }),
        ("closed", |ui| ui.send(Message::TogglePane)),
        ("New", |ui| assert!(ui.app_mut().replace(crate::Source::Empty))),
        ("Open", |ui| {
            let path = crate::ui_test::example_copy("subtractive.ron");
            assert!(ui.app_mut().replace(crate::Source::File(&path)));
        }),
    ];
    for (name, end) in ends {
        let mut ui = arranged();
        pick(&mut ui, "Cutoff, knob");
        end(&mut ui);
        let _ = ui.redraw();
        if !ui.app().pane_open {
            toggle(&mut ui);
        }
        assert!(!ui.app().panel_edited(), "{name}");
        assert!(ui.app().session.pane.edit.marks().is_none(), "{name}");
    }
}

/// Turning Edit on ends what is held in the pane: a button that is down, and
/// a field that is typed in. Turning it off ends a drag, whose step is kept.
#[test]
fn turning_edit_on_or_off_ends_what_is_held() {
    let mut ui = open(&with_panel(&patch(false), PANEL));
    let at = ui.pane_control("Gate");
    ui.move_to(at);
    ui.press();
    assert_eq!(crate::pane::tests::value(&ui, 3, "hold"), 1.0);
    ui.send(Message::PanelEdit(super::Message::Toggle));
    let _ = ui.redraw();
    assert_eq!(crate::pane::tests::value(&ui, 3, "hold"), 0.0, "the button lets go");
    ui.release();
    ui.send(Message::PanelEdit(super::Message::Toggle));
    let _ = ui.redraw();
    into_panel(&mut ui);
    ui.typewrite("5");
    assert!(ui.places().typed.is_some(), "a field is open");
    ui.send(Message::PanelEdit(super::Message::Toggle));
    let _ = ui.redraw();
    assert!(ui.places().typed.is_none(), "the field is gone");
    let before = steps(&ui);
    let from = hold(&mut ui, "Gate, button");
    let unit = unit(&mut ui);
    ui.move_to(from);
    ui.press();
    ui.move_to(Point::new(from.x, from.y + 3.0 * unit));
    let _ = ui.redraw();
    assert_eq!(area(&ui, "Gate, button").1, 3);
    ui.send(Message::PanelEdit(super::Message::Toggle));
    let _ = ui.redraw();
    assert_eq!(steps(&ui), before + 1, "the drag is a step");
    ui.move_to(Point::new(from.x, from.y + 5.0 * unit));
    ui.release();
    let _ = ui.redraw();
    turn_on(&mut ui);
    assert_eq!(area(&ui, "Gate, button").1, 3, "and has ended");
    assert_eq!(steps(&ui), before + 1);
}

/// What the pane draws in Edit: the canvas gets a mark for each item, the
/// selected ones, and the focused one, which shows its ring only where the
/// keys put the focus there.
#[test]
fn each_item_has_its_marks() {
    let mut ui = arranged();
    let marks = |ui: &Ui| {
        let marks = ui.app().session.pane.edit.marks().expect("marks");
        let of = |mark: fn(&kudelma_canvas::EditItem) -> bool| marks.items.iter().filter(|item| mark(item)).count();
        (
            marks.items.len(),
            of(|item| item.selected),
            of(|item| item.focused),
            of(|item| item.grows),
        )
    };
    assert_eq!(marks(&ui), (6, 0, 0, 2), "the scope and the frame can grow");
    pick(&mut ui, "Cutoff, knob");
    add(&mut ui, "Filter, frame");
    assert_eq!(marks(&ui), (6, 2, 0, 2), "no ring from the pointer");
    tap(&mut ui, Key::Tab, Modifiers::NONE);
    assert_eq!(marks(&ui), (6, 2, 1, 2));
}

/// A label and a frame whose file gave them no key get one, and the items
/// are named for a screen reader by what they show and what they are.
#[test]
fn items_are_called_by_what_they_show() {
    let ui = arranged();
    assert_eq!(
        said(&ui),
        [
            "Filter, frame",
            "Cutoff, knob",
            "Resonance, knob",
            "Gate, button",
            "Wave, scope",
            "Voice one, label",
        ]
    );
    let untitled = PANEL.replace(r#"title: Some("Filter")"#, "title: None");
    let mut ui = open(&with_panel(&patch(false), &untitled));
    turn_on(&mut ui);
    assert_eq!(said(&ui)[0], "Frame, no title");
}
