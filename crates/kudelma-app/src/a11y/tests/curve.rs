//! What a screen reader meets on a curve: a group with a slider for each
//! point's place and height and each segment's bend, actions that edit the
//! curve as the keys do, and a focus that follows the keys inside it
//! (panel-widgets.md, Curve, Screen reader).

use super::grid::sequence;
use crate::ui_test::Ui;
use crate::ui_test::announced::Listener;
use accesskit::{Action, Role};
use kudelma_core::Pattern;
use kudelma_ui_core::{Key, UiId};

/// The UI ID of `test.sequence`'s curve on `slot`, on module 1.
fn curve(slot: &str) -> UiId {
    crate::a11y::tree::tile_id(1).with("curve").with(slot)
}

/// The slider of point `point`'s height, or with `level` false its place
/// across, on the `shape` curve: a triangle through (0.5, 1), whose axis
/// words are "phase" and "level". Its IDs say "time" and "level" whatever
/// the words.
fn point(point: u64, level: bool) -> UiId {
    curve("shape")
        .with("point")
        .with(point)
        .with(if level { "level" } else { "time" })
}

/// The slider of segment `segment`'s bend on the `shape` curve.
fn segment(segment: u64) -> UiId {
    curve("shape").with("segment").with(segment)
}

/// Presses and lets go of `key`.
fn tap(ui: &mut Ui, key: Key) {
    let _ = ui.key_down(key, false);
    let _ = ui.key_up(key);
}

/// An editable curve is a group of sliders: two for each point, named in
/// its axis words, and one for each segment's bend from -1 to 1. An end
/// point's place across is read-only.
#[test]
fn a_curve_is_a_group_of_sliders() {
    let mut ui = sequence(Pattern::empty());
    let tree = ui.a11y_tree();
    assert_eq!(tree.node_by_id(&curve("shape")).role(), Role::Group);
    let middle = tree.node_by_id(&point(1, false));
    assert_eq!(middle.role(), Role::Slider);
    assert_eq!(middle.name(), Some("Point 2 phase"));
    assert_eq!(middle.number(), Some(0.5));
    assert!(!middle.is_read_only());
    assert_eq!(tree.node_by_id(&point(1, true)).name(), Some("Point 2 level"));
    assert!(tree.node_by_id(&point(0, false)).is_read_only(), "an end's place");
    assert!(!tree.node_by_id(&point(0, true)).is_read_only(), "an end's height");
    let bend = tree.node_by_id(&segment(1));
    assert_eq!(bend.name(), Some("Segment 2 bend"));
    assert_eq!(bend.range(), Some((-1.0, 1.0)));
}

/// Decrement steps a point's height 1% and Increment a bend 0.05, and Set
/// value sets a place across, kept between its neighbours; an end point's
/// place takes none.
#[test]
fn a_reader_edits_a_curve_as_the_keys_do() {
    let mut ui = sequence(Pattern::empty());
    let number = |ui: &mut Ui, id: &UiId| {
        let _ = ui.redraw();
        ui.a11y_tree().node_by_id(id).number().unwrap()
    };
    ui.a11y_action(&point(1, true), Action::Decrement);
    assert!((number(&mut ui, &point(1, true)) - 0.99).abs() < 1e-6);
    ui.a11y_action(&segment(0), Action::Increment);
    assert!((number(&mut ui, &segment(0)) - 0.05).abs() < 1e-6);
    ui.a11y_set_value(&point(1, false), 2.0);
    assert_eq!(number(&mut ui, &point(1, false)), 1.0, "up to its right neighbour");
    ui.a11y_action(&point(0, false), Action::Increment);
    assert_eq!(number(&mut ui, &point(0, false)), 0.0, "an end stays put");
}

/// Focus on a point's height puts the keys inside on that point, and the
/// tree reports that slider; Right moves to the next segment, and the tree
/// follows. A grab says so in the slider's description.
#[test]
fn focus_on_a_slider_selects_its_part() {
    let mut ui = sequence(Pattern::empty());
    ui.a11y_action(&point(1, true), Action::Focus);
    let _ = ui.redraw();
    assert_eq!(ui.a11y_tree().focused().ui_id(), Some(&point(1, true)));
    tap(&mut ui, Key::Right);
    let _ = ui.redraw();
    assert_eq!(ui.a11y_tree().focused().ui_id(), Some(&segment(1)));
    tap(&mut ui, Key::Enter);
    let _ = ui.redraw();
    assert_eq!(ui.a11y_tree().focused().description(), Some("Grabbed."));
    tap(&mut ui, Key::Left);
    let _ = ui.redraw();
    assert_eq!(
        ui.a11y_tree().focused().ui_id(),
        Some(&segment(1)),
        "a grabbed segment's Left does nothing"
    );
}

/// A grab and a let-go are announced, and Tab during a grab takes the
/// grab's line back.
#[test]
fn a_grab_and_a_let_go_are_announced() {
    use crate::canvas::access::{LET_GO_SAID, curve_said};
    let mut ui = sequence(Pattern::empty());
    let mut listener = Listener::starts(&mut ui);
    ui.a11y_action(&point(1, false), Action::Focus);
    let _ = listener.hears(&mut ui);
    let [_, point_grab, _] = curve_said();
    tap(&mut ui, Key::Space);
    assert_eq!(listener.hears(&mut ui), std::slice::from_ref(&point_grab));
    tap(&mut ui, Key::Escape);
    assert_eq!(listener.hears(&mut ui), [LET_GO_SAID]);
    tap(&mut ui, Key::Space);
    let _ = listener.hears(&mut ui);
    tap(&mut ui, Key::Tab);
    assert_ne!(ui.app().alerts.status(), point_grab, "the keys left the curve");
}

/// A remove of a point that holds a marker does nothing, and the status
/// line says why, in the marker's label. Its sliders say the markers it
/// holds, and the words follow a marker that moves.
#[test]
fn a_marked_point_is_kept_and_the_line_says_why() {
    use kudelma_core::{Curve, CurvePoint, ModuleId, SlotData, data_index};
    let mut ui = sequence(Pattern::empty());
    let slot = data_index!(kudelma_modules::test_modules::SEQUENCE, "curve");
    let held = Curve::of_points(
        vec![
            CurvePoint::new(0.0, 0.0),
            CurvePoint::new(0.5, 1.0),
            CurvePoint::new(1.0, 0.0),
        ],
        vec![("hold".to_owned(), 1), ("start".to_owned(), 2), ("end".to_owned(), 2)],
    );
    ui.app_mut()
        .session
        .controller
        .set_data_all(vec![(ModuleId(1), slot, SlotData::Curve(std::sync::Arc::new(held)))])
        .unwrap();
    let session = &mut ui.app_mut().session;
    session
        .data_widgets
        .refresh(&session.controller, &session.hierarchy, None, &session.lights);
    let _ = ui.redraw();
    let middle = curve("curve").with("point").with(1u64).with("time");
    let last = curve("curve").with("point").with(2u64).with("level");
    let tree = ui.a11y_tree();
    assert_eq!(tree.node_by_id(&middle).description(), Some("Hold marker here."));
    assert_eq!(
        tree.node_by_id(&last).description(),
        Some("Start marker here. End marker here. End point, always a corner.")
    );
    assert_eq!(
        tree.node_by_id(&curve("curve").with("point").with(0u64).with("level"))
            .description(),
        Some("End point, always a corner.")
    );
    // A flag's drag moves the hold marker to the first point, and the
    // words move with it.
    let widget = (kudelma_modules::test_modules::SEQUENCE.panel.widgets.iter())
        .position(|widget| widget.data_slot() == Some("curve"))
        .unwrap();
    let mark = |ui: &mut Ui, point| {
        let module = 1;
        ui.send(crate::Message::Canvas(kudelma_canvas::CanvasEvent::CurvePress {
            module,
            widget,
        }));
        ui.send(crate::Message::Canvas(kudelma_canvas::CanvasEvent::CurveEdit {
            module,
            widget,
            edit: kudelma_canvas::CurveEdit::Mark { marker: 0, point },
            moving: false,
        }));
        ui.send(crate::Message::Canvas(kudelma_canvas::CanvasEvent::CurveRelease {
            module,
            widget,
        }));
        let _ = ui.redraw();
    };
    mark(&mut ui, 0);
    let tree = ui.a11y_tree();
    let first = curve("curve").with("point").with(0u64).with("level");
    assert_eq!(
        tree.node_by_id(&first).description(),
        Some("Hold marker here. End point, always a corner.")
    );
    assert_eq!(tree.node_by_id(&middle).description(), None);
    // Back on the middle point for the remove below.
    mark(&mut ui, 1);
    ui.a11y_action(&middle, Action::Focus);
    let _ = ui.redraw();
    tap(&mut ui, Key::Delete);
    assert_eq!(ui.app().alerts.status(), "This point holds the Hold marker.");
    let _ = ui.redraw();
    assert_eq!(ui.a11y_tree().node_by_id(&middle).number(), Some(0.5), "still there");
}

/// A point's menu moves a marker to it, from the keys or a screen reader:
/// Alt+Enter on a selected point opens its menu, which lists "Move hold
/// marker here" for each marker elsewhere, first, and picking it moves the
/// marker and says so; ShowContextMenu on a point's slider opens the same
/// menu (panel-widgets.md, Curve, Context menu).
#[test]
fn a_point_s_menu_moves_a_marker_to_it() {
    use kudelma_ui_core::Modifiers;
    let mut ui = sequence(Pattern::empty());
    let end = curve("curve").with("point").with(1u64).with("level");
    ui.a11y_action(&end, Action::Focus);
    let _ = ui.redraw();
    ui.tap(Key::Enter, Modifiers::ALT);
    let menu = ui.app().menu_model().expect("the point's menu");
    let labels: Vec<&str> = menu.items.iter().take(3).map(|item| item.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "Move Hold marker here",
            "Move Start marker here",
            "Move End marker here"
        ]
    );
    let message = menu.items[0].message.clone().expect("an action");
    ui.send(crate::Message::CloseTileMenu);
    ui.send(message);
    let _ = ui.redraw();
    assert_eq!(ui.app().alerts.status(), "Hold marker here.");
    assert_eq!(
        ui.a11y_tree().node_by_id(&end).description(),
        Some("Hold marker here. End point, always a corner.")
    );
    // The reader opens the same menu, now without the marker the point holds.
    ui.a11y_action(&end, Action::ShowContextMenu);
    let menu = ui.app().menu_model().expect("the point's menu");
    assert_eq!(menu.items[0].label, "Move Start marker here");
}

/// The Segment envelope's panel curve is editable: lowering its second
/// point's height from the default 1 takes 1% off, and the curve reads the
/// new height (modulation-sources.md, Segment envelope, Panel).
#[test]
fn the_segment_envelope_s_panel_curve_is_editable() {
    let text = r#"Patch(version: 1, modules: [PatchModule(id: 1, kind: "core.mod.drawn-envelope@1")])"#;
    let mut ui = Ui::with_app(crate::tests::app_with_text(text));
    ui.centre_on(1);
    ui.zoom_canvas(1.0);
    let _ = ui.redraw();
    let height = point(1, true);
    assert_eq!(ui.a11y_tree().node_by_id(&height).number(), Some(1.0));
    ui.a11y_action(&height, Action::Decrement);
    let _ = ui.redraw();
    let now = ui.a11y_tree().node_by_id(&height).number().unwrap();
    assert!((now - 0.99).abs() < 1e-6, "the height is now {now}");
}

/// On a curve that repeats, C turns the selected point smooth and says so,
/// and the reader hears it on the point and on the segments it shapes. A
/// second press turns it back.
#[test]
fn c_turns_a_point_smooth_and_says_so() {
    let mut ui = sequence(Pattern::empty());
    let (middle, beside) = (point(1, true), segment(0));
    ui.a11y_action(&middle, Action::Focus);
    let _ = ui.redraw();
    tap(&mut ui, Key::Character('c'));
    let _ = ui.redraw();
    assert_eq!(ui.app().alerts.status(), "Smooth point.");
    let tree = ui.a11y_tree();
    assert_eq!(tree.node_by_id(&middle).description(), Some("Smooth point."));
    let shaped = tree.node_by_id(&beside);
    assert_eq!(shaped.description(), Some("Shaped by a smooth point."));
    assert!(shaped.is_read_only());
    tap(&mut ui, Key::Character('c'));
    let _ = ui.redraw();
    assert_eq!(ui.app().alerts.status(), "Corner.");
    let tree = ui.a11y_tree();
    assert_eq!(tree.node_by_id(&middle).description(), None);
    assert!(!tree.node_by_id(&beside).is_read_only());
}

/// On an end of a curve that does not repeat, the reader hears why there is
/// no choice, the menu shows the item with the same words and no action, and
/// C says them. On a curve that repeats, an end turns smooth.
#[test]
fn an_end_point_says_it_is_always_a_corner() {
    const WHY: &str = "End point, always a corner.";
    let mut ui = sequence(Pattern::empty());
    let item = |ui: &Ui| {
        let menu = ui.app().menu_model().expect("the point's menu");
        let item = menu.items.iter().find(|item| item.label == "Smooth").expect("the item");
        (item.description.clone(), item.checked, item.message.clone())
    };
    let end = curve("curve").with("point").with(0u64).with("level");
    ui.a11y_action(&end, Action::Focus);
    let _ = ui.redraw();
    assert_eq!(ui.a11y_tree().node_by_id(&end).description(), Some(WHY));
    tap(&mut ui, Key::Character('c'));
    assert_eq!(ui.app().alerts.status(), WHY);
    ui.a11y_action(&end, Action::ShowContextMenu);
    let (why, checked, message) = item(&ui);
    assert_eq!(
        (why.as_deref(), checked),
        (Some(WHY), Some(crate::menus::Check::Box(false)))
    );
    assert!(message.is_none());
    ui.send(crate::Message::CloseTileMenu);
    let _ = ui.redraw();
    let end = point(0, true);
    assert_eq!(ui.a11y_tree().node_by_id(&end).description(), None);
    ui.a11y_action(&end, Action::ShowContextMenu);
    let (why, _, message) = item(&ui);
    assert_eq!(why, None);
    ui.send(crate::Message::CloseTileMenu);
    ui.send(message.expect("an action"));
    let _ = ui.redraw();
    assert_eq!(ui.app().alerts.status(), "Smooth point.", "also once the menu closed");
    let tree = ui.a11y_tree();
    for end in [0, 2] {
        assert_eq!(tree.node_by_id(&point(end, true)).description(), Some("Smooth point."));
    }
}

/// A new Drawn Envelope has both ends pinned at 0: a reader hears it, the
/// height is read only, and Enter says how to unpin. The menu unpins them, and
/// then an end moves; pinning puts both back in one undo step. The points
/// between have no such item.
#[test]
fn a_drawn_envelope_s_ends_unpin_from_the_menu() {
    let text = r#"Patch(version: 1, modules: [PatchModule(id: 1, kind: "core.mod.drawn-envelope@1")])"#;
    let mut ui = Ui::with_app(crate::tests::app_with_text(text));
    ui.centre_on(1);
    ui.zoom_canvas(1.0);
    let _ = ui.redraw();
    let pick = |ui: &mut Ui, at: u64, label: &str| {
        ui.a11y_action(&point(at, true), Action::ShowContextMenu);
        let menu = ui.app().menu_model().expect("the point's menu");
        let item = menu.items.iter().find(|item| item.label == label);
        let message = item.and_then(|item| item.message.clone());
        ui.send(crate::Message::CloseTileMenu);
        let found = message.is_some();
        if let Some(message) = message {
            ui.send(message);
        }
        let _ = ui.redraw();
        found
    };
    let end = point(0, true);
    let level = |ui: &mut Ui| ui.a11y_tree().node_by_id(&end).number().unwrap();
    {
        let tree = ui.a11y_tree();
        let node = tree.node_by_id(&end);
        assert!(node.is_read_only());
        assert!(
            node.description()
                .unwrap()
                .contains("Pinned at 0. Unpin from the menu.")
        );
    }
    ui.a11y_action(&end, Action::Focus);
    let _ = ui.redraw();
    tap(&mut ui, Key::Enter);
    assert_eq!(ui.app().alerts.status(), "Pinned at 0. Unpin from the menu.");
    ui.a11y_action(&end, Action::Increment);
    let _ = ui.redraw();
    assert_eq!(level(&mut ui), 0.0);
    assert!(!pick(&mut ui, 1, "Unpin ends"), "a point between has no pin");
    assert!(pick(&mut ui, 0, "Unpin ends"));
    assert_eq!(ui.app().alerts.status(), "Ends unpinned.");
    ui.a11y_action(&end, Action::Increment);
    let _ = ui.redraw();
    assert!((level(&mut ui) - 0.01).abs() < 1e-6);
    // The result keeps the line until the selection moves, and the hint
    // of the next part shows then.
    assert_eq!(ui.app().alerts.status(), "Ends unpinned.");
    tap(&mut ui, Key::Right);
    let _ = ui.redraw();
    assert_eq!(ui.app().alerts.status(), kudelma_canvas::SEGMENT_KEYS_HINT);
    assert!(pick(&mut ui, 0, "Pin ends at 0"));
    assert_eq!(ui.app().alerts.status(), "Ends pinned.");
    assert_eq!(level(&mut ui), 0.0);
    ui.send(crate::Message::Undo);
    let _ = ui.redraw();
    assert!((level(&mut ui) - 0.01).abs() < 1e-6, "one undo step");
}
