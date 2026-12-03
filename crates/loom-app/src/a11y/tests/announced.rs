//! What a screen reader announces unasked: one message is one
//! announcement, and nothing that moves is one (ui-layer.md, section 7,
//! rule 33).

use crate::alerts::Cause;
use crate::ui_test::Ui;
use crate::ui_test::announced::Listener;
use crate::{Message, settings};
use accesskit::{Live, Role};
use loom_core::ModuleId;
use loom_ui_core::{Key, Modifiers};

/// No message, so a listener's silence can be compared.
const SILENCE: [&str; 0] = [];

/// The example patch's window with a screen reader listening.
fn listened() -> (Ui, Listener) {
    let mut ui = Ui::open("subtractive.ron");
    let listener = Listener::starts(&mut ui);
    (ui, listener)
}

/// Only a status has the live setting on, and politely: no meter, light,
/// reading, label, or group has it, so nothing that moves is announced. The
/// × inside a status has it off, so it is not announced beside it.
#[test]
fn only_a_status_is_live_and_it_is_polite() {
    let mut ui = Ui::open("subtractive.ron");
    ui.app_mut().alerts.error(Cause::File, "Patch not saved");
    for _ in 0..4 {
        ui.app_mut().process(512);
    }
    let mut statuses = 0;
    for (id, node) in ui.a11y_update().nodes {
        let live = node.live().filter(|live| *live != Live::Off);
        let status = (node.role() == Role::Status).then_some(Live::Polite);
        assert_eq!(live, status, "{id:?}: {node:?}");
        statuses += usize::from(live.is_some());
    }
    assert!(statuses > 0, "the error is a status");
}

/// A warning is announced once, with the canvas keeping the focus and the
/// engine running. Clearing the line, and ordinary info, announce nothing.
/// The same warning after that is a new message.
#[test]
fn a_warning_is_announced_once() {
    let (mut ui, mut listener) = listened();
    let focus = ui.runtime().focused().cloned();
    ui.app_mut().alerts.warn("No room for that");
    assert_eq!(listener.hears(&mut ui), ["Warning: No room for that"]);
    for _ in 0..4 {
        ui.app_mut().process(4800);
        assert_eq!(listener.hears(&mut ui), SILENCE, "a moving meter says nothing");
    }
    assert_eq!(ui.runtime().focused().cloned(), focus);
    ui.app_mut().alerts.say("");
    assert_eq!(listener.hears(&mut ui), SILENCE, "a cleared line says nothing");
    ui.app_mut().alerts.say("Saved");
    assert_eq!(listener.hears(&mut ui), SILENCE, "info is read, not announced");
    ui.app_mut().alerts.warn("No room for that");
    assert_eq!(listener.hears(&mut ui), ["Warning: No room for that"]);
    ui.app_mut().alerts.warn("No room for this");
    assert_eq!(listener.hears(&mut ui), ["Warning: No room for this"]);
}

/// The result of work the player waits for is announced each time, also
/// with the same words.
#[test]
fn spoken_info_is_announced_each_time() {
    let (mut ui, mut listener) = listened();
    for _ in 0..2 {
        ui.app_mut().alerts.announce("Loaded kick.wav");
        assert_eq!(listener.hears(&mut ui), ["Loaded kick.wav"]);
        assert_eq!(listener.hears(&mut ui), SILENCE);
    }
}

/// S on a focused face is announced once per press: again for a second
/// press with the same words, not for a held key, and nothing as the line
/// goes after 10 s (module-faces.md, Reading a face's whole state).
#[test]
fn s_on_a_face_is_announced_once_per_press() {
    const SVF_TILE: u32 = 4;
    let (mut ui, mut listener) = listened();
    ui.app_mut().session.selection = [SVF_TILE].into_iter().collect();
    ui.app_mut().a11y.request_control(Some((SVF_TILE, 0)));
    let _ = listener.hears(&mut ui);
    let s = |repeat| crate::ui_test::key_press(Key::Character('s'), Modifiers::NONE, Some("s"), repeat);
    ui.step(&[s(false)]);
    let first = listener.hears(&mut ui);
    assert_eq!(first.len(), 1, "{first:?}");
    assert!(first[0].starts_with("SVF response curve."), "{first:?}");
    ui.step(&[s(true)]);
    assert_eq!(listener.hears(&mut ui), SILENCE, "a held S says nothing more");
    ui.step(&[s(false)]);
    assert_eq!(listener.hears(&mut ui), first, "a second press says it again");
    let _ = ui.wake_after(crate::alerts::READING_LASTS);
    assert_eq!(listener.hears(&mut ui), SILENCE);
    assert_eq!(ui.app().alerts.severity(), crate::alerts::Severity::Normal);
}

/// A kept error is announced by the status line, and not again when it
/// moves to its own field as the next message comes, whatever kind that is.
/// Dismissing it says nothing.
#[test]
fn a_kept_error_is_announced_once() {
    for next in ["info", "spoken info", "warning"] {
        let (mut ui, mut listener) = listened();
        ui.app_mut().alerts.error(Cause::File, "Patch not saved");
        assert_eq!(listener.hears(&mut ui), ["Error: Patch not saved"], "{next}");
        let heard: &[&str] = match next {
            "info" => {
                ui.app_mut().alerts.say("Tap");
                &[]
            }
            "spoken info" => {
                ui.app_mut().alerts.announce("Tap");
                &["Tap"]
            }
            _ => {
                ui.app_mut().alerts.warn("Tap");
                &["Warning: Tap"]
            }
        };
        assert_eq!(listener.hears(&mut ui), heard, "{next}");
        let tree = ui.a11y_tree();
        let kept = tree.node_by_id(&crate::stats_bar::stats_id().with("kept"));
        assert_eq!(kept.name(), Some("Error: Patch not saved"), "it is there to be read");
        ui.app_mut().alerts.dismiss(Cause::File);
        assert_eq!(listener.hears(&mut ui), SILENCE, "{next}");
    }
}

/// A kept error the status line never said, as the next message came in the
/// same turn, is announced from its own field. So is a warning that is kept
/// and leaves the status line alone.
#[test]
fn a_kept_problem_the_line_did_not_say_is_announced() {
    let (mut ui, mut listener) = listened();
    ui.app_mut().alerts.error(Cause::File, "Patch not saved");
    ui.app_mut().alerts.say("Tap");
    assert_eq!(listener.hears(&mut ui), ["Error: Patch not saved"]);
    let (mut ui, mut listener) = listened();
    ui.app_mut().alerts.keep_warning(Cause::Autosave, "Autosave is off");
    assert_eq!(listener.hears(&mut ui), ["Warning: Autosave is off"]);
    assert_eq!(listener.hears(&mut ui), SILENCE);
}

/// A message announced before Preferences covers it is not announced again
/// when Preferences closes, however often. One that came while it was
/// covered is announced then.
#[test]
fn a_covered_status_is_not_announced_again() {
    let (mut ui, mut listener) = listened();
    let cover = |ui: &mut Ui, message| {
        let _ = ui.app_mut().send(Message::Preferences(message));
    };
    ui.app_mut().alerts.warn("No room for that");
    assert_eq!(listener.hears(&mut ui), ["Warning: No room for that"]);
    for _ in 0..2 {
        cover(&mut ui, settings::Message::Open);
        assert_eq!(listener.hears(&mut ui), SILENCE);
        assert!(
            ui.a11y_update()
                .nodes
                .iter()
                .any(|(_, node)| node.role() == Role::Status && node.is_hidden()),
            "the bar is covered"
        );
        cover(&mut ui, settings::Message::Close);
        assert_eq!(listener.hears(&mut ui), SILENCE, "said once");
    }
    cover(&mut ui, settings::Message::Open);
    let _ = listener.hears(&mut ui);
    ui.app_mut().alerts.warn("The disk is full");
    assert_eq!(listener.hears(&mut ui), SILENCE, "covered");
    cover(&mut ui, settings::Message::Close);
    assert_eq!(listener.hears(&mut ui), ["Warning: The disk is full"]);
    ui.app_mut().alerts.warn("No room for that");
    assert_eq!(
        listener.hears(&mut ui),
        ["Warning: No room for that"],
        "its words changed"
    );
}

/// Selecting a module, as its tile's meters move, announces nothing.
#[test]
fn working_on_the_canvas_announces_nothing() {
    let (mut ui, mut listener) = listened();
    for module in [1, 4, 5] {
        ui.app_mut().session.selection = [module].into_iter().collect();
        assert!(ui.app().session.controller.graph().node(ModuleId(module)).is_some());
        ui.app_mut().process(4800);
        assert_eq!(listener.hears(&mut ui), SILENCE);
    }
}
