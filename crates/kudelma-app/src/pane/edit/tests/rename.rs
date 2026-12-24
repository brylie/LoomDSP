//! A new name for an exposed item, and what follows it: the selection, the
//! focus, an open menu, and a clip light.

use super::*;
use crate::pane::tests::go_inside;
use crate::surface::app_tests::{clip, lit};
use crate::surface::{WidgetIndex, widget_named};
use kudelma_core::ModuleId;
use kudelma_patch::{FRONT_PANEL, ModulePath, RenameRefusal};

/// Gives the item `from` of the panel shown the name `to`.
fn rename(ui: &mut Ui, from: &str, to: &str) {
    ui.app_mut().rename_widget(from, to).expect("a name it can have");
    let _ = ui.redraw();
}

/// Sends Undo, or Redo.
fn history(ui: &mut Ui, message: Message) {
    ui.send(message);
    let _ = ui.redraw();
}

/// A voice with two meters on one output, inside another sub-patch, which
/// exposes one of them again, as the front panel does.
const METERS: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Meters"),
    subpatches: {
        "voice": SubPatch(
            metadata: Metadata(name: "Voice"),
            modules: [PatchModule(id: 1, kind: "core.display.meter@1")],
            cables: [],
            exposed: [
                Exposed(name: "Level", module: 1, output: "out"),
                Exposed(name: "Again", module: 1, output: "out"),
            ],
        ),
        "band": SubPatch(
            metadata: Metadata(name: "Band"),
            modules: [PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("voice"))],
            cables: [],
            exposed: [
                Exposed(name: "Voice level", module: 1, output: "Level"),
                Exposed(name: "Voice again", module: 1, output: "Again"),
            ],
        ),
    },
    modules: [PatchModule(id: 2, kind: "core.struct.subpatch@1", subpatch: Some("band"), position: Some((0.0, 0.0)))],
    exposed: [Exposed(name: "Band level", module: 2, output: "Voice level")],
)"#;

/// A renamed widget is the same item: it stays selected and focused, under
/// its new name, and Undo and Redo take the selection and the focus along.
#[test]
fn a_rename_keeps_the_selection_and_the_focus() {
    let mut ui = arranged();
    tab_to(&mut ui, "Cutoff, knob");
    pick(&mut ui, "Cutoff, knob");
    let before = steps(&ui);
    rename(&mut ui, "Cutoff", "  Tone ");
    assert_eq!(status(&ui), "Cutoff is now called Tone.");
    assert_eq!(steps(&ui), before + 1);
    assert_eq!(step_name(&ui), "rename Cutoff");
    for (message, name) in [
        (None, "Tone"),
        (Some(Message::Undo), "Cutoff"),
        (Some(Message::Redo), "Tone"),
    ] {
        if let Some(message) = message {
            history(&mut ui, message);
        }
        let item = format!("{name}, knob");
        assert_eq!(selected(&ui), [item.as_str()]);
        assert_eq!(focused(&mut ui), item);
        assert!(id_of(&ui, &item).to_string().ends_with(name), "the id has the name");
        // Its option in the list box has the new name, at the same place.
        let id = id_of(&ui, &item);
        let tree = ui.a11y_tree();
        let option = tree.node_by_id(&id);
        assert_eq!(
            (option.role(), option.name()),
            (Role::ListBoxOption, Some(item.as_str()))
        );
        assert_eq!((option.position_in_set(), option.is_selected()), (Some(1), true));
    }
    assert_eq!(steps(&ui), before + 1);
}

/// Two renames in one step are both followed by Undo, the last one first, and
/// by Redo.
#[test]
fn undo_follows_two_renames_of_one_step() {
    let mut ui = arranged();
    tab_to(&mut ui, "Cutoff, knob");
    pick(&mut ui, "Cutoff, knob");
    let before = steps(&ui);
    ui.app_mut().session.edits.start_gesture();
    for (from, to) in [("Cutoff", "Tone"), ("Tone", "Colour"), ("Resonance", "Cutoff")] {
        rename(&mut ui, from, to);
    }
    ui.app_mut().end_gesture();
    let _ = ui.redraw();
    assert_eq!(steps(&ui), before + 1);
    for (message, item) in [
        (Message::Undo, "Cutoff, knob"),
        (Message::Redo, "Colour, knob"),
        (Message::Undo, "Cutoff, knob"),
    ] {
        history(&mut ui, message);
        assert_eq!(selected(&ui), [item]);
        assert_eq!(focused(&mut ui), item);
    }
}

/// In Play the keys stay on the control, also through Undo, where a control
/// before it goes by another name.
#[test]
fn a_rename_keeps_the_keys_in_play() {
    let mut ui = open(&with_panel(&patch(false), PANEL));
    into_panel(&mut ui);
    tap(&mut ui, Key::Tab, Modifiers::NONE);
    assert_eq!(focused(&mut ui), "Resonance");
    for (from, to) in [("Cutoff", "Zed"), ("Resonance", "Q")] {
        rename(&mut ui, from, to);
    }
    assert_eq!(focused(&mut ui), "Q");
    for name in ["Resonance", "Resonance"] {
        history(&mut ui, Message::Undo);
        assert_eq!(focused(&mut ui), name);
    }
    for name in ["Resonance", "Q"] {
        history(&mut ui, Message::Redo);
        assert_eq!(focused(&mut ui), name);
    }
}

/// Undo of a rename from another level shows its level, and takes nothing
/// with it that was selected where the player was.
#[test]
fn undo_from_another_level() {
    let mut ui = derived();
    rename(&mut ui, "Cutoff", "Attack");
    go_inside(&mut ui, 1);
    turn_on(&mut ui);
    pick(&mut ui, "Attack, number");
    history(&mut ui, Message::Undo);
    assert!(ui.app().session.level.is_root());
    assert!(selected_anywhere(&ui).is_empty());
    let hierarchy = &ui.app().session.hierarchy;
    let names = |tile| -> Vec<String> {
        let items = hierarchy.exposed_items(tile);
        items.map(|(_, item)| item.name.clone()).collect()
    };
    assert_eq!(names(FRONT_PANEL)[0], "Cutoff");
    let voice = hierarchy.surface_tile(&ModulePath::top(1)).expect("the voice");
    assert_eq!(names(voice)[0], "Attack", "another surface's keeps its name");
}

/// What is selected, with Edit on or off.
fn selected_anywhere(ui: &Ui) -> Vec<String> {
    let edit = &ui.app().session.pane.edit;
    edit.selected.iter().map(|part| format!("{part:?}")).collect()
}

/// An item's menu stays open on it.
#[test]
fn an_open_menu_stays_on_its_item() {
    let mut ui = arranged();
    rename(&mut ui, "Cutoff", "Tone");
    tab_to(&mut ui, "Tone, knob");
    tap(&mut ui, Key::F10, Modifiers::SHIFT);
    let menu = |ui: &Ui| ui.app().menu_model().map(|menu| menu.label);
    assert_eq!(menu(&ui), Some("Tone menu".to_string()));
    history(&mut ui, Message::Undo);
    assert_eq!(menu(&ui), Some("Cutoff menu".to_string()));
}

/// A lit clip light stays lit on the surface whose item is renamed, and on
/// each surface outside it, also where two meters show one output, and
/// through Undo and Redo.
#[test]
fn a_rename_keeps_a_clip_light() {
    let mut ui = Ui::with_app(app_of(METERS));
    ui.resize(1800.0, 900.0);
    toggle(&mut ui);
    let hierarchy = &ui.app().session.hierarchy;
    let path = ModulePath::top(2).child(1);
    let voice = hierarchy.surface_tile(&path).expect("the voice");
    let band = hierarchy.surface_tile(&ModulePath::top(2)).expect("the band");
    // Each meter on the screen once, so that its light can be lit.
    let widget = |ui: &Ui, tile: ModuleId, name: &str| {
        let WidgetIndex(widget) = widget_named(&ui.app().session.hierarchy, tile, name).expect("shown");
        (tile.0, widget)
    };
    let light = |ui: &mut Ui, tile: ModuleId, name: &str| {
        let shown = Message::Pane(CanvasEvent::VisibleDisplays(vec![tile.0]));
        ui.send(shown);
        let meter = widget(ui, tile, name);
        clip(ui.app_mut(), meter);
        assert!(lit(ui.app(), meter), "{name} is lit");
    };
    light(&mut ui, FRONT_PANEL, "Band level");
    go_inside(&mut ui, 2);
    light(&mut ui, band, "Voice level");
    ui.send(Message::OpenLevel(path));
    let _ = ui.redraw();
    light(&mut ui, voice, "Level");
    let holds = |ui: &Ui, name: &str| {
        let lit = |tile, name: &str| ui.app().session.clip_holds.get(widget(ui, tile, name)).lit;
        let others = [(voice, "Again"), (band, "Voice again")];
        assert!(!others.iter().any(|(tile, name)| lit(*tile, name)));
        [
            lit(voice, name),
            lit(band, "Voice level"),
            lit(FRONT_PANEL, "Band level"),
        ]
    };
    assert_eq!(holds(&ui, "Level"), [true; 3]);
    rename(&mut ui, "Level", "Loudness");
    assert_eq!(holds(&ui, "Loudness"), [true; 3]);
    for (message, name) in [(Message::Undo, "Level"), (Message::Redo, "Loudness")] {
        history(&mut ui, message);
        assert_eq!(holds(&ui, name), [true; 3]);
    }
}

/// A name that cannot be given makes no step and changes nothing, and
/// neither does the name an item has.
#[test]
fn a_refused_name_changes_nothing() {
    let mut ui = derived();
    let before = (steps(&ui), said(&ui));
    let taken = ui.app_mut().rename_widget("Cutoff", "Gate");
    assert_eq!(taken, Err(RenameRefusal::Taken("Gate".to_string())));
    assert_eq!(ui.app_mut().rename_widget("Cutoff", "Cutoff "), Ok(()));
    assert_eq!((steps(&ui), said(&ui)), before);
}
