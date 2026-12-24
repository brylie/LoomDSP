//! Tests of a crossing grid driven by real input: the pointer and the keys
//! on the Matrix's cells, through the app, as a player gives them
//! (panel-widgets.md, Crossing grid).

use super::tests::{GRID, steps, value, with_matrix};
use crate::ui_test::Ui;
use crate::{Message, learn};
use kudelma_core::param;
use kudelma_modules::route::MATRIX;
use kudelma_ui_core::{Key, Modifiers, Point};

/// The window point at the centre of cell `(row, column)` of the grid,
/// moved by `by` in world units.
pub(super) fn cell(ui: &mut Ui, matrix: u32, (row, column): (usize, usize), by: Point) -> Point {
    ui.centre_on(matrix);
    let rect = ui.control_bounds(matrix, "in1_to_out1");
    let scene = &ui.app().session.scene;
    let widget = &scene.module(matrix).expect("the Matrix's tile").panel.widgets[GRID];
    let kudelma_canvas::WidgetViewKind::Crossings(view) = &widget.kind else {
        panic!("the Matrix's grid is a crossing grid");
    };
    let at = view.cell(row, column);
    // Where the crossing is drawn now, at the grid's rotation.
    let rotation = (ui.app().session.values.get(matrix, GRID))
        .and_then(|value| value.crossings.as_ref())
        .map_or(0, |value| value.turn.rotation);
    let centre = kudelma_canvas::crossing_rect(rect, view, at, rotation, crate::canvas::canvas_style()).center();
    ui.canvas().to_window(Point::new(centre.x + by.x, centre.y + by.y))
}

/// A click on a cell mutes it as one undo step, and a second click
/// unmutes it.
#[test]
fn a_click_on_a_cell_mutes_it() {
    let (mut ui, matrix) = with_matrix();
    let mute = param!(MATRIX, "mute_in2_to_out3");
    let at = cell(&mut ui, matrix, (1, 2), Point::ORIGIN);
    let before = steps(&ui);
    let _ = ui.move_to(at);
    let _ = ui.press();
    let _ = ui.release();
    assert_eq!(value(&ui, matrix, mute), 1.0);
    assert_eq!(steps(&ui), before + 1, "one step");
    ui.wait(std::time::Duration::from_secs(2));
    let _ = ui.press();
    let _ = ui.release();
    assert_eq!(value(&ui, matrix, mute), 0.0);
}

/// A drag up raises the level and leaves the mute, as one undo step;
/// Escape during a drag puts it back and leaves no step. A press soon
/// after a drag is no double-click, so it resets nothing.
#[test]
fn a_drag_sets_the_level_and_escape_puts_it_back() {
    let (mut ui, matrix) = with_matrix();
    let (level, mute) = (param!(MATRIX, "in1_to_out1"), param!(MATRIX, "mute_in1_to_out1"));
    let start = value(&ui, matrix, level);
    let from = cell(&mut ui, matrix, (0, 0), Point::ORIGIN);
    let before = steps(&ui);
    let _ = ui.drag(from, Point::new(from.x, from.y - 40.0), 8);
    assert!(value(&ui, matrix, level) > start, "up raises it");
    assert_eq!(value(&ui, matrix, mute), 0.0, "a drag never mutes");
    assert_eq!(steps(&ui), before + 1, "one step");
    let raised = value(&ui, matrix, level);
    // A frame between the drags, as the window draws: the canvas reads the
    // level it puts back from the values it last drew.
    let _ = ui.redraw();
    let _ = ui.move_to(from);
    let _ = ui.press();
    let _ = ui.move_to(Point::new(from.x, from.y - 60.0));
    let _ = ui.tap(Key::Escape, Modifiers::NONE);
    let _ = ui.release();
    assert_eq!(value(&ui, matrix, level), raised, "Escape puts it back");
    assert_eq!(steps(&ui), before + 1, "and leaves no step");
}

/// A double-click resets the level and the mute together.
#[test]
fn a_double_click_resets_the_crossing() {
    let (mut ui, matrix) = with_matrix();
    let (level, mute) = (param!(MATRIX, "in3_to_out4"), param!(MATRIX, "mute_in3_to_out4"));
    let default = MATRIX.params[level.index()].default;
    let from = cell(&mut ui, matrix, (2, 3), Point::ORIGIN);
    let _ = ui.drag(from, Point::new(from.x, from.y - 30.0), 6);
    ui.app_mut().set_param(matrix, mute.index(), 1.0);
    assert_ne!(value(&ui, matrix, level), default);
    ui.wait(std::time::Duration::from_secs(2));
    let _ = ui.move_to(from);
    for _ in 0..2 {
        let _ = ui.press();
        let _ = ui.release();
    }
    assert_eq!((value(&ui, matrix, level), value(&ui, matrix, mute)), (default, 0.0));
}

/// The keys: Enter goes inside, Enter grabs, the arrows step the level,
/// and Enter lets go, all one undo step; Space mutes; Delete resets the
/// cell and never deletes the module.
#[test]
fn the_keys_grab_step_mute_and_reset_a_cell() {
    let (mut ui, matrix) = with_matrix();
    let (level, mute) = (param!(MATRIX, "in1_to_out2"), param!(MATRIX, "mute_in1_to_out2"));
    let at = cell(&mut ui, matrix, (0, 0), Point::ORIGIN);
    let _ = ui.move_to(at);
    let _ = ui.press();
    let _ = ui.release();
    // The click that focused the grid muted its first cell: unmute it.
    ui.app_mut()
        .set_param(matrix, param!(MATRIX, "mute_in1_to_out1").index(), 0.0);
    let none = Modifiers::NONE;
    let _ = ui.tap(Key::Enter, none);
    let _ = ui.tap(Key::Right, none);
    let start = value(&ui, matrix, level);
    let before = steps(&ui);
    let _ = ui.tap(Key::Enter, none);
    let status = ui.app().alerts.status().to_string();
    assert!(
        status.ends_with(kudelma_canvas::CROSSING_GRAB_HINT),
        "the level's grab line: {status}"
    );
    for _ in 0..3 {
        let _ = ui.tap(Key::Up, none);
    }
    let _ = ui.tap(Key::Enter, none);
    assert!(value(&ui, matrix, level) > start, "the arrows raise it");
    assert_eq!(steps(&ui), before + 1, "the presses are one step");
    let _ = ui.tap(Key::Space, none);
    assert_eq!(value(&ui, matrix, mute), 1.0, "Space mutes");
    let _ = ui.tap(Key::Delete, none);
    let default = MATRIX.params[level.index()].default;
    assert_eq!((value(&ui, matrix, level), value(&ui, matrix, mute)), (default, 0.0));
    let graph = ui.app().session.controller.graph();
    assert!(graph.node(kudelma_core::ModuleId(matrix)).is_some(), "the module stays");
}

/// In learn mode a click, Space, or Enter on the grid arms nothing and
/// changes nothing, and the status line says to use the inspector
/// (panel-widgets.md, Crossing grid, MIDI learn).
#[test]
fn learn_mode_arms_nothing_on_a_cell() {
    let (mut ui, matrix) = with_matrix();
    let mute = param!(MATRIX, "mute_in1_to_out1");
    ui.send(Message::Learn(learn::Message::Toggle));
    let _ = ui.redraw();
    let at = cell(&mut ui, matrix, (0, 0), Point::ORIGIN);
    let _ = ui.move_to(at);
    let _ = ui.press();
    let _ = ui.release();
    let status = |ui: &Ui| ui.app().ui_snapshot().status;
    assert!(ui.app().session.learn.armed().is_none(), "a click arms nothing");
    assert_eq!(value(&ui, matrix, mute), 0.0, "a click mutes nothing");
    assert!(status(&ui).contains("inspector"), "{}", status(&ui));
    for key in [Key::Space, Key::Enter] {
        ui.app_mut().alerts.say(String::new());
        let _ = ui.tap(key, Modifiers::NONE);
        assert!(ui.app().session.learn.armed().is_none(), "{key:?} arms nothing");
        assert_eq!(value(&ui, matrix, mute), 0.0, "{key:?} mutes nothing");
        assert!(status(&ui).contains("inspector"), "{key:?}: {}", status(&ui));
    }
}

/// Right-clicks the window at `at`.
fn right_click(ui: &mut Ui, at: Point) {
    use kudelma_ui_core::{PointerButton, PointerEvent};
    let _ = ui.move_to(at);
    ui.step(&[crate::ui_test::Input::pointer(PointerEvent::Pressed(
        PointerButton::Right,
    ))]);
    ui.step(&[crate::ui_test::Input::pointer(PointerEvent::Released(
        PointerButton::Right,
    ))]);
    let _ = ui.redraw();
}

/// The labels of the open menu.
fn labels(ui: &Ui) -> Vec<String> {
    let menu = ui.app().menu_model().expect("the tile menu");
    menu.items.iter().map(|item| item.label.clone()).collect()
}

/// Picks the open menu's item `label`.
fn pick(ui: &mut Ui, label: &str) {
    let menu = ui.app().menu_model().expect("the tile menu");
    let item = menu.items.into_iter().find(|item| item.label == label);
    let message = item
        .and_then(|item| item.message)
        .unwrap_or_else(|| panic!("no {label}"));
    ui.send(message);
    let _ = ui.redraw();
}

/// A right-click on a cell opens its menu with Set level…, Mute, and Reset
/// to default first, then a line and the tile's items. Mute mutes it and
/// says Unmute next, Reset to default puts it back, each one undo step,
/// and the menu closes (panel-widgets.md, Crossing grid, Context menu).
#[test]
fn a_cell_s_menu_mutes_and_resets_it() {
    let (mut ui, matrix) = with_matrix();
    let mute = param!(MATRIX, "mute_in2_to_out3");
    let at = cell(&mut ui, matrix, (1, 2), Point::ORIGIN);
    right_click(&mut ui, at);
    let shown = labels(&ui);
    let first = shown
        .iter()
        .position(|label| label == super::SET_LEVEL)
        .expect("Set level…");
    assert_eq!(
        shown[first..first + 3],
        [super::SET_LEVEL, "Mute", crate::menus::RESET_CELL]
    );
    let before = steps(&ui);
    pick(&mut ui, "Mute");
    assert_eq!(value(&ui, matrix, mute), 1.0);
    assert_eq!(steps(&ui), before + 1, "one step");
    assert!(ui.app().overlays.tile_menu().is_none(), "the menu closed");
    let level = param!(MATRIX, "in2_to_out3");
    let default = value(&ui, matrix, level);
    ui.app_mut().set_param(matrix, level.index(), 0.25);
    right_click(&mut ui, at);
    assert!(labels(&ui).iter().any(|label| label == "Unmute"));
    let before = steps(&ui);
    pick(&mut ui, crate::menus::RESET_CELL);
    assert_eq!(value(&ui, matrix, mute), 0.0, "the mute resets");
    assert_eq!(value(&ui, matrix, level), default, "and so does the level");
    assert_eq!(steps(&ui), before + 1, "in one step");
}

/// Set level… opens the typed field on the cell with its level in its
/// knob's words; a level typed in dB sets it as one undo step
/// (panel-widgets.md, Crossing grid, Context menu).
#[test]
fn set_level_types_a_crossing_s_level() {
    let (mut ui, matrix) = with_matrix();
    // The control channel's record, which the snapshot reads.
    ui.app_mut().pointer = crate::pointer::Pointer::new(true);
    let level = param!(MATRIX, "in4_to_out1");
    let at = cell(&mut ui, matrix, (3, 0), Point::ORIGIN);
    right_click(&mut ui, at);
    pick(&mut ui, super::SET_LEVEL);
    let field = ui.app().a11y.typed.clone().expect("the field is open");
    assert_eq!(field.cell, Some((3, 0)));
    assert!(field.text.ends_with("dB"), "{}", field.text);
    // The field takes the level slider's place in the tree.
    let slider = super::tests::grid_id(matrix)
        .with("row")
        .with(3u64)
        .with(0u64)
        .with("level");
    let tree = ui.a11y_tree();
    let node = tree.node_by_id(&slider.clone().with("field"));
    assert!(node.is_focused(), "the field has the focus");
    assert!(
        node.name().is_some_and(|name| name.contains("In 4 to out 1")),
        "{:?}",
        node.name()
    );
    // The snapshot checks the text as the level's knob does.
    let _ = ui.typewrite("abc");
    let _ = ui.redraw();
    let shown = ui.app().ui_snapshot().typed_field.expect("the snapshot has the field");
    assert!(shown.reason.is_some(), "letters are no level");
    let before = steps(&ui);
    let _ = ui.tap(Key::Escape, Modifiers::NONE);
    assert_eq!(steps(&ui), before, "Escape sets nothing");
    right_click(&mut ui, at);
    pick(&mut ui, super::SET_LEVEL);
    let _ = ui.typewrite("-6");
    let _ = ui.tap(Key::Enter, Modifiers::NONE);
    let gain = value(&ui, matrix, level);
    assert!((20.0 * gain.log10() + 6.0).abs() < 0.01, "{gain}");
    assert_eq!(steps(&ui), before + 1, "one step");
}

/// The menu key inside the grid opens the focused cell's menu.
#[test]
fn the_menu_key_opens_the_focused_cell_s_menu() {
    let (mut ui, matrix) = with_matrix();
    let at = cell(&mut ui, matrix, (0, 0), Point::ORIGIN);
    let _ = ui.move_to(at);
    let _ = ui.press();
    let _ = ui.release();
    let none = Modifiers::NONE;
    let _ = ui.tap(Key::Enter, none);
    let _ = ui.tap(Key::Down, none);
    let _ = ui.tap(Key::F10, Modifiers::SHIFT);
    assert_eq!(ui.app().overlays.tile_menu_cell(), Some((1, 0)));
    assert!(labels(&ui).iter().any(|label| label == super::SET_LEVEL));
}

/// How many assignments the patch holds.
fn assignments(ui: &Ui) -> usize {
    ui.app().session.controller.graph().assignments().count()
}

/// An output dropped on a cell assigns it to that crossing's level, as one
/// undo step. One dropped between cells takes nothing and leaves no step
/// (panel-widgets.md, Crossing grid).
#[test]
fn an_output_dropped_on_a_cell_modulates_its_level() {
    let (mut ui, matrix) = with_matrix();
    let left = cell(&mut ui, matrix, (0, 0), Point::ORIGIN);
    let right = cell(&mut ui, matrix, (0, 1), Point::ORIGIN);
    let gap = Point::new((left.x + right.x) / 2.0, left.y);
    let at = cell(&mut ui, matrix, (2, 1), Point::ORIGIN);
    // The envelope's output, on screen with the grid.
    let from = ui.output(4, "out");
    let before = steps(&ui);
    let _ = ui.drag(from, gap, 12);
    let _ = ui.redraw();
    assert_eq!(assignments(&ui), 0, "between cells takes nothing");
    assert_eq!(steps(&ui), before, "and leaves no step");
    let _ = ui.drag(from, at, 12);
    let _ = ui.redraw();
    let (_, assignment) = (ui.app().session.controller.graph().assignments().last()).expect("an assignment");
    assert_eq!(assignment.target, kudelma_core::ModuleId(matrix));
    assert_eq!(assignment.param, param!(MATRIX, "in3_to_out2").index());
    assert_eq!(steps(&ui), before + 1, "one step");
}

/// A cell whose level an assignment moves says so: its value is marked
/// modulated, so the cell draws its still bar.
#[test]
fn a_modulated_cell_is_marked() {
    let (mut ui, matrix) = with_matrix();
    let at = cell(&mut ui, matrix, (2, 1), Point::ORIGIN);
    let from = ui.output(4, "out");
    let _ = ui.drag(from, at, 12);
    let _ = ui.redraw();
    let shown = |ui: &Ui| {
        let values = &ui.app().session.values;
        let crossings = values
            .get(matrix, GRID)
            .and_then(|value| value.crossings.clone())
            .expect("cells");
        crossings.cells.iter().map(|cell| cell.modulated).collect::<Vec<_>>()
    };
    let marked = shown(&ui);
    let index = 2 * 4 + 1;
    assert!(marked[index], "the dropped cell");
    assert_eq!(marked.iter().filter(|&&on| on).count(), 1, "and no other");
    let lines = ui.app().session.scene.modulations();
    assert_eq!(lines[0].cell, Some(index), "its line ends at the cell");
    let tree = ui.a11y_tree();
    let row = tree.node_by_id(&super::tests::grid_id(matrix).with("row").with(2u64));
    let level = row.node("In 3 to out 2");
    assert!(
        level.description().is_some_and(|words| words.ends_with(". Modulated")),
        "a screen reader hears it: {:?}",
        level.description()
    );
}
