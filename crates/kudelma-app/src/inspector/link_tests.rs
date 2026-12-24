//! A link's name in the inspector (routing.md, Send and receive): typing a
//! Send's new name takes its Receives with it, in one undo step, and the
//! tiles show each name, with a status line under it.

use super::ids;
use crate::Message;
use crate::ui_test::Ui;
use kudelma_core::{ModuleId, SlotData};
use kudelma_modules::route::{RECEIVE, SEND};
use kudelma_ui_core::{Key, Modifiers};

/// A window with a Send and two Receives, all at the default name, and a
/// third Receive named "other", with the Send selected.
fn with_links() -> (Ui, [u32; 4]) {
    let mut ui = Ui::open("sine.ron");
    let app = ui.app_mut();
    let mut add = |d| app.session.controller.add_module(d).expect("a built-in module").0;
    let ids = [add(&SEND), add(&RECEIVE), add(&RECEIVE), add(&RECEIVE)];
    app.session
        .controller
        .set_data(ModuleId(ids[3]), 0, SlotData::Text("other".into()))
        .unwrap();
    app.commit();
    ui.send(Message::Canvas(kudelma_canvas::CanvasEvent::Select(vec![ids[0]])));
    let _ = ui.redraw();
    (ui, ids)
}

/// The name module `id` holds, `None` at its default.
fn name(ui: &Ui, id: u32) -> Option<String> {
    let node = ui.app().session.controller.graph().node(ModuleId(id)).unwrap();
    node.data(0).and_then(SlotData::text).map(str::to_string)
}

/// The tile text of module `id`'s readout, and its status line.
fn readout(ui: &Ui, id: u32) -> (String, String) {
    let value = ui.app().session.values.get(id, 0).cloned().unwrap_or_default();
    (value.text, value.status)
}

/// A readout's words as `readout` gives them.
fn shown(text: &str, status: &str) -> (String, String) {
    (text.to_string(), status.to_string())
}

/// Renaming a Send renames the Receives joined to it, and no other, in one
/// undo step (rule 9).
#[test]
fn a_send_renamed_takes_its_receives() {
    let (mut ui, [send, joined, also, other]) = with_links();
    assert_eq!(readout(&ui, send), shown("send", "2 Receives"));
    assert_eq!(readout(&ui, other), shown("other", "No Send with this name"));
    let field = ids::text_field(&ids::panel(send), "name");
    let at = ui.field(&field);
    ui.move_to(at);
    ui.press();
    ui.release();
    ui.tap(Key::End, Modifiers::NONE);
    for _ in 0.."send".len() {
        ui.tap(Key::Backspace, Modifiers::NONE);
    }
    ui.typewrite("drums");
    ui.tap(Key::Enter, Modifiers::NONE);
    for id in [send, joined, also] {
        assert_eq!(name(&ui, id).as_deref(), Some("drums"), "module {id}");
    }
    assert_eq!(name(&ui, other).as_deref(), Some("other"));
    let _ = ui.redraw();
    assert_eq!(readout(&ui, send), shown("drums", "2 Receives"));
    assert_eq!(readout(&ui, joined), shown("drums", ""));
    ui.send(Message::Undo);
    for id in [send, joined, also] {
        assert_eq!(name(&ui, id), None, "module {id} is back at the default");
    }
}

/// Escape drops a typed name: the field shows the slot's text again and
/// nothing changes (module-data.md, Text).
#[test]
fn escape_drops_a_typed_name() {
    let (mut ui, [send, ..]) = with_links();
    let field = ids::text_field(&ids::panel(send), "name");
    let at = ui.field(&field);
    ui.move_to(at);
    ui.press();
    ui.release();
    ui.typewrite("x");
    assert!(ui.app().session.gestures.text_draft(send, 0).is_some());
    ui.tap(Key::Escape, Modifiers::NONE);
    assert_eq!(ui.app().session.gestures.text_draft(send, 0), None);
    assert_eq!(name(&ui, send), None);
}

/// A screen reader's text sets a name as typing and Enter would, and any
/// text is taken as it is: a name is a label, never read as code.
#[test]
fn a_screen_readers_text_sets_the_name() {
    let (mut ui, [send, ..]) = with_links();
    let set = crate::panel_actions::SetText::Text { module: send, index: 0 };
    for message in set.messages("a * q") {
        ui.send(message);
    }
    assert_eq!(name(&ui, send).as_deref(), Some("a * q"));
}

/// A screen reader hears a readout's name and its status line together,
/// and a joined end's name alone (panel-widgets.md, Readout).
#[test]
fn the_status_line_is_heard_with_the_name() {
    let mut ui = Ui::open("named-links.ron");
    let _ = ui.redraw();
    let labels = |ui: &mut Ui| -> Vec<String> {
        let tree = ui.a11y_update();
        tree.nodes
            .iter()
            // A readout is a label node, its words its value.
            .filter_map(|(_, node)| node.value())
            .filter(|label| label.starts_with("Name"))
            .map(str::to_string)
            .collect()
    };
    let joined = labels(&mut ui);
    // The Send counts its Receives; a joined Receive says its name alone.
    let heard = |words: &str| joined.iter().filter(|label| *label == words).count();
    assert_eq!(heard("Name: pitch. 2 Receives"), 1, "{joined:?}");
    assert_eq!(heard("Name: pitch"), 2, "{joined:?}");
    // One Receive's name no longer matches.
    let app = ui.app_mut();
    app.set_module_data(ModuleId(3), 0, SlotData::Text("other".into()))
        .unwrap();
    app.refresh();
    let _ = ui.redraw();
    let broken = labels(&mut ui);
    assert!(
        broken
            .iter()
            .any(|label| label == "Name: other. No Send with this name"),
        "{broken:?}"
    );
}

/// A Receive added live inside a sub-patch takes that level as its scope
/// when the app commits, so a Send above never feeds it, while one added
/// beside the Send joins (routing.md, Send and receive, rule 2).
#[test]
fn a_receive_added_live_in_a_sub_patch_stays_on_its_level() {
    use kudelma_core::LinkState;
    use kudelma_patch::ModulePath;
    let mut ui = Ui::open("fade.ron");
    let app = ui.app_mut();
    let mut add = |level: &ModulePath, descriptor| {
        let (_, id) = app.session.hierarchy.new_module(level).unwrap();
        app.session.controller.add_module_with_id(id, descriptor).unwrap();
        id
    };
    let send = add(&ModulePath::root(), &SEND);
    let beside = add(&ModulePath::root(), &RECEIVE);
    let inside = add(&ModulePath::top(3), &RECEIVE);
    assert!(app.commit());
    let graph = app.session.controller.graph();
    assert_eq!(graph.link_state(send), Some(LinkState::Send { receives: 1 }));
    assert_eq!(graph.link_state(beside), Some(LinkState::Joined));
    assert_eq!(graph.link_state(inside), Some(LinkState::NoSend));
}
