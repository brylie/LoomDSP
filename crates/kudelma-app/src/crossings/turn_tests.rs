//! Tests of a turned crossing grid driven by real input: the pointer and
//! the keys stay on the crossing they started on when the grid turns
//! (panel-widgets.md, Crossing grid, Rotation).

use super::input_tests::cell;
use super::tests::{GRID, value, with_matrix};
use crate::ui_test::Ui;
use kudelma_core::param;
use kudelma_modules::route::MATRIX;
use kudelma_ui_core::{Key, Modifiers, Point};

/// Turns the Matrix's grid to `rotation`, with no fade, as its reads would.
fn turn(ui: &mut Ui, matrix: u32, rotation: f32) {
    let lights = &mut ui.app_mut().session.lights;
    lights.insert((matrix, GRID, 0), rotation);
    lights.insert((matrix, GRID, 1), rotation);
    lights.insert((matrix, GRID, 2), 1.0);
    ui.app_mut().fill_crossing_meters();
    let _ = ui.redraw();
}

/// At rotation 1 "In 1 to out 1" draws under Out 2, and a click there
/// mutes it: the pointer acts on the crossing whose settings it shows.
#[test]
fn a_click_on_a_turned_cell_mutes_the_crossing_drawn_there() {
    let (mut ui, matrix) = with_matrix();
    let unturned = cell(&mut ui, matrix, (0, 1), Point::ORIGIN);
    turn(&mut ui, matrix, 1.0);
    let at = cell(&mut ui, matrix, (0, 0), Point::ORIGIN);
    assert_eq!(at, unturned, "In 1 to out 1 is drawn under Out 2");
    let _ = ui.move_to(at);
    let _ = ui.press();
    let _ = ui.release();
    assert_eq!(value(&ui, matrix, param!(MATRIX, "mute_in1_to_out1")), 1.0);
    assert_eq!(value(&ui, matrix, param!(MATRIX, "mute_in1_to_out2")), 0.0);
}

/// A turn between the two presses of a double-click puts another crossing
/// under the pointer: the second press is a click on it, and resets
/// nothing.
#[test]
fn a_turn_between_two_presses_is_no_double_click() {
    let (mut ui, matrix) = with_matrix();
    let at = cell(&mut ui, matrix, (0, 0), Point::ORIGIN);
    let _ = ui.move_to(at);
    let _ = ui.press();
    let _ = ui.release();
    turn(&mut ui, matrix, 1.0);
    let _ = ui.move_to(at);
    let _ = ui.press();
    let _ = ui.release();
    assert_eq!(
        value(&ui, matrix, param!(MATRIX, "mute_in1_to_out1")),
        1.0,
        "the first stays muted"
    );
    assert_eq!(
        value(&ui, matrix, param!(MATRIX, "mute_in1_to_out4")),
        1.0,
        "the second is a click on the one now there"
    );
}

/// The keyboard's focus stays on its crossing when the grid turns: Space
/// mutes it, and Right goes to the neighbour on screen from where it is
/// drawn now.
#[test]
fn the_focus_follows_its_crossing_through_a_turn() {
    let (mut ui, matrix) = with_matrix();
    let at = cell(&mut ui, matrix, (0, 0), Point::ORIGIN);
    let _ = ui.move_to(at);
    let _ = ui.press();
    let _ = ui.release();
    ui.app_mut()
        .set_param(matrix, param!(MATRIX, "mute_in1_to_out1").index(), 0.0);
    let none = Modifiers::NONE;
    let _ = ui.tap(Key::Enter, none);
    turn(&mut ui, matrix, 1.0);
    let _ = ui.tap(Key::Space, none);
    assert_eq!(
        value(&ui, matrix, param!(MATRIX, "mute_in1_to_out1")),
        1.0,
        "Space mutes its crossing"
    );
    // In 1 to out 1 is under Out 2; its right neighbour on screen, under
    // Out 3, is In 1 to out 2.
    let _ = ui.tap(Key::Right, none);
    let _ = ui.tap(Key::Space, none);
    assert_eq!(
        value(&ui, matrix, param!(MATRIX, "mute_in1_to_out2")),
        1.0,
        "Right goes by the screen"
    );
    assert_eq!(value(&ui, matrix, param!(MATRIX, "mute_in1_to_out3")), 0.0);
}

/// A grab stays on its crossing when the grid turns under it.
#[test]
fn a_grab_stays_on_its_crossing_through_a_turn() {
    let (mut ui, matrix) = with_matrix();
    let level = param!(MATRIX, "in1_to_out1");
    let at = cell(&mut ui, matrix, (0, 0), Point::ORIGIN);
    let _ = ui.move_to(at);
    let _ = ui.press();
    let _ = ui.release();
    let none = Modifiers::NONE;
    let _ = ui.tap(Key::Enter, none);
    let _ = ui.tap(Key::Enter, none);
    let start = value(&ui, matrix, level);
    turn(&mut ui, matrix, 1.0);
    for _ in 0..3 {
        let _ = ui.tap(Key::Down, none);
    }
    let _ = ui.tap(Key::Enter, none);
    assert!(value(&ui, matrix, level) < start, "the grabbed crossing moved");
    assert_eq!(
        value(&ui, matrix, param!(MATRIX, "in1_to_out2")),
        0.0,
        "the one under it now did not"
    );
}

/// A turned crossing's slider says the output it feeds now, and an
/// unturned one says nothing of it (panel-widgets.md, Crossing grid,
/// Screen reader).
#[test]
fn a_turned_slider_says_the_output_it_feeds_now() {
    let (mut ui, matrix) = with_matrix();
    let description = |ui: &mut Ui| {
        let tree = ui.a11y_tree();
        let row = tree.node_by_id(&super::tests::grid_id(matrix).with("row").with(1u64));
        row.node("In 2 to out 3")
            .description()
            .map(str::to_owned)
            .unwrap_or_default()
    };
    assert!(!description(&mut ui).contains("Now feeds"));
    turn(&mut ui, matrix, 1.0);
    // Live words reach the reader at most every 250 ms.
    ui.wait(std::time::Duration::from_millis(300));
    let _ = ui.redraw();
    assert!(
        description(&mut ui).ends_with(". Now feeds out 4"),
        "{}",
        description(&mut ui)
    );
}
