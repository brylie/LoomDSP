//! A crossing grid exposed on a surface, as the keys, a screen reader and a
//! cell's menu meet it: the same as on the Matrix's own tile, bound to the
//! instance (panel-widgets.md, Crossing grid, Exposed on a surface).

use super::app_tests::app_of;
use super::grid_tests::{GRID, matrix};
use super::grid_turn_tests::cell;
use crate::ui_test::Ui;
use kudelma_core::{ParamKey, param};
use kudelma_modules::route::MATRIX;
use kudelma_ui_core::{Key, Modifiers, Point};

/// The sub-patch tile that shows the grid, as its widget 0.
const TILE: u32 = 1;

/// A window on [`GRID`], drawn once.
fn opened() -> Ui {
    let mut ui = Ui::with_app(app_of(GRID));
    ui.resize(1400.0, 900.0);
    let _ = ui.redraw();
    ui
}

/// The value of `key` on the Matrix inside the instance.
fn inner(ui: &Ui, key: ParamKey) -> f32 {
    let graph = ui.app().session.controller.graph();
    graph.node(matrix(ui.app())).expect("the Matrix").params[key.index()]
}

/// How many undo steps the app holds.
fn steps(ui: &Ui) -> usize {
    ui.app().session.edits.history.len()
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

/// A screen reader finds the grid on the surface as a group named for its
/// surface name, with a group for each input, and in each a slider of each
/// crossing's level and a button of its mute, as on the Matrix's own tile.
/// The slider's words give the level in dB, as the cell's hover text does.
#[test]
fn a_screen_reader_finds_the_grid_on_a_surface_by_its_surface_name() {
    use accesskit::Role;
    let mut ui = opened();
    let tree = ui.a11y_tree();
    let grid = tree.node("Routing");
    assert_eq!(grid.role(), Role::Group);
    let row = grid.node("In 2");
    assert_eq!((row.role(), row.size_of_set()), (Role::Group, Some(4)));
    let level = row.node("In 2 to out 3");
    assert_eq!(level.role(), Role::Slider);
    assert!(
        level.description().is_some_and(|words| words.ends_with("dB")),
        "{:?}",
        level.description()
    );
    assert_eq!(row.node("Mute in 2 to out 3").role(), Role::Button);
    // In 3 to out 3 muted on the Matrix inside: its words say so.
    let module = matrix(ui.app()).0;
    ui.app_mut()
        .set_param(module, param!(MATRIX, "mute_in3_to_out3").index(), 1.0);
    let _ = ui.redraw();
    let tree = ui.a11y_tree();
    let muted = tree.node("Routing").node("In 3").node("In 3 to out 3");
    assert!(
        muted.description().is_some_and(|words| words.contains("Muted")),
        "{:?}",
        muted.description()
    );
}

/// A screen reader's Click on a crossing's mute, and Increment and SetValue
/// on its level, change the Matrix inside, each one undo step.
#[test]
fn a_screen_reader_on_a_surface_sets_the_matrix_inside() {
    let mut ui = opened();
    let ids = |ui: &mut Ui| {
        let tree = ui.a11y_tree();
        let row = tree.node("Routing").node("In 2");
        let id = |name: &str| row.node(name).ui_id().cloned().expect("its ID");
        (id("In 2 to out 3"), id("Mute in 2 to out 3"))
    };
    let (level, mute) = ids(&mut ui);
    let (level_key, mute_key) = (param!(MATRIX, "in2_to_out3"), param!(MATRIX, "mute_in2_to_out3"));
    let before = steps(&ui);
    ui.a11y_action(&mute, accesskit::Action::Click);
    assert_eq!(inner(&ui, mute_key), 1.0);
    assert_eq!(steps(&ui), before + 1);
    let start = inner(&ui, level_key);
    ui.a11y_action(&level, accesskit::Action::Increment);
    assert!(inner(&ui, level_key) > start);
    ui.a11y_set_value(&level, 0.5);
    assert!((inner(&ui, level_key) - 0.5).abs() < 1e-6);
}

/// The keys on the surface's grid act as on the Matrix's own tile: Enter
/// goes inside, Enter grabs, the arrows step the level and Enter lets go,
/// all one undo step; Space mutes; Delete resets the cell and never removes
/// the sub-patch.
#[test]
fn the_keys_on_a_surface_grab_step_mute_and_reset_a_cell() {
    let mut ui = opened();
    let (level, mute) = (param!(MATRIX, "in1_to_out2"), param!(MATRIX, "mute_in1_to_out2"));
    let at = cell(&mut ui, TILE, (0, 0));
    let _ = ui.move_to(at);
    let _ = ui.press();
    let _ = ui.release();
    // The click that focused the grid muted its first cell: unmute it.
    let first = param!(MATRIX, "mute_in1_to_out1");
    let module = matrix(ui.app()).0;
    ui.app_mut().set_param(module, first.index(), 0.0);
    let none = Modifiers::NONE;
    let _ = ui.tap(Key::Enter, none);
    let _ = ui.tap(Key::Right, none);
    let start = inner(&ui, level);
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
    assert!(inner(&ui, level) > start, "the arrows raise it");
    assert_eq!(steps(&ui), before + 1, "the presses are one step");
    let _ = ui.tap(Key::Space, none);
    assert_eq!(inner(&ui, mute), 1.0, "Space mutes");
    let _ = ui.tap(Key::Delete, none);
    let default = MATRIX.params[level.index()].default;
    assert_eq!((inner(&ui, level), inner(&ui, mute)), (default, 0.0));
    assert!(ui.app().session.scene.module(TILE).is_some(), "the sub-patch stays");
}

/// A right-click on a cell of the surface's grid opens its menu: Mute mutes
/// the Matrix inside, and Set level… opens the typed field on the cell,
/// where a level typed in dB sets it as one undo step.
#[test]
fn a_cell_s_menu_and_typed_field_on_a_surface_set_the_matrix_inside() {
    let mut ui = opened();
    let at = cell(&mut ui, TILE, (1, 2));
    right_click(&mut ui, at);
    let before = steps(&ui);
    pick(&mut ui, "Mute");
    assert_eq!(inner(&ui, param!(MATRIX, "mute_in2_to_out3")), 1.0);
    assert_eq!(steps(&ui), before + 1, "one step");
    let level = param!(MATRIX, "in4_to_out1");
    let at = cell(&mut ui, TILE, (3, 0));
    right_click(&mut ui, at);
    pick(&mut ui, crate::crossings::SET_LEVEL);
    let field = ui.app().a11y.typed.clone().expect("the field is open");
    assert_eq!(field.cell, Some((3, 0)));
    assert!(field.text.ends_with("dB"), "{}", field.text);
    let tree = ui.a11y_tree();
    let focused = tree.focused();
    assert!(
        focused.name().is_some_and(|name| name.contains("In 4 to out 1")),
        "the field has the focus: {:?}",
        focused.name()
    );
    let before = steps(&ui);
    let _ = ui.typewrite("-6");
    let _ = ui.tap(Key::Enter, Modifiers::NONE);
    let gain = inner(&ui, level);
    assert!((20.0 * gain.log10() + 6.0).abs() < 0.01, "{gain}");
    assert_eq!(steps(&ui), before + 1, "one step");
}

/// What the sub-patch tile `tile` says after its name: its description.
fn described(ui: &mut Ui, tile: u32) -> String {
    let tree = ui.a11y_tree();
    let node = tree.node_by_id(&crate::a11y::tree::tile_id(tile));
    node.description().unwrap_or_default().to_owned()
}

/// A surface with one grid ends its description with the grid's spoken
/// line, named for the grid's name on the surface, by the Matrix's own
/// rules: no "Turned" while it is not turned, and "Turned 1." first while
/// it is. The grid's group says only its name (panel-widgets.md, Crossing
/// grid, Exposed on a surface).
#[test]
fn a_surface_says_its_grid_s_line_by_its_surface_name() {
    let mut ui = opened();
    ui.app_mut().fill_crossing_meters();
    let _ = ui.redraw();
    let line = "Routing. In 1 to out 1, in 1 to out 2, in 2 to out 2, in 3 to out 3, in 4 to out 4.";
    let words = described(&mut ui, TILE);
    assert!(words.ends_with(line), "{words}");
    super::grid_turn_tests::turn(&mut ui, TILE, 1.0);
    // Live words reach the reader at most every 250 ms.
    ui.wait(std::time::Duration::from_millis(300));
    let _ = ui.redraw();
    let words = described(&mut ui, TILE);
    assert!(words.contains("Routing. Turned 1. In 1 to out 2,"), "{words}");
    let tree = ui.a11y_tree();
    let grid = tree.node("Routing");
    assert_eq!(grid.description(), None, "the group says only its name");
}

/// Two grids on one surface: two Matrices exposed as Routing and Sends.
const TWO_GRIDS: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Grids"),
    subpatches: {
        "voice": SubPatch(
            metadata: Metadata(name: "Voice"),
            modules: [
                PatchModule(id: 3, kind: "core.route.matrix@1", position: Some((0.0, 0.0))),
                PatchModule(id: 4, kind: "core.route.matrix@1", position: Some((400.0, 0.0))),
            ],
            exposed: [
                Exposed(name: "Routing", module: 3, control: "crossings"),
                Exposed(name: "Sends", module: 4, control: "crossings"),
            ],
        ),
    },
    modules: [
        PatchModule(id: 1, kind: "core.struct.subpatch@1", params: {"Sends in1_to_out1": 0.0}, subpatch: Some("voice"), position: Some((0.0, 0.0))),
        PatchModule(id: 2, kind: "core.clock.transport@1", position: Some((0.0, 600.0))),
    ],
)"#;

/// A surface with two grids says both lines, in reading order, each named
/// for its grid.
#[test]
fn a_surface_with_two_grids_says_both_in_reading_order() {
    let mut ui = Ui::with_app(app_of(TWO_GRIDS));
    ui.resize(1400.0, 1200.0);
    let _ = ui.redraw();
    ui.app_mut().fill_crossing_meters();
    let _ = ui.redraw();
    let words = described(&mut ui, TILE);
    let both = "Routing. In 1 to out 1, in 2 to out 2, in 3 to out 3, in 4 to out 4. \
                Sends. In 2 to out 2, in 3 to out 3, in 4 to out 4.";
    assert!(words.ends_with(both), "{words}");
}
