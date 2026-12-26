use super::*;
use crate::inspector::Inspector;
use crate::{Loaded, Source};
use kudelma_core::{EngineConfig, param};
use kudelma_modules::{filter, lfo, osc, structure, test_modules};
use kudelma_patch::{ModulePath, hierarchy};

mod displays;
mod empty;

/// Noise into a Voice sub-patch, out to the audio output. Inside Voice an
/// Multimode Filter has both its `low_pass` and its `high_pass` cabled to ports, and its
/// cutoff is exposed on the Voice tile.
const VOICE: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Slots"),
    subpatches: {
        "voice": SubPatch(
            metadata: Metadata(name: "Voice"),
            modules: [
                PatchModule(id: 1, kind: "core.struct.input@1", label: Some("in"), position: Some((0.0, 0.0))),
                PatchModule(id: 3, kind: "core.filter.multimode@2", params: {"cutoff": 800.0, "resonance": 0.109482}, position: Some((200.0, 0.0))),
                PatchModule(id: 4, kind: "core.struct.output@1", label: Some("out"), position: Some((400.0, 0.0))),
                PatchModule(id: 5, kind: "core.struct.output@1", label: Some("high"), position: Some((400.0, 120.0))),
            ],
            cables: [
                PatchCable(from: (1, "out"), to: (3, "in")),
                PatchCable(from: (3, "low_pass"), to: (4, "in")),
                PatchCable(from: (3, "high_pass"), to: (5, "in")),
            ],
            exposed: [Exposed(name: "Cutoff", module: 3, param: "cutoff")],
        ),
    },
    modules: [
        PatchModule(id: 1, kind: "core.osc.noise@1", position: Some((0.0, 0.0))),
        PatchModule(id: 2, kind: "core.struct.subpatch@1", subpatch: Some("voice"), params: {"Cutoff": 900.0}, position: Some((200.0, 0.0))),
        PatchModule(id: 3, kind: "core.io.audio-out@1", position: Some((400.0, 0.0))),
        PatchModule(id: 4, kind: "core.clock.transport@1", position: Some((0.0, 200.0))),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "in")),
        PatchCable(from: (2, "out"), to: (3, "in")),
    ],
)"#;

/// The app with [`VOICE`] open, no audio.
fn voice_app() -> App {
    app_of(VOICE)
}

/// The app with a patch open, no audio.
fn app_of(text: &str) -> App {
    let patch = kudelma_patch::Patch::from_ron(text).unwrap();
    let loaded = Loaded::read(
        EngineConfig::default(),
        false,
        Source::Recovered(Box::new(patch)),
        &kudelma_patch::NoLibrary,
    )
    .unwrap();
    App::assemble(
        Err("test".to_string()),
        48_000.0,
        loaded,
        1,
        &crate::tests::app_args(),
        crate::settings::Rig::empty(),
        false,
    )
}

/// The flat id of the tile with level id `lid` inside the Voice tile.
fn inside(app: &App, lid: u32) -> u32 {
    app.session
        .hierarchy
        .id_at(&ModulePath::top(2), lid)
        .expect("a tile inside Voice")
        .0
}

/// The tile menu's labels for a tile.
fn labels(app: &App, id: u32) -> Vec<String> {
    app.tile_menu_items(id).into_iter().map(|(l, _)| l).collect()
}

/// The titles of the tiles the canvas shows.
fn titles(app: &App) -> Vec<String> {
    app.ui_snapshot().tiles.into_iter().map(|t| t.title).collect()
}

/// The app showing the inside of Voice, with the Multimode Filter made a Filter slot
/// from its tile menu.
fn with_slot() -> (App, u32, u32) {
    let mut app = voice_app();
    app.show_level(&ModulePath::top(2));
    let svf = inside(&app, 3);
    assert!(
        labels(&app, svf).contains(&hierarchy::make_slot_label(&kudelma_core::roles::FILTER)),
        "{:?}",
        labels(&app, svf)
    );
    let _ = app.send(Message::MakeSlot {
        module: svf,
        role: "core.role.filter".to_string(),
    });
    let slot = app
        .session
        .hierarchy
        .slot_of_part(kudelma_core::ModuleId(svf))
        .expect("the Multimode Filter is a part now")
        .0;
    (app, slot, svf)
}

/// A mapped part uses the slot's field IDs, and a relative mapping has no range fields.
#[test]
fn midi_range_fields_follow_the_slot_part_and_mapping_mode() {
    use crate::inspector::ids;
    use kudelma_core::{MidiControl, MidiEncoding, MidiMappingOptions, MidiMode};

    let (mut app, slot, svf) = with_slot();
    let part = ModuleId(svf);
    let cutoff = param!(filter::SVF, "cutoff").index();
    app.session
        .controller
        .map_midi(
            MidiControl {
                channel: 0,
                controller: 21,
            },
            part,
            cutoff,
        )
        .unwrap();
    app.session.learn.toggle_options((svf, cutoff));
    app.session.selection = [slot].into();
    let Inspector::Slot(rows) = app.inspector_model() else {
        panic!("the slot is selected");
    };
    let (_, _, row) = rows
        .role_params
        .into_iter()
        .find(|(_, module, row)| *module == svf && row.index == cutoff)
        .unwrap();
    assert_eq!(
        app.midi_range_fields(),
        Some(["midi/settings/low", "midi/settings/high"].map(|name| ids::part(&row.ui, name)))
    );

    app.session
        .controller
        .set_midi_options(
            part,
            cutoff,
            MidiMappingOptions::DEFAULT.with_mode(MidiMode::Relative(MidiEncoding::Offset64)),
        )
        .unwrap();
    assert_eq!(app.midi_range_fields(), None);
}

/// Make slot from the tile menu: the Multimode Filter tile becomes a Filter slot tile
/// with the role's ports and the Multimode Filter's panel, where the Multimode Filter stood; the
/// `high_pass` cable is removed and named; the exposure follows onto the
/// slot; undo brings the Multimode Filter tile back in one step (sub-patches.md, Slots:
/// Make slot).
#[test]
fn make_slot_from_the_tile_menu() {
    let (mut app, slot, svf) = with_slot();
    assert_eq!(
        app.alerts.status(),
        "Filter slot made. The cable from High-pass was removed: a slot has only the Filter role's ports."
    );
    let snapshot = app.ui_snapshot();
    let tile = snapshot.tiles.iter().find(|t| t.id == slot).expect("the slot tile");
    assert_eq!(tile.title, "Filter");
    assert_eq!(
        tile.inputs.iter().map(|p| p.label.as_str()).collect::<Vec<_>>(),
        ["In", "Cutoff"]
    );
    assert_eq!(
        tile.outputs.iter().map(|p| p.label.as_str()).collect::<Vec<_>>(),
        ["Out"]
    );
    assert!(
        tile.widgets.iter().any(|w| w.label == "Cutoff") && tile.widgets.iter().any(|w| w.label == "Resonance"),
        "the Multimode Filter's panel: {:?}",
        tile.widgets
    );
    assert!(
        snapshot.tiles.iter().all(|t| t.id != svf),
        "the Multimode Filter is hidden"
    );
    assert_eq!(app.session.positions.get(&slot), Some(&(200.0, 0.0)));
    // Two cables through the slot, none to the high port.
    assert_eq!(snapshot.cables.len(), 2);
    assert_eq!(snapshot.selection, [slot]);
    // The exposure names the slot.
    let saved = app.current_patch();
    let voice = &saved.subpatches["voice"];
    let slot_lid = app.session.hierarchy.path_of(kudelma_core::ModuleId(slot)).last();
    assert_eq!(voice.exposed[0].module, slot_lid);
    assert_eq!(voice.exposed[0].item.name, "cutoff");
    // The Voice tile's surface control still moves the Multimode Filter's cutoff.
    let target = app
        .session
        .hierarchy
        .exposed_target(kudelma_core::ModuleId(2), kudelma_patch::ItemIndex(0))
        .unwrap();
    assert_eq!(target.module.0, svf);
    // One undo step: the Multimode Filter tile is back where it was, with its cables.
    assert_eq!(app.ui_snapshot().undo.as_deref(), Some("make Filter slot"));
    app.undo();
    let snapshot = app.ui_snapshot();
    assert!(
        snapshot
            .tiles
            .iter()
            .any(|t| t.id == svf && t.title == "Multimode Filter")
    );
    assert!(snapshot.tiles.iter().all(|t| t.id != slot));
    assert_eq!(snapshot.cables.len(), 3);
    assert_eq!(app.session.positions.get(&svf), Some(&(200.0, 0.0)));
}

/// Swap from the tile menu: the slot offers every filter but the current
/// one, the swap carries cutoff and resonance to the ladder, the tile shows
/// the ladder's panel, the fade finishes once the engine ran 10 ms, and
/// undo swaps back with a fade and restores the Multimode Filter's own values
/// (sub-patches.md, Slots: Swap; FR-ENCAP-08).
#[test]
fn swap_from_the_tile_menu_and_undo_fades_back() {
    let (mut app, slot, svf) = with_slot();
    let items = labels(&app, slot);
    assert!(items.contains(&"Swap to Ladder".to_string()), "{items:?}");
    assert!(items.contains(&"Swap to Gentle Filter".to_string()), "{items:?}");
    assert!(
        !items.contains(&"Swap to Multimode Filter".to_string()),
        "the current part is not offered"
    );
    assert_eq!(items.last().map(String::as_str), Some("Dissolve slot"));
    let _ = app.send(Message::SwapSlot {
        slot,
        to: SwapTarget::Module(filter::LADDER.kind()),
    });
    // The Ladder's tile is larger, so it makes room (free-places.md).
    let said = app.alerts.status();
    assert!(
        said.starts_with("Swapped Filter to Ladder. Filter grew and moved"),
        "{said}"
    );
    let ladder = app
        .session
        .hierarchy
        .part_of_slot(kudelma_core::ModuleId(slot))
        .expect("a part")
        .0;
    assert_ne!(ladder, svf);
    let (drive, descriptor_id, cutoff, resonance) = {
        let node = app
            .session
            .controller
            .graph()
            .node(kudelma_core::ModuleId(ladder))
            .unwrap();
        (
            param!(filter::LADDER, "drive").index(),
            node.descriptor.id,
            node.params[param!(filter::LADDER, "cutoff").index()],
            node.params[param!(filter::LADDER, "resonance").index()],
        )
    };
    assert_eq!(descriptor_id, filter::LADDER.id);
    assert_eq!(cutoff, 900.0);
    assert_eq!(resonance, 0.109482);
    let tile = app
        .ui_snapshot()
        .tiles
        .into_iter()
        .find(|t| t.id == slot)
        .expect("the slot tile");
    assert!(
        tile.widgets.iter().any(|w| w.label == "Drive"),
        "the ladder's panel: {:?}",
        tile.widgets
    );
    // Both parts run until the fade is done; the engine ran nothing yet.
    assert_eq!(app.session.hierarchy.fading_slots().len(), 1);
    assert!(
        app.session
            .controller
            .graph()
            .node(kudelma_core::ModuleId(svf))
            .is_some()
    );
    app.process(600);
    assert!(app.session.hierarchy.fading_slots().is_empty(), "the fade finished");
    assert!(
        app.session
            .controller
            .graph()
            .node(kudelma_core::ModuleId(svf))
            .is_none()
    );
    // The exposure follows the slot.
    let target = app
        .session
        .hierarchy
        .exposed_target(kudelma_core::ModuleId(2), kudelma_patch::ItemIndex(0))
        .unwrap();
    assert_eq!(target.module.0, ladder);
    // One undo step, and it fades: the Multimode Filter is back with its own resonance.
    assert_eq!(app.ui_snapshot().undo.as_deref(), Some("swap Filter"));
    app.session
        .controller
        .set_param(kudelma_core::ModuleId(ladder), drive, 0.6)
        .unwrap();
    app.undo();
    assert_eq!(app.session.hierarchy.fading_slots().len(), 1, "undo fades too");
    let back = app
        .session
        .hierarchy
        .part_of_slot(kudelma_core::ModuleId(slot))
        .expect("a part")
        .0;
    assert_eq!(back, svf, "the Multimode Filter comes back at its id");
    {
        let node = app
            .session
            .controller
            .graph()
            .node(kudelma_core::ModuleId(svf))
            .unwrap();
        assert_eq!(node.descriptor.id, filter::SVF.id);
        assert_eq!(node.params[param!(filter::SVF, "resonance").index()], 0.109482);
    }
    app.process(600);
    assert!(app.session.hierarchy.fading_slots().is_empty());
    assert!(
        app.session
            .controller
            .graph()
            .node(kudelma_core::ModuleId(ladder))
            .is_none()
    );
    // Redo fades again and brings the ladder back.
    app.redo();
    assert_eq!(app.session.hierarchy.fading_slots().len(), 1);
    let again = app
        .session
        .hierarchy
        .part_of_slot(kudelma_core::ModuleId(slot))
        .expect("a part")
        .0;
    assert_eq!(again, ladder);
}

/// The inspector for a slot shows the Part list with the current part
/// marked, the role's rows first and the part's own under its name, and
/// a swap from it works; Expose on a role parameter writes against the
/// slot, and on a part-only parameter is refused (sub-patches.md, Slots).
#[test]
fn the_inspector_shows_the_slot_and_swaps_it() {
    let (mut app, slot, svf) = with_slot();
    app.session.selection = std::collections::BTreeSet::from([slot]);
    let Inspector::Slot(rows) = app.inspector_model() else {
        panic!("a slot inspector");
    };
    assert_eq!(rows.name, "Filter");
    assert_eq!(rows.role, "Filter");
    assert_eq!(rows.part.as_deref(), Some("Multimode Filter"));
    assert_eq!(rows.part_id, Some(svf));
    let current: Vec<&str> = rows
        .choices
        .iter()
        .filter(|c| c.current)
        .map(|c| c.label.as_str())
        .collect();
    assert_eq!(current, ["Multimode Filter"]);
    assert!(rows.choices.iter().any(|c| c.label == "Ladder"));
    assert_eq!(
        rows.role_params.iter().map(|(l, _, _)| l.as_str()).collect::<Vec<_>>(),
        ["Cutoff", "Resonance"]
    );
    assert!(rows.role_params.iter().all(|(_, module, _)| *module == svf));
    assert!(rows.other_params.iter().all(|(l, _, _)| l != "Cutoff"));
    let _ = app.send(Message::SwapSlot {
        slot,
        to: SwapTarget::Module(filter::ONEPOLE.kind()),
    });
    let Inspector::Slot(rows) = app.inspector_model() else {
        panic!("a slot inspector");
    };
    assert_eq!(rows.part.as_deref(), Some("Gentle Filter"));
    assert_eq!(
        rows.role_params.iter().map(|(l, _, _)| l.as_str()).collect::<Vec<_>>(),
        ["Cutoff"],
        "the one-pole has no resonance"
    );
    // Expose on a part-only parameter is refused; on a role parameter it
    // goes through the slot.
    app.process(600);
    let _ = app.send(Message::SwapSlot {
        slot,
        to: SwapTarget::Module(filter::LADDER.kind()),
    });
    let ladder = app
        .session
        .hierarchy
        .part_of_slot(kudelma_core::ModuleId(slot))
        .unwrap()
        .0;
    let (slope, resonance) = {
        (
            param!(filter::LADDER, "slope").index(),
            param!(filter::LADDER, "resonance").index(),
        )
    };
    let _ = app.send(Message::Inspector(crate::inspector::Message::Expose {
        module: ladder,
        index: slope,
    }));
    assert_eq!(
        app.alerts.status(),
        "Cannot expose: Expose a Filter parameter: Slope is only on Ladder"
    );
    let _ = app.send(Message::Inspector(crate::inspector::Message::Expose {
        module: ladder,
        index: resonance,
    }));
    assert_eq!(app.alerts.status(), "Resonance is exposed on Voice");
    let voice = app.session.hierarchy.definition_of(kudelma_core::ModuleId(2)).unwrap();
    let slot_lid = app.session.hierarchy.path_of(kudelma_core::ModuleId(slot)).last();
    assert!(
        voice
            .exposed
            .iter()
            .any(|e| e.module == slot_lid && e.param() == Some("resonance"))
    );
}

/// The Voice tile's menu offers the swaps of the slot its surface control
/// is bound to, since a control's own menu items are only Expose and
/// Unexpose; the swap from
/// there keeps the surface control working (FR-PANEL-11).
#[test]
fn a_bound_surface_control_offers_the_swap_through_its_tile() {
    let (mut app, slot, _) = with_slot();
    app.show_level(&ModulePath::root());
    let items = labels(&app, 2);
    assert!(items.contains(&"Swap Filter to Ladder".to_string()), "{items:?}");
    let _ = app.send(Message::SwapSlot {
        slot,
        to: SwapTarget::Module(filter::LADDER.kind()),
    });
    let target = app
        .session
        .hierarchy
        .exposed_target(kudelma_core::ModuleId(2), kudelma_patch::ItemIndex(0))
        .unwrap();
    let node = app.session.controller.graph().node(target.module).unwrap();
    assert_eq!(node.descriptor.id, filter::LADDER.id);
    assert_eq!(target.param, "cutoff");
    let surface = crate::surface::control_target(
        app.session.controller.graph(),
        &app.session.hierarchy,
        2,
        crate::surface::WidgetIndex(0),
        kudelma_canvas::ControlPart::Main,
    )
    .expect("the surface control resolves");
    assert_eq!(surface.module, target.module);
}

/// Dissolve slot puts the Multimode Filter tile back where the slot stood.
#[test]
fn dissolve_slot_puts_the_part_back() {
    let (mut app, slot, svf) = with_slot();
    app.session.selection = std::collections::BTreeSet::from([slot]);
    let _ = app.send(Message::DissolveSlot(slot));
    assert_eq!(app.alerts.status(), "Filter slot dissolved");
    assert!(titles(&app).contains(&"Multimode Filter".to_string()));
    assert!(!titles(&app).contains(&"Filter".to_string()));
    assert_eq!(app.session.positions.get(&svf), Some(&(200.0, 0.0)));
    assert_eq!(app.ui_snapshot().undo.as_deref(), Some("dissolve Filter slot"));
    let saved = app.current_patch();
    assert!(saved.subpatches["voice"].modules.iter().all(|m| !m.is_slot()));
}

/// Paste selects only the new slot. Its part is independent, and undo
/// removes the copied slot and part in one step.
#[test]
fn a_pasted_slot_swaps_independently_and_undoes_as_one_step() {
    let (app, slot, svf) = with_slot();
    let mut ui = crate::ui_test::Ui::with_app(app);
    let text = ui.app_mut().copy().unwrap();
    ui.app_mut().paste(
        kudelma_ui_core::Point::new(600.0, 240.0),
        kudelma_ui::ClipboardText::Text(text),
    );
    let snapshot = ui.app().ui_snapshot();
    assert_eq!(snapshot.undo.as_deref(), Some("paste Filter"), "{:?}", snapshot.status);
    let [copy] = snapshot.selection.as_slice() else {
        panic!("one copied slot")
    };
    let (original, copy) = (ModuleId(slot), ModuleId(*copy));
    let hierarchy = &ui.app().session.hierarchy;
    let copy_part = hierarchy.part_of_slot(copy).unwrap();
    assert_ne!(copy_part, ModuleId(svf));
    ui.send(Message::SwapSlot {
        slot: copy.0,
        to: SwapTarget::Module(filter::LADDER.kind()),
    });
    assert_eq!(ui.app().session.hierarchy.part_of_slot(original), Some(ModuleId(svf)));
    assert_ne!(ui.app().session.hierarchy.part_of_slot(copy), Some(copy_part));
    ui.app_mut().undo();
    ui.app_mut().undo();
    assert!(ui.app().session.hierarchy.slot(copy).is_none());
    assert_eq!(ui.app().session.hierarchy.part_of_slot(original), Some(ModuleId(svf)));
}

/// The tile menu can collapse a slot and dissolve the result. Each undo
/// keeps the same slot and part and restores the previous level.
#[test]
fn a_slot_moves_across_subpatch_boundaries_in_one_undo_step() {
    let (app, slot, part) = with_slot();
    let mut ui = crate::ui_test::Ui::with_app(app);
    let (slot, part) = (ModuleId(slot), ModuleId(part));
    let outer = ModulePath::top(2);
    ui.send(Message::MakeSubPatch(slot.0));
    let instance = ModuleId(*ui.app().session.selection.first().unwrap());
    assert_ne!(instance, slot);
    let inner = ui.app().session.hierarchy.path_of(instance);
    assert_eq!(ui.app().session.hierarchy.level_of(slot), inner);
    ui.send(Message::DissolveSubPatch(instance.0));
    assert_eq!(ui.app().session.hierarchy.level_of(slot), outer);
    assert_eq!(ui.app().session.hierarchy.part_of_slot(slot), Some(part));
    ui.app_mut().undo();
    assert_eq!(ui.app().session.hierarchy.level_of(slot), inner);
    ui.app_mut().undo();
    assert_eq!(ui.app().session.hierarchy.level_of(slot), outer);
    assert_eq!(ui.app().session.hierarchy.part_of_slot(slot), Some(part));
}

/// The slot uses the role's port text and the same role's offline Help.
#[test]
fn a_slot_port_and_menu_show_help_for_its_role() {
    let (app, slot, _) = with_slot();
    let mut ui = crate::ui_test::Ui::with_app(app);
    let input = ui.input(slot, "cutoff");
    ui.move_to(input);
    let role = &kudelma_core::roles::FILTER;
    let cutoff = role.input("cutoff").unwrap();
    let tile = ui.app().session.scene.module(slot).unwrap();
    assert!(
        tile.inputs
            .iter()
            .any(|input| input.label == cutoff.label && input.hover.description == cutoff.description)
    );
    let (_, help) = ui
        .app()
        .tile_menu_items(slot)
        .into_iter()
        .find(|(label, _)| label == "Help")
        .unwrap();
    ui.send(help);
    let help = &ui.app().overlays.help.as_ref().unwrap().model;
    assert_eq!(help.id, role.id);
    assert_eq!(
        help.inputs
            .iter()
            .find(|entry| entry.name == "cutoff")
            .unwrap()
            .description,
        cutoff.description
    );
}

/// Noise into a Voice whose Ladder is already a Filter slot's part, with an
/// LFO inside assigned to the ladder's slope (a parameter outside the
/// role) and a MIDI mapping on it.
const LADDER_SLOT: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Slots"),
    subpatches: {
        "voice": SubPatch(
            metadata: Metadata(name: "Voice"),
            modules: [
                PatchModule(id: 1, kind: "core.struct.input@1", label: Some("in"), position: Some((0.0, 0.0))),
                PatchModule(id: 3, kind: "core.filter.ladder@1", params: {"cutoff": 800.0, "drive": 0.3}, position: Some((200.0, 0.0))),
                PatchModule(id: 4, kind: "core.struct.output@1", label: Some("out"), position: Some((400.0, 0.0))),
                PatchModule(id: 6, kind: "core.mod.lfo@1", position: Some((200.0, 200.0))),
                PatchModule(id: 9, kind: "core.struct.slot@1", slot: Some(Slot(role: "core.role.filter@1", part: Some(3))), position: Some((200.0, 0.0))),
            ],
            cables: [
                PatchCable(from: (1, "out"), to: (9, "in")),
                PatchCable(from: (9, "out"), to: (4, "in")),
            ],
            modulation: [PatchModulation(source: (6, "out"), target: (3, "slope"), depth: 0.3)],
            midi: [PatchMidiMapping(target: (3, "slope"), channel: 0, controller: 7)],
        ),
    },
    modules: [
        PatchModule(id: 1, kind: "core.osc.noise@1", position: Some((0.0, 0.0))),
        PatchModule(id: 2, kind: "core.struct.subpatch@1", subpatch: Some("voice"), position: Some((200.0, 0.0))),
        PatchModule(id: 3, kind: "core.io.audio-out@1", position: Some((400.0, 0.0))),
        PatchModule(id: 4, kind: "core.clock.transport@1", position: Some((0.0, 200.0))),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "in")),
        PatchCable(from: (2, "out"), to: (3, "in")),
    ],
)"#;

/// Noise into a Voice whose Filter slot holds the Comb sub-patch, with an
/// Multimode Filter held.
const COMB_SLOT: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Slots"),
    subpatches: {
        "comb": SubPatch(
            metadata: Metadata(name: "Comb"),
            modules: [
                PatchModule(id: 1, kind: "core.struct.input@1", label: Some("in")),
                PatchModule(id: 2, kind: "core.fx.simple-delay@1", params: {"time": 0.002}),
                PatchModule(id: 3, kind: "core.filter.gentle@1", params: {"cutoff": 500.0}),
                PatchModule(id: 4, kind: "core.struct.output@1", label: Some("out")),
            ],
            cables: [
                PatchCable(from: (1, "out"), to: (2, "in")),
                PatchCable(from: (2, "out"), to: (3, "in")),
                PatchCable(from: (3, "low_pass"), to: (4, "in")),
            ],
            exposed: [Exposed(name: "cutoff", module: 3, param: "cutoff")],
            roles: ["core.role.filter@1"],
        ),
        "voice": SubPatch(
            metadata: Metadata(name: "Voice"),
            modules: [
                PatchModule(id: 1, kind: "core.struct.input@1", label: Some("in")),
                PatchModule(id: 3, kind: "core.struct.subpatch@1", subpatch: Some("comb"), params: {"cutoff": 700.0}),
                PatchModule(id: 4, kind: "core.struct.output@1", label: Some("out")),
                PatchModule(id: 9, kind: "core.struct.slot@1", label: Some("Filter"), slot: Some(Slot(
                    role: "core.role.filter@1",
                    part: Some(3),
                    held: {Module("core.filter.multimode@2"): Held(params: {"cutoff": 800.0, "resonance": 0.4})},
                ))),
            ],
            cables: [
                PatchCable(from: (1, "out"), to: (9, "in")),
                PatchCable(from: (9, "out"), to: (4, "in")),
            ],
        ),
    },
    modules: [
        PatchModule(id: 1, kind: "core.osc.noise@1"),
        PatchModule(id: 2, kind: "core.struct.subpatch@1", subpatch: Some("voice")),
        PatchModule(id: 3, kind: "core.io.audio-out@1"),
        PatchModule(id: 5, kind: "core.clock.transport@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "in")),
        PatchCable(from: (2, "out"), to: (3, "in")),
    ],
)"#;

/// The app with `text` open, no audio.
fn app_with(text: &str) -> App {
    let patch = kudelma_patch::Patch::from_ron(text).unwrap();
    let loaded = Loaded::read(
        EngineConfig::default(),
        false,
        Source::Recovered(Box::new(patch)),
        &kudelma_patch::NoLibrary,
    )
    .unwrap();
    App::assemble(
        Err("test".to_string()),
        48_000.0,
        loaded,
        1,
        &crate::tests::app_args(),
        crate::settings::Rig::empty(),
        false,
    )
}

/// A swap removes the assignment and the mapping on a parameter only the
/// leaving part has, and names them; undo brings both back with their
/// ids; redo removes them again (sub-patches.md, Slots).
#[test]
fn undo_restores_the_links_a_swap_removed() {
    let mut app = app_with(LADDER_SLOT);
    let slot = inside(&app, 9);
    let ladder = inside(&app, 3);
    let (assignment, slope) = {
        let graph = app.session.controller.graph();
        let (id, a) = graph.assignments().next().expect("the slope assignment");
        assert_eq!(a.target.0, ladder);
        (id, a.param)
    };
    assert!(
        app.session
            .controller
            .graph()
            .midi_mapping_of(kudelma_core::ModuleId(ladder), slope)
            .is_some()
    );
    let _ = app.send(Message::SwapSlot {
        slot,
        to: SwapTarget::Module(filter::SVF.kind()),
    });
    assert_eq!(
        app.alerts.status(),
        "Swapped Filter to Multimode Filter. 2 modulations on Slope were removed."
    );
    app.process(600);
    assert!(app.session.controller.graph().assignment(assignment).is_none());
    assert!(app.session.controller.graph().midi_mappings().next().is_none());
    app.undo();
    app.process(600);
    let graph = app.session.controller.graph();
    let back = graph
        .assignment(assignment)
        .expect("the assignment is back with its id");
    assert_eq!((back.target.0, back.param), (ladder, slope));
    assert!(graph.midi_mapping_of(kudelma_core::ModuleId(ladder), slope).is_some());
    app.redo();
    app.process(600);
    assert!(app.session.controller.graph().assignment(assignment).is_none());
    assert!(app.session.controller.graph().midi_mappings().next().is_none());
}

/// A sub-patch part leaves and comes back through undo at the ids it
/// had: the graph's module set is what it was, nothing is left over, the
/// saved file is the same, and redo leaves no extra module either.
#[test]
fn undo_of_a_swap_from_a_sub_patch_part_leaves_no_extra_modules() {
    let mut app = app_with(COMB_SLOT);
    let slot = inside(&app, 9);
    let modules = |app: &App| -> std::collections::BTreeSet<u32> {
        app.session.controller.graph().nodes().map(|(id, _)| id.0).collect()
    };
    let before = modules(&app);
    let saved_before = app.current_patch().to_ron().unwrap();
    let _ = app.send(Message::SwapSlot {
        slot,
        to: SwapTarget::Module(filter::LADDER.kind()),
    });
    assert_eq!(app.alerts.status(), "Swapped Filter to Ladder.");
    app.process(600);
    let after_swap = modules(&app);
    assert!(after_swap.len() < before.len(), "the comb's modules went");
    app.undo();
    app.process(600);
    assert_eq!(modules(&app), before, "the comb is back at its ids, nothing left over");
    assert_eq!(app.current_patch().to_ron().unwrap(), saved_before);
    app.redo();
    app.process(600);
    assert_eq!(modules(&app), after_swap);
}

/// A swap asked for during a fade finishes the fade first, so a refused
/// swap leaves the graph and the hierarchy in step and adds no undo step
/// (sub-patches.md, How a swap crossfades, point 5).
#[test]
fn a_refused_swap_during_a_fade_leaves_everything_in_step() {
    let (mut app, slot, svf) = with_slot();
    let _ = app.send(Message::SwapSlot {
        slot,
        to: SwapTarget::Module(filter::LADDER.kind()),
    });
    assert_eq!(app.session.hierarchy.fading_slots().len(), 1);
    let steps = app.session.edits.history.len();
    let _ = app.send(Message::SwapSlot {
        slot,
        to: SwapTarget::Module(osc::OSCILLATOR.kind()),
    });
    assert_eq!(
        app.alerts.status(),
        "Cannot swap Filter: Oscillator does not fill Filter"
    );
    assert!(
        app.session.hierarchy.fading_slots().is_empty(),
        "the fade was finished first"
    );
    assert!(
        app.session
            .controller
            .graph()
            .node(kudelma_core::ModuleId(svf))
            .is_none()
    );
    assert!(
        app.session
            .controller
            .graph()
            .nodes()
            .all(|(_, n)| n.descriptor.id != structure::FADE.id && n.descriptor.id != osc::OSCILLATOR.id)
    );
    assert_eq!(app.session.edits.history.len(), steps, "no step for a refused swap");
    let _ = app.send(Message::SwapSlot {
        slot,
        to: SwapTarget::Module(filter::LADDER.kind()),
    });
    assert_eq!(app.alerts.status(), "Cannot swap Filter: it holds that part already");
}

/// Swapping from the app to a sub-patch the slot holds brings it back
/// whole, through the Part list's entry, and the status bar names it.
#[test]
fn swapping_back_to_a_held_sub_patch_from_the_app() {
    let mut app = app_with(COMB_SLOT);
    let slot = inside(&app, 9);
    let _ = app.send(Message::SwapSlot {
        slot,
        to: SwapTarget::Module(filter::SVF.kind()),
    });
    app.process(600);
    app.session.selection = std::collections::BTreeSet::from([slot]);
    let Inspector::Slot(rows) = app.inspector_model() else {
        panic!("a slot inspector");
    };
    let held = rows
        .choices
        .iter()
        .find(|c| matches!(c.to, SwapTarget::Held(_)))
        .expect("the held comb is offered");
    assert_eq!(held.label, "Comb");
    assert!(!held.current);
    let _ = app.send(Message::SwapSlot {
        slot,
        to: held.to.clone(),
    });
    assert_eq!(app.alerts.status(), "Swapped Filter to Comb.");
    app.process(600);
    let part = app
        .session
        .hierarchy
        .part_of_slot(kudelma_core::ModuleId(slot))
        .unwrap();
    assert_eq!(app.session.hierarchy.tile_name(part).as_deref(), Some("Comb"));
    let Inspector::Slot(rows) = app.inspector_model() else {
        panic!("a slot inspector");
    };
    assert_eq!(rows.part.as_deref(), Some("Comb"));
    assert!(rows.choices.iter().any(|c| c.current && c.label == "Comb"));
    // The comb's row names the inner one-pole, so its slider moves it.
    let (_, module, _) = &rows.role_params[0];
    let inner = app
        .session
        .controller
        .graph()
        .node(kudelma_core::ModuleId(*module))
        .unwrap();
    assert_eq!(inner.descriptor.id, filter::ONEPOLE.id);
    assert_eq!(
        rows.role_params.iter().map(|(l, _, _)| l.as_str()).collect::<Vec<_>>(),
        ["cutoff"]
    );
    let saved = app.current_patch();
    assert_eq!(saved.subpatches.len(), 2, "voice and the live comb");
}

/// The slot's inspector draws: its name, the role, the Part list, the
/// role's rows, the part's own rows under its name, and Dissolve slot.
#[test]
fn the_slot_inspector_draws() {
    let (mut app, slot, _) = with_slot();
    let _ = app.send(Message::SwapSlot {
        slot,
        to: SwapTarget::Module(filter::LADDER.kind()),
    });
    app.session.selection = std::collections::BTreeSet::from([slot]);
    let mut ui = crate::ui_test::Ui::with_app(app);
    ui.redraw();
    assert!(ui.text("Slot for Filter").is_some());
    assert!(ui.text("Ladder only").is_some());
    assert!(ui.text("Dissolve slot").is_some());
    assert!(ui.text("Slope").is_some(), "the ladder's own row");
}

/// Redo of Make slot and undo of Dissolve slot are plain hierarchy
/// changes, not swaps: both apply, and the history stays.
#[test]
fn make_slot_redoes_and_dissolve_slot_undoes() {
    let (mut app, slot, svf) = with_slot();
    app.undo();
    assert!(titles(&app).contains(&"Multimode Filter".to_string()));
    app.redo();
    assert_eq!(app.alerts.status(), "Redo: make Filter slot");
    assert!(titles(&app).contains(&"Filter".to_string()));
    assert_eq!(
        app.session.hierarchy.part_of_slot(kudelma_core::ModuleId(slot)),
        Some(kudelma_core::ModuleId(svf))
    );
    let _ = app.send(Message::DissolveSlot(slot));
    assert!(titles(&app).contains(&"Multimode Filter".to_string()));
    app.undo();
    assert_eq!(app.alerts.status(), "Undo: dissolve Filter slot");
    assert!(titles(&app).contains(&"Filter".to_string()));
    assert_eq!(
        app.session.hierarchy.part_of_slot(kudelma_core::ModuleId(slot)),
        Some(kudelma_core::ModuleId(svf))
    );
    assert!(app.ui_snapshot().redo.is_some(), "the history is intact");
}

/// `restore_links` puts back the assignments and mappings a failed swap
/// moved: one retargeted comes back to its source and target with its id,
/// one removed is restored, and a mapping that went is mapped again.
#[test]
fn restore_links_puts_moved_links_back() {
    let mut app = app_with(LADDER_SLOT);
    let ladder = inside(&app, 3);
    let lfo = inside(&app, 6);
    let links = crate::slots::Links::of(app.session.controller.graph());
    let (id, assignment) = links.assignments[0];
    assert_eq!(assignment.target.0, ladder);
    // Move the assignment onto the LFO's own rate, drop the mapping.
    let rate = param!(lfo::LFO, "rate").index();
    app.session
        .controller
        .retarget_assignment(id, assignment.source, kudelma_core::ModuleId(lfo), rate)
        .unwrap();
    app.session
        .controller
        .unmap_midi(links.midi[0].target, links.midi[0].param)
        .unwrap();
    app.restore_links(&links);
    assert_eq!(app.session.controller.graph().assignment(id), Some(&assignment));
    assert!(
        app.session
            .controller
            .graph()
            .midi_mapping_of(links.midi[0].target, links.midi[0].param)
            .is_some()
    );
    // Removed outright, it comes back with its id too.
    app.session.controller.remove_assignment(id).unwrap();
    app.restore_links(&links);
    assert_eq!(app.session.controller.graph().assignment(id), Some(&assignment));
}

/// A slot tile's controls are keyed under its part, so swapping the part
/// makes them new elements for a screen reader: new UI IDs and new node
/// IDs, even for a control whose name repeats, while the slot tile keeps
/// its own node (ui-layer.md, section 4).
#[test]
fn swapping_a_part_makes_its_controls_new_elements() {
    use crate::a11y::tree::{SlotPart, part_id, tile_id};
    let (mut app, slot, _) = with_slot();
    // The ID and node of the slot tile's control bound to `cutoff`, and the
    // slot tile's own node.
    let mut table = kudelma_ui_core::IdTable::new();
    let mut look = |app: &mut App| {
        let snapshot = app.ui_snapshot();
        let ids = app.a11y_widget_ids(&snapshot);
        let update = app.canvas_test_update(&mut table);
        let tile = snapshot.tiles.iter().find(|t| t.id == slot).expect("the slot tile");
        let (tile_node, tile_built) = update
            .nodes
            .iter()
            .find(|(_, n)| {
                n.role() == accesskit::Role::Group
                    && n.label().is_some_and(|label| label.starts_with(tile.title.as_str()))
            })
            .expect("the slot tile's node");
        let index = (0..tile.widgets.len())
            .find(|i| ids.get(slot, *i).is_some_and(|id| id.to_string().ends_with("/cutoff")))
            .expect("a control bound to cutoff");
        let id = ids.get(slot, index).unwrap().clone();
        let label = tile.widgets[index].label.clone();
        let node = *tile_built
            .children()
            .iter()
            .find(|child| {
                update
                    .nodes
                    .iter()
                    .any(|(n, built)| n == *child && built.label() == Some(label.as_str()))
            })
            .expect("the cutoff control's node");
        let all: Vec<accesskit::NodeId> = update.nodes.iter().map(|(n, _)| *n).collect();
        (id, node, *tile_node, all)
    };

    let (before_id, before_node, tile_before, _) = look(&mut app);
    assert_eq!(
        before_id,
        part_id(slot, SlotPart::Module(filter::SVF.id))
            .with("param")
            .with("cutoff")
    );
    assert!(before_id.is_under(&tile_id(slot)));

    let _ = app.send(Message::SwapSlot {
        slot,
        to: SwapTarget::Module(filter::ONEPOLE.kind()),
    });
    let (after_id, after_node, tile_after, all) = look(&mut app);

    assert_eq!(
        after_id,
        part_id(slot, SlotPart::Module(filter::ONEPOLE.id))
            .with("param")
            .with("cutoff")
    );
    assert_ne!(after_id, before_id);
    assert_ne!(after_node, before_node, "the new part's cutoff is a new element");
    assert!(!all.contains(&before_node), "the old part's control left the tree");
    assert_eq!(tile_after, tile_before, "the slot tile is the same element");

    // A sub-patch part is keyed apart from a module type of the same name.
    assert_ne!(
        part_id(slot, SlotPart::SubPatch(filter::SVF.id)),
        part_id(slot, SlotPart::Module(filter::SVF.id))
    );
}

/// A slot whose part is a sub-patch keys its controls under `subpatch`
/// and the part's key, with the kind `exposed`, so they are not taken for
/// a module's parameters of the same name. Each has a node under the slot
/// tile (ui-layer.md, section 4).
#[test]
fn a_sub_patch_part_keys_the_slots_controls_under_its_key() {
    use crate::a11y::tree::{SlotPart, part_id};
    let mut app = app_with(COMB_SLOT);
    app.show_level(&ModulePath::top(2));
    let slot = inside(&app, 9);
    let snapshot = app.ui_snapshot();
    let ids = app.a11y_widget_ids(&snapshot);
    let tile = snapshot.tiles.iter().find(|t| t.id == slot).expect("the slot tile");
    let found: Vec<_> = (0..tile.widgets.len()).filter_map(|i| ids.get(slot, i)).collect();
    assert_eq!(
        found,
        [&part_id(slot, SlotPart::SubPatch("comb")).with("exposed").with("cutoff")]
    );
    let update = app.canvas_test_update(&mut kudelma_ui_core::IdTable::new());
    let cutoff = update
        .nodes
        .iter()
        .find(|(_, node)| node.role() == accesskit::Role::Slider)
        .expect("the comb's cutoff is a slider");
    assert_eq!(cutoff.1.label(), Some(tile.widgets[0].label.as_str()));
}

/// Every item of a tile menu is keyed by what it does, never by what it
/// says: on a module, a slot, and a sub-patch tile, each item has an ID of
/// its own, and none falls back to the unnamed key (ui-layer.md, section 4).
#[test]
fn tile_menu_items_are_keyed_by_what_they_do() {
    use crate::overlays::{ContextMenu, Overlay};
    let (mut app, slot, svf) = with_slot();
    let check = |app: &mut App, module: u32| {
        app.overlays.open(Overlay::Menu(ContextMenu::Tile {
            widget: None,
            cell: None,
            point: None,
            module,
            at: kudelma_ui_core::Point::new(10.0, 10.0),
        }));
        let menu = app.menu_model().expect("the menu is open");
        let ids: Vec<String> = menu.items.iter().map(|item| item.id.to_string()).collect();
        assert!(!ids.is_empty(), "{module}: items");
        assert!(ids.iter().all(|id| !id.ends_with("/unnamed")), "{module}: {ids:?}");
        let mut unique = ids.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), ids.len(), "{module}: {ids:?}");
        app.overlays.close_tile_menu();
    };
    check(&mut app, slot);
    app.overlays
        .open(crate::overlays::Overlay::Menu(crate::overlays::ContextMenu::Tile {
            widget: None,
            cell: None,
            point: None,
            module: slot,
            at: kudelma_ui_core::Point::new(10.0, 10.0),
        }));
    let ids: Vec<String> = app
        .menu_model()
        .unwrap()
        .items
        .iter()
        .map(|item| item.id.to_string())
        .collect();
    assert!(ids.contains(&format!("menu/tile/{slot}/dissolve-slot")), "{ids:?}");
    assert!(
        ids.iter()
            .any(|id| id.starts_with(&format!("menu/tile/{slot}/swap/{slot}/"))),
        "{ids:?}"
    );
    app.overlays.close_tile_menu();
    let other = app
        .ui_snapshot()
        .tiles
        .iter()
        .map(|tile| tile.id)
        .find(|id| *id != slot && *id != svf)
        .expect("another tile inside the Voice");
    check(&mut app, other);
    app.show_level(&ModulePath::root());
    check(&mut app, 2);
}

/// A slot's role parameter takes a typed value in the inspector: the draft
/// is keyed by the part's module, and every key stays in it until Enter
/// commits it.
#[test]
fn a_slot_value_field_takes_a_typed_value() {
    let (mut app, slot, svf) = with_slot();
    app.session.selection = std::collections::BTreeSet::from([slot]);
    let cutoff = param!(filter::SVF, "cutoff").index();
    let mut ui = crate::ui_test::Ui::with_app(app);
    ui.redraw();
    assert!(matches!(ui.app().inspector_model(), Inspector::Slot(_)));
    ui.type_a_value(svf, cutoff, "440");
    let value = ui
        .app()
        .session
        .controller
        .graph()
        .node(kudelma_core::ModuleId(svf))
        .unwrap()
        .params[cutoff];
    assert!((value - 440.0).abs() < 0.5, "{value}");
}

/// A slot's tile menu, opened from the keyboard, has items two and more
/// keys deep (`swap/<slot>/module/<kind>`), which the runtime keys in
/// columns. Every item is a menu item with its model's UI ID, its place in
/// the whole menu (from 0, in the model's order), and the menu says how
/// many there are; the columns themselves add no node (ui-layer.md,
/// section 4; section 7, rule 2).
#[test]
fn a_slot_menu_reads_each_item_in_its_place_among_all() {
    let (app, slot, _) = with_slot();
    let mut ui = crate::ui_test::Ui::with_app(app);
    ui.send(Message::A11y(crate::a11y::Event::Activated));
    ui.send(Message::Canvas(kudelma_canvas::CanvasEvent::Select(vec![slot])));
    let area = kudelma_ui_core::Rect::new(
        kudelma_ui_core::Point::new(0.0, 0.0),
        kudelma_ui_core::Size::new(800.0, 600.0),
    );
    ui.send(Message::Canvas(kudelma_canvas::CanvasEvent::TileMenu {
        widget: None,
        module: slot,
        at: kudelma_ui_core::Point::new(100.0, 100.0),
        area,
        cell: None,
        point: None,
        by_key: true,
    }));
    ui.redraw();
    let menu = ui.app().menu_model().expect("the slot's menu is open");
    let deep = menu
        .items
        .iter()
        .filter(|item| item.id.keys().len() > menu.id.keys().len() + 2)
        .count();
    assert!(deep >= 2, "more than one swap item, keyed in columns: {:?}", menu.items);
    let tree = ui.a11y_tree();
    let root = tree.node_by_id(&menu.id);
    assert_eq!(root.size_of_set(), Some(menu.items.len()), "the menu says how many");
    for (at, item) in menu.items.iter().enumerate() {
        let node = tree.node_by_id(&item.id);
        assert_eq!(node.role(), accesskit::Role::MenuItem, "{}", item.id);
        assert_eq!(node.name(), Some(item.label.as_str()), "{}", item.id);
        assert_eq!(node.position_in_set(), Some(at), "{} is item {at} of all", item.id);
    }
    let mut nodes = tree.parts_under(&menu.id);
    nodes.sort_by_key(ToString::to_string);
    let mut expected: Vec<_> = std::iter::once(menu.id.clone())
        .chain(menu.items.iter().map(|item| item.id.clone()))
        .collect();
    expected.sort_by_key(ToString::to_string);
    assert_eq!(nodes, expected, "the columns add no node");
}

/// Every row a slot shows is the one the canvas's focus goes to from its
/// control (`inspected_param_id`): a role row at `<slot>/<part>/param/…`,
/// and a part-only row inside the `<slot>/<part>/others` group (the 4d.2
/// renames). Checked for a module part and for a sub-patch part's
/// `exposed/<name>` rows.
#[test]
fn the_canvas_focus_reaches_each_slot_row() {
    let check = |app: &App, slot: u32| {
        let Inspector::Slot(rows) = app.inspector_model() else {
            panic!("a slot inspector");
        };
        let others = rows.rows_id.clone().expect("a part").with("others");
        assert!(!rows.other_params.is_empty(), "a part-only row to check");
        for (label, module, row) in rows.role_params.iter().chain(&rows.other_params) {
            assert_eq!(
                app.inspected_param_id(kudelma_core::ModuleId(*module), row.index)
                    .as_ref(),
                Some(&row.ui),
                "{label}"
            );
        }
        for (label, _, row) in &rows.role_params {
            assert!(!row.ui.is_under(&others), "{label} is a role row");
        }
        for (label, _, row) in &rows.other_params {
            assert!(row.ui.is_under(&others), "{label} is in the group");
        }
        let _ = slot;
    };
    let (mut app, slot, _) = with_slot();
    let _ = app.send(Message::SwapSlot {
        slot,
        to: SwapTarget::Module(filter::LADDER.kind()),
    });
    app.session.selection = std::collections::BTreeSet::from([slot]);
    check(&app, slot);

    // A sub-patch part that exposes an item the role does not have.
    let text = COMB_SLOT.replace(
        r#"exposed: [Exposed(name: "cutoff", module: 3, param: "cutoff")],"#,
        r#"exposed: [Exposed(name: "cutoff", module: 3, param: "cutoff"), Exposed(name: "time", module: 2, param: "time")],"#,
    );
    let mut app = app_with(&text);
    let slot = inside(&app, 9);
    app.session.selection = std::collections::BTreeSet::from([slot]);
    let Inspector::Slot(rows) = app.inspector_model() else {
        panic!("a slot inspector");
    };
    assert!(
        rows.other_params
            .iter()
            .any(|(_, _, row)| row.ui.to_string().contains("/others/exposed/time")),
        "{:?}",
        rows.other_params
            .iter()
            .map(|(_, _, row)| row.ui.to_string())
            .collect::<Vec<_>>()
    );
    check(&app, slot);
}

/// The tree has the part-only rows in a group named by its heading,
/// "Ladder only", and the role rows outside it.
#[test]
fn the_part_only_rows_are_a_group_named_by_its_heading() {
    let (mut app, slot, _) = with_slot();
    let _ = app.send(Message::SwapSlot {
        slot,
        to: SwapTarget::Module(filter::LADDER.kind()),
    });
    app.session.selection = std::collections::BTreeSet::from([slot]);
    let Inspector::Slot(rows) = app.inspector_model() else {
        panic!("a slot inspector");
    };
    let others = rows.rows_id.clone().expect("a part").with("others");
    let mut ui = crate::ui_test::Ui::with_app(app);
    ui.app_mut().a11y_event(crate::a11y::Event::Activated);
    let _ = ui.redraw();
    let tree = ui.a11y_tree();
    let group = tree.node_by_id(&others);
    assert_eq!(group.role(), accesskit::Role::Group);
    assert_eq!(group.name(), Some("Ladder only"));
    let inside = tree.parts_under(&others);
    for (label, _, row) in &rows.other_params {
        assert!(inside.contains(&row.ui), "{label} is in the group");
    }
    for (label, _, row) in &rows.role_params {
        assert!(!inside.contains(&row.ui), "{label} is outside it");
        assert_eq!(
            tree.node_by_id(&row.ui).role(),
            accesskit::Role::Group,
            "{label} is reported"
        );
    }
}

/// A face on a slot's tile sits under its part, `canvas/<slot>/<part>/face`,
/// and a swap of the part gives the face and its handles new node IDs, so a
/// screen reader does not read the new filter's face as the old one's
/// (module-faces.md, Its accessibility nodes).
#[test]
fn a_slots_face_sits_under_its_part_and_a_swap_gives_it_new_ids() {
    use crate::a11y::tree::{SlotPart, part_id};
    let (app, slot, _) = with_slot();
    let mut ui = crate::ui_test::Ui::with_app(app);
    let svf = part_id(slot, SlotPart::Module(filter::SVF.id)).with("face");
    let tree = ui.a11y_tree();
    assert_eq!(tree.node_by_id(&svf).role(), accesskit::Role::Group);
    assert_eq!(
        tree.node_by_id(&svf.clone().with("cutoff")).role(),
        accesskit::Role::Slider
    );
    let before = (ui.node_of(&svf), ui.node_of(&svf.clone().with("cutoff")));
    let _ = ui.app_mut().send(Message::SwapSlot {
        slot,
        to: SwapTarget::Module(filter::LADDER.kind()),
    });
    let ladder = part_id(slot, SlotPart::Module(filter::LADDER.id)).with("face");
    let tree = ui.a11y_tree();
    assert!(!tree.has_part_under(&svf), "the old part's face is gone");
    assert_eq!(tree.node_by_id(&ladder).role(), accesskit::Role::Group);
    let after = (ui.node_of(&ladder), ui.node_of(&ladder.clone().with("cutoff")));
    assert_ne!(after.0, before.0, "the face has a new node ID");
    assert_ne!(after.1, before.1, "and so does its handle");
}

/// A slot that holds a sub-patch is one tile: the part has none of its own,
/// and the sub-patch tile above does not count it (sub-patches.md, Slots).
#[test]
fn a_slots_sub_patch_part_has_no_tile_of_its_own() {
    let mut app = app_with(COMB_SLOT);
    let structure = app.session.patch_map.structure.tiles.values();
    let kinds: Vec<&str> = structure.map(|tile| tile.kind.as_str()).collect();
    assert!(kinds.contains(&"Sub-patch, 3 modules inside"), "{kinds:?}");
    app.show_level(&ModulePath::top(2));
    assert_eq!(titles(&app), ["in", "out", "Filter"]);
}

/// Several steps of a slot in a row come back one after the other, each with the
/// module ids it had, also when a part is a sub-patch: the older of two undone steps
/// knows none of the newer one's ids.
#[test]
fn slot_steps_in_a_row_come_back() {
    let sine = "Patch(version: 1, modules: [(id: 2, kind: \"core.osc.oscillator@1\")])";
    for sub_patch in [false, true] {
        let mut app = if sub_patch { app_with(COMB_SLOT) } else { app_of(sine) };
        let (slot, kinds) = if sub_patch {
            (inside(&app, 9), [&filter::LADDER.kind(), &filter::SVF.kind()])
        } else {
            let role = "core.role.source".to_string();
            let _ = app.send(Message::MakeSlot { module: 2, role });
            let slot = app.session.hierarchy.slot_of_part(kudelma_core::ModuleId(2)).unwrap().0;
            (slot, [&osc::ADDITIVE.kind(), &osc::OSCILLATOR.kind()])
        };
        for kind in kinds {
            let to = SwapTarget::Module(kind.to_string());
            let _ = app.send(Message::SwapSlot { slot, to });
            app.finish_all_fades();
        }
        // The patch, with the ids of its modules.
        let now = |app: &App| {
            let ids: Vec<_> = app.session.controller.graph().nodes().map(|(id, _)| id).collect();
            (ids, app.current_patch().to_ron().unwrap())
        };
        let end = now(&app);
        for _ in 0..2 {
            let mut before = Vec::new();
            while app.session.edits.history.undo_step().is_some() {
                before.push(now(&app));
                app.undo();
                app.finish_all_fades();
                let status = app.alerts.status();
                assert!(status.starts_with("Undo: "), "{status}");
            }
            assert!(before.len() >= 2);
            while let Some(want) = before.pop() {
                app.redo();
                app.finish_all_fades();
                assert_eq!(now(&app), want, "{}", app.alerts.status());
            }
            assert_eq!(now(&app), end);
        }
    }
}

/// A step grid drawn on a slot's tile is its part's: Set value… opens on
/// its cell, and the snapshot's target names the grid on the slot's tile
/// with a name that finds it again (control-channel.md, rule 10).
#[test]
fn set_value_on_a_slot_s_grid_names_it_on_the_slot_s_tile() {
    let text = r#"Patch(version: 1, modules: [
        (id: 2, kind: "test.sequence@1"),
        (id: 9, kind: "core.struct.slot@1", slot: Some(Slot(role: "core.role.source@1", part: Some(2)))),
    ])"#;
    let mut ui = crate::ui_test::Ui::with_app(app_with(text));
    ui.app_mut().pointer = crate::pointer::Pointer::new(true);
    ui.centre_on(9);
    ui.zoom_canvas(1.0);
    let widgets = test_modules::SEQUENCE.panel.widgets;
    let grid = widgets.iter().position(|w| w.data_slot() == Some("pattern")).unwrap();
    // A right-click on the value lane's fourth cell, then its Set value….
    let tile = ui.app().session.scene.module(9).expect("the slot's tile is drawn");
    let rect = tile.widget_bounds(grid).expect("the grid is placed");
    let kudelma_canvas::WidgetViewKind::Grid(view) = &tile.panel.widgets[grid].kind else {
        panic!("a step grid");
    };
    let cell = view
        .cell_rect(
            kudelma_canvas::GridPlace::new(kudelma_ui_core::Point::new(rect.x, rect.y), 0),
            2,
            3,
        )
        .center();
    let at = ui.canvas().to_window(cell);
    ui.move_to(at);
    for event in [
        kudelma_ui_core::PointerEvent::Pressed(kudelma_ui_core::PointerButton::Right),
        kudelma_ui_core::PointerEvent::Released(kudelma_ui_core::PointerButton::Right),
    ] {
        ui.step(&[crate::ui_test::Input::pointer(event)]);
    }
    let _ = ui.redraw();
    let menu = ui.app().menu_model().expect("the cell's menu");
    assert_eq!(menu.items[0].label, crate::menus::SET_CELL);
    ui.send(menu.items[0].message.clone().expect("it acts"));
    let _ = ui.redraw();
    let shown = ui.app().ui_snapshot().typed_field.expect("the cell's field is open");
    assert_eq!(shown.cell, Some([2, 3]));
    assert_eq!(shown.target, "9:pattern", "the slot's tile, by the slot's name");
    let app = ui.app();
    let graph = app.session.controller.graph();
    let found = crate::targets::find(graph, &app.session.hierarchy, 9, "pattern");
    assert_eq!(found, Ok(crate::targets::Part::Data(9, grid)));
    let found = crate::targets::find(graph, &app.session.hierarchy, 9, "data:pattern");
    assert_eq!(found, Ok(crate::targets::Part::Data(9, grid)));
}

/// The Swap menu lists the built-in parts by name, not by module ID, so a
/// rename of an ID never reorders it (ADR-0075).
#[test]
fn the_swap_menu_lists_modules_by_name() {
    let (app, slot, _) = with_slot();
    let modules: Vec<String> = app
        .swap_choices(slot)
        .into_iter()
        .filter(|c| matches!(c.to, SwapTarget::Module(_)))
        .map(|c| c.label)
        .collect();
    assert_eq!(modules, ["Gentle Filter", "Ladder", "Multimode Filter", "Slope Filter"]);
}
