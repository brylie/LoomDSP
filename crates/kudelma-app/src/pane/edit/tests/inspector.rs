//! What the inspector shows of the items that are selected, and its field.

use super::*;
use crate::inspector::{Inspector, panel::inspector_id};
use crate::pane::edit::{frame_id, label_id, menu::Command};
use crate::ui_test::announced::Listener;

/// What the inspector shows: its heading, and its first field's label and
/// text.
fn rows(ui: &Ui) -> (String, Option<(&'static str, String)>) {
    match ui.app().inspector_model() {
        Inspector::PanelItem(rows) => {
            let first = rows.fields().next().map(|row| (row.label, row.text.clone()));
            (rows.heading, first)
        }
        Inspector::PanelItems(words) => (words, None),
        _ => ("the canvas's".to_string(), None),
    }
}

/// The inspector's field of the item selected.
fn field(ui: &mut Ui) -> UiId {
    let tree = ui.a11y_tree();
    let mut parts = tree.parts_under(&inspector_id()).into_iter();
    parts
        .find(|id| tree.node_by_id(id).role() == Role::TextInput)
        .expect("a field")
}

/// Each kind of item has its heading, and its fields. Several are counted,
/// every one of them.
#[test]
fn headings_say_where_the_item_is() {
    let mut ui = arranged();
    for (name, heading, field) in [
        (
            "Cutoff, knob",
            "Panel item: Cutoff (knob)",
            Some(("Caption", String::new())),
        ),
        (
            "Filter, frame",
            "Panel item: Filter (frame)",
            Some(("Title", "Filter".to_string())),
        ),
        (
            "Voice one, label",
            "Panel item: Voice one (label)",
            Some(("Text", "Voice one".to_string())),
        ),
    ] {
        pick(&mut ui, name);
        assert_eq!(rows(&ui), (heading.to_string(), field));
        assert!(ui.text(heading).is_some(), "{heading} is drawn");
        assert!(ui.a11y_tree().names().contains(&heading.to_string()));
    }
    let captioned = PANEL.replace(r#"bind: "Cutoff")"#, r#"bind: "Cutoff", caption: Some("Bright"))"#);
    let mut captioned = open(&with_panel(&patch(false), &captioned));
    turn_on(&mut captioned);
    pick(&mut captioned, "Bright, knob");
    assert_eq!(
        rows(&captioned),
        (
            "Panel item: Bright (knob)".to_string(),
            Some(("Caption", "Bright".to_string()))
        )
    );
    add(&mut ui, "Filter, frame");
    add(&mut ui, "Cutoff, knob");
    assert_eq!(rows(&ui).0, "Panel: 3 items selected", "a widget in its frame counts");
    assert!(ui.text("Panel: 3 items selected").is_some());
}

/// The inspector shows what was selected last. Selecting on the canvas clears
/// the pane's selection, and clearing the pane's shows the canvas's again.
#[test]
fn the_inspector_shows_what_was_selected_last() {
    let mut ui = arranged();
    let canvas = |ui: &mut Ui, id: u32| {
        ui.send(Message::Canvas(CanvasEvent::Select(vec![id])));
        let _ = ui.redraw();
    };
    canvas(&mut ui, 2);
    assert_eq!(rows(&ui).0, "the canvas's");
    pick(&mut ui, "Gate, button");
    assert_eq!(rows(&ui).0, "Panel item: Gate (button)");
    assert_eq!(ui.app().session.selection, [2].into(), "the canvas's selection stays");
    let at = place(&mut ui, "Gate, button");
    let unit = unit(&mut ui);
    click(&mut ui, Point::new(at.x + unit, at.y + at.height + 3.0 * unit));
    assert!(selected(&ui).is_empty());
    assert_eq!(rows(&ui).0, "the canvas's");
    pick(&mut ui, "Gate, button");
    canvas(&mut ui, 3);
    assert!(selected(&ui).is_empty(), "another tile");
    assert_eq!(rows(&ui).0, "the canvas's");
}

/// Enter on an item opens a closed sidebar on the Inspector tab, with the
/// keys in the item's field.
#[test]
fn enter_opens_a_closed_sidebar() {
    let mut ui = arranged();
    tab_to(&mut ui, "Voice one, label");
    ui.send(crate::Message::ToggleSidebar);
    let _ = ui.redraw();
    assert!(!ui.app().sidebar_open);
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    assert!(ui.app().sidebar_open);
    assert_eq!(ui.focused_field(), Some(field(&mut ui)), "the field has the keys");
}

/// A label's text is typed in its field, as one step, and Enter goes back to
/// the item. The item keeps its selection under its new name.
#[test]
fn enter_goes_to_the_field_and_back() {
    let mut ui = arranged();
    tab_to(&mut ui, "Voice one, label");
    ui.app_mut().right_tab = crate::matrix::Tab::Matrix;
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    assert_eq!(ui.focused_field(), Some(field(&mut ui)), "the Inspector tab opens");
    let before = steps(&ui);
    ui.typewrite("  Reverb ");
    assert_eq!(steps(&ui), before, "nothing yet");
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    assert_eq!(focused(&mut ui), "Reverb, label", "spaces at the ends go");
    assert_eq!(selected(&ui), ["Reverb, label"]);
    assert_eq!((steps(&ui), step_name(&ui)), (before + 1, "edit label".to_string()));
    // Escape drops what was typed.
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    ui.typewrite("Delay");
    tap(&mut ui, Key::Escape, Modifiers::NONE);
    assert_eq!(focused(&mut ui), "Reverb, label");
    assert_eq!(steps(&ui), before + 1);
    assert!(ui.app().panel_edited(), "and Edit stays on");
    // Tab out of the field keeps it, as every field of the inspector does.
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    ui.typewrite("Delay");
    tap(&mut ui, Key::Tab, Modifiers::NONE);
    assert!(said(&ui).contains(&"Delay, label".to_string()));
    // Another item picked takes it too.
    tab_to(&mut ui, "Filter, frame");
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    ui.typewrite("Echo");
    pick(&mut ui, "Gate, button");
    assert!(said(&ui).contains(&"Echo, frame".to_string()));
    assert_eq!(step_name(&ui), "rename frame");
}

/// The keys of Edit are the field's while it has the focus: no item moves,
/// goes, or is selected.
#[test]
fn the_field_takes_its_keys() {
    let mut ui = arranged();
    tab_to(&mut ui, "Voice one, label");
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    let before = (steps(&ui), items(&ui));
    for key in [Key::Left, Key::Delete, Key::Backspace, Key::Space, Key::Right] {
        tap(&mut ui, key, Modifiers::NONE);
    }
    shortcut(&mut ui, 'a');
    assert_eq!((steps(&ui), items(&ui)), before);
    assert!(ui.focused_field().is_some());
}

/// A label keeps its text when the field is left empty, and the line says
/// which. An emptied title goes.
#[test]
fn an_empty_field() {
    let mut ui = arranged();
    tab_to(&mut ui, "Voice one, label");
    let before = steps(&ui);
    for text in ["", "   "] {
        ui.a11y_action(&id_of(&ui, "Voice one, label"), Action::Click);
        let id = field(&mut ui);
        ui.a11y_set_value(&id, text);
        assert_eq!(status(&ui), "A label needs text. Kept \"Voice one\".");
        assert_eq!(steps(&ui), before);
        assert_eq!(rows(&ui).1, Some(("Text", "Voice one".to_string())));
    }
    ui.a11y_action(&id_of(&ui, "Filter, frame"), Action::Click);
    let id = field(&mut ui);
    ui.a11y_set_value(&id, " ");
    assert_eq!(status(&ui), "Title removed");
    assert_eq!(steps(&ui), before + 1);
    assert_eq!(rows(&ui).0, "Panel item: frame, no title");
    assert!(said(&ui).contains(&"Frame, no title".to_string()));
}

/// A text a screen reader sets is taken at once, as one step.
#[test]
fn a_screen_reader_sets_the_text() {
    let mut ui = arranged();
    ui.a11y_action(&id_of(&ui, "Voice one, label"), Action::Click);
    let before = steps(&ui);
    let id = field(&mut ui);
    ui.a11y_set_value(&id, "Reverb");
    assert!(said(&ui).contains(&"Reverb, label".to_string()));
    assert_eq!(steps(&ui), before + 1);
}

/// Label and Frame say what they refuse: no place, and one more than 256.
/// The button keeps the keys of the press.
#[test]
fn the_palette_refuses() {
    let labels: String = (0..256)
        .map(|at| format!("Label(at: ({}, {}), text: \"{at}\"),", at % 16 * 4, 30 + at / 16))
        .collect();
    let panel = format!("panel: Some(Panel(size: (64, 64), widgets: [], frames: [], labels: [{labels}])),)");
    let mut ui = open(&with_panel(&patch(false), &panel));
    turn_on(&mut ui);
    let before = steps(&ui);
    click_on(&mut ui, &label_id());
    assert_eq!(status(&ui), "The panel has 256 labels, the most it can have.");
    assert_eq!(steps(&ui), before);
    assert_eq!(focused(&mut ui), "Add label");
    let panel = r#"panel: Some(Panel(size: (64, 64), widgets: [],
        frames: [Frame(at: (0, 0), size: (64, 64), title: Some("All"))], labels: [])),)"#;
    let mut ui = open(&with_panel(&patch(false), panel));
    turn_on(&mut ui);
    let before = steps(&ui);
    let mut listener = Listener::starts(&mut ui);
    let _ = listener.hears(&mut ui);
    click_on(&mut ui, &frame_id());
    assert_eq!(status(&ui), "No room for a frame. Move something first.");
    assert_eq!(
        listener.hears(&mut ui),
        ["Warning: No room for a frame. Move something first."],
        "spoken once"
    );
    assert_eq!(steps(&ui), before);
    assert_eq!(focused(&mut ui), "Add frame");
}

/// A click on Label goes to the field, as the keys do, and the Inspector tab
/// opens. A menu's Edit text does too.
#[test]
fn commands_that_go_to_a_field_open_the_inspector() {
    let mut ui = arranged();
    ui.app_mut().right_tab = crate::matrix::Tab::Matrix;
    let before = steps(&ui);
    click_on(&mut ui, &label_id());
    assert_eq!(ui.app().right_tab, crate::matrix::Tab::Inspector);
    let id = field(&mut ui);
    assert_eq!(ui.focused_field(), Some(id));
    assert_eq!((steps(&ui), step_name(&ui)), (before + 1, "add label".to_string()));
    ui.typewrite("Echo");
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    assert!(
        said(&ui).contains(&"Echo, label".to_string()),
        "typing replaced the text"
    );
    ui.app_mut().right_tab = crate::matrix::Tab::Matrix;
    tab_to(&mut ui, "Filter, frame");
    ui.send(Message::PanelEdit(super::super::Message::Command(Command::EditText)));
    let _ = ui.redraw();
    assert_eq!(ui.app().right_tab, crate::matrix::Tab::Inspector);
}

/// The names of the steps that Undo and Redo would take.
fn next(ui: &Ui) -> (Option<String>, Option<String>) {
    let history = &ui.app().session.edits.history;
    let name = |step: Option<&crate::undo::Step>| step.map(|step| step.name().to_string());
    (name(history.undo_step()), name(history.redo_step()))
}

/// A sub-patch's panel with a label, in Edit, with `text` typed in the
/// label's field, and one step at the top before it.
fn typing_inside(text: &str) -> Ui {
    let panel = r#"exposed: [
                Exposed(name: "Attack","#;
    let labelled = r#"panel: Some(Panel(size: (20, 12), labels: [Label(at: (0, 8), text: "Voice one")])),
            exposed: [
                Exposed(name: "Attack","#;
    let source = patch(false);
    assert!(source.contains(panel), "{source}");
    let mut ui = open(&source.replacen(panel, labelled, 1));
    ui.send(Message::Canvas(CanvasEvent::Select(vec![2])));
    ui.send(Message::Canvas(CanvasEvent::Delete(vec![2])));
    assert_eq!(next(&ui).0.as_deref(), Some("delete Multimode Filter"));
    crate::pane::tests::go_inside(&mut ui, 1);
    turn_on(&mut ui);
    tab_to(&mut ui, "Voice one, label");
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    ui.typewrite(text);
    ui
}

/// Undo with a text still typed takes that text back alone, on its level.
/// The next Undo goes to the level of the step before, and Redo brings both
/// back. The toolbar and the message of the control channel act alike.
#[test]
fn undo_takes_a_typed_text_first() {
    let toolbar: fn(&mut Ui, &str) = |ui, name| {
        let _ = ui.click_at(&crate::toolbar::toolbar_id().with(name.to_lowercase().as_str()));
        let _ = ui.redraw();
    };
    let channel: fn(&mut Ui, &str) = |ui, name| {
        ui.send(if name == "Undo" { Message::Undo } else { Message::Redo });
        let _ = ui.redraw();
    };
    for press in [toolbar, channel] {
        let mut ui = typing_inside("Reverb");
        let inside = ui.app().session.level.clone();
        assert_eq!(ui.app().undo_hint().as_deref(), Ok("Undo: edit label"));
        assert!(ui.app().redo_hint().is_err());
        press(&mut ui, "Undo");
        assert_eq!(status(&ui), "Undo: edit label");
        assert!(said(&ui).contains(&"Voice one, label".to_string()));
        assert_eq!(
            next(&ui),
            (
                Some("delete Multimode Filter".to_string()),
                Some("edit label".to_string())
            )
        );
        assert_eq!(ui.app().session.level, inside);
        assert!(ui.app().panel_edited(), "Edit stays on");
        press(&mut ui, "Undo");
        assert_eq!(next(&ui), (None, Some("delete Multimode Filter".to_string())));
        assert!(ui.app().session.level.is_root());
        press(&mut ui, "Redo");
        press(&mut ui, "Redo");
        assert_eq!(next(&ui), (Some("edit label".to_string()), None));
        assert_eq!(ui.app().session.level, inside);
    }
}

/// Redo with a text still typed makes it a step, as any new edit, so there
/// is nothing left to redo, and the panel stays.
#[test]
fn redo_takes_a_typed_text_first() {
    let mut ui = typing_inside("Reverb");
    let inside = ui.app().session.level.clone();
    ui.send(Message::Redo);
    let _ = ui.redraw();
    assert_eq!(next(&ui), (Some("edit label".to_string()), None));
    assert_eq!(ui.app().session.level, inside);
    assert!(said(&ui).contains(&"Reverb, label".to_string()));
}

/// A text that is refused is all that Undo takes. A text as its item has it
/// is no step, so Undo takes the step before.
#[test]
fn undo_with_nothing_new_typed() {
    let mut ui = typing_inside(" ");
    assert_eq!(ui.app().undo_hint().as_deref(), Ok("Undo: edit label"));
    let _ = ui.click_at(&crate::toolbar::toolbar_id().with("undo"));
    let _ = ui.redraw();
    assert_eq!(
        next(&ui).0.as_deref(),
        Some("delete Multimode Filter"),
        "nothing else is undone"
    );
    assert_eq!(status(&ui), "A label needs text. Kept \"Voice one\".");
    let mut ui = typing_inside("Voice one");
    assert!(ui.app().undo_hint().is_ok_and(|hint| hint != "Undo: edit label"));
    let _ = ui.click_at(&crate::toolbar::toolbar_id().with("undo"));
    let _ = ui.redraw();
    assert_eq!(next(&ui).0, None);
}

/// Undo's keys in the field are the field's: they take back what is typed,
/// and no step of the patch.
#[test]
fn undo_by_keys_in_the_field_is_the_fields() {
    let mut ui = typing_inside("Reverb");
    shortcut(&mut ui, 'z');
    let typed = rows(&ui).1.expect("the field").1;
    assert_ne!(typed, "Reverb");
    assert_eq!(next(&ui).0.as_deref(), Some("delete Multimode Filter"));
}

/// A label whose text is refused as Edit ends, or as the level changes, says
/// why, after what the end itself says.
#[test]
fn a_refused_text_is_said_as_edit_ends() {
    const WHY: &str = "A label needs text. Kept \"Voice one\".";
    let mut ui = typing_inside(" ");
    click_on(&mut ui, &edit_id());
    assert_eq!(status(&ui), format!("Play mode. {WHY}"));
    let mut ui = typing_inside(" ");
    ui.send(Message::OpenLevel(kudelma_patch::ModulePath::default()));
    let _ = ui.redraw();
    assert!(status(&ui).ends_with(WHY) && status(&ui) != WHY, "{}", status(&ui));
}
