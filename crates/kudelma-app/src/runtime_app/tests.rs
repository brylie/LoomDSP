//! Tests for the app as the runtime runs it (`runtime_app.rs`).

use crate::tests::app;

/// The app's window spec carries the title the window shows.
#[test]
fn the_app_describes_its_window() {
    let app = app();
    let spec = kudelma_ui::App::window(&app);
    assert_eq!(spec.title, app.title());
}

/// A screen reader's start, request, and departure reach the app as its
/// own messages, a request with the UI ID the runtime found for its node
/// (ui-layer.md, section 7, rule 6). A request the runtime could not place
/// names nothing the app has, so it is dropped.
#[test]
fn a_screen_readers_events_become_the_apps() {
    use crate::Message;
    use crate::a11y::Event;
    let app = app();
    let request = accesskit::ActionRequest {
        action: accesskit::Action::Click,
        target_tree: accesskit::TreeId::ROOT,
        target_node: accesskit::NodeId(7),
        data: None,
    };
    let target: kudelma_ui_core::UiId = "toolbar/play".parse().expect("a UI ID");
    let heard = |event: kudelma_ui::AccessEvent| kudelma_ui::App::accessibility_event(&app, &event);
    assert!(matches!(
        heard(kudelma_ui::AccessEvent::Activated),
        Some(Message::A11y(Event::Activated))
    ));
    assert!(matches!(
        heard(kudelma_ui::AccessEvent::Request { request: request.clone(), target: target.clone() }),
        Some(Message::A11y(Event::Action { request: got, target: to })) if got == request && to == target
    ));
    assert!(heard(kudelma_ui::AccessEvent::Action(request)).is_none());
    assert!(matches!(
        heard(kudelma_ui::AccessEvent::Deactivated),
        Some(Message::A11y(Event::Deactivated))
    ));
}

/// A message that changes no model rebuilds no panel: the runtime
/// compares each panel's model and builds only those that changed
/// (ui-layer.md, section 2). A slow tick with no recording running is
/// such a message.
#[test]
fn a_message_that_changes_nothing_rebuilds_no_panel() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    ui.redraw();
    let before = ui.runtime().counts();
    ui.send(crate::Message::Tick);
    ui.redraw();
    let after = ui.runtime().counts();
    assert!(after.updates > before.updates, "the tick reached the app");
    assert!(
        after.panels_compared > before.panels_compared,
        "the panels were compared"
    );
    assert_eq!(after.panels_changed, before.panels_changed, "no panel was built again");
}
