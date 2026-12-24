//! The Arrange menu and the menus of items.

use super::*;
use crate::pane::{
    edit::{arrange_id, menu::arrange_list_id},
    menu::menu_id,
};

/// What an open menu shows of its items: the name, whether it is on, and its
/// second line.
fn shown(ui: &mut Ui) -> Vec<(String, bool, Option<String>)> {
    let tree = ui.a11y_tree();
    let menu = tree.node_by_id(&menu_id());
    let groups = menu.children().into_iter().flat_map(|node| {
        let inside = node.children();
        std::iter::once(node).chain(inside)
    });
    groups
        .filter(|node| matches!(node.role(), Role::MenuItem | Role::MenuItemRadio))
        .map(|node| {
            let name = node.name().expect("a name").to_string();
            (name, !node.is_disabled(), node.description().map(str::to_string))
        })
        .collect()
}

/// The names of an open menu's items.
pub(super) fn names(ui: &mut Ui) -> Vec<String> {
    shown(ui).into_iter().map(|(name, ..)| name).collect()
}

/// Opens the Arrange menu by its button.
fn arrange(ui: &mut Ui) {
    click_on(ui, &arrange_id());
    assert!(ui.app().overlays.pane_menu().is_some());
}

/// Opens the menu of the item `said` by a right-click.
pub(super) fn menu_of(ui: &mut Ui, said: &str) {
    let at = hold(ui, said);
    ui.move_to(at);
    let button = kudelma_ui_core::PointerButton::Right;
    for event in [
        kudelma_ui_core::PointerEvent::Pressed(button),
        kudelma_ui_core::PointerEvent::Released(button),
    ] {
        ui.step(&[crate::ui_test::Input::pointer(event)]);
    }
    let _ = ui.redraw();
}

/// Every item of Arrange that does not apply is off, still a stop, and says
/// why; with a selection that it applies to, it is on.
#[test]
fn arrange_says_why_an_item_is_off() {
    let mut ui = derived();
    arrange(&mut ui);
    let items = shown(&mut ui);
    let of = |items: &[(String, bool, Option<String>)], name: &str| {
        let item = items.iter().find(|(item, ..)| item == name);
        let (_, on, why) = item.unwrap_or_else(|| panic!("no {name}")).clone();
        (on, why.unwrap_or_default())
    };
    for (name, why) in [
        ("Align left", "Select two or more items"),
        ("Align middle", "Select two or more items"),
        ("Distribute horizontally", "Select three or more items"),
        ("Move up", "Select an item"),
        ("Group", "Select a control"),
        ("Ungroup", "Select a frame"),
        ("Reset to automatic layout", "The panel is already automatic."),
        ("Clear selection", "Nothing selected"),
    ] {
        assert_eq!(of(&items, name), (false, why.to_string()), "{name}");
    }
    for (name, says) in [
        ("Wider", "Makes the panel wider"),
        ("Narrower", "Makes the panel narrower"),
        ("Taller", "Makes the panel taller"),
        ("Shorter", "Makes the panel shorter"),
        ("Select all", ""),
    ] {
        assert_eq!(of(&items, name), (true, says.to_string()), "{name}");
    }
    tap(&mut ui, Key::Escape, Modifiers::NONE);
    let count = items.len();
    ui.a11y_action(&arrange_id(), Action::Focus);
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    let mut visited = std::collections::BTreeSet::new();
    for _ in 0..count {
        visited.insert(focused(&mut ui));
        tap(&mut ui, Key::Down, Modifiers::NONE);
    }
    assert_eq!(visited.len(), count, "each is a stop");
    // Enter on one that is off does nothing.
    let before = steps(&ui);
    tap(&mut ui, Key::Home, Modifiers::NONE);
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    assert_eq!(steps(&ui), before);
    tap(&mut ui, Key::Escape, Modifiers::NONE);
    let mut ui = arranged();
    pick(&mut ui, "Filter, frame");
    arrange(&mut ui);
    let items = shown(&mut ui);
    assert_eq!(of(&items, "Group"), (false, "A frame cannot hold a frame".to_string()));
    assert_eq!(of(&items, "Ungroup"), (true, String::new()));
    assert!(of(&items, "Wider").0);
    let (on, says) = of(&items, "Reset to automatic layout");
    assert!(on);
    assert_eq!(
        says,
        "Removes frames, labels, captions, chosen widgets, and controller slots"
    );
}

/// The words that the open menu shows.
fn words(ui: &mut Ui) -> Vec<String> {
    let shown = ui.shown_texts(kudelma_ui::Layer::Overlays);
    shown.into_iter().map(|(text, _)| text).collect()
}

/// Each row is one line. Why a row is off is shown once, at the menu's foot,
/// for the row that the keys or the pointer are on, and nothing moves as it
/// comes and goes.
#[test]
fn the_reason_shows_at_the_foot() {
    let mut ui = derived();
    ui.a11y_action(&arrange_id(), Action::Focus);
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    let row = |ui: &mut Ui, key: &str| ui.box_of(&arrange_list_id().with(key));
    let two = "Select two or more items".to_string();
    let count = |ui: &mut Ui, what: &String| words(ui).iter().filter(|text| *text == what).count();
    assert_eq!(count(&mut ui, &two), 1, "for the first row alone");
    let heights: Vec<f32> = ["align-left", "move-up", "wider", "group"]
        .map(|key| row(&mut ui, key).height)
        .to_vec();
    assert!(heights.windows(2).all(|two| two[0] == two[1]), "{heights:?}");
    let foot = ui.text(&two).expect("the note");
    tap(&mut ui, Key::End, Modifiers::NONE);
    assert_eq!(count(&mut ui, &two), 0);
    // End may scroll the list to its last row; from there, nothing moves.
    let before = row(&mut ui, "group");
    let nothing = ui.text("Nothing selected").expect("the note");
    assert_eq!((nothing.x, nothing.y), (foot.x, foot.y), "in one place");
    // The pointer highlights a row too.
    let at = row(&mut ui, "group").center();
    ui.move_to(at);
    let _ = ui.redraw();
    assert_eq!(count(&mut ui, &"Select a control".to_string()), 1);
    assert_eq!(focused(&mut ui), "Group");
    assert_eq!(row(&mut ui, "group"), before, "and nothing moves");
    // A row with no note leaves the place empty.
    let at = row(&mut ui, "select-all").center();
    ui.move_to(at);
    let _ = ui.redraw();
    assert_eq!(count(&mut ui, &"Select a control".to_string()), 0);
    assert_eq!(row(&mut ui, "group"), before);
}

/// The menu opens below its button and over none of the header. One that is
/// too tall for the window scrolls: the last row comes into view with the
/// keys, also in a short window and at 200%. Escape gives the focus back.
#[test]
fn arrange_scrolls_below_its_button() {
    for (size, scale) in [((1800.0, 900.0), 1.0), ((1800.0, 480.0), 1.0), ((1800.0, 900.0), 2.0)] {
        let mut ui = arranged();
        ui.resize(size.0 / scale, size.1 / scale);
        let _ = ui.redraw();
        ui.a11y_action(&arrange_id(), Action::Focus);
        tap(&mut ui, Key::Enter, Modifiers::NONE);
        let button = ui.box_of(&arrange_id());
        let menu = ui.box_of(&menu_id());
        assert_eq!(menu.y, button.y + button.height, "{size:?} {scale}");
        let line = ui.box_of(&crate::stats_bar::stats_id());
        assert!(menu.y + menu.height <= line.y - 8.0, "{menu:?} over {line:?}");
        tap(&mut ui, Key::End, Modifiers::NONE);
        let _ = ui.redraw();
        assert_eq!(focused(&mut ui), "Clear selection");
        let last = ui.box_of(&arrange_list_id().with("clear"));
        let list = ui.box_of(&arrange_list_id());
        assert!(
            last.y >= list.y && last.y + last.height <= list.y + list.height,
            "{last:?} in {list:?}"
        );
        tap(&mut ui, Key::Escape, Modifiers::NONE);
        assert_eq!(focused(&mut ui), "Arrange", "{size:?} {scale}");
    }
}

/// The pointer on a row of Arrange highlights it, so the note at the foot is
/// about it. The foot has room for the longest of them: no row moves, also
/// where the menu scrolls.
#[test]
fn the_note_is_about_the_row_under_the_pointer() {
    const LONGEST: &str = "Removes frames, labels, captions, chosen widgets, and controller slots";
    for height in [900.0, 600.0] {
        let mut ui = arranged();
        ui.resize(1800.0, height);
        let _ = ui.redraw();
        arrange(&mut ui);
        assert_eq!(ui.app().overlays.menu_highlight(), None);
        assert_eq!(ui.text(LONGEST), None);
        let boxes = |ui: &mut Ui| (ui.box_of(&menu_id()), ui.box_of(&arrange_list_id()));
        let before = boxes(&mut ui);
        let items = ui.app().menu_model().expect("a menu").items;
        let mut told = Vec::new();
        for (at, item) in items.iter().enumerate() {
            let row = ui.box_of(&item.id);
            if !before.1.contains(row.center()) {
                continue;
            }
            ui.move_to(row.center());
            let _ = ui.redraw();
            assert_eq!(ui.app().overlays.menu_highlight(), Some(at), "{}", item.label);
            assert_eq!(boxes(&mut ui), before, "{}", item.label);
            assert_eq!(ui.box_of(&item.id), row, "{}", item.label);
            if let Some(note) = &item.description {
                assert!(ui.text(note).is_some(), "{note}");
                told.push(note.as_str());
            }
        }
        assert_eq!(told.contains(&LONGEST), height > 800.0, "{told:?}");
        // The keys go to the rows that are out of view.
        tap(&mut ui, Key::End, Modifiers::NONE);
        for _ in 0..3 {
            tap(&mut ui, Key::Up, Modifiers::NONE);
            assert_eq!(boxes(&mut ui), before);
        }
    }
}

/// The room of the note holds three lines, and every reason fits in it in
/// the Arrange menu, also one that says a name of 40 letters.
///
/// It measures each reason in the bundled Inter, as the window sets it
/// (ADR-0098), and in the gallery's fixed measure, which is wider for most
/// text.
#[test]
fn every_reason_fits_the_room_of_the_note() {
    use kudelma_patch::panel::arrange::Refusal;
    let name = || "Second filter envelope attack amount, up".to_string();
    assert_eq!(name().len(), 40);
    let reasons = [
        Refusal::NoRoomThere,
        Refusal::InTheWay(name()),
        Refusal::CannotResize(name()),
        Refusal::OneSize(name()),
        Refusal::Smallest,
        Refusal::OverlapInRows,
        Refusal::OverlapInColumns,
        Refusal::NotEnoughRoom,
        Refusal::SelectOne,
        Refusal::FrameInFrame,
    ];
    let mut inter = kudelma_ui::paint::Typesetter::new();
    let mut fixed = kudelma_ui::paint::testing::Recorder::default();
    let measures: [(&str, &mut dyn kudelma_ui::paint::TextMeasure); 2] = [("Inter", &mut inter), ("fixed", &mut fixed)];
    let mut ui = arranged();
    arrange(&mut ui);
    let list = ui.box_of(&arrange_list_id());
    let padding = crate::style::MENU_ROW_PADDING;
    let room = list.width - 2.0 * crate::style::scroll().ring - padding.left - padding.right;
    for (measure, text) in measures {
        for reason in &reasons {
            let size = text.measure(&reason.to_string(), crate::style::BODY_TEXT, Some(room));
            let needs = size.height + padding.top + padding.bottom;
            let given = crate::style::PANELS.menu_note;
            assert!(
                needs <= given,
                "{reason}: needs {needs} px in {measure}, the note gives {given}, at a line width of {room} px"
            );
        }
    }
}

/// While an item's menu is open, by the pointer or by the keys, the item has
/// a mark of its own, which is not that of a selected item. The selection
/// stays as it is, and the mark goes with the menu.
#[test]
fn an_items_menu_marks_its_item() {
    let mut ui = arranged();
    pick(&mut ui, "Voice one, label");
    let marked = |ui: &Ui| -> Vec<(String, bool, bool)> {
        let shown = items(ui);
        let marks = ui.app().session.pane.edit.marks().expect("the marks").clone();
        let marks = marks.items.into_iter().filter(|item| item.selected || item.menu);
        let name = |id: &UiId| {
            let item = shown.iter().find(|item| item.id == *id);
            item.expect("an item").said.clone()
        };
        marks.map(|item| (name(&item.id), item.selected, item.menu)).collect()
    };
    let label = ("Voice one, label".to_string(), true, false);
    let scope = ("Wave, scope".to_string(), false, true);
    assert_eq!(marked(&ui), std::slice::from_ref(&label));
    menu_of(&mut ui, "Wave, scope");
    assert_eq!(marked(&ui), [scope.clone(), label.clone()]);
    assert_eq!(selected(&ui), ["Voice one, label"]);
    tap(&mut ui, Key::Escape, Modifiers::NONE);
    assert_eq!(marked(&ui), std::slice::from_ref(&label));
    assert_eq!(focused(&mut ui), "Wave, scope");
    tap(&mut ui, Key::F10, Modifiers::SHIFT);
    assert!(ui.app().overlays.pane_menu().is_some());
    assert_eq!(marked(&ui), [scope, label]);
    // The menu of a selected item leaves it selected.
    tap(&mut ui, Key::Escape, Modifiers::NONE);
    pick(&mut ui, "Wave, scope");
    menu_of(&mut ui, "Wave, scope");
    assert_eq!(marked(&ui), [("Wave, scope".to_string(), true, true)]);
}

/// Lines part the kinds of rows from each other.
#[test]
fn lines_part_the_rows_of_arrange() {
    let mut ui = arranged();
    arrange(&mut ui);
    let items = ui.app().menu_model().expect("a menu").items;
    let parted: Vec<_> = (items.iter().filter(|item| item.parted))
        .map(|item| item.label.as_str())
        .collect();
    assert_eq!(
        parted,
        [
            "Distribute horizontally",
            "Move left",
            "Group",
            "Reset to automatic layout",
            "Select all"
        ]
    );
}

/// Each item of the menus shows its key, where it has one.
#[test]
fn items_show_their_keys() {
    let mut ui = arranged();
    pick(&mut ui, "Gate, button");
    arrange(&mut ui);
    let all = if cfg!(target_os = "macos") { "Cmd+A" } else { "Ctrl+A" };
    let wider = if cfg!(target_os = "macos") {
        "Option+Right"
    } else {
        "Alt+Right"
    };
    let items = ui.app().menu_model().expect("a menu").items;
    let key = |label: &str| {
        let item = items.iter().find(|item| item.label == label);
        item.unwrap_or_else(|| panic!("no {label}")).key.clone()
    };
    assert_eq!(key("Move left").as_deref(), Some("Left"));
    assert_eq!(key("Wider").as_deref(), Some(wider));
    assert_eq!(key("Select all").as_deref(), Some(all));
    assert_eq!(key("Clear selection").as_deref(), Some("Escape"));
    assert_eq!(key("Group"), None);
    let shown = ui.shown_texts(kudelma_ui::Layer::Overlays);
    assert!(shown.iter().any(|(text, _)| text == wider), "{shown:?}");
}

/// The commands of Arrange are one step each, and say what they did.
#[test]
fn the_commands_of_arrange() {
    let mut ui = arranged();
    pick(&mut ui, "Gate, button");
    add(&mut ui, "Voice one, label");
    let before = steps(&ui);
    arrange(&mut ui);
    ui.click_text("Align top");
    let _ = ui.redraw();
    assert_eq!(status(&ui), "2 items, column 13, row 1");
    assert_eq!((steps(&ui), step_name(&ui)), (before + 1, "align".to_string()));
    assert_eq!(area(&ui, "Voice one, label").1, 0);
    arrange(&mut ui);
    ui.click_text("Move down");
    let _ = ui.redraw();
    assert_eq!(area(&ui, "Gate, button").1, 1);
    assert_eq!(step_name(&ui), "move 2 items");
    arrange(&mut ui);
    ui.click_text("Select all");
    let _ = ui.redraw();
    assert_eq!(status(&ui), "6 items selected");
    arrange(&mut ui);
    // The last row, which the list may need to scroll to: End, then Enter.
    tap(&mut ui, Key::End, Modifiers::NONE);
    assert_eq!(focused(&mut ui), "Clear selection");
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    let _ = ui.redraw();
    assert_eq!(status(&ui), "Nothing selected");
    let now = steps(&ui);
    arrange(&mut ui);
    ui.click_text("Reset to automatic layout");
    let _ = ui.redraw();
    assert_eq!(status(&ui), "Panel is automatic again.");
    assert_eq!(
        (steps(&ui), step_name(&ui)),
        (now + 1, "reset panel layout".to_string())
    );
    assert_eq!(said(&ui).len(), 4, "the frame and the label are gone");
    ui.send(Message::Undo);
    let _ = ui.redraw();
    assert_eq!(said(&ui).len(), 6, "in one step");
}

/// Distribute needs three items, and one command is one step.
#[test]
fn distribute_is_one_step() {
    let mut ui = arranged();
    for name in ["Gate, button", "Wave, scope", "Voice one, label"] {
        add(&mut ui, name);
    }
    let before = steps(&ui);
    arrange(&mut ui);
    ui.click_text("Distribute vertically");
    let _ = ui.redraw();
    assert!(steps(&ui) <= before + 1);
    assert!(!status(&ui).is_empty());
}

/// The menu of an item by a right-click, by its keys, and by a screen
/// reader's ShowContextMenu leaves the selection as it is, and has what the
/// item can do.
#[test]
fn the_menu_of_each_kind_of_item() {
    let mut ui = arranged();
    pick(&mut ui, "Cutoff, knob");
    for (name, has) in [
        (
            "Gate, button",
            vec!["Caption…", "Controller slot…", "Unexpose", "Add to selection"],
        ),
        ("Voice one, label", vec!["Edit text…", "Delete", "Add to selection"]),
        ("Filter, frame", vec!["Rename…", "Ungroup", "Add to selection"]),
    ] {
        menu_of(&mut ui, name);
        let got = names(&mut ui);
        assert_eq!(got, has, "{name}");
        assert_eq!(selected(&ui), ["Cutoff, knob"], "{name}: the selection stays");
        tap(&mut ui, Key::Escape, Modifiers::NONE);
        let id = id_of(&ui, name);
        ui.a11y_action(&id, Action::ShowContextMenu);
        assert_eq!(names(&mut ui), got, "{name}: by a screen reader");
        tap(&mut ui, Key::Escape, Modifiers::NONE);
        ui.a11y_action(&id, Action::Focus);
        tap(&mut ui, Key::F10, Modifiers::SHIFT);
        assert_eq!(names(&mut ui), got, "{name}: by its keys");
        assert_eq!(focused(&mut ui), got[0]);
        tap(&mut ui, Key::Escape, Modifiers::NONE);
        assert_eq!(focused(&mut ui), name);
    }
}

/// A command of an item's menu selects the item alone first, unless it is in
/// a selection of several. Add to selection adds it.
#[test]
fn an_items_menu_acts_on_its_item() {
    let mut ui = arranged();
    pick(&mut ui, "Cutoff, knob");
    menu_of(&mut ui, "Gate, button");
    ui.click_text("Add to selection");
    let _ = ui.redraw();
    assert_eq!(selected(&ui), ["Cutoff, knob", "Gate, button"]);
    assert_eq!(status(&ui), "2 items selected");
    // In a selection of several, the menu is for all of them.
    menu_of(&mut ui, "Gate, button");
    assert_eq!(names(&mut ui), ["Group", "Delete", "Remove from selection"]);
    ui.click_text("Delete");
    let _ = ui.redraw();
    assert_eq!(status(&ui), "Removed from the panel: 2 controls.");
    ui.send(Message::Undo);
    let _ = ui.redraw();
    pick(&mut ui, "Cutoff, knob");
    add(&mut ui, "Filter, frame");
    menu_of(&mut ui, "Filter, frame");
    let group = shown(&mut ui).into_iter().find(|(name, ..)| name == "Group");
    assert_eq!(
        group,
        Some((
            "Group".to_string(),
            false,
            Some("A frame cannot hold a frame".to_string())
        ))
    );
    ui.click_text("Remove from selection");
    let _ = ui.redraw();
    assert_eq!(selected(&ui), ["Cutoff, knob"]);
    // One that is not selected, alone.
    menu_of(&mut ui, "Gate, button");
    ui.click_text("Unexpose");
    let _ = ui.redraw();
    assert_eq!(status(&ui), "Removed from the panel: 1 control.");
    assert!(said(&ui).contains(&"Cutoff, knob".to_string()));
    assert!(!said(&ui).contains(&"Gate, button".to_string()));
}

/// Edit text… and Rename…, by the pointer and by the keys, go to the field of
/// an item that was not selected.
#[test]
fn the_menu_goes_to_the_text() {
    for by_key in [false, true] {
        for (said, command, after) in [
            ("Voice one, label", "Edit text…", "Lead, label"),
            ("Filter, frame", "Rename…", "Lead, frame"),
        ] {
            let mut ui = arranged();
            pick(&mut ui, "Cutoff, knob");
            if by_key {
                tab_to(&mut ui, said);
                let id = id_of(&ui, said);
                ui.a11y_action(&id, Action::ShowContextMenu);
                tap(&mut ui, Key::Enter, Modifiers::NONE);
            } else {
                menu_of(&mut ui, said);
                ui.click_text(command);
            }
            let _ = ui.redraw();
            let field = ui.focused_field().expect("its field");
            assert!(field.is_under(&crate::inspector::panel::inspector_id()), "{command}");
            assert_eq!(selected(&ui), [said]);
            ui.typewrite("Lead");
            tap(&mut ui, Key::Enter, Modifiers::NONE);
            assert_eq!(focused(&mut ui), after, "{command}");
        }
    }
}

/// Show as is a group of radio items with the chosen one marked. Another
/// kind is one step, says so, and the widget keeps its corner.
#[test]
fn show_as_is_a_group_of_radios() {
    let mut ui = arranged();
    menu_of(&mut ui, "Cutoff, knob");
    let tree = ui.a11y_tree();
    let group = tree.node_by_id(&menu_id().with("show-as"));
    assert_eq!((group.role(), group.name()), (Role::Group, Some("Show as")));
    let radios: Vec<_> = group
        .children()
        .into_iter()
        .filter(|node| node.role() == Role::MenuItemRadio)
        .map(|node| (node.name().expect("a name").to_string(), node.toggled()))
        .collect();
    let (on, off) = (Some(Toggled::True), Some(Toggled::False));
    assert_eq!(
        radios,
        [
            ("Knob".to_string(), on),
            ("Fader".to_string(), off),
            ("Horizontal fader".to_string(), off),
            ("Number".to_string(), off),
        ]
    );
    let before = steps(&ui);
    ui.click_text("Number");
    let _ = ui.redraw();
    assert_eq!(status(&ui), "Cutoff is now a number.");
    assert_eq!(
        (steps(&ui), step_name(&ui)),
        (before + 1, "show Cutoff as number".to_string())
    );
    let now = area(&ui, "Cutoff, number");
    assert_eq!((now.0, now.1), (0, 2), "Resonance leaves no room at its corner");
    menu_of(&mut ui, "Resonance, knob");
    ui.click_text("Fader");
    let _ = ui.redraw();
    assert_eq!(status(&ui), "Resonance is now a fader.");
    let now = area(&ui, "Resonance, fader");
    assert_eq!((now.0, now.1), (5, 2), "at its corner");
    // A momentary button can be nothing else: it has no group.
    menu_of(&mut ui, "Gate, button");
    let of_a_button = ["Caption…", "Controller slot…", "Unexpose", "Add to selection"];
    assert_eq!(names(&mut ui), of_a_button);
}

/// A menu whose item goes closes, and so does one whose panel does.
#[test]
fn a_menu_closes_with_its_item() {
    let mut ui = arranged();
    menu_of(&mut ui, "Gate, button");
    ui.app_mut().unexpose(kudelma_patch::FRONT_PANEL.0, 2);
    let _ = ui.redraw();
    assert!(ui.app().overlays.pane_menu().is_none());
    arrange(&mut ui);
    ui.send(Message::PanelEdit(super::super::Message::Toggle));
    let _ = ui.redraw();
    assert!(ui.app().overlays.pane_menu().is_none());
}

/// Show as is fenced below by a line, so the item after it does not read
/// as one more way to show the control (visual-system.md, Menus).
#[test]
fn a_line_follows_show_as() {
    let mut ui = arranged();
    menu_of(&mut ui, "Cutoff, knob");
    let texts = ui.painted_texts(kudelma_ui::Layer::Overlays);
    let at = |said: &str| {
        texts
            .iter()
            .find(|(text, _)| text == said)
            .map(|(_, at)| *at)
            .unwrap_or_else(|| panic!("no {said} in {texts:?}"))
    };
    let (last, next) = (at("Number"), at("Caption…"));
    let lines = ui.painted_quads(kudelma_ui::Layer::Overlays);
    assert!(
        lines.iter().any(|quad| quad.fill == crate::style::MENU_SEPARATOR
            && quad.rect.y > last.y + last.height
            && quad.rect.y < next.y),
        "a line between Number and Caption…"
    );
}
