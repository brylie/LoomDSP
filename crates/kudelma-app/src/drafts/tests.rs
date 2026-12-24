//! Drafts at a save (`docs/design/files.md`, Asking before losing work, Text
//! still being typed; #897), tested through the window: real presses and
//! keys on the subtractive example, whose module 4 is a filter with cutoff
//! at index 0.

use crate::files::fake::{self, Asked};
use crate::inspector::Inspector;
use crate::pane::edit::{self, inspect::Row, menu::Command};
use crate::question::{Answer, Message as QuestionMessage};
use crate::ui_test::Ui;
use crate::{FileAction, Message};
use kudelma_core::{MidiControl, ModuleId};
use kudelma_ui_core::{Key, Modifiers, UiId};
use std::path::Path;

/// The filter in the subtractive example.
const FILTER: u32 = 4;
/// Its cutoff parameter.
const CUTOFF: usize = 0;

/// The kinds of draft. A label's text stands for a frame's title and a
/// widget's caption too, which no save refuses.
#[derive(Clone, Copy, Debug)]
enum Draft {
    Tag,
    Value,
    Range,
    Label,
    Ends,
    Name,
}

/// Every kind of draft.
const DRAFTS: [Draft; 6] = [
    Draft::Tag,
    Draft::Value,
    Draft::Range,
    Draft::Label,
    Draft::Ends,
    Draft::Name,
];

/// Text that commits, or text that cannot.
#[derive(Clone, Copy, Debug)]
enum Text {
    Good,
    Bad,
}

/// The subtractive example, clean and saved, with the filter's cutoff
/// mapped to a MIDI control and on its front panel beside a label, and saved
/// that way, so every draft has something to edit.
fn clean() -> Ui {
    let mut ui = Ui::open("subtractive.ron");
    ui.app_mut()
        .session
        .controller
        .map_midi(
            MidiControl {
                channel: 0,
                controller: 21,
            },
            ModuleId(FILTER),
            CUTOFF,
        )
        .unwrap();
    ui.app_mut().commit();
    ui.send(Message::Inspector(crate::inspector::Message::Expose {
        module: FILTER,
        index: CUTOFF,
    }));
    arrange(&mut ui);
    ui.send(Message::PanelEdit(edit::Message::Command(Command::AddLabel)));
    ui.send(Message::PanelEdit(edit::Message::Toggle));
    ui.send(Message::TogglePane);
    ui.focus(&crate::toolbar::toolbar_id().with("file"));
    ui.send(Message::File(FileAction::Save));
    assert!(!ui.app().unsaved(), "clean to start");
    let _ = fake::asked();
    ui
}

/// Opens the Panel pane with Edit on.
fn arrange(ui: &mut Ui) {
    ui.send(Message::TogglePane);
    ui.send(Message::PanelEdit(edit::Message::Toggle));
    let _ = ui.redraw();
    assert!(ui.app().panel_edited());
}

/// The patch's file.
fn file(ui: &Ui) -> std::path::PathBuf {
    ui.app()
        .session
        .document
        .file()
        .expect("the example has a file")
        .to_path_buf()
}

/// Types `text` into `kind`'s field, without committing it, and returns
/// the field. A bad tag is a 21st: the patch is given 20 tags first.
fn type_draft(ui: &mut Ui, kind: Draft, text: Text) -> UiId {
    match kind {
        Draft::Tag => {
            if matches!(text, Text::Bad) {
                ui.app_mut().session.document.edit_info(|info| {
                    info.tags = (0..kudelma_patch::metadata::MAX_TAGS)
                        .map(|n| format!("tag-{n}"))
                        .collect();
                });
            }
            ui.send(Message::Canvas(kudelma_canvas::CanvasEvent::Select(Vec::new())));
            let _ = ui.redraw();
            let part = crate::patch_info::tags_part();
            ui.focus(&part);
            let _ = ui.typewrite("drafted");
            assert_eq!(ui.app().session.patch_info.tag_draft, "drafted");
            part
        }
        Draft::Value => {
            ui.send(Message::Inspector(crate::inspector::Message::SelectModule(FILTER)));
            ui.open_value_field(FILTER, CUTOFF);
            let _ = ui.typewrite(match text {
                Text::Good => "1234",
                Text::Bad => "abc",
            });
            assert!(ui.app().session.value_draft.is_some());
            ui.app().value_field_part(FILTER, CUTOFF).unwrap()
        }
        Draft::Range => {
            ui.send(Message::Inspector(crate::inspector::Message::SelectModule(FILTER)));
            ui.send(Message::Learn(crate::learn::Message::MidiOptionsRows {
                module: FILTER,
                index: CUTOFF,
            }));
            let [low, _] = ui.app().midi_range_fields().unwrap();
            let at = ui.field(&low);
            let _ = ui.move_to(at);
            let _ = ui.press();
            let _ = ui.release();
            // Low must be below High (midi-learn.md).
            let (low_text, high_text) = match text {
                Text::Good => ("0.2", "0.8"),
                Text::Bad => ("0.9", "0.1"),
            };
            ui.send(Message::Learn(crate::learn::Message::MidiRangeText {
                module: FILTER,
                index: CUTOFF,
                low: low_text.into(),
                high: high_text.into(),
            }));
            assert!(ui.app().session.learn.range_draft_param().is_some());
            low
        }
        Draft::Label => {
            let field = item_field(ui, ", label", Row::Text);
            retype(
                ui,
                &field,
                match text {
                    Text::Good => "drafted",
                    Text::Bad => " ",
                },
            )
        }
        Draft::Ends => {
            let field = item_field(ui, ", knob", Row::Low);
            retype(
                ui,
                &field,
                match text {
                    Text::Good => "200",
                    Text::Bad => "30000",
                },
            )
        }
        Draft::Name => {
            let field = item_field(ui, ", knob", Row::Name);
            retype(
                ui,
                &field,
                match text {
                    Text::Good => "drafted",
                    Text::Bad => " ",
                },
            )
        }
    }
}

/// Selects the first item in Edit whose words end with `kind`, and returns
/// the field of `row`.
fn item_field(ui: &mut Ui, kind: &str, row: Row) -> UiId {
    arrange(ui);
    let shown = ui.app().ui_snapshot().pane.and_then(|pane| pane.edit);
    let items = shown.expect("Edit is on").items;
    let item = items.iter().find(|item| item.said.ends_with(kind)).expect("the item");
    ui.a11y_action(&item.id, accesskit::Action::Click);
    let _ = ui.redraw();
    match ui.app().inspector_model() {
        Inspector::PanelItem(rows) => rows.row_id(row),
        other => panic!("no item: {other:?}"),
    }
}

/// Types `text` in `field` in place of what it has.
fn retype(ui: &mut Ui, field: &UiId, text: &str) -> UiId {
    let at = ui.field(field);
    let _ = ui.move_to(at);
    let _ = ui.press();
    let _ = ui.release();
    ui.tap(Key::Character('a'), Modifiers::platform_shortcut());
    let _ = ui.typewrite(text);
    assert!(ui.app().session.pane.edit.has_draft());
    field.clone()
}

/// The filter's cutoff in the patch.
fn cutoff(ui: &Ui) -> f32 {
    ui.app()
        .session
        .controller
        .graph()
        .node(ModuleId(FILTER))
        .unwrap()
        .params[CUTOFF]
}

/// True if the file at `path` holds `kind`'s good draft.
fn holds(path: &Path, kind: Draft) -> bool {
    let saved = crate::patch_file::load(path).expect("the file loads");
    match kind {
        Draft::Tag => saved.metadata.tags.iter().any(|tag| tag == "drafted"),
        Draft::Value => saved
            .modules
            .iter()
            .find(|module| module.id == FILTER)
            .and_then(|module| module.params.get("cutoff").and_then(kudelma_core::SavedValue::number))
            .is_some_and(|hz| (hz - 1234.0).abs() < 1.0),
        Draft::Range => saved
            .midi
            .iter()
            .any(|m| m.target.0 == FILTER && (m.range.0 - 0.2).abs() < 1e-6 && (m.range.1 - 0.8).abs() < 1e-6),
        Draft::Label => (saved.panel.iter())
            .flat_map(|panel| &panel.labels)
            .any(|label| label.text == "drafted"),
        Draft::Ends => saved
            .exposed
            .iter()
            .any(|item| item.range.is_some_and(|range| range.0 == 200.0)),
        Draft::Name => saved.exposed.iter().any(|item| item.name == "drafted"),
    }
}

/// Answers the open question, as its button does.
fn answer(ui: &mut Ui, answer: Answer) {
    ui.send(Message::Question(QuestionMessage::Answer(answer)));
}

/// True if nothing asked where to save.
fn no_save_dialog() -> bool {
    fake::asked().iter().all(|asked| !matches!(asked, Asked::Save(_)))
}

/// After a save stopped on `field`'s draft: the focus is on the field, its
/// node gives the reason, the status line says "Patch not saved", and the draft
/// is kept.
fn assert_refused(ui: &mut Ui, field: &UiId, kind: Draft) {
    let _ = ui.redraw();
    assert_eq!(
        ui.focused_field().as_ref(),
        Some(field),
        "{kind:?}: the focus is on the field"
    );
    let tree = ui.a11y_tree();
    let reason = tree.node_by_id(field).description().map(str::to_string);
    assert!(
        reason.is_some_and(|r| !r.is_empty()),
        "{kind:?}: its node gives the reason"
    );
    let status = ui.app().alerts.status().to_string();
    assert!(status.starts_with("Patch not saved: "), "{kind:?}: {status}");
    assert!(ui.app().has_draft(), "{kind:?}: the draft is kept");
}

/// The question's Save commits each kind of draft, as Enter would, so the
/// file holds what was typed, and then the close goes on. Before #897 the
/// file lacked the draft.
#[test]
fn the_questions_save_writes_each_draft() {
    for kind in DRAFTS {
        let mut ui = clean();
        let path = file(&ui);
        let _ = type_draft(&mut ui, kind, Text::Good);
        ui.send(Message::File(FileAction::Close));
        assert!(
            ui.app().overlays.question.is_some(),
            "{kind:?}: the draft makes Close ask"
        );
        answer(&mut ui, Answer::Save);
        assert!(holds(&path, kind), "{kind:?} is in the file");
        assert!(ui.app().quit, "{kind:?}: the close went on");
    }
}

/// A draft that cannot commit stops the question's Save: nothing is
/// written, the app stays, the question is gone, and the field has the
/// focus with its reason.
#[test]
fn a_bad_draft_stops_the_questions_save() {
    for kind in DRAFTS {
        let mut ui = clean();
        let path = file(&ui);
        let before = std::fs::read(&path).unwrap();
        let field = type_draft(&mut ui, kind, Text::Bad);
        ui.send(Message::File(FileAction::Close));
        answer(&mut ui, Answer::Save);
        assert_eq!(std::fs::read(&path).unwrap(), before, "{kind:?}: the file is unchanged");
        assert!(!ui.app().quit, "{kind:?}: the app stays");
        assert!(ui.app().overlays.question.is_none(), "{kind:?}: the question closed");
        assert_refused(&mut ui, &field, kind);
    }
}

/// Don't Save goes on without the drafts, even one that cannot commit:
/// only Save can be stopped.
#[test]
fn dont_save_drops_the_drafts() {
    for text in [Text::Good, Text::Bad] {
        for kind in DRAFTS {
            let mut ui = clean();
            let path = file(&ui);
            let before = std::fs::read(&path).unwrap();
            let _ = type_draft(&mut ui, kind, text);
            ui.send(Message::File(FileAction::Close));
            answer(&mut ui, Answer::DontSave);
            assert!(ui.app().quit, "{kind:?} {text:?}: Don't Save quits");
            assert_eq!(
                std::fs::read(&path).unwrap(),
                before,
                "{kind:?} {text:?}: nothing written"
            );
            assert!(no_save_dialog());
        }
    }
}

/// Cancel gives the field the focus back with its draft, and the patch did
/// not change under the question.
#[test]
fn cancel_keeps_the_draft_and_its_focus() {
    for kind in DRAFTS {
        let mut ui = clean();
        let field = type_draft(&mut ui, kind, Text::Good);
        let before = ui.app().current_patch();
        ui.send(Message::File(FileAction::Close));
        answer(&mut ui, Answer::Cancel);
        let _ = ui.redraw();
        assert_eq!(ui.focused_field().as_ref(), Some(&field), "{kind:?}: the focus is back");
        assert!(ui.app().has_draft(), "{kind:?}: the draft is there");
        assert_eq!(ui.app().current_patch(), before, "{kind:?}: the patch did not change");
    }
}

/// Cmd+S with a draft in a focused field writes the draft, and the field
/// keeps the focus with the committed text.
#[test]
fn save_commits_the_focused_fields_draft() {
    for kind in DRAFTS {
        let mut ui = clean();
        let path = file(&ui);
        let field = type_draft(&mut ui, kind, Text::Good);
        ui.tap(Key::Character('s'), Modifiers::platform_shortcut());
        assert!(holds(&path, kind), "{kind:?} is in the file");
        let _ = ui.redraw();
        // A value's field gives its place back to the value box, under the
        // same UI ID, so the focus stays on the part.
        assert_eq!(
            ui.runtime().focused(),
            Some(&field),
            "{kind:?}: the field keeps the focus"
        );
        assert!(!ui.app().has_draft(), "{kind:?}: the draft committed");
        assert!(!ui.app().unsaved(), "{kind:?}: saved");
    }
}

/// A pick of File › Save with the pointer is not leaving the field: a draft
/// that cannot commit stays, and stops the save with its reason, rather
/// than being dropped by the field's leave rule. A toolbar button takes no
/// focus from a press, so the field keeps it and its leave rule never runs;
/// this guards that.
#[test]
fn a_press_on_save_keeps_a_bad_draft() {
    for kind in DRAFTS {
        let mut ui = clean();
        let path = file(&ui);
        let before = std::fs::read(&path).unwrap();
        let field = type_draft(&mut ui, kind, Text::Bad);
        let _ = ui.choose(crate::toolbar::BarMenu::File, "save");
        assert_eq!(std::fs::read(&path).unwrap(), before, "{kind:?}: nothing written");
        assert_refused(&mut ui, &field, kind);
    }
}

/// A pick of File › Save with the pointer writes a good draft.
#[test]
fn a_press_on_save_writes_the_draft() {
    for kind in DRAFTS {
        let mut ui = clean();
        let path = file(&ui);
        let _ = type_draft(&mut ui, kind, Text::Good);
        let _ = ui.choose(crate::toolbar::BarMenu::File, "save");
        assert!(holds(&path, kind), "{kind:?} is in the file");
        assert!(!ui.app().unsaved(), "{kind:?}: saved");
    }
}

/// Save As stops on a draft that cannot commit before its dialog opens.
#[test]
fn a_bad_draft_stops_save_as() {
    for kind in DRAFTS {
        let mut ui = clean();
        let field = type_draft(&mut ui, kind, Text::Bad);
        ui.send(Message::File(FileAction::SaveAs));
        assert!(no_save_dialog(), "{kind:?}: no dialog");
        assert_refused(&mut ui, &field, kind);
    }
}

/// Undo after a save takes back a committed value in one step.
#[test]
fn undo_after_save_takes_back_the_value() {
    let mut ui = clean();
    let before = cutoff(&ui);
    let _ = type_draft(&mut ui, Draft::Value, Text::Good);
    ui.send(Message::File(FileAction::Save));
    assert!((cutoff(&ui) - 1234.0).abs() < 1.0, "the value committed");
    ui.send(Message::Undo);
    assert_eq!(cutoff(&ui), before, "one step takes it back");
}

/// A draft on a clean patch marks the title and makes Close ask, with no
/// undo step; Don't Save then quits without writing.
#[test]
fn a_draft_alone_marks_the_title_and_asks() {
    for kind in DRAFTS {
        let mut ui = clean();
        let path = file(&ui);
        let before = std::fs::read(&path).unwrap();
        assert!(!ui.app().title().starts_with("* "), "{kind:?}: clean to start");
        let _ = type_draft(&mut ui, kind, Text::Good);
        assert!(ui.app().title().starts_with("* "), "{kind:?}: {}", ui.app().title());
        assert!(ui.app().session.edits.history.is_saved(), "{kind:?}: no undo step");
        ui.send(Message::File(FileAction::Close));
        assert!(ui.app().overlays.question.is_some(), "{kind:?}: Close asks");
        answer(&mut ui, Answer::DontSave);
        assert!(ui.app().quit);
        assert_eq!(std::fs::read(&path).unwrap(), before, "{kind:?}: nothing written");
    }
}

/// New and Open ask too when a draft is the only unsaved work. Open asks once a file
/// is chosen, as it asks last. Cancel keeps the draft and the patch.
#[test]
fn a_draft_alone_makes_new_and_open_ask() {
    for kind in DRAFTS {
        for ask in [FileAction::New, FileAction::Open] {
            let mut ui = clean();
            let mine = file(&ui);
            let other = mine.with_file_name("Other.ron");
            std::fs::copy(&mine, &other).unwrap();
            let _ = type_draft(&mut ui, kind, Text::Good);
            fake::answer_open(Some(other));
            ui.send(Message::File(ask));
            fake::answer_open(None);
            let question = ui.app().overlays.question.as_ref();
            let title = question.map(|question| question.model().title);
            let title = title.unwrap_or_else(|| panic!("{kind:?}: {ask:?} asks"));
            if ask == FileAction::Open {
                assert!(
                    title.contains("\"Other.ron\""),
                    "{kind:?}: the file is chosen first: {title}"
                );
            }
            answer(&mut ui, Answer::Cancel);
            assert!(ui.app().has_draft(), "{kind:?}: {ask:?} keeps the draft");
            assert_eq!(file(&ui), mine, "{kind:?}: {ask:?} keeps the patch");
        }
    }
}

/// Escape drops the draft, and on a patch with nothing else unsaved the
/// mark clears.
#[test]
fn escape_clears_the_mark_on_a_clean_patch() {
    for kind in DRAFTS {
        let mut ui = clean();
        let _ = type_draft(&mut ui, kind, Text::Good);
        ui.tap(Key::Escape, Modifiers::NONE);
        assert!(!ui.app().has_draft(), "{kind:?}: dropped");
        assert!(!ui.app().title().starts_with("* "), "{kind:?}: {}", ui.app().title());
    }
}

/// `commit_drafts` keeps a refused tag in the field with its note, where
/// Enter clears the field.
#[test]
fn a_refused_tag_stays_a_draft_at_a_save() {
    let mut ui = clean();
    let _ = type_draft(&mut ui, Draft::Tag, Text::Bad);
    let refused = ui.app_mut().commit_drafts().expect_err("a 21st tag is refused");
    assert_eq!(refused.label, "Tags");
    assert_eq!(ui.app().session.patch_info.tag_draft, "drafted");
    assert!(ui.app().session.patch_info.tag_note.is_some());
}

/// With no draft, `commit_drafts` changes nothing.
#[test]
fn no_draft_commits_nothing() {
    let mut ui = clean();
    let before = ui.app().current_patch();
    assert_eq!(ui.app_mut().commit_drafts(), Ok(()));
    assert_eq!(ui.app().current_patch(), before);
    assert!(!ui.app().unsaved());
}

/// A label of a hidden character alone is no text. It stops a save, and stays
/// in its field with the reason.
#[test]
fn a_hidden_character_is_no_text_of_a_label() {
    let mut ui = clean();
    let field = item_field(&mut ui, ", label", Row::Text);
    for text in ["\u{200b}", "\u{202e}\u{feff} "] {
        retype(&mut ui, &field, text);
        ui.send(Message::File(FileAction::Save));
        assert_refused(&mut ui, &field, Draft::Label);
        assert_eq!(ui.app().alerts.status(), "Patch not saved: fix Text first");
        let tree = ui.a11y_tree();
        let said = tree.node_by_id(&field).description().map(str::to_string);
        assert!(said.is_some_and(|said| said.starts_with("A label needs text.")));
    }
}

/// With no field to see, the line says what to put right once.
#[test]
fn a_field_that_is_not_shown_is_named_once() {
    let status = |label: &str, reason: &str| {
        let refused = crate::drafts::Refused {
            field: None,
            label: label.to_string(),
            reason: reason.to_string(),
        };
        refused.status()
    };
    assert_eq!(
        status("Low", "Low: type a number"),
        "Patch not saved: Low: type a number"
    );
    assert_eq!(
        status("Low", "Low must be below High."),
        "Patch not saved: Low must be below High."
    );
    assert_eq!(status("Low", "Lower it"), "Patch not saved: Low. Lower it");
    assert_eq!(
        status("Text", "A label needs text."),
        "Patch not saved: Text. A label needs text."
    );
}

/// A refused label's reason is in one place too, its field's warning line,
/// and typing takes it away. Leaving the field then keeps the old text, and
/// the status line says why.
#[test]
fn a_refused_labels_reason_is_said_in_one_place() {
    let mut ui = clean();
    let field = type_draft(&mut ui, Draft::Label, Text::Bad);
    ui.send(Message::File(FileAction::Save));
    assert_refused(&mut ui, &field, Draft::Label);
    assert_eq!(ui.app().alerts.status(), "Patch not saved: fix Text first");
    let warned = |ui: &mut Ui| {
        let names = ui.a11y_tree().names();
        names.contains(&"Warning: A label needs text.".to_string())
    };
    assert!(warned(&mut ui), "by the field");
    let _ = ui.typewrite("x");
    let _ = ui.redraw();
    assert!(!warned(&mut ui), "another text");
    ui.tap(Key::Backspace, Modifiers::NONE);
    let _ = ui.tap(Key::Tab, Modifiers::NONE);
    assert!(!ui.app().has_draft(), "leaving drops the bad text");
    let status = ui.app().alerts.status().to_string();
    assert!(status.starts_with("A label needs text. Kept"), "{status}");
}

/// A refused value's reason is said in one place: while the field shows
/// its warning line, a status a screen reader says as it appears, the
/// status line says only "Patch not saved: fix Cutoff first"; once the field is left and
/// its line is gone, the status line carries the reason (visual-system.md,
/// The inspector, a warning; review item 6).
#[test]
fn a_refused_values_reason_is_said_in_one_place() {
    let mut ui = clean();
    let field = type_draft(&mut ui, Draft::Value, Text::Bad);
    ui.send(Message::File(FileAction::Save));
    assert_refused(&mut ui, &field, Draft::Value);
    let reason = ui
        .app()
        .session
        .value_draft
        .as_ref()
        .and_then(|draft| draft.draft.error().map(str::to_string))
        .expect("a reason");
    assert_eq!(
        ui.app().alerts.status(),
        "Patch not saved: fix Cutoff first",
        "no reason in the status line"
    );
    let warnings = |ui: &mut Ui| {
        let tree = ui.a11y_tree();
        tree.parts_under(&UiId::panel("inspector"))
            .into_iter()
            .filter(|id| tree.node_by_id(id).role() == accesskit::Role::Status)
            .filter_map(|id| tree.node_by_id(&id).name().map(str::to_string))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        warnings(&mut ui),
        vec![format!("Warning: {reason}")],
        "the line is a status"
    );

    let _ = ui.tap(Key::Tab, Modifiers::NONE);
    let _ = ui.redraw();
    assert!(ui.app().session.value_draft.is_none(), "leaving drops the bad text");
    assert!(warnings(&mut ui).is_empty(), "the line is gone");
    let status = ui.app().alerts.status().to_string();
    assert!(status.ends_with(&reason), "the status line carries it now: {status}");
}

/// A save that stops on a widget's draft names the row to put right, and its
/// reason is at the field alone.
#[test]
fn a_refused_row_is_named() {
    for (kind, label, reason) in [
        (Draft::Ends, "Low", "Low must be below High."),
        (Draft::Name, "Name", "A name needs text."),
    ] {
        let mut ui = clean();
        let field = type_draft(&mut ui, kind, Text::Bad);
        ui.send(Message::File(FileAction::Save));
        assert_refused(&mut ui, &field, kind);
        assert_eq!(ui.app().alerts.status(), format!("Patch not saved: fix {label} first"));
        let tree = ui.a11y_tree();
        let said = tree.node_by_id(&field).description().map(str::to_string);
        assert!(said.is_some_and(|said| said.starts_with(reason)), "{kind:?}");
    }
}

/// Closing the sidebar with Cmd+I or Ctrl+I while its field holds a draft
/// settles the draft as leaving the field does: a bad one is dropped and
/// a good one commits. A save after it never stops on a field that is not
/// laid out (visual-system.md, The sidebar).
#[test]
fn closing_the_sidebar_settles_its_draft() {
    for text in [Text::Bad, Text::Good] {
        let mut ui = clean();
        let path = file(&ui);
        let before = std::fs::read(&path).unwrap();
        let _ = type_draft(&mut ui, Draft::Value, text);
        let _ = ui.tap(
            kudelma_ui_core::Key::Character('i'),
            kudelma_ui_core::Modifiers::platform_shortcut(),
        );
        let _ = ui.redraw();
        assert!(!ui.app().sidebar_open);
        assert!(ui.app().session.value_draft.is_none(), "{text:?}: settled");
        ui.send(Message::File(FileAction::Save));
        let _ = ui.redraw();
        let written = std::fs::read(&path).unwrap() != before;
        assert_eq!(written, matches!(text, Text::Good), "{text:?}");
        assert!(ui.app().alerts.status().starts_with("saved"), "{text:?}");
    }
}
