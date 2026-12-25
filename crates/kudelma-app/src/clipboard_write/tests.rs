//! Copy and cut wait for the clipboard's answer (`docs/design/clipboard.md`,
//! When the clipboard does not take the text; issue #840).

use super::*;
use crate::tests::app;
use kudelma_core::{ModuleId, input, output};
use kudelma_modules::{math, osc};
use std::collections::BTreeSet;

/// A sine into a multiply, both selected, with no undo steps yet.
fn two_selected(app: &mut App) -> (ModuleId, ModuleId) {
    let sine = app.session.controller.add_module(&osc::OSCILLATOR).unwrap();
    let vca = app.session.controller.add_module(&math::MUL).unwrap();
    app.session
        .controller
        .connect_ports(sine, output!(osc::OSCILLATOR, "out"), vca, input!(math::MUL, "a"))
        .unwrap();
    app.session.positions.insert(sine.0, (0.0, 0.0));
    app.session.positions.insert(vca.0, (240.0, 0.0));
    app.commit();
    app.session.edits.history.clear();
    app.session.selection = BTreeSet::from([sine.0, vca.0]);
    (sine, vca)
}

/// Whether the graph holds the module `id`.
fn has(app: &App, id: ModuleId) -> bool {
    app.session.controller.graph().node(id).is_some()
}

/// A cut the clipboard took deletes exactly the group it copied, as one
/// undo step, and says so only then.
#[test]
fn an_accepted_cut_deletes_its_group_as_one_step() {
    let mut app = app();
    let (sine, vca) = two_selected(&mut app);
    app.cut().expect("a cut");
    assert!(has(&app, sine) && has(&app, vca), "nothing goes before the answer");
    assert_ne!(app.alerts.status(), "Cut 2 modules");
    app.answer_write(ClipboardWritten::Accepted);
    assert!(!has(&app, sine) && !has(&app, vca));
    assert_eq!(app.alerts.status(), "Cut 2 modules");
    assert_eq!(app.session.edits.history.len(), 1, "one step");
    app.undo();
    assert!(has(&app, sine) && has(&app, vca));
}

/// A cut the clipboard refused keeps the graph and the selection, adds no
/// undo step, and says why.
#[test]
fn a_refused_cut_keeps_everything_and_says_so() {
    let mut app = app();
    let (sine, vca) = two_selected(&mut app);
    let selection = app.session.selection.clone();
    app.cut().expect("a cut");
    app.answer_write(ClipboardWritten::Refused);
    assert!(has(&app, sine) && has(&app, vca));
    assert_eq!(app.session.selection, selection);
    assert!(app.session.edits.history.undo_step().is_none());
    assert_eq!(app.alerts.status(), CUT_NOT_WRITTEN);
    assert!(app.session.clipboard_write.is_none(), "the answer ends the wait");
}

/// Copy says what it copied only once the clipboard took it, and a
/// refused copy says it could not.
#[test]
fn copy_reports_success_only_after_acceptance() {
    let mut app = app();
    two_selected(&mut app);
    app.copy().expect("a copy");
    assert_ne!(app.alerts.status(), "Copied 2 modules");
    app.answer_write(ClipboardWritten::Accepted);
    assert_eq!(app.alerts.status(), "Copied 2 modules");
    app.copy().expect("a copy");
    app.answer_write(ClipboardWritten::Refused);
    assert_eq!(app.alerts.status(), COULD_NOT_WRITE);
}

/// An answer that comes after the selection changed deletes the group the
/// cut copied, not the new selection. One that comes after the patch
/// changed deletes nothing, and says the modules were only copied.
#[test]
fn a_late_answer_never_deletes_a_different_selection() {
    let mut app = app();
    let (sine, vca) = two_selected(&mut app);
    let other = app.session.controller.add_module(&osc::OSCILLATOR).unwrap();
    app.commit();
    app.session.edits.history.clear();
    app.session.selection = BTreeSet::from([sine.0, vca.0]);
    app.cut().expect("a cut");
    app.session.selection = BTreeSet::from([other.0]);
    app.answer_write(ClipboardWritten::Accepted);
    assert!(!has(&app, sine) && !has(&app, vca), "the group it copied");
    assert!(has(&app, other), "not the selection made since");

    app.session.selection = BTreeSet::from([other.0]);
    app.cut().expect("a cut");
    app.session.controller.add_module(&math::MUL).unwrap();
    app.answer_write(ClipboardWritten::Accepted);
    assert!(has(&app, other), "the patch changed meanwhile");
    assert_eq!(app.alerts.status(), CUT_OVERTAKEN);
}

/// An answer that comes after New edits nothing in the new patch, and a
/// cut replaced by a later one is answered by the later one alone.
#[test]
fn an_answer_after_a_patch_switch_or_a_later_cut_does_nothing() {
    let mut app = app();
    two_selected(&mut app);
    app.cut().expect("a cut");
    let old = app.latest_write();
    assert!(app.replace_with_empty_patch(), "New, after Don't Save");
    let id = app.session.id;
    assert_ne!(id, old.session, "a new session");
    assert!(app.session.clipboard_write.is_none());
    let nodes = app.session.controller.graph().nodes().count();
    let _ = app.send(Message::ClipboardWritten {
        request: old,
        written: ClipboardWritten::Accepted,
    });
    assert_eq!(app.session.controller.graph().nodes().count(), nodes);
    assert!(app.session.edits.history.undo_step().is_none());

    let (sine_two, vca_two) = two_selected(&mut app);
    app.session.selection = BTreeSet::from([sine_two.0]);
    app.cut().expect("the first cut");
    let first = app.latest_write();
    app.session.selection = BTreeSet::from([vca_two.0]);
    app.cut().expect("the second cut");
    let _ = app.send(Message::ClipboardWritten {
        request: first,
        written: ClipboardWritten::Accepted,
    });
    assert!(
        has(&app, sine_two) && has(&app, vca_two),
        "the older answer deletes nothing"
    );
    app.answer_write(ClipboardWritten::Accepted);
    assert!(has(&app, sine_two) && !has(&app, vca_two), "the latest cut goes");
}

/// An ordinary copy in one patch pastes into the next: the clipboard's
/// text is the patch's, not the session's.
#[test]
fn a_copy_pastes_into_another_patch() {
    let mut app = app();
    two_selected(&mut app);
    let text = app.copy().expect("a copy");
    app.answer_write(ClipboardWritten::Accepted);
    assert!(app.replace_with_empty_patch(), "New, after Don't Save");
    let nodes = app.session.controller.graph().nodes().count();
    app.paste(
        kudelma_ui_core::Point::new(100.0, 100.0),
        kudelma_ui::ClipboardText::Text(text),
    );
    assert_eq!(app.session.controller.graph().nodes().count(), nodes + 2);
    assert_eq!(app.alerts.status(), "Pasted 2 modules");
}
