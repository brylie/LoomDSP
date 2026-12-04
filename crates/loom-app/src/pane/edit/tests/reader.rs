//! What a screen reader meets on a panel that is arranged, and what it can
//! do there with its actions alone.

use super::*;
use crate::pane::edit::{items_id, size_id};
use crate::ui_test::announced::Listener;

/// The number of the pane's tile.
fn tile(ui: &Ui) -> u32 {
    ui.app().session.pane.tile().expect("the panel").id
}

/// Takes the item `label` of the menu that is open, by a screen reader.
fn choose(ui: &mut Ui, label: &str) {
    let items = ui.app().menu_model().expect("a menu").items;
    let item = items.into_iter().find(|item| item.label == label);
    let id = item.unwrap_or_else(|| panic!("no {label}")).id;
    ui.a11y_action(&id, Action::Click);
    let _ = ui.redraw();
}

/// Opens the menu of the item `said`, by a screen reader.
fn menu_of(ui: &mut Ui, said: &str) {
    let id = id_of(ui, said);
    ui.a11y_action(&id, Action::ShowContextMenu);
}

/// The items are the options of a list box that selects many, each with its
/// place, its state, and the frame it is in. The grip is a button that opens
/// a menu. No control of the panel has a node.
#[test]
fn the_items_are_a_list_box() {
    let mut ui = arranged();
    pick(&mut ui, "Gate, button");
    let tile = tile(&ui);
    let tree = ui.a11y_tree();
    let list = tree.node_by_id(&items_id(tile));
    assert_eq!((list.role(), list.name()), (Role::ListBox, Some("Panel items")));
    let keys = "Arrow keys move an item. Space selects it. Alt-arrow resizes.";
    assert_eq!(list.description(), Some(keys));
    assert_eq!(list.size_of_set(), Some(6));
    let options: Vec<_> = list
        .children()
        .into_iter()
        .map(|option| {
            assert_eq!(option.role(), Role::ListBoxOption);
            assert!(option.offers(Action::Click) && option.offers(Action::ShowContextMenu));
            for value in [Action::Increment, Action::Decrement, Action::SetValue] {
                assert!(!option.offers(value), "{value:?}");
            }
            (
                option.name().expect("a name"),
                option.position_in_set(),
                option.is_selected(),
                option.description(),
            )
        })
        .collect();
    let filter = Some("in Filter");
    assert_eq!(
        options,
        [
            ("Filter, frame", Some(0), false, None),
            ("Cutoff, knob", Some(1), false, filter),
            ("Resonance, knob", Some(2), false, filter),
            ("Gate, button", Some(3), true, None),
            ("Wave, scope", Some(4), false, None),
            ("Voice one, label", Some(5), false, None),
        ]
    );
    // The size an option reports is its list's.
    let reader = crate::ui_test::announced::Listener::starts(&mut ui);
    for (name, ..) in &options {
        assert_eq!(reader.size_of_set(name), Some(6), "{name}");
    }
    let grip = tree.node_by_id(&size_id(tile));
    assert_eq!((grip.role(), grip.name()), (Role::Button, Some("Panel size")));
    assert_eq!(grip.description(), Some("30 by 12. Alt-arrow resizes."));
    assert!(grip.opens_menu());
    let under = tree.parts_under(&View::Pane.id());
    for id in &under {
        let role = tree.node_by_id(id).role();
        assert!(
            !matches!(role, Role::Slider | Role::Switch | Role::SpinButton | Role::ComboBox),
            "{id}: {role:?}"
        );
    }
    turn_off(&mut ui);
    let tree = ui.a11y_tree();
    assert!(!tree.has_part_under(&items_id(tile)), "gone in Play");
}

/// Turns Edit off by its button.
fn turn_off(ui: &mut Ui) {
    click_on(ui, &edit_id());
    assert!(!ui.app().panel_edited());
}

/// A screen reader's actions alone select two items, group them, align them,
/// and make the panel larger. Each is said once.
#[test]
fn actions_alone_arrange_the_panel() {
    let mut ui = arranged();
    let mut listener = Listener::starts(&mut ui);
    let _ = listener.hears(&mut ui);
    let id = id_of(&ui, "Gate, button");
    ui.a11y_action(&id, Action::Click);
    assert_eq!(selected(&ui), ["Gate, button"]);
    assert_eq!(focused(&mut ui), "Gate, button");
    let _ = listener.hears(&mut ui);
    menu_of(&mut ui, "Wave, scope");
    choose(&mut ui, "Add to selection");
    assert_eq!(selected(&ui), ["Gate, button", "Wave, scope"]);
    assert_eq!(listener.hears(&mut ui), ["2 items selected"]);
    let before = steps(&ui);
    ui.a11y_action(&crate::pane::edit::arrange_id(), Action::Click);
    choose(&mut ui, "Move down");
    assert_eq!(steps(&ui), before + 1);
    assert_eq!(listener.hears(&mut ui), ["2 items, column 13, row 2"]);
    ui.a11y_action(&crate::pane::edit::arrange_id(), Action::Click);
    choose(&mut ui, "Align bottom");
    let bottom = |ui: &Ui, name: &str| area(ui, name).1 + area(ui, name).3;
    assert_eq!(bottom(&ui, "Gate, button"), bottom(&ui, "Wave, scope"));
    menu_of(&mut ui, "Gate, button");
    choose(&mut ui, "Group");
    assert!(said(&ui).contains(&"Group, frame".to_string()));
    assert_eq!(focused(&mut ui), "Group, frame");
    let _ = listener.hears(&mut ui);
    let size = ui.app().session.pane.edit.size;
    let grip = size_id(tile(&ui));
    ui.a11y_action(&grip, Action::Click);
    choose(&mut ui, "Wider");
    assert_eq!(ui.app().session.pane.edit.size, (size.0 + 1, size.1));
    let said = format!("Panel size {} by {}", size.0 + 1, size.1);
    assert_eq!(listener.hears(&mut ui), [said]);
    menu_of(&mut ui, "Wave, scope");
    choose(&mut ui, "Unexpose");
    assert_eq!(listener.hears(&mut ui), ["Removed from the panel: 1 control."]);
}

/// What Edit says as it is turned on and off, and after a move, is spoken
/// once, also where the same words come again.
#[test]
fn each_message_is_spoken_once() {
    let mut ui = arranged();
    let mut listener = Listener::starts(&mut ui);
    let _ = listener.hears(&mut ui);
    turn_off(&mut ui);
    assert_eq!(listener.hears(&mut ui), [OFF]);
    turn_on(&mut ui);
    assert_eq!(listener.hears(&mut ui), [ON]);
    tab_to(&mut ui, "Gate, button");
    let _ = listener.hears(&mut ui);
    tap(&mut ui, Key::Right, Modifiers::NONE);
    assert_eq!(listener.hears(&mut ui), ["Gate, column 14, row 1, 4 of 6"]);
    for _ in 0..2 {
        tap(&mut ui, Key::Up, Modifiers::NONE);
        let heard = listener.hears(&mut ui);
        assert_eq!(heard.len(), 1, "{heard:?}");
        assert!(heard[0].contains("No room above"), "{heard:?}");
    }
}

/// A screen reader's Focus moves the focus and selects nothing.
#[test]
fn focus_selects_nothing() {
    let mut ui = arranged();
    for name in ["Voice one, label", "Filter, frame"] {
        let id = id_of(&ui, name);
        ui.a11y_action(&id, Action::Focus);
        assert_eq!(focused(&mut ui), name);
        assert!(selected(&ui).is_empty());
    }
    let grip = size_id(tile(&ui));
    ui.a11y_action(&grip, Action::Focus);
    assert_eq!(focused(&mut ui), "Panel size");
}

/// The tree's place of an item and of the grip, in Edit, is where the pane
/// draws them, and the control channel's `locate` finds the same place.
#[test]
fn locate_finds_the_items_and_the_grip() {
    let mut ui = arranged();
    let places = ui.places();
    let id = id_of(&ui, "Gate, button");
    let bounds = ui.app().a11y_bounds(&id, &places).expect("the item's place");
    assert!(bounds.contains(place(&mut ui, "Gate, button").center()), "{bounds:?}");
    let found = crate::control::Found {
        places: places.clone(),
        ..Default::default()
    };
    let located = crate::control::locate(ui.app(), &id.to_string(), &found);
    assert_eq!(located, Ok(bounds), "the control channel finds it by its ID");
    let grip = size_id(tile(&ui));
    assert!(ui.app().a11y_bounds(&grip, &places).is_some(), "the grip's place");
}
