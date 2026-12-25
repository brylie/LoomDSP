//! What the pointer, the keys, and a screen reader do on a step grid in the
//! bars layout, through the whole app (panel-widgets.md, Step grid, The bars
//! layout).

use crate::ui_test::Ui;
use accesskit::{Action, Role};
use kudelma_core::{ModuleId, SlotData, param_index};
use kudelma_modules::test_modules::BARS;
use kudelma_ui_core::{Key, Modifiers, Point, Rect, UiId};

/// The UI ID of `test.bars`'s grid on module 1.
fn grid() -> UiId {
    crate::a11y::tree::tile_id(1).with("grid").with("levels")
}

/// The UI ID of bar `step`.
fn bar(step: u64) -> UiId {
    grid().with("lane").with(0_u64).with(step)
}

/// A window with a `test.bars` module at 100% zoom, with these parameters.
fn bars(params: &str) -> Ui {
    let text =
        format!(r#"Patch(version: 1, modules: [PatchModule(id: 1, kind: "test.bars@1", params: {{{params}}})])"#);
    let mut ui = Ui::with_app(crate::tests::app_with_text(&text));
    ui.resize(1440.0, 900.0);
    ui.centre_on(1);
    ui.zoom_canvas(1.0);
    let _ = ui.redraw();
    ui
}

/// The plain gain step `step` of the slot holds, or its default's.
fn gain(ui: &Ui, step: usize) -> f32 {
    let node = ui.app().session.controller.graph().node(ModuleId(1)).unwrap();
    let data = (node.data(0).cloned()).filter(|data| matches!(data, SlotData::Pattern(_)));
    match data.unwrap_or_else(|| SlotData::played_default(&node.descriptor.data[0])) {
        SlotData::Pattern(pattern) => pattern.step(0, step).value,
        other => panic!("a pattern, not {other:?}"),
    }
}

/// Where bar `step`'s place is in the window.
fn place(ui: &mut Ui, step: usize) -> Rect {
    let own = {
        let tile = ui.app().session.scene.module(1).expect("the tile");
        let kudelma_canvas::WidgetViewKind::Grid(view) = &tile.panel.widgets[0].kind else {
            panic!("the bars");
        };
        let corner = tile.widget_bounds(0).expect("shown").position();
        view.cell_rect(kudelma_canvas::GridPlace::new(corner, 0), 0, step)
    };
    ui.canvas().rect_to_window(own)
}

/// The point in the window over bar `step` at `height`, from 0 to 1.
fn over(ui: &mut Ui, step: usize, height: f32) -> Point {
    let own = place(ui, step);
    let pad = kudelma_style::DARK.faces.levels.pad;
    let room = own.height - 2.0 * pad;
    Point::new(own.center_x(), own.y + pad + room * (1.0 - height))
}

/// What a reader says of bar `step`.
fn said(ui: &mut Ui, step: u64) -> String {
    let tree = ui.a11y_tree();
    tree.node_by_id(&bar(step)).description().unwrap_or_default().to_owned()
}

/// Sets parameter `param` from outside the panel, as an undo does.
fn set(ui: &mut Ui, param: usize, value: f32) {
    let app = ui.app_mut();
    app.session
        .controller
        .set_param(ModuleId(1), param, value)
        .expect("in range");
    app.refresh_values();
}

/// Presses and lets go of `key`, and draws.
fn tap(ui: &mut Ui, key: Key) {
    let _ = ui.tap(key, Modifiers::default());
    let _ = ui.redraw();
}

/// True when `gain` is `decibels`, within a twentieth of one.
fn is_db(gain: f32, decibels: f32) -> bool {
    (20.0 * gain.log10() - decibels).abs() < 0.05
}

/// Every bar in use is a slider in decibels, named for its partial, and one
/// above the length has no node.
#[test]
fn each_bar_is_a_slider_in_decibels() {
    let mut ui = bars("");
    let tree = ui.a11y_tree();
    let node = tree.node_by_id(&bar(4));
    assert_eq!(node.role(), Role::Slider);
    assert_eq!(node.name(), Some("Level, partial 5 of 16"));
    assert_eq!(node.number(), Some(-14.0));
    assert_eq!(node.range(), Some((-60.0, 0.0)));
    assert_eq!(node.description(), Some("\u{2212}14.0 dB"));
    assert_eq!(
        tree.node_by_id(&grid())
            .children()
            .iter()
            .filter(|n| n.role() == Role::Slider)
            .count(),
        16
    );
}

/// A drag from bar 1 at 0 dB to bar 9 at −40 dB leaves bar 5 at −20 dB: the
/// line is straight in decibels, as the eye sees it. The stroke is one undo
/// step.
#[test]
fn a_stroke_is_a_straight_line_in_decibels_and_one_undo_step() {
    let mut ui = bars("");
    let (from, to) = (over(&mut ui, 0, 1.0), over(&mut ui, 8, 1.0 / 3.0));
    let _ = ui.drag(from, to, 1);
    let _ = ui.redraw();
    assert!(is_db(gain(&ui, 4), -20.0), "{}", gain(&ui, 4));
    assert!(is_db(gain(&ui, 8), -40.0), "{}", gain(&ui, 8));
    assert_eq!(gain(&ui, 9), 0.1, "the next bar is as it was");
    ui.wait(std::time::Duration::from_secs(1));
    let _ = ui.redraw();
    ui.app_mut().undo();
    for step in 0..16 {
        assert_eq!(gain(&ui, step), 1.0 / (step + 1) as f32);
    }
}

/// Escape during a stroke puts every bar back.
#[test]
fn escape_takes_a_stroke_back() {
    let mut ui = bars("");
    let (from, to) = (over(&mut ui, 0, 0.2), over(&mut ui, 6, 0.2));
    let _ = ui.move_to(from);
    let _ = ui.press();
    let _ = ui.move_to(to);
    let _ = ui.redraw();
    assert!(gain(&ui, 0) < 0.1);
    tap(&mut ui, Key::Escape);
    let _ = ui.release();
    for step in 0..7 {
        assert_eq!(gain(&ui, step), 1.0 / (step + 1) as f32);
    }
}

/// A double-click resets the bar to its own default, and the press before
/// it is in the same undo step.
#[test]
fn a_double_click_resets_the_bar() {
    let mut ui = bars("");
    let at = over(&mut ui, 3, 0.9);
    let _ = ui.move_to(at);
    let _ = ui.press();
    let _ = ui.release();
    assert!(gain(&ui, 3) > 0.4);
    let _ = ui.press();
    let _ = ui.release();
    let _ = ui.redraw();
    assert_eq!(gain(&ui, 3), 0.25);
}

/// The arrows move between bars and change one only while it is grabbed:
/// 1 dB, 6 dB a page, and silence at the floor.
#[test]
fn the_arrows_change_a_bar_only_while_it_is_grabbed() {
    let mut ui = bars("");
    ui.a11y_action(&bar(0), Action::Focus);
    let _ = ui.redraw();
    tap(&mut ui, Key::Down);
    assert_eq!(gain(&ui, 0), 1.0, "not grabbed");
    tap(&mut ui, Key::Enter);
    tap(&mut ui, Key::Down);
    assert!(is_db(gain(&ui, 0), -1.0), "{}", gain(&ui, 0));
    tap(&mut ui, Key::PageDown);
    assert!(is_db(gain(&ui, 0), -7.0), "{}", gain(&ui, 0));
    let _ = ui.tap(
        Key::Down,
        Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    );
    let _ = ui.redraw();
    assert!(is_db(gain(&ui, 0), -7.1), "{}", gain(&ui, 0));
    for _ in 0..9 {
        tap(&mut ui, Key::PageDown);
    }
    assert_eq!(gain(&ui, 0), 0.0, "the floor is silence");
    tap(&mut ui, Key::Up);
    assert!(is_db(gain(&ui, 0), -59.0), "{}", gain(&ui, 0));
    tap(&mut ui, Key::Escape);
    tap(&mut ui, Key::Right);
    assert_eq!(ui.a11y_tree().focused().ui_id(), Some(&bar(1)));
    tap(&mut ui, Key::Down);
    assert_eq!(gain(&ui, 1), 0.5);
}

/// A reader's Increment is the key's step, and its number is decibels.
#[test]
fn a_reader_sets_decibels() {
    let mut ui = bars("");
    ui.a11y_action(&bar(0), Action::Decrement);
    let _ = ui.redraw();
    assert!(is_db(gain(&ui, 0), -1.0), "{}", gain(&ui, 0));
    ui.a11y_set_value(&bar(2), -20.0);
    let _ = ui.redraw();
    assert!(is_db(gain(&ui, 2), -20.0), "{}", gain(&ui, 2));
    ui.a11y_set_value(&bar(2), -60.0);
    let _ = ui.redraw();
    assert_eq!(gain(&ui, 2), 0.0);
    assert_eq!(said(&mut ui, 2), "silent");
}

/// Bars stay where they are when the length changes, and a level above the
/// length comes back with it.
#[test]
fn the_length_moves_no_bar_and_keeps_the_levels_above_it() {
    let mut ui = bars("");
    let at = over(&mut ui, 12, 1.0);
    let _ = ui.move_to(at);
    let _ = ui.press();
    let _ = ui.release();
    let _ = ui.redraw();
    let before = place(&mut ui, 3);
    let partials = param_index!(BARS, "partials");
    set(&mut ui, partials, 8.0);
    let _ = ui.redraw();
    assert_eq!(place(&mut ui, 3), before);
    assert_eq!(gain(&ui, 12), 1.0, "kept");
}

/// Reset all brings back every level of the slot, those above the length
/// too, in one undo step.
#[test]
fn reset_all_is_one_undo_step() {
    let mut ui = bars(r#""partials": 32.0"#);
    let (from, to) = (over(&mut ui, 0, 0.5), over(&mut ui, 31, 0.5));
    let _ = ui.drag(from, to, 1);
    ui.wait(std::time::Duration::from_secs(1));
    let _ = ui.redraw();
    let partials = param_index!(BARS, "partials");
    set(&mut ui, partials, 4.0);
    let _ = ui.redraw();
    let drawn = gain(&ui, 31);
    ui.send(crate::Message::GridReset {
        tile: 1,
        widget: 0,
        lane: 0,
        step: None,
    });
    let _ = ui.redraw();
    for step in 0..32 {
        assert_eq!(gain(&ui, step), 1.0 / (step + 1) as f32);
    }
    ui.app_mut().undo();
    assert_eq!(gain(&ui, 31), drawn, "one undo brings the drawing back");
}

/// A tilt gives the bars marks, and the words the level each sounds at; at
/// rest there are none.
#[test]
fn a_tilt_marks_the_sounding_levels() {
    let mut ui = bars(r#""tilt": 1.0"#);
    let marks = ui.app().session.values.grid_sounding(1, 0).map(<[f32]>::to_vec);
    let marks = marks.expect("marks");
    assert_eq!(marks.len(), 16);
    assert!((marks[1] - 0.25).abs() < 1e-6);
    assert_eq!(said(&mut ui, 1), "\u{2212}6.0 dB, sounds at \u{2212}12.0 dB");
    assert_eq!(said(&mut ui, 0), "0.0 dB", "the first partial has no tilt");
    let tilt = param_index!(BARS, "tilt");
    set(&mut ui, tilt, 0.0);
    let _ = ui.redraw();
    assert!(ui.app().session.values.grid_sounding(1, 0).is_none());
}
