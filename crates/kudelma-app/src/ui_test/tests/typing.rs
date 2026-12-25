//! Typing an exact value into a focused control on a tile: the typed
//! field, its units, and what Enter keeps (panel-widgets.md, Typing a value).

use super::*;

/// #579: the snapshot shows the canvas's typed field: which control it is
/// on, its text, and the reason bad text gives. It opens with real keys, and
/// goes when Escape closes it.
#[test]
fn the_snapshot_shows_the_typed_field() {
    let mut ui = Ui::open("subtractive.ron");
    ui.app_mut().pointer = crate::pointer::Pointer::new(true);
    let id = select_new(&mut ui, &filter::SVF);
    focus_control(&mut ui, id, "cutoff");
    ui.redraw();
    assert_eq!(ui.app().ui_snapshot().typed_field, None, "a click opens no field");

    ui.typewrite("4");
    ui.redraw();
    let typed = ui.app().ui_snapshot().typed_field.expect("the digit opened the field");
    assert_eq!(typed.target, format!("{}:cutoff", id.0));
    assert_eq!(typed.text, "4");
    assert_eq!(typed.reason, None);

    ui.typewrite("x");
    ui.redraw();
    let typed = ui.app().ui_snapshot().typed_field.expect("the field is still open");
    assert_eq!(typed.text, "4x");
    assert!(typed.reason.is_some(), "bad text gives its reason");

    ui.tap(Key::Escape, Modifiers::NONE);
    ui.redraw();
    assert_eq!(ui.app().ui_snapshot().typed_field, None, "Escape closed it");
}

/// Without the control channel's pointer state, the field is not reported,
/// as with `pointer` (control-channel.md).
#[test]
fn the_typed_field_is_null_without_the_control_channel() {
    let mut ui = Ui::open("subtractive.ron");
    let id = select_new(&mut ui, &filter::SVF);
    focus_control(&mut ui, id, "cutoff");
    ui.typewrite("4");
    ui.redraw();
    assert_eq!(ui.app().ui_snapshot().typed_field, None);
}

/// Typing 128 on a focused Tempo knob sets exactly 128 BPM, as one undo
/// step. A drag or an arrow key rarely lands on it (panel-widgets.md,
/// Typing a value).
#[test]
fn typing_on_a_focused_knob_sets_the_exact_value() {
    let mut ui = Ui::open("sine.ron");
    let transport = ui.app().session.controller.transport_module().expect("a transport");
    let _ = ui
        .app_mut()
        .send(Message::Inspector(crate::inspector::Message::SelectModule(transport.0)));
    ui.redraw();
    focus_control(&mut ui, transport, "tempo");
    let steps = ui.app().session.edits.history.len();
    ui.typewrite("128");
    ui.tap(Key::Enter, Modifiers::NONE);
    assert_eq!(
        param_value(&ui, transport, param!(transport::TRANSPORT, "tempo")),
        128.0
    );
    assert_eq!(
        ui.app().session.edits.history.len(),
        steps + 1,
        "one commit is one undo step"
    );
}

/// "2k" commits 2000, and "abc" leaves the value and blocks Enter. Then
/// Backspace corrects it, and the module is still there: Backspace in the
/// field never reaches the canvas.
#[test]
fn typed_text_commits_units_and_bad_text_is_corrected_in_place() {
    let none = Modifiers::NONE;
    let mut ui = Ui::open("sine.ron");
    let id = select_new(&mut ui, &test_modules::PANEL);
    focus_control(&mut ui, id, "cutoff");
    ui.typewrite("2k");
    ui.tap(Key::Enter, none);
    assert_eq!(param_value(&ui, id, param!(test_modules::PANEL, "cutoff")), 2000.0);

    focus_control(&mut ui, id, "tempo");
    ui.typewrite("1");
    ui.typewrite("abc");
    let before = param_value(&ui, id, param!(test_modules::PANEL, "tempo"));
    ui.tap(Key::Enter, none);
    assert_eq!(
        param_value(&ui, id, param!(test_modules::PANEL, "tempo")),
        before,
        "bad text commits nothing"
    );
    for _ in 0..3 {
        ui.tap(Key::Backspace, none);
    }
    ui.typewrite("50");
    ui.tap(Key::Enter, none);
    assert_eq!(param_value(&ui, id, param!(test_modules::PANEL, "tempo")), 150.0);
    assert!(
        ui.app().session.controller.graph().node(id).is_some(),
        "the module stays"
    );
}

/// A time takes milliseconds, as its knob shows them: "400 ms" and
/// "400ms" commit 0.4 s, and "0,5 ms" is 0.0005 s, clamped to the Delay's
/// shortest time (panel-widgets.md, Typing a value; module-faces.md, The
/// taps face).
#[test]
fn a_time_takes_typed_milliseconds() {
    let none = Modifiers::NONE;
    let mut ui = Ui::open("sine.ron");
    let id = select_new(&mut ui, &fx::delay::DELAY);
    // Time shows in Seconds; a new Delay starts in Notes.
    ui.app_mut()
        .set_param(id.0, param!(fx::delay::DELAY, "time_mode").index(), 0.0);
    for (text, value) in [("400 ms", 0.4), ("400ms", 0.4), ("0,5 ms", 0.001)] {
        focus_control(&mut ui, id, "time");
        ui.typewrite(text);
        ui.tap(Key::Enter, none);
        let time = param_value(&ui, id, param!(fx::delay::DELAY, "time"));
        assert!((time - value).abs() < 1e-6, "{text} gave {time}");
    }
}

/// Enter then Enter on a value the text rounds keeps the exact value, with
/// no undo step (panel-widgets.md, Typing a value, Unchanged text).
#[test]
fn enter_then_enter_keeps_a_value_the_text_rounds() {
    let none = Modifiers::NONE;
    let mut ui = Ui::open("sine.ron");
    let id = select_new(&mut ui, &test_modules::PANEL);
    let index = param!(test_modules::PANEL, "tempo").index();
    let _ = ui
        .app_mut()
        .send(Message::Inspector(crate::inspector::Message::ParamValue {
            module: id.0,
            index,
            value: 127.96,
        }));
    let _ = ui.app_mut().send(Message::SliderReleased);
    ui.redraw();
    focus_control(&mut ui, id, "tempo");
    let steps = ui.app().session.edits.history.len();
    ui.tap(Key::Enter, none);
    ui.tap(Key::Enter, none);
    assert_eq!(param_value(&ui, id, param!(test_modules::PANEL, "tempo")), 127.96);
    assert_eq!(ui.app().session.edits.history.len(), steps, "no undo step");
}
