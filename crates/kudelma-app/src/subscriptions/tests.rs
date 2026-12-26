//! Tests for what the runtime hands the app about the window
//! (`subscriptions.rs`).

use super::*;
use kudelma_core::param;
use kudelma_modules::{filter, osc};

/// The close request becomes the app's close, so the window stays open
/// until the app has asked about unsaved work (files.md). It comes as the
/// runtime's window event, as the shell hands it over.
#[test]
fn the_close_request_is_the_apps_close() {
    assert!(matches!(
        window_message(&kudelma_ui::WindowEvent::CloseRequested),
        Some(Message::File(FileAction::Close))
    ));
}

/// A close request through the runtime, with unsaved changes, asks first
/// and keeps the window open.
#[test]
fn a_close_request_with_changes_asks_first() {
    let mut app = crate::tests::app();
    app.edit(|app| {
        app.session.controller.add_module(&osc::OSCILLATOR).unwrap();
        app.commit();
    });
    let _ = crate::files::fake::asked();
    let mut ui = crate::ui_test::Ui::with_app(app);
    let messages = ui.window_event(kudelma_ui::WindowEvent::CloseRequested);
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
    let _ = ui.window_event(kudelma_ui::WindowEvent::CloseRequested);
    assert!(ui.app().overlays.question.is_none());
    assert!(ui.app().quit, "the app quits");
}

/// The other window events: a dropped file becomes its message, a new
/// scale a redraw, and the rest nothing.
#[test]
fn window_events_become_their_messages() {
    let path = std::path::PathBuf::from("/tmp/a.ron");
    assert!(matches!(
        window_message(&kudelma_ui::WindowEvent::FileDropped(path.clone())),
        Some(Message::FileDropped(found)) if found == path
    ));
    assert!(matches!(
        window_message(&kudelma_ui::WindowEvent::ScaleChanged(2.0)),
        Some(Message::WindowRescaled)
    ));
    assert!(window_message(&kudelma_ui::WindowEvent::Focused(true)).is_none());
    assert!(window_message(&kudelma_ui::WindowEvent::Hidden(true)).is_none());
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
        .node(kudelma_core::ModuleId(filter))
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
/// screen, and not while the canvas reports it off screen or at the header-and-jacks step
/// (an empty list), so it asks for no frame then (ui-layer.md, section 2,
/// rule 8). When the knob comes back on screen it shows where the LFO is
/// now, at once.
#[test]
fn a_live_dot_moves_only_while_its_knob_is_shown() {
    let (mut ui, filter, knob) = modulated_knob();
    assert!(
        ui.app()
            .session
            .seen
            .controls()
            .is_some_and(|shown| shown.contains(&filter)),
        "the canvas reported the filter on screen"
    );
    assert!(play_a_frame(&mut ui), "the dot moves while shown");
    let _ = ui
        .app_mut()
        .send(crate::Message::Canvas(kudelma_canvas::CanvasEvent::VisibleControls(
            Vec::new(),
        )));
    let held = ui.app().session.values.get(filter, knob).cloned();
    for _ in 0..3 {
        assert!(!play_a_frame(&mut ui), "off screen or far, nothing moves");
    }
    assert_eq!(ui.app().session.values.get(filter, knob).cloned(), held);
    let _ = ui
        .app_mut()
        .send(crate::Message::Canvas(kudelma_canvas::CanvasEvent::VisibleControls(
            vec![filter],
        )));
    let app = ui.app();
    let cutoff = param!(filter::SVF, "cutoff").index();
    let now = app.session.controller.modulated(kudelma_core::ModuleId(filter), cutoff);
    assert!(now.is_some());
    assert_eq!(
        app.session.values.get(filter, knob).and_then(|value| value.live),
        now,
        "shown again, the dot is where the LFO is now"
    );
}

/// Lost graphics are said in a kept warning with no dismiss button, which
/// a screen reader hears even with no frame drawn; a failed restart says
/// so in its place; and the first frame on a new device clears it, saying
/// nothing more (ui-layer.md, section 2, rule 12). The patch is not
/// touched.
#[test]
fn lost_graphics_are_said_until_a_new_device_draws() {
    use crate::alerts::{Cause, GRAPHICS_FAILED, GRAPHICS_RESTARTING};
    let mut app = crate::tests::app();
    let nodes = app.session.controller.graph().nodes().count();
    let message = window_message(&kudelma_ui::WindowEvent::Graphics(kudelma_ui::Graphics::Restarting))
        .expect("graphics reach the app");
    let _ = app.send(message);
    assert_eq!(app.alerts.status(), GRAPHICS_RESTARTING);
    let kept = app.alerts.top_kept().expect("kept");
    assert_eq!(kept.cause, Cause::Graphics);
    assert!(!kept.dismissible, "no dismiss button");
    app.alerts.dismiss(Cause::Graphics);
    assert!(app.alerts.top_kept().is_some(), "dismiss does nothing");

    let _ = app.send(Message::Graphics(kudelma_ui::Graphics::Failed));
    assert_eq!(app.alerts.status(), GRAPHICS_FAILED);
    assert_eq!(app.alerts.kept().len(), 1, "in place of the first");

    let _ = app.send(Message::Graphics(kudelma_ui::Graphics::Restored));
    assert!(app.alerts.top_kept().is_none());
    assert_eq!(app.alerts.status(), "", "nothing more is said");
    assert_eq!(app.session.controller.graph().nodes().count(), nodes);
}

/// While a Chord has chord lists, the patch's Scale module's `active`
/// readout is watched even with no tile on screen, so a scale switched by
/// a cable reaches the Root list. Without a Chord, it is not.
#[test]
fn the_active_scale_is_watched_for_the_chord_lists_off_screen() {
    let scale = r#"PatchModule(id: 2, kind: "core.pitch.scale@1")"#;
    let chord = r#"PatchModule(id: 1, kind: "core.seq.chords@1")"#;
    let watches_scale = |modules: &str| {
        let app = crate::tests::app_with_text(&format!("Patch(version: 1, modules: [{modules}])"));
        assert!(app.visible_owners().is_empty(), "no tile on screen");
        app.watched_lights()
            .is_some_and(|on| on.lights.iter().any(|entry| entry.light.0 == 2))
    };
    assert!(watches_scale(&format!("{chord}, {scale}")));
    assert!(!watches_scale(scale));
}

/// Growing Pattern's step is read as a playing step is, not as a readout's
/// number: it moves at every read, and at most every 250 ms while motion is
/// reduced (module-faces.md, The rows form, Reduced motion).
#[test]
fn a_rows_faces_step_is_read_as_a_playing_step() {
    let mut app = crate::tests::app();
    let id = app
        .session
        .controller
        .add_module(&kudelma_modules::gate::AUTOMATON)
        .unwrap();
    app.commit();
    let _ = app.send(Message::Canvas(kudelma_canvas::CanvasEvent::VisibleDisplays(vec![
        id.0,
    ])));
    let watch = app.watched_lights().expect("the face's step is on screen");
    let d = &kudelma_modules::gate::AUTOMATON;
    let face = d.panel.widgets.iter().position(|w| w.face_spec().is_some()).unwrap();
    let step: Vec<_> = watch
        .lights
        .iter()
        .filter(|entry| entry.light.0 == id.0 && entry.light.1 == face)
        .collect();
    assert_eq!(step.len(), 1, "the step alone");
    assert!(step[0].playing && step[0].readout.is_none() && step[0].range.is_some());
}
