//! A press on a button of the pane's header.

use super::*;
use crate::pane::edit::arrange_id;

/// A press on a button of the header gives it the keys, with no ring. So
/// with a tile selected on the canvas, Space after it plays nothing, and an
/// arrow moves no tile. A menu that closes gives the keys back to Arrange.
#[test]
fn a_press_on_the_header_takes_the_keys() {
    let mut ui = open(&with_panel(&patch(false), PANEL));
    ui.a11y_action(&crate::canvas::canvas_id(), Action::Focus);
    ui.send(Message::Canvas(CanvasEvent::Select(vec![2])));
    let _ = ui.redraw();
    let still = |ui: &Ui| {
        let session = &ui.app().session;
        let (module, run) = crate::transport_run(&session.controller).expect("a Transport");
        let node = session.controller.graph().node(module).expect("a node");
        (node.params[run].to_bits(), session.positions.clone())
    };
    // The canvas plays and stops by Space, which is what must not happen.
    let playing = still(&ui);
    tap(&mut ui, Key::Space, Modifiers::NONE);
    assert_ne!(still(&ui), playing, "Space plays or stops on the canvas");
    let before = still(&ui);
    for (button, name) in [(edit_id(), "Edit panel"), (arrange_id(), "Arrange")] {
        click_on(&mut ui, &button);
        if button == arrange_id() {
            assert!(ui.app().overlays.pane_menu().is_some(), "Arrange opened");
            assert_eq!(ui.app().overlays.menu_highlight(), None, "by the pointer");
            tap(&mut ui, Key::Escape, Modifiers::NONE);
        } else {
            assert_eq!(ui.runtime().focus_ring(), None, "no ring after a press");
        }
        assert_eq!(focused(&mut ui), name);
        tap(&mut ui, Key::Right, Modifiers::NONE);
        assert_eq!(still(&ui), before, "{name}");
    }
    // Space presses the button that has the keys, and nothing else.
    tap(&mut ui, Key::Space, Modifiers::NONE);
    assert!(ui.app().overlays.pane_menu().is_some(), "Space opened Arrange");
    tap(&mut ui, Key::Escape, Modifiers::NONE);
    click_on(&mut ui, &edit_id());
    assert!(!ui.app().panel_edited());
    tap(&mut ui, Key::Space, Modifiers::NONE);
    assert!(ui.app().panel_edited(), "Space turned Edit on");
    assert_eq!(still(&ui), before);
}
