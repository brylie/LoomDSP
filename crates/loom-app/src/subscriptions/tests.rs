//! Tests for what the runtime hands the app about the window
//! (`subscriptions.rs`).

use super::*;

/// The close request becomes the app's close, so the window stays open
/// until the app has asked about unsaved work (files.md). It comes as the
/// runtime's window event, as the shell hands it over.
#[test]
fn the_close_request_is_the_apps_close() {
    assert!(matches!(
        window_message(&loom_ui::WindowEvent::CloseRequested),
        Some(Message::File(FileAction::Close))
    ));
}

/// A close request through the runtime, with unsaved changes, asks first
/// and keeps the window open.
#[test]
fn a_close_request_with_changes_asks_first() {
    let mut app = crate::tests::app();
    app.edit(|app| {
        app.session.controller.add_module("loom.osc.sine").unwrap();
        app.commit();
    });
    let _ = crate::files::fake::asked();
    let mut ui = crate::ui_test::Ui::with_app(app);
    let messages = ui.window_event(loom_ui::WindowEvent::CloseRequested);
    assert!(
        messages.iter().any(|m| matches!(m, Message::File(FileAction::Close))),
        "{messages:?}"
    );
    assert!(ui.app().overlays.question.is_some(), "the unsaved-changes question");
    assert!(!ui.app().quit);
}

/// A close request through the runtime, with nothing unsaved, quits.
#[test]
fn a_close_request_with_no_changes_quits() {
    let mut ui = crate::ui_test::Ui::with_app(crate::tests::app());
    assert!(!ui.app().unsaved());
    let _ = ui.window_event(loom_ui::WindowEvent::CloseRequested);
    assert!(ui.app().overlays.question.is_none());
    assert!(ui.app().quit, "the app quits");
}

/// The other window events: a dropped file becomes its message, a new
/// scale a redraw, and the rest nothing.
#[test]
fn window_events_become_their_messages() {
    let path = std::path::PathBuf::from("/tmp/a.ron");
    assert!(matches!(
        window_message(&loom_ui::WindowEvent::FileDropped(path.clone())),
        Some(Message::FileDropped(found)) if found == path
    ));
    assert!(matches!(
        window_message(&loom_ui::WindowEvent::ScaleChanged(2.0)),
        Some(Message::WindowRescaled)
    ));
    assert!(window_message(&loom_ui::WindowEvent::Focused(true)).is_none());
    assert!(window_message(&loom_ui::WindowEvent::Hidden(true)).is_none());
}

/// The modulation example's filter, its cutoff knob, and the app with the
/// LFO's live dot on the knob, after the canvas's first report.
fn modulated_knob() -> (crate::ui_test::Ui, u32, usize) {
    let mut ui = crate::ui_test::Ui::open("modulation.ron");
    let _ = ui.redraw();
    let filter = 4;
    let descriptor = ui
        .app()
        .session
        .controller
        .graph()
        .node(loom_core::ModuleId(filter))
        .unwrap()
        .descriptor;
    let knob = descriptor.panel.widgets.iter().position(|w| w.binds("cutoff")).unwrap();
    (ui, filter, knob)
}

/// Plays a tenth of a second and runs the frame refresh of live dots.
/// Returns whether the panel values' generation moved.
fn play_a_frame(ui: &mut crate::ui_test::Ui) -> bool {
    let before = ui.app().session.values.generation();
    ui.app_mut().process(4_800);
    let _ = ui.app_mut().send(crate::Message::LiveFrame);
    ui.app().session.values.generation() != before
}

/// A moving LFO's live dot moves the panel values while its knob is on
/// screen, and not while the canvas reports it off screen or at far zoom
/// (an empty list), so it asks for no frame then (ui-layer.md, section 2,
/// rule 8). When the knob comes back on screen it shows where the LFO is
/// now, at once.
#[test]
fn a_live_dot_moves_only_while_its_knob_is_shown() {
    let (mut ui, filter, knob) = modulated_knob();
    assert!(
        ui.app()
            .session
            .visible_controls
            .as_ref()
            .is_some_and(|shown| shown.contains(&filter)),
        "the canvas reported the filter on screen"
    );
    assert!(play_a_frame(&mut ui), "the dot moves while shown");
    let _ = ui
        .app_mut()
        .send(crate::Message::Canvas(loom_canvas::CanvasEvent::VisibleControls(
            Vec::new(),
        )));
    let held = ui.app().session.values.get(filter, knob).cloned();
    for _ in 0..3 {
        assert!(!play_a_frame(&mut ui), "off screen or far, nothing moves");
    }
    assert_eq!(ui.app().session.values.get(filter, knob).cloned(), held);
    let _ = ui
        .app_mut()
        .send(crate::Message::Canvas(loom_canvas::CanvasEvent::VisibleControls(vec![
            filter,
        ])));
    let app = ui.app();
    let cutoff = app
        .session
        .controller
        .graph()
        .node(loom_core::ModuleId(filter))
        .unwrap()
        .descriptor
        .param_index("cutoff")
        .unwrap();
    let now = app.session.controller.modulated(loom_core::ModuleId(filter), cutoff);
    assert!(now.is_some());
    assert_eq!(
        app.session.values.get(filter, knob).and_then(|value| value.live),
        now,
        "shown again, the dot is where the LFO is now"
    );
}
