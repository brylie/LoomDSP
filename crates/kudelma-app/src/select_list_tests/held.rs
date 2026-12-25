//! Choices held back (panels.md, Choices held back), on every list that
//! offers a parameter's choices: the tile's, by the pointer, the keys, and a
//! screen reader, and the inspector's. A list leaves rows out, so each test
//! checks the choice a row stores against the parameter's own full list.
//! Then modules held back (module-browser.md, Modules held back).

use super::{control, is_open, value, with_module};
use crate::a11y::tree::{list_id, tile_id};
use crate::inspector::ids;
use crate::ui_test::Ui;
use crate::{Message, inspector};
use accesskit::Action;
use kudelma_core::{ModuleDescriptor, ModuleId, param};
use kudelma_modules::acoustic;
use kudelma_ui_core::{Key, Modifiers, UiId};

/// The Drum's full list, in the order patches, modulation, and MIDI use.
const DRUMS: [&str; 7] = [
    "Timpani",
    "Tom",
    "Bass drum",
    "Snare drum",
    "Frame drum",
    "Hand drum",
    "Kick drum",
];

/// The places of [`DRUMS`] a list offers when the drum is at none of the
/// others.
const OFFERED: [usize; 4] = [1, 2, 3, 6];

/// The rows a list shows while the drum is at `now`.
fn rows(now: usize) -> Vec<usize> {
    (0..DRUMS.len())
        .filter(|place| OFFERED.contains(place) || *place == now)
        .collect()
}

/// The drum's place in its full list.
fn drum_at(ui: &Ui, module: u32) -> usize {
    value(ui, module, param!(acoustic::DRUM, "instrument")) as usize
}

/// Moves the drum to `place`, as MIDI or a surface control does: straight to
/// the value, through no list.
fn move_to(ui: &mut Ui, module: u32, place: usize) {
    ui.send(Message::Inspector(inspector::Message::ParamValue {
        module,
        index: param!(acoustic::DRUM, "instrument").index(),
        value: place as f32,
    }));
    let _ = ui.redraw();
    assert_eq!(drum_at(ui, module), place, "every place can be reached");
}

/// The names in the open list of `id`.
fn names(ui: &mut Ui, id: &UiId) -> Vec<String> {
    let tree = ui.a11y_tree();
    let list = tree.node_by_id(&list_id(id));
    let rows = list.children();
    assert_eq!(list.size_of_set(), Some(rows.len()));
    for (at, row) in rows.iter().enumerate() {
        assert_eq!(row.position_in_set(), Some(at));
    }
    rows.iter()
        .map(|row| row.name().expect("a row has a name").to_string())
        .collect()
}

/// The names of the choices at `places`.
fn named(places: &[usize]) -> Vec<&'static str> {
    places.iter().map(|&place| DRUMS[place]).collect()
}

/// The Instrument select in the drum's inspector.
fn inspector_select(module: u32) -> UiId {
    ids::part(&ids::row(module, ids::Kind::Param, "instrument"), "value")
}

/// From every place the drum can be at, the tile's list shows what is
/// offered and the current one, and each row stores the choice it names: by a
/// screen reader's click, and by the keys.
#[test]
fn every_row_of_a_tiles_list_stores_the_choice_it_names() {
    let (mut ui, drum) = with_module(&acoustic::DRUM);
    let id = control(drum, "instrument");
    for (now, name) in DRUMS.into_iter().enumerate() {
        let shown = rows(now);
        for (row, &place) in shown.iter().enumerate() {
            move_to(&mut ui, drum, now);
            ui.a11y_action(&id, Action::Expand);
            assert_eq!(names(&mut ui, &id), named(&shown), "at {}", name);
            ui.a11y_action(&list_id(&id).with(place as u64), Action::Click);
            assert_eq!(drum_at(&ui, drum), place, "a click, from {}", name);

            move_to(&mut ui, drum, now);
            ui.a11y_action(&id, Action::Expand);
            ui.tap(Key::Home, Modifiers::NONE);
            for _ in 0..row {
                ui.tap(Key::Down, Modifiers::NONE);
            }
            let tree = ui.a11y_tree();
            let active = tree.node_by_id(&id).active_descendant().cloned();
            assert_eq!(active, Some(list_id(&id).with(place as u64)), "from {}", name);
            ui.tap(Key::Enter, Modifiers::NONE);
            assert_eq!(drum_at(&ui, drum), place, "Enter, from {}", name);
        }
    }
}

/// A typed letter goes only to a row that shows.
#[test]
fn a_typed_letter_finds_no_choice_held_back() {
    let (mut ui, drum) = with_module(&acoustic::DRUM);
    let id = control(drum, "instrument");
    for (now, letter, place) in [
        (2, "t", 1),
        (2, "f", 2),
        (2, "h", 2),
        (0, "t", 1),
        (1, "k", 6),
        (4, "s", 3),
    ] {
        move_to(&mut ui, drum, now);
        ui.a11y_action(&id, Action::Expand);
        ui.typewrite(letter);
        ui.tap(Key::Enter, Modifiers::NONE);
        assert_eq!(drum_at(&ui, drum), place, "{letter} from {}", DRUMS[now]);
    }
}

/// A step of the closed list, by a key or a screen reader, passes over what
/// is held back, and stays put when nothing is left that way.
#[test]
fn a_closed_list_steps_over_the_choices_held_back() {
    let (mut ui, drum) = with_module(&acoustic::DRUM);
    let id = control(drum, "instrument");
    let next = |now: usize| OFFERED.into_iter().find(|&place| place > now).unwrap_or(now);
    let back = |now: usize| OFFERED.into_iter().rfind(|&place| place < now).unwrap_or(now);
    for (now, name) in DRUMS.into_iter().enumerate() {
        for (key, action, to) in [
            (Key::Down, Action::Increment, next(now)),
            (Key::Up, Action::Decrement, back(now)),
        ] {
            move_to(&mut ui, drum, now);
            ui.a11y_action(&id, Action::Focus);
            ui.tap(key, Modifiers::NONE);
            assert_eq!(drum_at(&ui, drum), to, "{key:?} from {}", name);
            let inspector = inspector_select(drum);
            for step in [&id, &inspector] {
                move_to(&mut ui, drum, now);
                if to != now {
                    ui.a11y_action(step, action);
                }
                assert_eq!(drum_at(&ui, drum), to, "{action:?} on {step} from {}", name);
            }
        }
    }
}

/// The inspector's list has the same rows, and each stores the choice it
/// names.
#[test]
fn every_row_of_the_inspectors_list_stores_the_choice_it_names() {
    let (mut ui, drum) = with_module(&acoustic::DRUM);
    let id = inspector_select(drum);
    for (now, name) in DRUMS.into_iter().enumerate() {
        let shown = rows(now);
        for (row, &place) in shown.iter().enumerate() {
            move_to(&mut ui, drum, now);
            assert_eq!(ui.a11y_tree().node_by_id(&id).value(), Some(name));
            ui.a11y_action(&id, Action::Focus);
            ui.tap(Key::Space, Modifiers::NONE);
            for shown in named(&shown) {
                assert!(ui.text(shown).is_some(), "{shown} at {name}");
            }
            ui.tap(Key::Home, Modifiers::NONE);
            for _ in 0..row {
                ui.tap(Key::Down, Modifiers::NONE);
            }
            ui.tap(Key::Enter, Modifiers::NONE);
            assert_eq!(drum_at(&ui, drum), place, "from {}", name);
        }
    }
}

/// While a tile's list is open its rows stay as they were, though MIDI moves
/// the value to a choice that would take a row away: a pick stores what its
/// row says. The inspector's list closes then, with no choice, as any of the
/// toolkit's does when its options change (ui-layer.md, section 5, rule 18).
#[test]
fn a_pick_is_right_though_the_value_moved_while_the_list_was_open() {
    let (mut ui, drum) = with_module(&acoustic::DRUM);
    let (tile, inspector) = (control(drum, "instrument"), inspector_select(drum));
    move_to(&mut ui, drum, 0);
    ui.a11y_action(&tile, Action::Expand);
    move_to(&mut ui, drum, 3);
    // From Timpani, the first row, down to Bass drum, the third.
    ui.tap(Key::Down, Modifiers::NONE);
    ui.tap(Key::Down, Modifiers::NONE);
    ui.tap(Key::Enter, Modifiers::NONE);
    assert_eq!(drum_at(&ui, drum), 2);

    move_to(&mut ui, drum, 0);
    ui.a11y_action(&inspector, Action::Expand);
    assert!(is_open(&mut ui, &inspector));
    move_to(&mut ui, drum, 3);
    assert!(!is_open(&mut ui, &inspector));
    assert_eq!(drum_at(&ui, drum), 3);
}

/// An old patch's choice held back has its row until it is left, and undo
/// brings the value and its row back.
#[test]
fn undo_brings_a_choice_held_back_and_its_row_back() {
    let (mut ui, drum) = with_module(&acoustic::DRUM);
    let id = control(drum, "instrument");
    move_to(&mut ui, drum, 0);
    ui.app_mut().commit();
    ui.a11y_action(&id, Action::Expand);
    assert_eq!(names(&mut ui, &id).len(), 5);
    ui.a11y_action(&list_id(&id).with(1_u64), Action::Click);
    ui.a11y_action(&id, Action::Expand);
    assert_eq!(names(&mut ui, &id), named(&OFFERED));
    ui.tap(Key::Escape, Modifiers::NONE);
    ui.send(Message::Undo);
    let _ = ui.redraw();
    assert_eq!(drum_at(&ui, drum), 0);
    assert_eq!(ui.a11y_tree().node_by_id(&id).value(), Some("Timpani"));
    ui.a11y_action(&id, Action::Expand);
    assert_eq!(names(&mut ui, &id).len(), 5);
}

/// A new module and a reset control land on a choice that is offered, for
/// every module with some held back.
#[test]
fn a_new_module_and_a_reset_land_on_an_offered_choice() {
    let mut checked = 0;
    for kind in kudelma_modules::registry().browsable().filter(|d| !d.is_held_back()) {
        for (index, spec) in kind.params.iter().enumerate() {
            let held = spec.left_out_choices();
            if held.is_empty() {
                continue;
            }
            checked += 1;
            let (mut ui, module) = with_module(kind);
            let at = |ui: &Ui| {
                let node = ui.app().session.controller.graph().node(ModuleId(module)).unwrap();
                node.params[index]
            };
            let new = at(&ui);
            assert!(!held.contains(&((new - spec.min) as u32)), "{kind}");
            ui.send(Message::Inspector(inspector::Message::ParamValue {
                module,
                index,
                value: spec.min + held[0] as f32,
            }));
            let tile = ui.app().session.scene.module(module).expect("its tile");
            let widget = tile.panel.widgets.iter().position(|w| w.label == spec.label);
            ui.send(Message::Canvas(kudelma_canvas::CanvasEvent::ResetControl {
                module,
                widget: widget.expect("its list"),
                part: kudelma_canvas::ControlPart::Main,
            }));
            assert_eq!(at(&ui), new, "{kind}");
        }
    }
    assert!(checked >= 2, "the Drum and the Shaker");
}

/// A module with every instrument held back, in a patch that has it: its list
/// still offers them all, its help opens, and the outline and the
/// accessibility tree name it.
#[test]
fn a_module_held_back_still_works_in_a_patch_that_has_it() {
    let bowed: &'static ModuleDescriptor = &acoustic::BOWED_STRING;
    assert!(bowed.is_held_back());
    assert!(!acoustic::STRING_SECTION.is_held_back());
    let (mut ui, module) = with_module(bowed);
    let id = control(module, "instrument");
    ui.a11y_action(&id, Action::Expand);
    assert_eq!(names(&mut ui, &id).len(), 6);
    ui.a11y_action(&list_id(&id).with(5_u64), Action::Click);
    assert_eq!(value(&ui, module, param!(acoustic::BOWED_STRING, "instrument")), 5.0);
    assert!(!is_open(&mut ui, &id));

    let name = ui.a11y_tree().node_by_id(&tile_id(module)).name().map(str::to_string);
    assert!(
        name.is_some_and(|name| name.contains("Bowed String")),
        "the tree names it"
    );
    let rows = ui.app().outline_rows();
    assert!(
        rows.iter().any(|row| row.name.starts_with("Bowed String")),
        "the outline names it"
    );
    ui.send(Message::ShowModuleHelp(module));
    let help = ui.app().overlays.help.as_ref().expect("its help opens");
    assert_eq!(help.model.id, bowed.id);
}

/// A patch with a Drum in a sub-patch, whose Instrument is on the surface.
const EXPOSED: &str = r#"Patch(
    version: 1,
    subpatches: {
        "kit": SubPatch(
            metadata: Metadata(name: "Kit"),
            modules: [PatchModule(id: 1, kind: "core.acoustic.drum@1")],
            exposed: [Exposed(name: "Which", module: 1, param: "instrument")],
        ),
    },
    modules: [PatchModule(id: 2, kind: "core.struct.subpatch@1", subpatch: Some("kit"), position: Some((0.0, 0.0)))],
)"#;

/// A list on a sub-patch's surface, and in its inspector, leaves out what the
/// module's own does.
#[test]
fn an_exposed_list_leaves_out_the_choices_held_back() {
    let mut ui = Ui::with_app(crate::surface::app_tests::app_of(EXPOSED));
    let _ = ui.redraw();
    let scene = &ui.app().session.scene;
    let widget = &scene.module(2).expect("the sub-patch").panel.widgets[0];
    let kudelma_canvas::WidgetViewKind::Select { options, held, .. } = &widget.kind else {
        panic!("a list: {:?}", widget.kind);
    };
    assert_eq!(options, &DRUMS);
    assert_eq!(kudelma_canvas::listed_options(DRUMS.len(), held, 1), OFFERED);
    ui.send(Message::Canvas(kudelma_canvas::CanvasEvent::Select(vec![2])));
    let _ = ui.redraw();
    let id = ids::part(&ids::row(2, ids::Kind::Exposed, "Which"), "value");
    ui.a11y_action(&id, Action::Expand);
    assert!(ui.text("Kick drum").is_some() && ui.text("Timpani").is_none());
}
