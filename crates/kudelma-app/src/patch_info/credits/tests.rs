//! **Credit to** in patch info (patch-metadata.md, Credit to), through the
//! window: real presses, keys, and a screen reader's actions.

use super::*;
use crate::ui_test::Ui;
use crate::{App, FileAction, Message as AppMessage};
use kudelma_test::TempDir;
use kudelma_ui_core::{Key, Modifiers};

/// A patch file with these credits, and a sub-patch with these.
fn patch(own: &str, part: &str) -> String {
    format!(
        r#"Patch(
    version: 1,
    metadata: Metadata(name: "Drone", credit_to: [{own}]),
    subpatches: {{
        "voice": SubPatch(
            metadata: Metadata(name: "Voice", authors: ["Lena"], credit_to: [{part}]),
            modules: [(id: 1, kind: "core.osc.oscillator@1")],
        ),
    }},
    modules: [(id: 1, kind: "core.osc.oscillator@1"), (id: 2, kind: "core.struct.subpatch@1", subpatch: Some("voice"))],
)"#
    )
}

/// A window on a patch with the credits `own`, and its folder.
fn open(name: &str, own: &str, part: &str) -> (Ui, TempDir) {
    let dir = TempDir::new(&format!("credits-{name}"));
    let file = dir.join("drone.ron");
    std::fs::write(&file, patch(own, part)).unwrap();
    let mut args = crate::tests::app_args();
    args.patch = Some(file);
    let mut ui = Ui::with_app(App::new(args));
    let _ = ui.redraw();
    assert!(!ui.app().unsaved());
    (ui, dir)
}

const ADA: &str = r#"Credit(name: "Ada Example", work: "Held tones", url: "https://video.example/a")"#;
const SAM: &str = r#"Credit(name: "Sam Example")"#;

/// The stored credits.
fn stored(ui: &Ui) -> &[Credit] {
    &ui.app().session.document.info().credit_to
}

/// The runtime's focus.
fn focused(ui: &Ui) -> Option<UiId> {
    ui.runtime().focused().cloned()
}

fn status(ui: &Ui) -> String {
    ui.app().ui_snapshot().status
}

fn tap(ui: &mut Ui, key: Key) {
    let _ = ui.tap(key, Modifiers::NONE);
}

fn back(ui: &mut Ui) {
    let _ = ui.tap(Key::Tab, Modifiers::SHIFT);
}

/// Empties the focused field, and types `text`.
fn retype(ui: &mut Ui, text: &str) {
    let _ = ui.tap(Key::Character('a'), Modifiers::platform_shortcut());
    tap(ui, Key::Delete);
    let _ = ui.typewrite(text);
}

/// Presses the pointer on the part `id`.
fn click(ui: &mut Ui, id: &UiId) {
    let at = ui.field(id);
    let _ = ui.move_to(at);
    let _ = ui.press();
    let _ = ui.release();
}

/// Add credit opens a card with the focus in its Name, by the pointer and by
/// a key. Each field commits as Tab leaves it, the link gets its start, and
/// the sentence shows. It is no undo step, and marks the patch unsaved.
#[test]
fn a_credit_is_added_field_by_field() {
    let (mut ui, _dir) = open("add", "", "");
    let steps = ui.app().session.edits.history.len();
    click(&mut ui, &add_id());
    assert_eq!(focused(&ui), Some(field_id(0, Field::Name)));
    assert!(!ui.app().unsaved(), "an empty card is no change");
    let _ = ui.typewrite(" Ada Example ");
    assert!(ui.app().unsaved(), "a draft counts as unsaved");
    assert!(stored(&ui).is_empty(), "nothing is stored while typing");
    tap(&mut ui, Key::Tab);
    assert_eq!(stored(&ui)[0].name, "Ada Example");
    assert_eq!(focused(&ui), Some(field_id(0, Field::Work)));
    let _ = ui.typewrite("Held tones");
    tap(&mut ui, Key::Tab);
    let _ = ui.typewrite("video.example/a");
    tap(&mut ui, Key::Enter);
    let expected = Credit {
        name: "Ada Example".into(),
        work: "Held tones".into(),
        url: "https://video.example/a".into(),
    };
    assert_eq!(stored(&ui), std::slice::from_ref(&expected));
    let rows = ui.app().credit_rows();
    assert_eq!(rows[0].fields[2], "https://video.example/a");
    assert_eq!(rows[0].sentence, Some(expected.sentence()));
    assert_eq!(ui.app().session.edits.history.len(), steps, "no undo step");

    // From the keyboard, past the link and Remove to Add credit.
    tap(&mut ui, Key::Tab);
    assert_eq!(focused(&ui), Some(remove_id(0)));
    tap(&mut ui, Key::Tab);
    assert_eq!(focused(&ui), Some(add_id()));
    tap(&mut ui, Key::Enter);
    assert_eq!(focused(&ui), Some(field_id(1, Field::Name)));
}

/// A new credit with no name goes when the focus leaves it: with a notice
/// when something was typed, and silently when nothing was.
#[test]
fn a_credit_with_no_name_is_not_added() {
    let (mut ui, _dir) = open("nameless", "", "");
    click(&mut ui, &add_id());
    let before = status(&ui);
    back(&mut ui);
    assert!(ui.app().credit_rows().is_empty());
    assert_eq!(status(&ui), before, "nothing typed, nothing said");

    click(&mut ui, &add_id());
    tap(&mut ui, Key::Tab);
    let key = ui.app().credit_rows()[0].key;
    assert_eq!(ui.app().credit_rows()[0].errors[0], Some(NEEDS_NAME));
    let _ = ui.typewrite("Held tones");
    back(&mut ui);
    assert_eq!(focused(&ui), Some(field_id(key, Field::Name)), "still in the card");
    assert_eq!(ui.app().credit_rows()[0].fields[1], "Held tones", "the work stays");
    back(&mut ui);
    assert!(ui.app().credit_rows().is_empty());
    assert_eq!(status(&ui), "Credit not added: it needs a name");
    assert!(!ui.app().unsaved());
}

/// A cleared name and a refused link keep their text and their warning
/// while the focus is in the credit, and go back when it leaves, each with
/// its reason.
#[test]
fn refused_fields_go_back_when_the_focus_leaves_the_credit() {
    let (mut ui, _dir) = open("refused", &format!("{ADA}, {SAM}"), "");
    ui.focus(&field_id(0, Field::Name));
    retype(&mut ui, "");
    tap(&mut ui, Key::Tab);
    tap(&mut ui, Key::Tab);
    retype(&mut ui, "my video");
    tap(&mut ui, Key::Tab);
    assert_eq!(focused(&ui), Some(remove_id(0)), "Remove is in the credit");
    let row = &ui.app().credit_rows()[0];
    assert_eq!(row.fields, ["", "Held tones", "my video"]);
    assert_eq!(row.errors, [Some(NEEDS_NAME), None, Some(LINK_START)]);
    assert_eq!(stored(&ui)[0].name, "Ada Example");

    tap(&mut ui, Key::Tab);
    assert_eq!(focused(&ui), Some(field_id(1, Field::Name)));
    let row = &ui.app().credit_rows()[0];
    assert_eq!(row.fields, ["Ada Example", "Held tones", "https://video.example/a"]);
    assert_eq!(row.errors, [None; 3]);
    let said = status(&ui);
    assert!(
        said.contains("name was not changed") && said.contains("link was not changed"),
        "{said}"
    );
    assert!(!ui.app().unsaved());
}

/// Escape drops the focused field's text and gives the keys back to the
/// canvas.
#[test]
fn escape_drops_the_field() {
    let (mut ui, _dir) = open("escape", ADA, "");
    ui.focus(&field_id(0, Field::Name));
    retype(&mut ui, "Sam");
    let before = status(&ui);
    tap(&mut ui, Key::Escape);
    assert_eq!(ui.focused_field(), None);
    assert_eq!(stored(&ui)[0].name, "Ada Example");
    assert!(!ui.app().unsaved());
    assert_eq!(status(&ui), before, "an Escape is no refusal");

    click(&mut ui, &add_id());
    let _ = ui.typewrite("Sam");
    tap(&mut ui, Key::Escape);
    assert_eq!(stored(&ui).len(), 1, "a new credit goes too");
}

/// Undo in a credit's field undoes the typing in it, and never reaches the
/// patch's history (undo.md, What is not undoable, Root Patch info).
#[test]
fn undo_in_a_credit_undoes_its_typing() {
    let (mut ui, _dir) = open("undo", ADA, "");
    let steps = ui.app().session.edits.history.len();
    ui.focus(&field_id(0, Field::Work));
    let before = ui.app().credit_rows()[0].fields[1].clone();
    let _ = ui.typewrite("x");
    assert_ne!(ui.app().credit_rows()[0].fields[1], before);
    let _ = ui.tap(Key::Character('z'), Modifiers::platform_shortcut());
    assert_eq!(ui.app().credit_rows()[0].fields[1], before);
    assert_eq!(focused(&ui), Some(field_id(0, Field::Work)));
    assert_eq!(ui.app().session.edits.history.len(), steps);
    assert!(!ui.app().unsaved(), "nothing is left to commit");
}

/// Remove takes one credit, and the focus goes to the next credit's Name,
/// else the one before, else Add credit, so a second Enter removes nothing.
/// The cards after it keep their UI IDs.
#[test]
fn remove_moves_the_focus_to_a_name() {
    let three = format!("{ADA}, {SAM}, Credit(name: \"Lin\")");
    let (mut ui, _dir) = open("remove", &three, "");
    ui.focus(&field_id(1, Field::Link));
    tap(&mut ui, Key::Tab);
    assert_eq!(focused(&ui), Some(remove_id(1)));
    tap(&mut ui, Key::Enter);
    assert_eq!(status(&ui), "Removed the credit to Sam Example");
    assert_eq!(focused(&ui), Some(field_id(2, Field::Name)), "the next one");
    tap(&mut ui, Key::Enter);
    assert_eq!(stored(&ui).len(), 2, "Enter again removes nothing");

    click(&mut ui, &remove_id(2));
    assert_eq!(focused(&ui), Some(field_id(0, Field::Name)), "the one before");
    ui.app_mut().a11y_event(crate::a11y::Event::Activated);
    let _ = ui.redraw();
    ui.a11y_action(&remove_id(0), accesskit::Action::Click);
    let _ = ui.redraw();
    assert!(stored(&ui).is_empty());
    assert_eq!(focused(&ui), Some(add_id()));

    click(&mut ui, &add_id());
    let key = ui.app().credit_rows()[0].key;
    click(&mut ui, &remove_id(key));
    assert!(ui.app().credit_rows().is_empty());
    assert_eq!(status(&ui), "Removed credit 1");
}

/// A press on Remove while its credit has a refused field removes that
/// credit and says only that.
#[test]
fn remove_drops_a_refused_draft() {
    let (mut ui, _dir) = open("remove-draft", &format!("{ADA}, {SAM}"), "");
    ui.focus(&field_id(0, Field::Name));
    retype(&mut ui, "");
    click(&mut ui, &remove_id(0));
    assert_eq!(stored(&ui).len(), 1);
    assert_eq!(status(&ui), "Removed the credit to Ada Example");
    assert!(!ui.app().has_draft());
}

/// What a file holds is kept as written: a link of another kind and a
/// credit with no name show with a warning, editing another field leaves
/// them, and a save writes them back (patch-metadata.md, rule 1).
#[test]
fn what_a_file_holds_is_kept() {
    let odd = r#"Credit(name: "Ada", url: "javascript:alert(1)"), Credit(work: "Held tones")"#;
    let (mut ui, dir) = open("kept", odd, "");
    let rows = ui.app().credit_rows();
    assert_eq!(rows[0].fields[2], "javascript:alert(1)");
    assert_eq!(rows[0].errors, [None, None, Some(LINK_START)]);
    assert_eq!(rows[1].errors, [Some(NEEDS_NAME), None, None]);
    assert_eq!(
        (rows[1].spoken.as_str(), &rows[1].sentence),
        ("Credit 2, no name yet", &None)
    );
    ui.focus(&field_id(0, Field::Work));
    let _ = ui.typewrite("Drones");
    tap(&mut ui, Key::Tab);
    tap(&mut ui, Key::Tab);
    tap(&mut ui, Key::Tab);
    tap(&mut ui, Key::Tab);
    let _ = ui.typewrite("!");
    ui.send(AppMessage::File(FileAction::Save));
    assert!(!ui.app().unsaved(), "{}", status(&ui));
    let saved = crate::patch_file::load(dir.join("drone.ron"))
        .unwrap()
        .metadata
        .credit_to;
    assert_eq!(saved[0].url, "javascript:alert(1)");
    assert_eq!(saved[0].work, "Drones");
    assert_eq!((saved[1].name.as_str(), saved[1].work.as_str()), ("", "Held tones!"));
}

/// Save commits what is typed in a credit, and stops on a field that is
/// refused, with the focus on it (files.md, Text still being typed). A new
/// card with nothing typed stops nothing.
#[test]
fn a_save_commits_or_stops_on_a_credit() {
    let (mut ui, dir) = open("save", ADA, "");
    let file = dir.join("drone.ron");
    ui.focus(&field_id(0, Field::Name));
    retype(&mut ui, "Ada B. Example");
    ui.send(AppMessage::File(FileAction::Save));
    assert!(!ui.app().unsaved());
    let load = || crate::patch_file::load(&file).unwrap().metadata.credit_to;
    assert_eq!(load()[0].name, "Ada B. Example");

    ui.focus(&field_id(0, Field::Link));
    retype(&mut ui, "my video");
    ui.send(AppMessage::File(FileAction::Save));
    let _ = ui.redraw();
    assert_eq!(status(&ui), "Patch not saved: fix Link first");
    assert_eq!(focused(&ui), Some(field_id(0, Field::Link)));
    assert_eq!(ui.app().credit_rows()[0].fields[2], "my video");
    assert!(ui.app().unsaved());
    tap(&mut ui, Key::Escape);
    assert!(!ui.app().unsaved());

    click(&mut ui, &add_id());
    ui.send(AppMessage::File(FileAction::Save));
    assert!(!status(&ui).contains("not saved"), "{}", status(&ui));
    tap(&mut ui, Key::Tab);
    let _ = ui.typewrite("Held tones");
    ui.send(AppMessage::File(FileAction::Save));
    assert_eq!(status(&ui), "Patch not saved: fix Name first");
    assert_eq!(load().len(), 1);
}

/// An overlay that takes the focus is not leaving the credit: the refused
/// text waits for it to close.
#[test]
fn an_overlay_keeps_the_draft() {
    let (mut ui, _dir) = open("overlay", ADA, "");
    ui.focus(&field_id(0, Field::Name));
    retype(&mut ui, "");
    ui.send(AppMessage::PatchInfo(Message::ChooseLicence));
    let _ = ui.redraw();
    assert!(ui.app().has_credit_draft());
    assert_eq!(ui.app().credit_rows()[0].fields[0], "");
    tap(&mut ui, Key::Escape);
    let _ = ui.redraw();
    assert_eq!(focused(&ui), Some(field_id(0, Field::Name)), "the field has it back");
    assert!(ui.app().has_credit_draft());
}

/// A selection that replaces patch info ends the draft, as Tab does.
#[test]
fn selecting_a_module_leaves_the_credit() {
    let (mut ui, _dir) = open("select", ADA, "");
    ui.focus(&field_id(0, Field::Name));
    retype(&mut ui, "Sam");
    ui.send(AppMessage::Canvas(kudelma_canvas::CanvasEvent::Select(vec![1])));
    let _ = ui.redraw();
    assert_eq!(stored(&ui)[0].name, "Sam");
    assert!(!ui.app().has_draft());
}

/// A screen reader hears each card as a named group with its fields, a
/// warning as the field's description, and what the empty list is for; and
/// its SetValue on a field without focus is stored at once, or refused.
#[test]
fn a_screen_reader_reads_and_edits_a_credit() {
    let (mut ui, _dir) = open("a11y", &format!("{ADA}, {SAM}"), "");
    ui.app_mut().a11y_event(crate::a11y::Event::Activated);
    let _ = ui.redraw();
    let tree = ui.a11y_tree();
    assert_eq!(tree.node_by_id(&card_id(0)).name(), Some("Credit 1, Ada Example"));
    assert_eq!(tree.node_by_id(&field_id(0, Field::Name)).name(), Some("Name"));
    assert_eq!(
        tree.node_by_id(&remove_id(0)).name(),
        Some("Remove credit to Ada Example")
    );

    ui.a11y_set_value(&field_id(1, Field::Link), "video.example/b");
    assert_eq!(stored(&ui)[1].url, "https://video.example/b");
    ui.a11y_set_value(&field_id(1, Field::Link), "my video");
    let _ = ui.redraw();
    if focused(&ui) == Some(field_id(1, Field::Link)) {
        tap(&mut ui, Key::Tab);
        assert_eq!(
            ui.a11y_tree().node_by_id(&field_id(1, Field::Link)).description(),
            Some(LINK_START)
        );
    } else {
        assert!(status(&ui).contains("link was not changed"));
    }
    assert_eq!(stored(&ui)[1].url, "https://video.example/b");

    let (mut ui, _dir) = open("a11y-empty", "", "");
    ui.app_mut().a11y_event(crate::a11y::Event::Activated);
    let _ = ui.redraw();
    let about = ui.a11y_tree().node_by_id(&add_id()).description().map(str::to_owned);
    assert!(about.is_some_and(|about| about.contains("whose idea this patch follows")));
}

/// Credit for parts: a sub-patch keeps its credits through load and save,
/// and patch info shows each in full, with no repeats and none the patch
/// has itself.
#[test]
fn the_credits_of_parts_are_shown_and_kept() {
    let part = format!("{ADA}, {SAM}, Credit(name: \"sam example\"), Credit(name: \"Lin\")");
    let (mut ui, dir) = open("parts", r#"Credit(name: "LIN")"#, &part);
    let name = |name: &str| Credit {
        name: name.into(),
        ..Credit::default()
    };
    let ada = Credit {
        work: "Held tones".into(),
        ..name("Ada Example")
    };
    let expected = [ada.sentence(), name("Sam Example").sentence()];
    assert_eq!(ui.app().part_credit_sentences(), expected);
    ui.resize(1200.0, 1600.0);
    let _ = ui.redraw();
    assert!(ui.text("Includes parts with credit to:").is_some());

    ui.app_mut()
        .session
        .document
        .edit_info(|info| info.tags.push("a".into()));
    ui.send(AppMessage::File(FileAction::Save));
    let saved = crate::patch_file::load(dir.join("drone.ron")).unwrap();
    let names: Vec<_> = saved.subpatches["voice"]
        .metadata
        .credit_to
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    assert_eq!(names, ["Ada Example", "Sam Example", "sam example", "Lin"]);
    assert_eq!(
        saved.subpatches["voice"].metadata.credit_to[0].url,
        "https://video.example/a"
    );
}
