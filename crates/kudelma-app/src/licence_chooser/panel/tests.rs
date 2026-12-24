//! The licence chooser as the runtime's panel: what a screen reader meets
//! in it, its keys, and how it gives the input back (patch-metadata.md,
//! Licence chooser, Keys). Keys go through the `Ui` harness as real
//! events, so the runtime's own routing is what is tested.

use super::{body_id, button_id, licence_id, other_text_id, question_id};
use crate::Message;
use crate::licence_chooser::Target;
use crate::ui_test::{Ui, key_press};
use accesskit::{Action, Role};
use kudelma_ui_core::{Key, Modifiers, UiId};

/// A window with the chooser open for the patch's licence, as patch info's
/// **Choose** opens it, on a patch with no licence yet, so nothing is
/// chosen.
fn chooser() -> Ui {
    let mut ui = Ui::open("subtractive.ron");
    ui.app_mut().session.document.edit_info(|info| info.license = None);
    ui.send(Message::PatchInfo(crate::patch_info::Message::ChooseLicence));
    let _ = ui.redraw();
    assert!(ui.app().overlays.chooser.is_some(), "the chooser is open");
    ui
}

/// What the chooser shows now.
fn model(ui: &Ui) -> crate::licence_chooser::Model {
    ui.app().overlays.chooser.as_ref().expect("open").model()
}

/// Chooses answer `index` of question `question` by its keys: Down opens
/// the list on the first answer when none is chosen, Down moves the
/// highlight, and Enter chooses (ui-layer.md, section 6, rule 12).
fn pick(ui: &mut Ui, question: &str, index: usize) {
    ui.a11y_action(&question_id(question), Action::Focus);
    tap(ui, Key::Down, Modifiers::NONE);
    for _ in 0..index {
        tap(ui, Key::Down, Modifiers::NONE);
    }
    tap(ui, Key::Enter, Modifiers::NONE);
}

/// One of the three buttons.
fn button(key: &str) -> UiId {
    button_id(key)
}

/// Presses `key` with `modifiers` and draws the frame after it.
fn tap(ui: &mut Ui, key: Key, modifiers: Modifiers) {
    ui.tap(key, modifiers);
    let _ = ui.redraw();
}

/// The runtime's focus.
fn focused(ui: &Ui) -> Option<UiId> {
    ui.runtime().focused().cloned()
}

/// The stops Tab meets from where the focus is, `count` times, forward or
/// back, starting with the one that has the focus.
fn walk(ui: &mut Ui, count: usize, back: bool) -> Vec<UiId> {
    let shift = if back { Modifiers::SHIFT } else { Modifiers::NONE };
    let mut met = vec![focused(ui).expect("a stop has the focus")];
    for _ in 1..count {
        tap(ui, Key::Tab, shift);
        met.push(focused(ui).expect("a stop has the focus"));
    }
    met
}

/// Opening the chooser moves the focus to the first question's select,
/// the first focusable element (the WAI-ARIA modal dialog pattern), with
/// no answer when the patch has no licence, and opened on a licence it
/// already has, with that licence's answer.
#[test]
fn opening_it_focuses_the_first_question() {
    let mut ui = chooser();
    assert_eq!(focused(&ui), Some(question_id("changes")));
    assert!(model(&ui).changes.iter().all(|pick| !pick.chosen), "nothing answered");
    ui.send(Message::Licence(crate::licence_chooser::Message::Cancel));
    let _ = ui.redraw();
    ui.app_mut()
        .session
        .document
        .edit_info(|info| info.license = Some("CC-BY-ND-4.0".to_string()));
    ui.send(Message::PatchInfo(crate::patch_info::Message::ChooseLicence));
    let _ = ui.redraw();
    assert_eq!(focused(&ui), Some(question_id("changes")));
    let tree = ui.a11y_tree();
    assert_eq!(
        tree.node_by_id(&question_id("changes")).value(),
        Some("No, only unchanged copies"),
        "on the licence's answer"
    );
}

/// A screen reader meets a dialog named by its title with no description;
/// each question is a select named by it, with no value until it is
/// answered, and the chosen answer's explanation as its description; the
/// second question and the licence field wait; **Use this licence** is
/// turned off until the answers give a licence.
#[test]
fn a_screen_reader_meets_its_questions_as_selects() {
    let mut ui = chooser();
    let tree = ui.a11y_tree();
    let dialog = tree.node_by_id(&licence_id());
    assert_eq!(dialog.role(), Role::Dialog);
    assert_eq!(dialog.name(), Some("Choose a licence"));
    assert_eq!(dialog.description(), None);
    let changes = tree.node_by_id(&question_id("changes"));
    assert_eq!(changes.role(), Role::ComboBox);
    assert_eq!(changes.name(), Some("Allow others to change it and share the result?"));
    assert_eq!(changes.value(), Some(""), "not answered yet");
    assert!(ui.text("Choose an answer").is_some(), "the select says so in words");
    assert!(
        !tree.has_part_under(&question_id("commercial")),
        "the second question waits for the first"
    );
    assert!(
        !tree.has_part_under(&other_text_id()),
        "the field waits for Another licence…"
    );
    let use_it = tree.node_by_id(&button("use"));
    assert!(use_it.is_disabled(), "nothing to use yet");
    assert!(!use_it.offers(Action::Click));
    assert_eq!(tree.node_by_id(&button("clear")).name(), Some("No licence"));

    pick(&mut ui, "changes", 0);
    let tree = ui.a11y_tree();
    let changes = tree.node_by_id(&question_id("changes"));
    assert_eq!(changes.value(), Some("Yes"));
    let line = "Others may change it and share their version, as long as they credit you.";
    assert_eq!(changes.description(), Some(line));
    assert!(ui.text(line).is_some(), "its line shows under the select");
    assert_eq!(tree.node_by_id(&question_id("commercial")).role(), Role::ComboBox);
}

/// In a question's list the arrows move the highlight and Enter chooses,
/// back on the select; Enter there never uses the licence. The second
/// question shows once the first has an answer. Tab then goes through the
/// first question, the second, Clear, Cancel, and Use, once each, and
/// wraps; Shift+Tab goes the other way.
#[test]
fn tab_goes_through_every_part_once_and_wraps() {
    let mut ui = chooser();
    pick(&mut ui, "changes", 1);
    assert!(model(&ui).changes[1].chosen, "the second answer");
    assert_eq!(focused(&ui), Some(question_id("changes")), "back on the select");
    pick(&mut ui, "commercial", 0);
    assert!(model(&ui).ready, "the answers give a licence");
    assert!(
        ui.app().overlays.chooser.is_some(),
        "Enter in a list chose, and used nothing"
    );
    let order = [
        question_id("changes"),
        question_id("commercial"),
        button("clear"),
        button("cancel"),
        button("use"),
    ];
    ui.a11y_action(&order[0], Action::Focus);
    assert_eq!(walk(&mut ui, order.len() + 1, false)[..order.len()], order, "in order");
    assert_eq!(focused(&ui), Some(order[0].clone()), "it wraps to the first question");
    tap(&mut ui, Key::Tab, Modifiers::SHIFT);
    assert_eq!(focused(&ui), Some(button("use")), "Shift+Tab wraps back to Use");
}

/// While the answers give no licence, Use is turned off and Tab skips it:
/// from Cancel, Tab wraps to the first question (ui-layer.md, section 6,
/// rule 2).
#[test]
fn tab_skips_use_while_it_is_off() {
    let mut ui = chooser();
    tap(&mut ui, Key::Tab, Modifiers::SHIFT);
    assert_eq!(focused(&ui), Some(button("cancel")), "Shift+Tab wraps to the last stop");
    tap(&mut ui, Key::Tab, Modifiers::NONE);
    assert_eq!(focused(&ui), Some(question_id("changes")));
}

/// A question's open list is reported inside the chooser's dialog, which
/// owns the input (ui-layer.md, section 7, rule 32): a list box the select
/// controls, with each answer's explanation as its option's description,
/// **Another licence…** last.
#[test]
fn an_open_list_is_reported_inside_the_dialog() {
    let mut ui = chooser();
    tap(&mut ui, Key::Down, Modifiers::NONE);
    let tree = ui.a11y_tree();
    let select = tree.node_by_id(&question_id("changes"));
    assert_eq!(select.expanded(), Some(true));
    let list = select.controls()[0].clone();
    let mut under = vec![tree.node_by_id(&licence_id())];
    let mut found = None;
    while let Some(node) = under.pop() {
        if node.ui_id() == Some(&list) {
            found = Some(node);
            break;
        }
        under.extend(node.children());
    }
    let list = found.expect("the list is inside the dialog");
    assert_eq!(list.role(), Role::ListBox);
    let mut options = Vec::new();
    let mut under = vec![list];
    while let Some(node) = under.pop() {
        if node.role() == Role::ListBoxOption {
            options.push(node);
        }
        under.extend(node.children());
    }
    options.sort_by_key(|option| option.position_in_set());
    assert_eq!(options.len(), model(&ui).changes.len(), "one option per answer");
    let last = options.last().expect("its answers");
    assert_eq!(last.name(), Some("Another licence\u{2026}"));
    assert_eq!(
        last.description(),
        Some(model(&ui).changes[crate::licence_chooser::ANOTHER].note)
    );
}

/// Escape in an open list closes only the list, back on its select: the
/// chooser stays open, the question stays unanswered, and Use stays off.
/// The chooser never answers for the player.
#[test]
fn escape_in_an_open_list_closes_only_the_list() {
    let mut ui = chooser();
    tap(&mut ui, Key::Down, Modifiers::NONE);
    tap(&mut ui, Key::Down, Modifiers::NONE);
    tap(&mut ui, Key::Escape, Modifiers::NONE);
    assert!(ui.app().overlays.chooser.is_some(), "the chooser stays open");
    assert_eq!(focused(&ui), Some(question_id("changes")));
    assert!(model(&ui).changes.iter().all(|pick| !pick.chosen), "still unanswered");
    assert!(!model(&ui).ready, "Use stays off");
}

/// **Another licence…**, the first question's last answer, leaves the
/// guided path: choosing it moves the focus into its field, labelled
/// **Licence (SPDX)** and described by its note; empty, it gives no
/// licence and no error. Text that is no licence says so under the field,
/// as its description, and Enter does not use it. An expression the
/// questions also give stays as typed, and Enter uses it (designer,
/// 2026-12-19).
#[test]
fn another_licence_moves_the_focus_into_its_field_and_enter_uses_it() {
    let mut ui = chooser();
    pick(&mut ui, "changes", crate::licence_chooser::ANOTHER);
    assert!(model(&ui).other, "Another licence… is chosen");
    assert_eq!(focused(&ui), Some(other_text_id()), "the focus went into its field");
    assert!(ui.text("Licence (SPDX)").is_some(), "the field has a visible label");
    assert!(
        ui.text(crate::licence_chooser::UNSTATED).is_some(),
        "no licence, no error"
    );
    let tree = ui.a11y_tree();
    let field = tree.node_by_id(&other_text_id());
    assert_eq!(field.role(), Role::TextInput);
    assert_eq!(field.name(), Some("Licence (SPDX)"));
    assert_eq!(
        field.description(),
        Some(model(&ui).changes[crate::licence_chooser::ANOTHER].note)
    );

    let _ = ui.typewrite("MITT");
    let _ = ui.redraw();
    let error = "Not a known licence: MITT";
    assert!(ui.text(error).is_some(), "said under the field");
    assert_eq!(ui.a11y_tree().node_by_id(&other_text_id()).description(), Some(error));
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    assert!(ui.app().overlays.chooser.is_some(), "an invalid expression is not used");
    for _ in 0.."MITT".len() {
        tap(&mut ui, Key::Backspace, Modifiers::NONE);
    }
    let _ = ui.typewrite("CC-BY-SA-4.0");
    let _ = ui.redraw();
    assert!(
        model(&ui).changes[crate::licence_chooser::ANOTHER].chosen,
        "a guided licence typed stays as typed"
    );
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    assert!(ui.app().overlays.chooser.is_none(), "Enter used it");
    assert_eq!(
        ui.app().session.document.info().license.as_deref(),
        Some("CC-BY-SA-4.0")
    );
}

/// A screen reader's SetValue on the licence field types its text,
/// through the runtime's field, as the window's adapter hands it to the
/// runtime.
#[test]
fn a_screen_reader_types_in_the_licence_field() {
    let mut ui = chooser();
    pick(&mut ui, "changes", crate::licence_chooser::ANOTHER);
    ui.reader_starts();
    let node = ui.node_of(&other_text_id());
    let _ = ui.accessibility_turn(kudelma_ui::AccessEvent::Action(accesskit::ActionRequest {
        action: Action::SetValue,
        target_tree: accesskit::TreeId::ROOT,
        target_node: node,
        data: Some(accesskit::ActionData::Value("CC-BY-4.0 OR MIT".into())),
    }));
    let _ = ui.redraw();
    let model = model(&ui);
    assert!(model.other);
    assert_eq!(model.other_text, "CC-BY-4.0 OR MIT");
    assert!(model.ready, "a valid expression turns Use on");
}

/// Escape closes the chooser from a question, a button, and the licence
/// field, as Cancel does, and changes nothing.
#[test]
fn escape_closes_it_from_anywhere() {
    for part in [question_id("changes"), button("cancel"), other_text_id()] {
        let mut ui = chooser();
        if part == other_text_id() {
            pick(&mut ui, "changes", crate::licence_chooser::ANOTHER);
        }
        let before = ui.app().session.document.info().license.clone();
        ui.a11y_action(&part, Action::Focus);
        assert_eq!(focused(&ui), Some(part.clone()));
        tap(&mut ui, Key::Escape, Modifiers::NONE);
        assert!(ui.app().overlays.chooser.is_none(), "Escape on {part} closed it");
        assert_eq!(ui.app().session.document.info().license, before, "nothing changed");
    }
}

/// While an input method composes in the licence field, Escape and Tab
/// are the composition's: the chooser stays open and the focus stays in
/// the field (patch-metadata.md, Keys).
#[test]
fn escape_and_tab_while_composing_are_the_compositions() {
    let mut ui = chooser();
    pick(&mut ui, "changes", crate::licence_chooser::ANOTHER);
    let _ = ui.step(&[
        kudelma_ui_core::Event::Ime(kudelma_ui_core::ImeEvent::Enabled),
        kudelma_ui_core::Event::Ime(kudelma_ui_core::ImeEvent::Preedit {
            text: "に".to_owned(),
            cursor: Some((3, 3)),
        }),
    ]);
    let none = Modifiers::NONE;
    let _ = ui.step(&[key_press(Key::Escape, none, None, false)]);
    let _ = ui.redraw();
    assert!(ui.app().overlays.chooser.is_some(), "Escape was the composition's");
    let _ = ui.step(&[key_press(Key::Tab, none, None, false)]);
    let _ = ui.redraw();
    assert_eq!(focused(&ui), Some(other_text_id()), "Tab was the composition's");
}

/// Help opened over the chooser covers it: only help is reported, a
/// screen reader's Click on a chooser part does nothing, and closing help
/// gives the focus back to the chooser's part that had it.
#[test]
fn help_over_the_chooser_covers_it_and_gives_the_focus_back() {
    let mut ui = chooser();
    tap(&mut ui, Key::Tab, Modifiers::NONE);
    let before = focused(&ui).expect("a chooser part has the focus");
    tap(&mut ui, Key::F1, Modifiers::NONE);
    assert!(ui.app().overlays.help.is_some(), "F1 opened help");
    let tree = ui.a11y_tree();
    assert!(!tree.has_part_under(&licence_id()), "the chooser is not reported");
    assert!(tree.has_part_under(&crate::overlays::access::help_id()));
    assert!(
        ui.app().chooser_click(&button("cancel")).is_none(),
        "it refuses a click"
    );
    assert!(ui.app().chooser_stops().is_empty(), "nor is it a place to focus");
    tap(&mut ui, Key::Escape, Modifiers::NONE);
    assert!(ui.app().overlays.help.is_none());
    assert!(ui.app().overlays.chooser.is_some(), "Escape closed only help");
    assert_eq!(focused(&ui), Some(before), "the focus came back");
}

/// In a short window the box shrinks, its buttons stay in view, and the
/// body scrolls: Tab to a part out of view scrolls it into view.
#[test]
fn in_a_short_window_the_body_scrolls_to_a_focused_part() {
    let mut ui = chooser();
    pick(&mut ui, "changes", 0);
    ui.resize(1000.0, 300.0);
    let _ = ui.redraw();
    let window = ui.runtime().bounds(&licence_id()).expect("the panel");
    let cancel = ui.runtime().bounds(&button("cancel")).expect("Cancel");
    assert!(
        cancel.y + cancel.height <= window.y + window.height,
        "Cancel is in the window: {cancel:?} in {window:?}"
    );
    let body = ui.runtime().bounds(&body_id()).expect("the body");
    let second = question_id("commercial");
    let select = ui.runtime().bounds(&second).expect("the second question");
    assert!(
        select.y + select.height > body.y + body.height,
        "the second question starts out of view: {select:?} in {body:?}"
    );
    tap(&mut ui, Key::Tab, Modifiers::NONE);
    assert_eq!(focused(&ui), Some(second), "Tab reached the second question");
    let (offset, _) = ui.runtime().scroll_offset(&body_id()).expect("the body scrolls");
    assert!(offset > 0.0, "Tab scrolled the body");
}

/// The chooser opened for the default licence says so in its title and
/// its clearing button.
#[test]
fn the_default_chooser_says_what_it_is_for() {
    let mut ui = Ui::open("subtractive.ron");
    ui.app_mut().overlays.chooser = Some(crate::licence_chooser::Chooser::open(Target::Default, None));
    let tree = ui.a11y_tree();
    assert_eq!(
        tree.node_by_id(&licence_id()).name(),
        Some("Default licence for new patches")
    );
    assert_eq!(tree.node_by_id(&button("clear")).name(), Some("No default"));
}
