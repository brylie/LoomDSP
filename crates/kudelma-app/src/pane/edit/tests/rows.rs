//! The rows of a widget in the inspector: its caption, its narrower range,
//! and its name.

use super::*;
use crate::inspector::Inspector;
use crate::pane::edit::inspect::{Field, ItemRow, ItemRows, Row};
use crate::pane::edit::range::RangeError;
use crate::pane::tests::go_inside;
use crate::ui_test::announced::Listener;
use kudelma_core::{ModuleId, param};
use kudelma_modules::filter;
use kudelma_patch::ModulePath;
use kudelma_patch::arrange::PanelPart;

/// The rows the inspector shows.
fn rows(ui: &Ui) -> ItemRows {
    match ui.app().inspector_model() {
        Inspector::PanelItem(rows) => rows,
        other => panic!("no item: {other:?}"),
    }
}

/// The UI ID of the field of `row`.
fn field(ui: &Ui, row: Row) -> UiId {
    rows(ui).row_id(row)
}

/// The text and the hint of `row`.
fn text(ui: &Ui, row: Row) -> (String, String) {
    let rows = rows(ui);
    let mut found = rows.fields().filter(|field| field.row == row);
    let field = found.next().expect("the row");
    (field.text.clone(), field.hint.clone())
}

/// The text of `row`.
fn text_of(ui: &Ui, row: Row) -> String {
    text(ui, row).0
}

/// Why `row` is refused, as its field's description says it.
fn refused(ui: &mut Ui, row: Row) -> Option<String> {
    let id = field(ui, row);
    let tree = ui.a11y_tree();
    let node = tree.node_by_id(&id);
    let reason = node.description().map(str::to_string);
    reason.filter(|_| node.is_invalid())
}

/// Puts the keys in the field of `row` by a press, with its text selected.
fn press(ui: &mut Ui, row: Row) {
    let at = ui.field(&field(ui, row));
    ui.move_to(at);
    ui.press();
    ui.release();
    let _ = ui.redraw();
    ui.tap(Key::Character('a'), Modifiers::platform_shortcut());
}

/// Types `typed` in `row` in place of what it has.
fn type_in(ui: &mut Ui, row: Row, typed: &str) {
    press(ui, row);
    if typed.is_empty() {
        tap(ui, Key::Backspace, Modifiers::NONE);
    } else {
        ui.typewrite(typed);
    }
    let _ = ui.redraw();
}

/// The panel of [`super::PANEL`] with `said` picked.
fn picked(said: &str) -> Ui {
    let mut ui = arranged();
    pick(&mut ui, said);
    ui
}

/// The front panel's item called `name`: its range.
fn range(ui: &Ui, name: &str) -> Option<(f32, f32)> {
    let session = &ui.app().session;
    let item = session
        .hierarchy
        .item_range(session.controller.graph(), &session.level, name);
    item.expect("an item with a range").range
}

/// The filter's cutoff.
fn cutoff(ui: &Ui) -> f32 {
    let graph = ui.app().session.controller.graph();
    let filter = graph.node(ModuleId(2)).expect("the filter");
    filter.params[param!(filter::SVF, "cutoff").index()]
}

/// A widget has the rows that apply to it, each with a field that is named,
/// and 24 pixels high or more.
#[test]
fn a_widget_has_the_rows_that_apply() {
    let mut ui = arranged();
    let all = [Row::Caption, Row::ShowAs, Row::Low, Row::High, Row::Slot, Row::Name];
    for (said, expected) in [
        ("Cutoff, knob", &all[..]),
        ("Gate, button", &[Row::Caption, Row::Slot, Row::Name]),
        ("Wave, scope", &[Row::Caption, Row::ShowAs, Row::Name]),
    ] {
        pick(&mut ui, said);
        let has: Vec<Row> = rows(&ui).rows.iter().map(ItemRow::row).collect();
        assert_eq!(has, expected, "{said}");
        for row in has {
            let id = field(&ui, row);
            let size = ui.box_of(&id);
            assert!(size.height >= 24.0, "{said}, {row:?}: {size:?}");
            let tree = ui.a11y_tree();
            let node = tree.node_by_id(&id);
            let list = matches!(row, Row::ShowAs | Row::Slot);
            let role = if list { Role::ComboBox } else { Role::TextInput };
            assert_eq!(node.role(), role);
            assert_eq!(node.name(), Some(row.label()));
        }
        assert!(ui.text("Name").is_some());
    }
    pick(&mut ui, "Cutoff, knob");
    assert_eq!(text(&ui, Row::Caption), (String::new(), "Cutoff".to_string()));
    assert_eq!(text(&ui, Row::Low), (String::new(), "20 Hz".to_string()));
    assert_eq!(text(&ui, Row::Name), ("Cutoff".to_string(), String::new()));
    let id = field(&ui, Row::High);
    let tree = ui.a11y_tree();
    assert_eq!(
        tree.node_by_id(&id).description(),
        Some("Cutoff's range is 20 Hz to 20.0 kHz here. Empty means that end.")
    );
    assert_eq!(
        tree.node_by_id(&id).placeholder(),
        Some(text(&ui, Row::High).1.as_str())
    );
}

/// Enter on a widget goes to its caption. The caption is typed as one step,
/// and an empty one, or one that is the name, is none.
#[test]
fn a_caption_is_typed() {
    let mut ui = arranged();
    tab_to(&mut ui, "Cutoff, knob");
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    assert_eq!(ui.focused_field(), Some(field(&ui, Row::Caption)));
    let before = steps(&ui);
    ui.typewrite(" Bright ");
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    assert_eq!(focused(&mut ui), "Bright, knob", "the item has the keys");
    assert_eq!(
        (steps(&ui), step_name(&ui)),
        (before + 1, "change caption of Cutoff".into())
    );
    // The same caption is no step.
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    ui.typewrite("Bright");
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    assert_eq!(steps(&ui), before + 1);
    // Escape drops what is typed.
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    ui.typewrite("Dark");
    tap(&mut ui, Key::Escape, Modifiers::NONE);
    assert_eq!(focused(&mut ui), "Bright, knob");
    assert_eq!(text(&ui, Row::Caption).0, "Bright");
    for (none, count) in [("Cutoff", 2), ("Bright", 3), ("", 4)] {
        type_in(&mut ui, Row::Caption, none);
        tap(&mut ui, Key::Enter, Modifiers::NONE);
        assert_eq!(steps(&ui), before + count);
        let caption = if none == "Bright" { "Bright" } else { "" };
        assert_eq!(text(&ui, Row::Caption).0, caption);
    }
    assert_eq!(focused(&mut ui), "Cutoff, knob");
}

/// A caption makes an automatic panel a designed one, and says so. A name and
/// a range leave it automatic, and Reset keeps them.
#[test]
fn the_panel_and_the_item() {
    let mut ui = derived();
    let designed = |ui: &Ui| ui.app().session.hierarchy.panel_at(&ModulePath::root()).is_some();
    pick(&mut ui, "Cutoff, knob");
    for (row, typed) in [(Row::Low, "200"), (Row::Name, "Tone")] {
        let id = field(&ui, row);
        ui.a11y_set_value(&id, typed);
        assert!(!designed(&ui), "{row:?}");
    }
    let id = field(&ui, Row::Caption);
    ui.a11y_set_value(&id, "Bright");
    assert!(designed(&ui));
    assert_eq!(status(&ui), "Panel is now arranged by hand.");
    ui.send(Message::PanelEdit(crate::pane::edit::Message::Command(
        crate::pane::edit::menu::Command::Reset,
    )));
    let _ = ui.redraw();
    assert!(!designed(&ui));
    assert_eq!(selected(&ui), ["Tone, knob"], "no caption");
    assert_eq!(range(&ui, "Tone"), Some((200.0, 20_000.0)));
}

/// A range is typed in two fields that share a draft, and is one step with
/// the value it moves.
#[test]
fn a_range_is_typed() {
    let mut ui = picked("Cutoff, knob");
    let before = steps(&ui);
    type_in(&mut ui, Row::Low, "2 kHz");
    tap(&mut ui, Key::Tab, Modifiers::NONE);
    assert_eq!(ui.focused_field(), Some(field(&ui, Row::High)));
    assert_eq!(steps(&ui), before, "Tab between them takes nothing");
    assert_eq!(text(&ui, Row::Low).0, "2 kHz");
    ui.typewrite("4k");
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    assert_eq!(focused(&mut ui), "Cutoff, knob");
    assert_eq!(range(&ui, "Cutoff"), Some((2_000.0, 4_000.0)));
    assert_eq!(status(&ui), "Cutoff: 2.0 kHz to 4.0 kHz. The value moved to 2.0 kHz.");
    assert_eq!(
        (steps(&ui), step_name(&ui)),
        (before + 1, "change range of Cutoff".into())
    );
    assert_eq!(cutoff(&ui), 2_000.0);
    // A range with the value in it leaves the value.
    let id = field(&ui, Row::Low);
    ui.a11y_set_value(&id, "");
    assert_eq!(status(&ui), "Cutoff: 20 Hz to 4.0 kHz.");
    assert_eq!(cutoff(&ui), 2_000.0, "a wider range keeps the value");
    let id = field(&ui, Row::High);
    ui.a11y_set_value(&id, " ");
    assert_eq!(status(&ui), "Cutoff: the full range.");
    assert_eq!(cutoff(&ui), 2_000.0, "the full range keeps it too");
    assert_eq!((range(&ui, "Cutoff"), steps(&ui)), (None, before + 3));
    for _ in 0..3 {
        ui.send(Message::Undo);
    }
    assert_eq!((range(&ui, "Cutoff"), cutoff(&ui)), (None, 1_000.0));
    ui.send(Message::Redo);
    assert_eq!((range(&ui, "Cutoff"), cutoff(&ui)), (Some((2_000.0, 4_000.0)), 2_000.0));
}

/// A text left as it was shown makes no step, though it is rounded. An end
/// past the one it can have is moved to it, and the line says so.
#[test]
fn an_end_is_kept_or_moved() {
    let mut ui = picked("Cutoff, knob");
    let id = field(&ui, Row::Low);
    ui.a11y_set_value(&id, "333.3333");
    let exact = range(&ui, "Cutoff");
    let (before, shown) = (steps(&ui), text(&ui, Row::Low).0);
    type_in(&mut ui, Row::Low, &shown);
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    assert_eq!((steps(&ui), range(&ui, "Cutoff")), (before, exact));
    let id = field(&ui, Row::High);
    ui.a11y_set_value(&id, "5000");
    assert_eq!(
        range(&ui, "Cutoff").expect("a range").0,
        exact.expect("one").0,
        "Low as it was"
    );
    ui.a11y_set_value(&id, "30 kHz");
    assert_eq!(status(&ui), "Cutoff: 333 Hz to 20.0 kHz. High moved to 20.0 kHz.");
    let before = steps(&ui);
    ui.a11y_set_value(&id, "90k");
    assert_eq!(
        status(&ui),
        "Cutoff: 333 Hz to 20.0 kHz. High moved to 20.0 kHz.",
        "also with no step"
    );
    assert_eq!(steps(&ui), before);
}

/// Enter keeps a refused range, with its reason at both fields, and makes no
/// step. Leaving drops both texts, and the line says why and what stays.
/// Escape drops both with no word.
#[test]
fn a_range_is_refused() {
    let mut ui = picked("Cutoff, knob");
    const WHY: &str = "Low must be below High.";
    let before = steps(&ui);
    type_in(&mut ui, Row::Low, "500");
    tap(&mut ui, Key::Tab, Modifiers::NONE);
    ui.typewrite("500");
    let _ = ui.redraw();
    let mut reader = Listener::starts(&mut ui);
    let said_before = status(&ui);
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    assert_eq!(reader.hears(&mut ui), [format!("Warning: {WHY}")], "once");
    assert_eq!(status(&ui), said_before);
    assert_eq!(ui.focused_field(), Some(field(&ui, Row::High)));
    for row in [Row::Low, Row::High] {
        assert_eq!(refused(&mut ui, row).as_deref(), Some(WHY));
        assert_eq!(text(&ui, row).0, "500");
    }
    // Typing takes the reason away.
    ui.typewrite("0");
    let _ = ui.redraw();
    assert_eq!(refused(&mut ui, Row::High), None);
    type_in(&mut ui, Row::High, "100");
    tap(&mut ui, Key::Tab, Modifiers::NONE);
    assert_eq!(
        ui.runtime().focused(),
        Some(&field(&ui, Row::Slot)),
        "the focus goes on"
    );
    assert_eq!(status(&ui), format!("{WHY} The full range stays."));
    assert_eq!((text(&ui, Row::Low).0, text(&ui, Row::High).0), Default::default());
    let id = field(&ui, Row::Low);
    ui.a11y_set_value(&id, "200");
    let id = field(&ui, Row::High);
    ui.a11y_set_value(&id, "2000");
    type_in(&mut ui, Row::Low, "abc");
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    // What is no value is marked alone, and the reason under the pair names it.
    let marked = |ui: &mut Ui| [Row::Low, Row::High].map(|row| refused(ui, row));
    let why = |text: &str| Some(text.to_string());
    const LOW: &str = "Low: type a number";
    assert_eq!(marked(&mut ui), [why(LOW), None]);
    assert!(ui.text(&format!("Warning: {LOW}")).is_some());
    pick(&mut ui, "Gate, button");
    assert_eq!(status(&ui), "Low: type a number. The range stays 200 Hz to 2.0 kHz.");
    pick(&mut ui, "Cutoff, knob");
    const HIGH: &str = "High: type a number";
    type_in(&mut ui, Row::High, "abc");
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    assert_eq!(marked(&mut ui), [None, why(HIGH)]);
    const BOTH: &str = "Low and High: type a number";
    type_in(&mut ui, Row::Low, "x");
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    assert_eq!(marked(&mut ui), [why(BOTH), why(BOTH)]);
    assert_eq!(ui.runtime().focused(), Some(&field(&ui, Row::Low)));
    pick(&mut ui, "Gate, button");
    assert_eq!(
        status(&ui),
        "Low and High: type a number. The range stays 200 Hz to 2.0 kHz."
    );
    pick(&mut ui, "Cutoff, knob");
    let quiet = status(&ui);
    type_in(&mut ui, Row::Low, "9000");
    tap(&mut ui, Key::Tab, Modifiers::NONE);
    ui.typewrite("8000");
    tap(&mut ui, Key::Escape, Modifiers::NONE);
    assert_eq!(focused(&mut ui), "Cutoff, knob");
    assert_eq!(status(&ui), quiet);
    assert_eq!(text(&ui, Row::Low).0, "200 Hz");
    assert_eq!(steps(&ui), before + 2);
}

/// The Name row renames the item as one step. A refused name stays on Enter,
/// and goes when it is left.
#[test]
fn a_name_is_typed() {
    let mut ui = picked("Cutoff, knob");
    let before = steps(&ui);
    type_in(&mut ui, Row::Name, "Tone");
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    assert_eq!(focused(&mut ui), "Tone, knob");
    assert_eq!(status(&ui), "Cutoff is now called Tone.");
    assert_eq!((steps(&ui), step_name(&ui)), (before + 1, "rename Cutoff".into()));
    let long = "x".repeat(81);
    for (bad, why) in [
        ("Gate", "Gate is on the panel already."),
        ("  ", "A name needs text. Kept \"Tone\"."),
        (long.as_str(), "A name has at most 80 characters."),
    ] {
        type_in(&mut ui, Row::Name, bad);
        tap(&mut ui, Key::Enter, Modifiers::NONE);
        assert_eq!(ui.focused_field(), Some(field(&ui, Row::Name)));
        assert_eq!(refused(&mut ui, Row::Name).as_deref(), Some(why));
        assert_eq!(text(&ui, Row::Name).0, bad);
        press(&mut ui, Row::Caption);
        assert_eq!(status(&ui), why);
        assert_eq!(text(&ui, Row::Name).0, "Tone");
    }
    assert_eq!(steps(&ui), before + 1);
    assert!(
        rows(&ui)
            .fields()
            .find_map(|field| field.hover)
            .is_some_and(|hover| hover.starts_with("A name is what other levels"))
    );
}

/// Tab from a changed Name goes on, Shift+Tab goes to the row before, and a
/// press in Low lands in Low: the name is taken first.
#[test]
fn leaving_a_changed_name_goes_where_it_was_going() {
    let mut ui = picked("Cutoff, knob");
    type_in(&mut ui, Row::Name, "Tone");
    tap(&mut ui, Key::Tab, Modifiers::SHIFT);
    assert_eq!(ui.runtime().focused(), Some(&field(&ui, Row::Slot)));
    assert_eq!(selected(&ui), ["Tone, knob"]);
    type_in(&mut ui, Row::Name, "Colour");
    press(&mut ui, Row::Low);
    assert_eq!(ui.focused_field(), Some(field(&ui, Row::Low)));
    assert_eq!(selected(&ui), ["Colour, knob"]);
    ui.typewrite("300");
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    assert_eq!(range(&ui, "Colour"), Some((300.0, 20_000.0)));
    // Tab goes past the last row, as it does with nothing typed.
    press(&mut ui, Row::Name);
    tap(&mut ui, Key::Tab, Modifiers::NONE);
    let past = ui.app().focus.clone();
    type_in(&mut ui, Row::Name, "Hue");
    tap(&mut ui, Key::Tab, Modifiers::NONE);
    assert_eq!(ui.app().focus, past);
    assert_eq!(selected(&ui), ["Hue, knob"]);
    // A caption and a range that are dropped leave the next row to go to.
    type_in(&mut ui, Row::High, "1");
    tap(&mut ui, Key::Tab, Modifiers::NONE);
    assert_eq!(ui.runtime().focused(), Some(&field(&ui, Row::Slot)));
}

/// A screen reader sets each field, as one step each.
#[test]
fn a_screen_reader_sets_each_row() {
    let mut ui = picked("Cutoff, knob");
    for (row, typed, step) in [
        (Row::Caption, "Bright", "change caption of Cutoff"),
        (Row::Low, "200", "change range of Cutoff"),
        (Row::High, "2000", "change range of Cutoff"),
        (Row::Name, "Tone", "rename Cutoff"),
    ] {
        let before = steps(&ui);
        let id = field(&ui, row);
        ui.a11y_set_value(&id, typed);
        assert_eq!((steps(&ui), step_name(&ui)), (before + 1, step.to_string()), "{row:?}");
    }
    let before = steps(&ui);
    let id = field(&ui, Row::Low);
    ui.a11y_set_value(&id, "3000");
    assert_eq!(refused(&mut ui, Row::Low).as_deref(), Some("Low must be below High."));
    assert_eq!(steps(&ui), before);
}

/// A caption that is the item's name, once cleaned, changes nothing, so
/// Undo's hover text names the step before it. Another caption is a step.
#[test]
fn a_caption_that_is_the_name_is_no_step() {
    let mut ui = picked("Cutoff, knob");
    let id = field(&ui, Row::Low);
    ui.a11y_set_value(&id, "200");
    for name in ["Cutoff", " Cut\u{ad}off "] {
        type_in(&mut ui, Row::Caption, name);
        let hint = ui.app().undo_hint();
        assert_eq!(hint.as_deref(), Ok("Undo: change range of Cutoff"), "{name:?}");
    }
    type_in(&mut ui, Row::Caption, "Bright");
    let hint = ui.app().undo_hint();
    assert_eq!(hint.as_deref(), Ok("Undo: change caption of Cutoff"));
}

/// A screen reader's text goes to the widget whose field it acted on, though
/// the selection moved before the text arrived. For a widget that is gone
/// the text is dropped: no step, nothing said, and what is typed in the
/// widget selected stays typed.
#[test]
fn a_screen_readers_text_goes_to_its_own_widget() {
    use crate::pane::edit::Message as Edit;
    let set = |name: &str, text: &str| {
        let part = PanelPart::Widget(name.to_string());
        Message::PanelEdit(Edit::Field(
            Row::Caption,
            Field::Set {
                part,
                text: text.into(),
            },
        ))
    };
    let mut ui = picked("Cutoff, knob");
    pick(&mut ui, "Gate, button");
    let before = steps(&ui);
    ui.send(set("Cutoff", "Bright"));
    let caption = |ui: &Ui, name: &str| {
        let session = &ui.app().session;
        let panel = session.hierarchy.panel_at(&session.level).expect("a panel");
        panel.widget(name).expect("the widget").caption.clone()
    };
    assert_eq!(caption(&ui, "Cutoff").as_deref(), Some("Bright"));
    assert_eq!(caption(&ui, "Gate"), None);
    assert_eq!(selected(&ui), ["Gate, button"], "the selection stays");
    assert_eq!(
        (steps(&ui), step_name(&ui)),
        (before + 1, "change caption of Cutoff".into())
    );
    // What is typed in the widget selected stays typed.
    type_in(&mut ui, Row::Caption, "Dark");
    let said = status(&ui);
    ui.send(set("Gone", "Light"));
    assert_eq!((steps(&ui), status(&ui)), (before + 1, said));
    assert_eq!(text_of(&ui, Row::Caption), "Dark");
    assert_eq!(caption(&ui, "Gate"), None);
}

/// A screen reader's new name for one of two selected items, sent from a
/// tree made before the second was added, carries to the selection. The
/// renamed item stays selected under its new name, whether it is the first
/// of the two or the second.
#[test]
fn a_screen_readers_rename_carries_to_a_selection_of_two() {
    use crate::pane::edit::Message as Edit;
    let cases = [
        ("Gate", "Tone, button", "Cutoff, knob"),
        ("Cutoff", "Bright, knob", "Gate, button"),
    ];
    for (renamed, now_said, other) in cases {
        let mut ui = picked("Cutoff, knob");
        add(&mut ui, "Gate, button");
        assert_eq!(selected(&ui).len(), 2, "two selected");
        let new = now_said.split(',').next().unwrap_or_default();
        ui.send(Message::PanelEdit(Edit::Field(
            Row::Name,
            Field::Set {
                part: PanelPart::Widget(renamed.to_string()),
                text: new.into(),
            },
        )));
        let _ = ui.redraw();
        assert_eq!(step_name(&ui), format!("rename {renamed}"));
        let mut now = selected(&ui);
        now.sort();
        let mut want = vec![now_said.to_string(), other.to_string()];
        want.sort();
        assert_eq!(now, want, "{renamed}");
    }
}

/// A screen reader's text for the widget `name`, from a field of `row` that
/// it set, sent as it arrives, whatever is selected by then.
fn set_text(name: &str, row: Row, text: &str) -> Message {
    use crate::pane::edit::Message as Edit;
    Message::PanelEdit(Edit::Field(
        row,
        Field::Set {
            part: PanelPart::Widget(name.to_string()),
            text: text.into(),
        },
    ))
}

/// The caption that the widget `name` has on the panel shown.
fn caption_of(ui: &Ui, name: &str) -> Option<String> {
    let session = &ui.app().session;
    let panel = session.hierarchy.panel_at(&session.level).expect("a panel");
    panel.widget(name).expect("the widget").caption.clone()
}

/// A screen reader's text for another widget leaves what is typed in the
/// one selected as it is. Cutoff takes its text as one step of Undo, and
/// Gate's field still shows what was typed there, not taken.
#[test]
fn a_screen_readers_text_for_another_widget_leaves_a_typed_text() {
    let mut ui = picked("Gate, button");
    type_in(&mut ui, Row::Caption, "Dark");
    let before = steps(&ui);
    ui.send(set_text("Cutoff", Row::Caption, "Bright"));
    let _ = ui.redraw();
    assert_eq!(caption_of(&ui, "Cutoff").as_deref(), Some("Bright"));
    assert_eq!(text_of(&ui, Row::Caption), "Dark");
    assert_eq!(caption_of(&ui, "Gate"), None, "Gate's text is not taken");
    assert_eq!(
        (steps(&ui), step_name(&ui)),
        (before + 1, "change caption of Cutoff".into())
    );
}

/// A text that Enter refused in the widget selected is still there, with
/// its reason, after a screen reader's text for another widget.
#[test]
fn a_screen_readers_text_for_another_widget_keeps_a_refused_text() {
    let mut ui = picked("Gate, button");
    type_in(&mut ui, Row::Name, "Cutoff");
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    let reason = refused(&mut ui, Row::Name).expect("a name in use is refused");
    ui.send(set_text("Cutoff", Row::Caption, "Bright"));
    let _ = ui.redraw();
    assert_eq!(caption_of(&ui, "Cutoff").as_deref(), Some("Bright"));
    assert_eq!(text_of(&ui, Row::Name), "Cutoff");
    assert_eq!(refused(&mut ui, Row::Name), Some(reason));
}

/// A screen reader's text for another widget moves neither the focus nor
/// the selection.
#[test]
fn a_screen_readers_text_for_another_widget_moves_no_focus() {
    let mut ui = picked("Gate, button");
    type_in(&mut ui, Row::Caption, "Dark");
    let focus = ui.runtime().focused().cloned();
    assert_eq!(focus, Some(field(&ui, Row::Caption)), "in Gate's field");
    ui.send(set_text("Cutoff", Row::Caption, "Bright"));
    let _ = ui.redraw();
    assert_eq!(ui.runtime().focused().cloned(), focus);
    assert_eq!(selected(&ui), ["Gate, button"]);
}

/// A screen reader's text that is refused for another widget says why, and
/// leaves what is typed in the widget selected as it is.
#[test]
fn a_refused_screen_reader_text_leaves_the_typed_text() {
    let mut ui = picked("Gate, button");
    type_in(&mut ui, Row::Caption, "Dark");
    let before = steps(&ui);
    ui.send(set_text("Cutoff", Row::Name, "Gate"));
    let _ = ui.redraw();
    assert_eq!(status(&ui), "Gate is on the panel already.", "the line says why");
    assert_eq!(steps(&ui), before, "no step");
    assert_eq!(text_of(&ui, Row::Caption), "Dark");
    assert_eq!(refused(&mut ui, Row::Caption), None);
    assert_eq!(caption_of(&ui, "Gate"), None);
}

/// Undo with a range still typed takes it back alone, and its hover text
/// names it. With a refused one no step is undone.
#[test]
fn undo_takes_a_typed_range_first() {
    let mut ui = picked("Cutoff, knob");
    let id = field(&ui, Row::Caption);
    ui.a11y_set_value(&id, "Bright");
    for low in ["200", "30000"] {
        type_in(&mut ui, Row::Low, low);
        let hint = ui.app().undo_hint();
        assert_eq!(hint.as_deref(), Ok("Undo: change range of Cutoff"));
        ui.send(Message::Undo);
        let _ = ui.redraw();
        assert_eq!(range(&ui, "Cutoff"), None);
        assert_eq!(selected(&ui), ["Bright, knob"], "the caption stays");
        let next = ui.app().session.edits.history.redo_step();
        let next = next.map(|step| step.name().to_string());
        assert_eq!(next.as_deref(), Some("change range of Cutoff"), "{low}");
        assert_eq!(step_name(&ui), "change caption of Cutoff");
    }
    assert_eq!(status(&ui), "Low must be below High. The full range stays.");
    type_in(&mut ui, Row::Name, "Tone");
    assert_eq!(ui.app().undo_hint().as_deref(), Ok("Undo: rename Cutoff"));
    ui.send(Message::Redo);
    let _ = ui.redraw();
    assert_eq!(selected(&ui), ["Bright, knob"]);
    assert_eq!(step_name(&ui), "rename Cutoff", "a new edit leaves nothing to redo");
}

/// A select of two sub-patches, whose Member control the front panel shows.
const SELECT: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Select"),
    subpatches: {
        "select": SubPatch(
            metadata: Metadata(name: "Select"),
            mode: Select,
            members: [1, 2],
            modules: [
                PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("part")),
                PatchModule(id: 2, kind: "core.struct.subpatch@1", subpatch: Some("other")),
            ],
        ),
        "part": SubPatch(
            metadata: Metadata(name: "Part"),
            modules: [
                PatchModule(id: 1, kind: "core.math.constant@1"),
                PatchModule(id: 2, kind: "core.struct.output@1", label: Some("out")),
            ],
            cables: [PatchCable(from: (1, "out"), to: (2, "in"))],
        ),
        "other": SubPatch(
            metadata: Metadata(name: "Other"),
            modules: [
                PatchModule(id: 1, kind: "core.math.constant@1"),
                PatchModule(id: 2, kind: "core.struct.output@1", label: Some("out")),
            ],
            cables: [PatchCable(from: (1, "out"), to: (2, "in"))],
        ),
    },
    modules: [PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("select"), position: Some((0.0, 0.0)))],
    exposed: [Exposed(name: "Pick", module: 1, param: "member")],
)"#;

/// The Member control of a select has its caption and no range or name, and
/// the same control exposed again on an outer surface has every row.
#[test]
fn the_member_control_has_its_caption() {
    let mut ui = open(SELECT);
    turn_on(&mut ui);
    let has = |ui: &Ui| -> Vec<Row> { rows(ui).rows.iter().map(ItemRow::row).collect() };
    let find = |ui: &Ui, name: &str| said(ui).into_iter().find(|said| said.starts_with(name));
    let pick_named = find(&ui, "Pick").expect("the outer one");
    pick(&mut ui, &pick_named);
    assert!(has(&ui).contains(&Row::Name));
    go_inside(&mut ui, 1);
    turn_on(&mut ui);
    let member = find(&ui, "member").expect("the Member control");
    pick(&mut ui, &member);
    assert_eq!(has(&ui), [Row::Caption, Row::ShowAs]);
    let id = field(&ui, Row::Caption);
    ui.a11y_set_value(&id, "Which");
    assert!(find(&ui, "Which").is_some());
}

/// A range moves the value of every copy of a stack, and what a mapped MIDI
/// control sends next lands at its place in it.
#[test]
fn a_range_reaches_every_copy() {
    let text = patch(false).replacen(
        r#"Metadata(name: "Voice"),"#,
        r#"Metadata(name: "Voice"), mode: Stack, copies: 3,"#,
        1,
    );
    assert!(text.contains("mode: Stack"), "{text}");
    let mut ui = open(&text);
    go_inside(&mut ui, 1);
    turn_on(&mut ui);
    pick(&mut ui, "Attack, number");
    let item = {
        let session = &ui.app().session;
        let item = session
            .hierarchy
            .item_range(session.controller.graph(), &session.level, "Attack");
        item.expect("its range")
    };
    let values = |ui: &Ui| -> Vec<f32> {
        let session = &ui.app().session;
        let copies = session.hierarchy.copies_of(item.module).iter().map(|(copy, _)| *copy);
        let of = |module: ModuleId| session.controller.graph().node(module).expect("a copy").params[item.index];
        std::iter::once(item.module).chain(copies).map(of).collect()
    };
    let control = kudelma_core::MidiControl {
        channel: 0,
        controller: 20,
    };
    let app = ui.app_mut();
    app.session
        .controller
        .map_midi(control, item.module, item.index)
        .unwrap();
    app.commit();
    let midi = app.rig.midi.input.clone().expect("the idle engine's MIDI input");
    let turn = |ui: &mut Ui, value: u8| {
        let change = kudelma_core::MidiEvent::from_bytes(0, &[0xB0, 20, value]);
        assert!(kudelma_host_desktop::send_midi(&midi, change));
        ui.app_mut().process(128);
    };
    // The app has not read what was sent.
    turn(&mut ui, 127);
    let id = field(&ui, Row::High);
    ui.a11y_set_value(&id, "0.5");
    assert_eq!(values(&ui), [0.5; 3]);
    assert_eq!(status(&ui), "Attack: 0.50 ms to 500 ms. The value moved to 500 ms.");
    turn(&mut ui, 0);
    ui.send(Message::Midi);
    assert_eq!(values(&ui), [0.0005; 3]);
    turn(&mut ui, 127);
    ui.send(Message::Midi);
    assert_eq!(values(&ui), [0.5; 3]);
}

/// A range leaves nothing of an outer one, so that is cleared, and Undo
/// brings both back.
#[test]
fn a_range_clears_an_outer_one() {
    let text = patch(false).replace(
        r#"Exposed(name: "Cutoff", module: 2, param: "cutoff"),"#,
        r#"Exposed(name: "Cutoff", module: 2, param: "cutoff"),
        Exposed(name: "Rise", module: 1, param: "Attack", range: Some((1.0, 2.0))),"#,
    );
    let mut ui = open(&text);
    go_inside(&mut ui, 1);
    turn_on(&mut ui);
    pick(&mut ui, "Attack, number");
    let id = field(&ui, Row::High);
    ui.a11y_set_value(&id, "0.5");
    assert_eq!(
        status(&ui),
        "Attack: 0.50 ms to 500 ms. The front panel's range of Rise did not meet it, so it is cleared."
    );
    let outer = |ui: &Ui| ui.app().session.hierarchy.surface_items(&ModulePath::root())[1].range;
    assert_eq!(outer(&ui), None);
    ui.send(Message::Undo);
    assert_eq!((outer(&ui), range(&ui, "Attack")), (Some((1.0, 2.0)), None));
}

/// An end that is not typed in is read when the range is taken, not when
/// typing starts. So where the stored range changes in between, as a library
/// swap can clear it, the untouched High takes what it shows then, here the
/// item's own end, and stores no end of its own.
#[test]
fn an_untouched_end_is_read_when_the_range_is_taken() {
    let text = patch(false).replace(
        r#"Exposed(name: "Cutoff", module: 2, param: "cutoff"),"#,
        r#"Exposed(name: "Cutoff", module: 2, param: "cutoff"),
        Exposed(name: "Rise", module: 1, param: "Attack", range: Some((0.5, 2.0))),"#,
    );
    let mut ui = open(&text);
    turn_on(&mut ui);
    pick(&mut ui, "Rise, number");
    assert_ne!(text_of(&ui, Row::High), "", "High has an end of its own");
    type_in(&mut ui, Row::Low, "1");
    let session = &mut ui.app_mut().session;
    let graph = session.controller.graph();
    let cleared = session
        .hierarchy
        .set_exposed_range(graph, &ModulePath::root(), "Rise", None, None);
    assert!(cleared.unwrap().changed);
    assert_eq!(text_of(&ui, Row::High), "", "the High field shows the item's end now");
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    let session = &ui.app().session;
    let item = session
        .hierarchy
        .item_range(session.controller.graph(), &ModulePath::root(), "Rise");
    let item = item.expect("Rise has a range");
    assert_eq!(item.range, Some((1.0, item.ends.1)), "High is the item's own end");
    assert_eq!(text_of(&ui, Row::High), "");
}

/// A voice of three copies, with a Depth and Offset's depth on its surface.
const GAINS: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Gains"),
    subpatches: {
        "voice": SubPatch(
            metadata: Metadata(name: "Voice"), mode: Stack, copies: 3,
            modules: [
                PatchModule(id: 1, kind: "core.level.depth-offset@1"),
                PatchModule(id: 2, kind: "core.struct.output@1"),
            ],
            cables: [PatchCable(from: (1, "out"), to: (2, "in"))],
            exposed: [Exposed(name: "Amount", module: 1, param: "depth")],
        ),
    },
    modules: [
        PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("voice"), params: {"Amount": -0.5}),
        PatchModule(id: 2, kind: "core.io.audio-out@1"),
    ],
    cables: [PatchCable(from: (1, "out"), to: (2, "in"))],
)"#;

/// The panel of [`GAINS`]'s voice in Edit, with the Amount picked, and a MIDI
/// control on it when `mapped`.
fn gains(mapped: bool) -> Ui {
    let mut ui = open(GAINS);
    go_inside(&mut ui, 1);
    turn_on(&mut ui);
    pick(&mut ui, "Amount, knob");
    if mapped {
        let item = item(&ui, "Amount");
        let control = kudelma_core::MidiControl {
            channel: 0,
            controller: 20,
        };
        let app = ui.app_mut();
        app.session
            .controller
            .map_midi(control, item.module, item.index)
            .unwrap();
        app.commit();
    }
    ui.app_mut().process(64);
    ui
}

/// The item called `name` on the panel shown.
fn item(ui: &Ui, name: &str) -> kudelma_patch::ItemRange {
    let session = &ui.app().session;
    let item = session
        .hierarchy
        .item_range(session.controller.graph(), &session.level, name);
    item.expect("an item with a range")
}

/// What a range edit changes of the item `name`: its range, and the control
/// range and the value of its parameter in every stack copy, and of the other
/// one of its range widget.
#[derive(Debug, Clone, PartialEq)]
struct Held {
    range: Option<(f32, f32)>,
    controls: Vec<(f32, f32)>,
    values: Vec<f32>,
}

/// What [`Held`] says of the item `name` now.
fn held(ui: &Ui, name: &str) -> Held {
    let item = item(ui, name);
    let session = &ui.app().session;
    let copies = session.hierarchy.copies_of(item.module).iter().map(|(copy, _)| *copy);
    let nodes: Vec<_> = std::iter::once(item.module)
        .chain(copies)
        .map(|id| session.controller.graph().node(id).expect("a copy"))
        .collect();
    let partner = nodes[0].descriptor.range_partner(item.index);
    let of = nodes.iter().flat_map(|node| {
        [Some(item.index), partner]
            .into_iter()
            .flatten()
            .map(move |at| (node, at))
    });
    let control = |(node, at): (&&kudelma_core::Node, usize)| {
        let range = node.range(at).expect("a control range");
        (range.min, range.max)
    };
    Held {
        range: item.range,
        controls: of.clone().map(control).collect(),
        values: of.map(|(node, at)| node.params[at]).collect(),
    }
}

/// The steps that Undo has.
fn undo_step(ui: &Ui) -> Option<String> {
    ui.app()
        .session
        .edits
        .history
        .undo_step()
        .map(|step| step.name().to_string())
}

/// A range that the control range does not hold selects one that does, in
/// every copy of a stack, in the step of the range and the value it moves.
/// So it is with a MIDI control on it.
#[test]
fn a_range_selects_a_control_range() {
    for mapped in [false, true] {
        let mut ui = gains(mapped);
        let before = held(&ui, "Amount");
        assert_eq!(before.controls, [(-1.0, 1.0); 3]);
        let first = undo_step(&ui);
        let id = field(&ui, Row::High);
        ui.a11y_set_value(&id, "4");
        let wide = held(&ui, "Amount");
        assert_eq!(wide.range, Some((-10.0, 4.0)));
        assert_eq!(wide.controls, [(-10.0, 10.0); 3]);
        let id = field(&ui, Row::Low);
        ui.a11y_set_value(&id, "2");
        let after = held(&ui, "Amount");
        assert_eq!(after.range, Some((2.0, 4.0)), "{mapped}");
        assert_eq!(after.values, [2.0; 3], "{mapped}");
        assert_eq!(after.controls, [(-10.0, 10.0); 3], "{mapped}");
        ui.send(Message::Undo);
        assert_eq!(held(&ui, "Amount"), wide, "{mapped}");
        ui.send(Message::Undo);
        assert_eq!(held(&ui, "Amount"), before, "{mapped}");
        assert_eq!(undo_step(&ui), first);
        ui.send(Message::Redo);
        assert_eq!(held(&ui, "Amount"), wide, "{mapped}");
        ui.send(Message::Redo);
        assert_eq!(held(&ui, "Amount"), after, "{mapped}");
    }
}

/// So it is in one edit, and on a range widget both parameters have it.
#[test]
fn a_range_selects_the_control_range_of_a_range_widget() {
    let mut ui = open(CLAMP);
    go_inside(&mut ui, 1);
    turn_on(&mut ui);
    pick(&mut ui, "Floor, knob");
    let before = held(&ui, "Floor");
    assert_eq!((before.controls.len(), before.range), (2, None));
    assert_eq!(before.controls, [(-1.0, 1.0); 2]);
    for (row, typed) in [(Row::Low, "2"), (Row::High, "4")] {
        type_in(&mut ui, row, typed);
    }
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    let after = held(&ui, "Floor");
    assert_eq!(after.range, Some((2.0, 4.0)));
    assert_eq!(after.controls, [(-5.0, 5.0); 2]);
    assert_eq!(after.values, [2.0, before.values[1]]);
    ui.send(Message::Undo);
    assert_eq!(held(&ui, "Floor"), before);
    ui.send(Message::Redo);
    assert_eq!(held(&ui, "Floor"), after);
}

/// Leaves the engine's queue room for `free` commands. A message would let
/// the engine take what waits, so what follows calls the app.
fn fill_the_queue(ui: &mut Ui, free: usize) {
    ui.app_mut().process(64);
    let controller = &mut ui.app_mut().session.controller;
    while controller.free_commands() > free {
        controller.set_running(false).unwrap();
    }
}

/// A range that the engine's queue has no room for changes nothing: not the
/// range, the control range, the value, or the steps. It is taken whole with
/// room for the value in three copies twice and the commit, with a new control
/// range and without.
#[test]
fn a_range_with_no_room_in_the_queue_changes_nothing() {
    for (low, high, range, control) in [
        ("2", "", (2.0, 10.0), (-10.0, 10.0)),
        ("0", "1", (0.0, 1.0), (-1.0, 1.0)),
    ] {
        let mut ui = gains(false);
        let before = held(&ui, "Amount");
        let first = undo_step(&ui);
        for free in [0, 1, 4, 6] {
            fill_the_queue(&mut ui, free);
            let app = ui.app_mut();
            assert_eq!(
                app.take_range("Amount", Some(low), Some(high)),
                Err(RangeError::Busy),
                "{free}"
            );
            assert_eq!(held(&ui, "Amount"), before, "{free}");
            assert_eq!(undo_step(&ui), first, "{free}");
            assert!(ui.app().session.retry_commit.is_none(), "{free}");
        }
        fill_the_queue(&mut ui, 7);
        assert_eq!(ui.app_mut().take_range("Amount", Some(low), Some(high)), Ok(()));
        let after = held(&ui, "Amount");
        assert_eq!((after.range, after.values), (Some(range), vec![range.0; 3]));
        assert_eq!(after.controls, [control; 3]);
        assert!(ui.app().session.retry_commit.is_none(), "{low}");
    }
}

/// Such a range is refused as any text is: Enter and a save keep it with its
/// reason, Undo undoes nothing, and leaving drops it.
#[test]
fn a_range_with_no_room_is_refused_as_text_is() {
    const WHY: &str = "Cannot change the range: the audio engine is still busy with earlier edits. Try again";
    let mut ui = gains(false);
    let before = held(&ui, "Amount");
    let first = undo_step(&ui);
    type_in(&mut ui, Row::Low, "2");
    fill_the_queue(&mut ui, 1);
    ui.app_mut().edit_field(Row::Low, Field::Committed);
    assert_eq!(held(&ui, "Amount"), before);
    for row in [Row::Low, Row::High] {
        assert_eq!(refused(&mut ui, row).as_deref(), Some(WHY));
    }
    assert_eq!(text(&ui, Row::Low).0, "2");
    fill_the_queue(&mut ui, 1);
    assert!(!ui.app_mut().ready_to_save());
    assert_eq!(status(&ui), "Patch not saved: fix Low first");
    assert_eq!((held(&ui, "Amount"), undo_step(&ui)), (before.clone(), first.clone()));
    assert_eq!(text(&ui, Row::Low).0, "2");
    fill_the_queue(&mut ui, 1);
    ui.app_mut().undo();
    assert_eq!(status(&ui), format!("{WHY}. The full range stays."));
    assert_eq!((held(&ui, "Amount"), undo_step(&ui)), (before, first));
    assert!(!ui.app().has_draft(), "leaving drops it");
    // With room it is taken, and a save goes on.
    type_in(&mut ui, Row::Low, "2");
    fill_the_queue(&mut ui, 1);
    ui.app_mut().edit_field(Row::Low, Field::Committed);
    assert!(ui.app().has_draft());
    ui.app_mut().process(64);
    assert!(ui.app_mut().ready_to_save());
    assert_eq!(held(&ui, "Amount").range, Some((2.0, 10.0)));
}

/// What a range gave the parameter before the rest of it was refused goes
/// back: the control range and the value, in every stack copy.
#[test]
fn a_range_gives_back_what_it_changed() {
    let mut ui = gains(false);
    let before = held(&ui, "Amount");
    let app = ui.app_mut();
    let mut tried = app.session.hierarchy.clone();
    let graph = app.session.controller.graph();
    let change = tried
        .set_exposed_range(graph, &app.session.level, "Amount", Some(2.0), None)
        .unwrap();
    let was = app.hold_range(&change).unwrap().expect("another control range");
    // As far as a sync came.
    tried.sync(&mut app.session.controller).unwrap();
    let changed = held(&ui, "Amount");
    assert_ne!((&changed.controls, &changed.values), (&before.controls, &before.values));
    ui.app_mut().give_back_range(&change, was, Some(before.values[0]));
    assert_eq!(held(&ui, "Amount"), before);
}

/// Two levels around the Low of a Clamp, whose High is not exposed. Both have
/// Clamp's seven control ranges, and share the one selected.
const CLAMP: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Clamp"),
    subpatches: {
        "voice": SubPatch(
            metadata: Metadata(name: "Voice"),
            modules: [PatchModule(id: 1, kind: "core.level.clamp@1")],
            exposed: [Exposed(name: "Floor", module: 1, param: "low")],
        ),
    },
    modules: [PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("voice"), position: Some((0.0, 0.0)))],
    exposed: [Exposed(name: "Bottom", module: 1, param: "Floor")],
)"#;

/// The row of the Clamp's High in [`CLAMP`], with its Range list.
fn high_row(ui: &mut Ui) -> crate::inspector::ParamRow {
    // In Edit the inspector is the selected item's.
    if ui.app().panel_edited() {
        click_on(ui, &edit_id());
    }
    let session = &ui.app().session;
    let clamp = session.hierarchy.id_at(&session.level, 1).expect("the Clamp");
    ui.send(Message::Inspector(crate::inspector::Message::SelectModule(clamp.0)));
    let _ = ui.redraw();
    let crate::inspector::Inspector::Module(rows) = ui.app().inspector_model() else {
        panic!("a module's rows");
    };
    assert!(rows.params[0].range.is_none(), "the surface gives Low's");
    rows.params[1].clone()
}

/// What the Range list of the Clamp's High offers, and what is chosen.
fn offered(ui: &mut Ui) -> (Vec<String>, Option<String>) {
    let range = high_row(ui).range.expect("a Range list");
    let chosen = range.selected.map(|at| range.choices[at].clone());
    (range.choices, chosen)
}

/// While a narrower range is set, the Range list offers only the choices
/// that hold it. The surface around the module and the front panel count, by
/// the part they share. A choice selects the range it names. With the
/// narrower ranges cleared, all choices are back (control-ranges.md, rule
/// 11).
#[test]
fn the_range_list_offers_what_holds_a_narrower_range() {
    let all = [
        "-0.1 to 0.1",
        "-1 to 1",
        "0 to 1",
        "-5 to 5",
        "0 to 5",
        "-10 to 10",
        "0 to 10",
    ];
    let mut ui = open(CLAMP);
    let set = |ui: &mut Ui, level: ModulePath, said: &str, low: &str, high: &str| {
        ui.send(Message::OpenLevel(level));
        let _ = ui.redraw();
        if !ui.app().panel_edited() {
            turn_on(ui);
        }
        pick(ui, said);
        for (row, text) in [(Row::Low, low), (Row::High, high)] {
            let id = field(ui, row);
            ui.a11y_set_value(&id, text);
        }
    };
    let (root, voice) = (ModulePath::root(), ModulePath::top(1));
    go_inside(&mut ui, 1);
    assert_eq!(offered(&mut ui).0, all);
    // The front panel's, two levels out.
    set(&mut ui, root.clone(), "Bottom, knob", "-7", "4");
    go_inside(&mut ui, 1);
    let (choices, chosen) = offered(&mut ui);
    assert_eq!(choices, ["-10 to 10"]);
    assert_eq!(chosen.as_deref(), Some("-10 to 10"));
    // What it shares with the surface's: 0.5 to 4.
    set(&mut ui, voice.clone(), "Floor, knob", "0.5", "9");
    assert_eq!(offered(&mut ui).0, ["-5 to 5", "0 to 5", "-10 to 10", "0 to 10"]);
    // A choice is the range it names, by a screen reader and by the pointer.
    let list = crate::inspector::ids::part(&high_row(&mut ui).ui, "range");
    ui.a11y_action(&list, Action::Increment);
    let _ = ui.redraw();
    assert_eq!(offered(&mut ui).1.as_deref(), Some("0 to 10"));
    let at = ui.field(&list);
    click(&mut ui, at);
    let option = ui.text("0 to 5").expect("the open list's choice").center();
    click(&mut ui, option);
    assert_eq!(offered(&mut ui).1.as_deref(), Some("0 to 5"));
    set(&mut ui, voice, "Floor, knob", "", "");
    set(&mut ui, root, "Bottom, knob", "", "");
    go_inside(&mut ui, 1);
    assert_eq!(offered(&mut ui).0, all);
}

/// Low and High read a value whose dB span follows another in the span of
/// the module's own values: Drive's `drive` in Fuzz reaches "+48 dB", and
/// "+24 dB" typed in High is half its range (shapers.md, rule 41).
#[test]
fn a_span_that_follows_the_mode_is_read_in_it() {
    let drive = patch(false)
        .replace(
            r#"PatchModule(id: 2, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128, "cutoff": 1000.0},"#,
            r#"PatchModule(id: 2, kind: "core.distort.drive@2", params: {"mode": "Fuzz"},"#,
        )
        .replace(
            r#"Exposed(name: "Cutoff", module: 2, param: "cutoff"),"#,
            r#"Exposed(name: "Cutoff", module: 2, param: "drive"),"#,
        )
        .replace(r#"Exposed(name: "Resonance", module: 2, param: "resonance"),"#, "");
    let mut ui = open(&drive);
    turn_on(&mut ui);
    pick(&mut ui, "Cutoff, knob");
    assert_eq!(text(&ui, Row::High).1, "+48 dB");
    type_in(&mut ui, Row::High, "+24 dB");
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    assert_eq!(range(&ui, "Cutoff"), Some((0.0, 0.5)));
}
