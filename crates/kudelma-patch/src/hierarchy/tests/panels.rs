//! Designed panels in the live patch: every edit leaves each panel as
//! loading the saved file would.

use super::*;
use crate::slot::tests::SLOT_FILE;
use crate::{Mode, PanelKind};
use kudelma_modules::filter;

/// A Voice with a knob, a light, and a scope of its own, and the knob and
/// the light of a nested Env. Both have a designed panel.
pub(super) const DESIGNED: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Designed"),
    subpatches: {
        "voice": SubPatch(
            metadata: Metadata(name: "Voice"),
            modules: [
                PatchModule(id: 1, kind: "core.mod.envelope@1"),
                PatchModule(id: 2, kind: "core.display.scope@1"),
                PatchModule(id: 3, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128}),
                PatchModule(id: 4, kind: "core.struct.subpatch@1", subpatch: Some("env")),
                PatchModule(id: 5, kind: "core.struct.output@1", label: Some("out")),
            ],
            cables: [PatchCable(from: (2, "out"), to: (5, "in")), PatchCable(from: (3, "low_pass"), to: (2, "in"))],
            exposed: [
                Exposed(name: "Cutoff", module: 3, param: "cutoff"),
                Exposed(name: "Level", module: 1, display: "level"),
                Exposed(name: "Scope", module: 2, output: "out"),
                Exposed(name: "Attack", module: 4, param: "Attack"),
                Exposed(name: "Inner level", module: 4, display: "Level"),
            ],
            panel: Some(Panel(
                size: (20, 14),
                widgets: [
                    Widget(kind: HorizontalFader, at: (1, 1), bind: "Cutoff", caption: Some("Cut"), slot: Some(2)),
                    Widget(kind: Fader, at: (8, 0), bind: "Attack"),
                    Widget(kind: Light, at: (11, 0), bind: "Level"),
                    Widget(kind: Readout, at: (14, 0), bind: "Inner level"),
                    Widget(kind: Scope, at: (0, 8), bind: "Scope", size: Some((20, 6))),
                ],
                labels: [Label(at: (11, 3), text: "Hi")],
                frames: [Frame(at: (0, 0), size: (8, 4), title: Some("Filter"))],
            )),
        ),
        "env": SubPatch(
            metadata: Metadata(name: "Env"),
            modules: [PatchModule(id: 1, kind: "core.mod.envelope@1")],
            exposed: [
                Exposed(name: "Attack", module: 1, param: "attack"),
                Exposed(name: "Level", module: 1, display: "level"),
            ],
            panel: Some(Panel(size: (6, 3), widgets: [
                Widget(kind: Knob, at: (0, 0), bind: "Attack"),
                Widget(kind: Light, at: (3, 0), bind: "Level"),
            ])),
        ),
    },
    modules: [
        PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("voice")),
        PatchModule(id: 2, kind: "core.io.audio-out@1"),
        PatchModule(id: 3, kind: "core.clock.transport@1"),
    ],
    cables: [PatchCable(from: (1, "out"), to: (2, "in"))],
)"#;

/// The saved patch, checked to need no repair when it is loaded, and to load
/// and save the same.
fn saved(hierarchy: &Hierarchy, controller: &Controller) -> Patch {
    let patch = written(hierarchy, controller, &Metadata::default());
    assert_eq!(
        patch.clone().settle_panels(controller.registry()),
        [],
        "an edit leaves what loading gives"
    );
    let (again, reread) = load(&patch);
    assert_eq!(
        text(&written(&reread, &again, &Metadata::default())),
        text(&patch),
        "the saved file opens and saves the same"
    );
    patch
}

/// Syncs, commits, and saves.
pub(super) fn settled(hierarchy: &mut Hierarchy, controller: &mut Controller) -> Patch {
    hierarchy.sync(controller).unwrap();
    controller.commit().unwrap();
    super::surfaces::check(hierarchy, controller);
    saved(hierarchy, controller)
}

/// The panel of the definition `key`.
fn panel<'a>(patch: &'a Patch, key: &str) -> &'a DesignedPanel {
    patch.subpatches[key].panel.as_ref().expect("a designed panel")
}

/// The names of the widgets of the definition `key`, in file order.
fn names(patch: &Patch, key: &str) -> Vec<String> {
    panel(patch, key).widgets.iter().map(|w| w.bind.clone()).collect()
}

/// The Voice's path.
fn voice() -> ModulePath {
    ModulePath::top(1)
}

/// The name of a role, for a mode change.
fn role(kind: &str) -> String {
    kind.to_string()
}

/// A file with panels opens and saves the same, and needs no repair.
#[test]
fn a_designed_panel_round_trips() {
    let (mut controller, mut hierarchy) = load_text(DESIGNED);
    let before = Patch::from_ron(DESIGNED).unwrap();
    let after = settled(&mut hierarchy, &mut controller);
    for key in ["voice", "env"] {
        assert_eq!(panel(&after, key), panel(&before, key));
    }
    assert_eq!(
        hierarchy.panel_at(&voice()),
        before.subpatches["voice"].panel.as_ref(),
        "and the editor reads it"
    );
}

/// Expose puts a widget at the first free place of a designed panel, and
/// Unexpose takes it away, on every surface above too. Nothing else moves.
#[test]
fn expose_and_unexpose_change_one_widget() {
    let (mut controller, mut hierarchy) = load_text(DESIGNED);
    let before = saved(&hierarchy, &controller);
    let resonance = ItemRef::param("resonance");
    hierarchy.expose(controller.graph(), &voice(), 3, &resonance).unwrap();
    let patch = settled(&mut hierarchy, &mut controller);
    let widget = panel(&patch, "voice").widget("Resonance").expect("a widget");
    assert_eq!((widget.kind, widget.at), (PanelKind::Knob, (17, 0)));
    assert!(hierarchy.unexpose(&voice(), 3, &resonance));
    assert_eq!(settled(&mut hierarchy, &mut controller), before);
    assert!(hierarchy.unexpose(&voice().child(4), 1, &ItemRef::param("attack")));
    let patch = settled(&mut hierarchy, &mut controller);
    assert_eq!(names(&patch, "env"), ["Level"]);
    assert_eq!(names(&patch, "voice"), ["Cutoff", "Level", "Inner level", "Scope"]);
}

/// Exposing alone keeps a surface that lays itself out laying itself out.
#[test]
fn exposing_alone_designs_no_panel() {
    let mut patch = Patch::from_ron(DESIGNED).unwrap();
    for definition in patch.subpatches.values_mut() {
        definition.panel = None;
    }
    let (mut controller, mut hierarchy) = load(&patch);
    hierarchy
        .expose(controller.graph(), &voice(), 3, &ItemRef::param("resonance"))
        .unwrap();
    let patch = settled(&mut hierarchy, &mut controller);
    assert!(patch.subpatches.values().all(|d| d.panel.is_none()));
    assert!(!text(&patch).contains("panel"));
}

/// A full panel refuses one more item, with the reason, and changes nothing.
/// An item that is there already is no refusal.
#[test]
fn a_full_panel_refuses_expose() {
    let mut patch = Patch::from_ron(DESIGNED).unwrap();
    let panel = patch.subpatches.get_mut("voice").unwrap().panel.as_mut().unwrap();
    let scope = panel.widgets.iter_mut().find(|w| w.bind == "Scope").unwrap();
    (scope.at, scope.size) = ((0, 0), Some((64, 64)));
    panel.widgets.rotate_right(1);
    let (mut controller, mut hierarchy) = load(&patch);
    let before = settled(&mut hierarchy, &mut controller);
    assert!(before.subpatches["voice"].panel.as_ref().unwrap().size.1 > 64);
    let graph = controller.graph();
    for item in [ItemRef::param("resonance"), ItemRef::display("level")] {
        let module = if item.kind == ItemKind::Param { 3 } else { 1 };
        hierarchy.unexpose(&voice(), 1, &ItemRef::display("level"));
        assert_eq!(
            hierarchy.expose(graph, &voice(), module, &item),
            Err(PANEL_FULL.to_string())
        );
    }
    assert_eq!(
        hierarchy.expose(graph, &voice(), 3, &ItemRef::param("cutoff")),
        Ok("Cutoff".to_string())
    );
}

/// An edit that is not about the panel is never refused for a full one: the
/// panel grows, and the edit says so once. Making a select puts Member on it.
#[test]
fn a_select_grows_a_full_panel_and_says_so() {
    let mut patch = Patch::from_ron(DESIGNED).unwrap();
    let voice = patch.subpatches.get_mut("voice").unwrap();
    voice.exposed.retain(|e| e.name == "Scope");
    voice.panel = Some(
        ron::from_str(r#"Panel(size: (64, 64), widgets: [Widget(kind: Scope, bind: "Scope", size: Some((64, 64)))])"#)
            .unwrap(),
    );
    let (mut controller, mut hierarchy) = load(&patch);
    settled(&mut hierarchy, &mut controller);
    assert_eq!(hierarchy.take_panel_notes(), [""; 0], "full is not past the end");
    hierarchy
        .set_mode(controller.graph(), ModuleId(1), Mode::Select, &role)
        .unwrap();
    let patch = settled(&mut hierarchy, &mut controller);
    assert_eq!(panel(&patch, "voice").size, (64, 67));
    assert_eq!(
        hierarchy.take_panel_notes(),
        ["The Voice panel is now taller than 64 rows."]
    );
    settled(&mut hierarchy, &mut controller);
    assert_eq!(hierarchy.take_panel_notes(), [""; 0], "said once");
}

/// An item with no room at all is said once, and not when the patch it was
/// saved in is opened.
#[test]
fn an_item_with_no_room_is_said_once() {
    let (mut controller, mut hierarchy) = load(&crowded());
    for _ in 0..2 {
        hierarchy.sync(&mut controller).unwrap();
        assert_eq!(hierarchy.take_panel_notes(), [""; 0], "Cutoff had none already");
    }
    hierarchy
        .set_mode(controller.graph(), ModuleId(1), Mode::Select, &role)
        .unwrap();
    hierarchy.sync(&mut controller).unwrap();
    assert_eq!(
        hierarchy.take_panel_notes(),
        ["The Voice panel has no room for \"member\"."]
    );
    hierarchy.sync(&mut controller).unwrap();
    assert_eq!(hierarchy.take_panel_notes(), [""; 0], "said once");
}

/// [`DESIGNED`] with a Voice panel that scopes fill to row 255, so Cutoff has
/// no room.
fn crowded() -> Patch {
    let mut patch = Patch::from_ron(DESIGNED).unwrap();
    let voice = patch.subpatches.get_mut("voice").unwrap();
    voice.exposed.retain(|e| e.name == "Cutoff");
    let mut panel = DesignedPanel {
        size: (64, 255),
        ..DesignedPanel::default()
    };
    for (index, height) in [64, 64, 64, 63].into_iter().enumerate() {
        let name = format!("Scope {index}");
        panel.widgets.push(crate::PanelWidget {
            at: (0, 64 * index as i64),
            size: Some((64, height)),
            bind: name.clone(),
            ..ron::from_str(r#"Widget(kind: Scope, bind: "Scope")"#).unwrap()
        });
        voice.exposed.push(Exposed {
            hover: None,
            name,
            module: 2,
            item: ItemRef::output("out"),
            range: None,
            grid: None,
        });
    }
    voice.panel = Some(panel);
    patch
}

/// Renaming the sub-patch, or an item its panel has no room for, says
/// nothing: nothing outgrew the panel. Nor does collapsing the module behind
/// it, which keeps the item's name.
#[test]
fn a_rename_or_a_collapse_says_nothing_of_a_full_panel() {
    let (mut controller, mut hierarchy) = load(&crowded());
    let said = |hierarchy: &mut Hierarchy, controller: &mut Controller| {
        hierarchy.sync(controller).unwrap();
        hierarchy.take_panel_notes()
    };
    assert_eq!(said(&mut hierarchy, &mut controller), [""; 0]);
    let key = hierarchy.instances[&voice()].key.clone();
    hierarchy.definitions.get_mut(&key).unwrap().metadata.name = "Lead".into();
    assert_eq!(said(&mut hierarchy, &mut controller), [""; 0], "the sub-patch");
    hierarchy.rename_item(&voice(), "Cutoff", "Tone");
    assert_eq!(said(&mut hierarchy, &mut controller), [""; 0], "the item");
    let filter = hierarchy.id_at(&voice(), 3).unwrap().0;
    hierarchy.collapse(controller.graph(), &voice(), &[filter]).unwrap();
    assert_eq!(said(&mut hierarchy, &mut controller), [""; 0], "the module behind it");
}

/// Inserting a file whose panel has no room for an item says it in the
/// repair note, and the next sync does not say it again.
#[test]
fn an_inserted_panel_with_no_room_is_said_once() {
    let (mut controller, mut hierarchy) = load_text(DESIGNED);
    let crowded = crowded();
    for _ in 0..2 {
        let inserted = hierarchy
            .insert_definition(
                &mut controller,
                &ModulePath::root(),
                crowded.subpatches["voice"].clone(),
                crowded.subpatches.clone(),
                None,
                None,
                Vec::new(),
            )
            .unwrap();
        let notes: Vec<String> = inserted.notes.iter().map(ToString::to_string).collect();
        assert!(
            notes.join(" ").contains("there was no room for \"Cutoff\""),
            "{notes:?}"
        );
        hierarchy.sync(&mut controller).unwrap();
        assert_eq!(hierarchy.take_panel_notes(), [""; 0]);
    }
}

/// Inserting a file with thousands of items that have no room says a few.
#[test]
fn an_inserted_panel_with_thousands_too_many_says_a_few() {
    let (mut controller, mut hierarchy) = load_text(DESIGNED);
    let mut file = crowded();
    let voice = file.subpatches.get_mut("voice").unwrap();
    voice.exposed.extend((0..5_000).map(|index| Exposed {
        hover: None,
        name: format!("Light {index}"),
        module: 1,
        item: ItemRef::display("level"),
        range: None,
        grid: None,
    }));
    let inserted = hierarchy
        .insert_definition(
            &mut controller,
            &ModulePath::root(),
            file.subpatches["voice"].clone(),
            file.subpatches.clone(),
            None,
            None,
            Vec::new(),
        )
        .unwrap();
    let notes: Vec<String> = inserted.notes.iter().map(ToString::to_string).collect();
    assert!(notes.join(" ").len() < 600, "{notes:?}");
    hierarchy.sync(&mut controller).unwrap();
    assert_eq!(hierarchy.take_panel_notes(), [""; 0]);
}

/// Thousands of items that find no room in one edit make three lines and a
/// count.
#[test]
fn thousands_with_no_room_are_counted() {
    let (mut controller, mut hierarchy) = load(&crowded());
    hierarchy.sync(&mut controller).unwrap();
    let _ = hierarchy.take_panel_notes();
    let key = hierarchy.instances[&voice()].key.clone();
    let exposed = &mut hierarchy.definitions.get_mut(&key).unwrap().exposed;
    for index in 0..5_000 {
        exposed.push(Exposed {
            hover: None,
            name: format!("Light {index}"),
            module: 1,
            item: ItemRef::display("level"),
            range: None,
            grid: None,
        });
    }
    hierarchy.sync(&mut controller).unwrap();
    let notes = hierarchy.take_panel_notes();
    assert_eq!(notes.len(), 4);
    assert_eq!(notes[0], "The Voice panel has no room for \"Light 0\".");
    assert_eq!(notes[3], "And 4997 more.");
    hierarchy.sync(&mut controller).unwrap();
    assert_eq!(hierarchy.take_panel_notes(), [""; 0], "said once");
}

/// Collapse and dissolve keep the panel around them as it is: the items keep
/// their names on this surface.
#[test]
fn collapse_and_dissolve_keep_the_panel() {
    let (mut controller, mut hierarchy) = load_text(DESIGNED);
    let before = panel(&saved(&hierarchy, &controller), "voice").clone();
    let members: Vec<u32> = [1, 2, 4]
        .iter()
        .map(|lid| hierarchy.id_at(&voice(), *lid).unwrap().0)
        .collect();
    let made = hierarchy.collapse(controller.graph(), &voice(), &members).unwrap();
    let patch = settled(&mut hierarchy, &mut controller);
    assert_eq!(panel(&patch, "voice"), &before);
    assert!(
        patch.subpatches["sub-patch"].panel.is_none(),
        "a new one lays itself out"
    );
    hierarchy.dissolve(controller.graph(), made.instance).unwrap();
    assert_eq!(panel(&settled(&mut hierarchy, &mut controller), "voice"), &before);
    let env = hierarchy.id_at(&voice(), 4).or_else(|| {
        let level = hierarchy
            .ids()
            .paths()
            .find(|(p, _)| hierarchy.key_at(p) == Some("env"));
        level.map(|(_, id)| id)
    });
    hierarchy.dissolve(controller.graph(), env.unwrap()).unwrap();
    assert_eq!(panel(&settled(&mut hierarchy, &mut controller), "voice"), &before);
}

/// A single sub-patch made a layer keeps its panel outside, and its one
/// member has the same one. Made single again, the panel is as before.
#[test]
fn single_to_layer_and_back_keeps_the_panel() {
    let (mut controller, mut hierarchy) = load_text(DESIGNED);
    let before = panel(&saved(&hierarchy, &controller), "voice").clone();
    for mode in [Mode::Layer, Mode::Single] {
        hierarchy
            .set_mode(controller.graph(), ModuleId(1), mode, &role)
            .unwrap();
        let patch = settled(&mut hierarchy, &mut controller);
        assert_eq!(panel(&patch, "voice"), &before, "{mode:?}");
        if mode == Mode::Layer {
            assert_eq!(panel(&patch, "voice member"), &before);
        }
    }
}

/// A select's Member control gets a widget on a designed panel, which is
/// saved though the file never holds the item. It goes with the mode.
#[test]
fn a_select_puts_its_member_control_on_the_panel() {
    let (mut controller, mut hierarchy) = load_text(DESIGNED);
    hierarchy
        .set_mode(controller.graph(), ModuleId(1), Mode::Select, &role)
        .unwrap();
    let patch = settled(&mut hierarchy, &mut controller);
    assert!(panel(&patch, "voice").widget("member").is_some());
    assert!(patch.subpatches["voice"].exposed.iter().all(|e| e.name != "member"));
    hierarchy
        .set_mode(controller.graph(), ModuleId(1), Mode::Single, &role)
        .unwrap();
    let patch = settled(&mut hierarchy, &mut controller);
    assert!(panel(&patch, "voice").widget("member").is_none());
}

/// An item renamed to make way for the Member control keeps its widget, its
/// spread, and its place on the surface outside, the top level's too.
#[test]
fn a_rename_is_followed_everywhere() {
    let text = DESIGNED.replace("\"Cutoff\"", "\"member\"").replace(
        "    cables: [PatchCable(from: (1, \"out\"), to: (2, \"in\"))],\n)",
        r#"
            cables: [PatchCable(from: (1, "out"), to: (2, "in"))],
            exposed: [Exposed(name: "Outside", module: 1, param: "member")],
            panel: Some(Panel(size: (3, 3), widgets: [Widget(kind: Knob, bind: "Outside")])),
        )"#,
    );
    let (mut controller, mut hierarchy) = load_text(&text);
    hierarchy.set_spread(ModuleId(1), "member", 0.5);
    hierarchy
        .set_mode(controller.graph(), ModuleId(1), Mode::Select, &role)
        .unwrap();
    let patch = settled(&mut hierarchy, &mut controller);
    let widget = panel(&patch, "voice").widget("member 2").expect("the widget follows");
    assert_eq!((widget.at, widget.caption.as_deref()), ((1, 1), Some("Cut")));
    assert_eq!(patch.exposed[0].item, ItemRef::param("member 2"));
    assert_eq!(patch.panel.unwrap().widgets[0].bind, "Outside");

    let (_, mut hierarchy) = load_text(DESIGNED);
    hierarchy.set_spread(ModuleId(1), "Cutoff", 0.5);
    hierarchy.rename_item(&voice(), "Cutoff", "Tone");
    let definition = hierarchy.definition_at(&voice()).unwrap();
    assert_eq!(definition.modes.spread.get("Tone"), Some(&0.5));
    hierarchy.rename_item(&voice().child(4), "Level", "Glow");
    let definition = hierarchy.definition_at(&voice()).unwrap();
    assert_eq!(definition.exposed[4].item, ItemRef::display("Glow"));
    assert_eq!(definition.exposed[4].name, "Inner level", "the outer name is its own");
}

/// Making a slot of a module with one exposed parameter keeps that widget and
/// all the others, and so does dissolving it. (`a_slot_exposes_no_displays`
/// checks the displays a slot takes off.)
#[test]
fn a_slot_keeps_the_panel_matched() {
    let (mut controller, mut hierarchy) = load_text(DESIGNED);
    let filter = hierarchy.id_at(&voice(), 3).unwrap();
    let made = hierarchy
        .make_slot(controller.graph(), filter, &kudelma_core::roles::FILTER)
        .unwrap();
    let patch = settled(&mut hierarchy, &mut controller);
    assert_eq!(names(&patch, "voice").len(), 5);
    hierarchy.dissolve_slot(controller.graph(), made.slot).unwrap();
    let patch = settled(&mut hierarchy, &mut controller);
    assert_eq!(names(&patch, "voice").len(), 5);
}

/// A part swapped two levels down: the outer surface's widgets stay as they
/// are, and so does one right beside.
#[test]
fn a_swap_inside_moves_no_widget_outside() {
    let mut patch = Patch::from_ron(SLOT_FILE).unwrap();
    let voice = patch.subpatches.get_mut("voice").unwrap();
    voice.panel = Some(ron::from_str(r#"Panel(size: (3, 3), widgets: [Widget(kind: Knob, bind: "cutoff")])"#).unwrap());
    let mut outer = SubPatch::new("Outer");
    outer.modules.push(PatchModule {
        subpatch: Some("voice".into()),
        ..PatchModule::new(1, SUBPATCH_KIND)
    });
    outer.modules.push(PatchModule::new(2, filter::SVF.kind()));
    for (name, module, param) in [("A", 1, "cutoff"), ("B", 2, "cutoff")] {
        outer.exposed.push(Exposed {
            hover: None,
            name: name.into(),
            module,
            item: ItemRef::param(param),
            range: None,
            grid: None,
        });
    }
    outer.panel = Some(
        ron::from_str(
            r#"Panel(size: (6, 3), widgets: [
                Widget(kind: Knob, at: (0, 0), bind: "A"),
                Widget(kind: Knob, at: (3, 0), bind: "B"),
            ])"#,
        )
        .unwrap(),
    );
    patch.subpatches.insert("outer".into(), outer);
    for module in patch.modules.iter_mut().filter(|m| m.subpatch.is_some()) {
        module.subpatch = Some("outer".into());
        module.params.clear();
    }
    patch.cables.clear();
    let (mut controller, mut hierarchy) = load(&patch);
    let before = settled(&mut hierarchy, &mut controller);
    let slot = hierarchy
        .ids()
        .paths()
        .find(|(p, _)| hierarchy.slots.contains_key(p))
        .map(|(_, id)| id)
        .unwrap();
    hierarchy
        .swap_to_module(&mut controller, &|_| Layout::default(), slot, &filter::ONEPOLE.kind())
        .unwrap();
    hierarchy.sync(&mut controller).unwrap();
    for level in [ModulePath::top(2), ModulePath::top(2).child(1)] {
        let key = hierarchy.key_at(&level).unwrap().to_string();
        assert_eq!(
            hierarchy.panel_at(&level),
            before.subpatches[&key].panel.as_ref(),
            "{key}"
        );
    }
}

/// Deleting a module behind a declared role's item always works, and takes
/// the widget with it. Putting the snapshot back brings both back.
#[test]
fn a_module_behind_a_role_item_can_go_and_come_back() {
    let mut patch = Patch::from_ron(SLOT_FILE).unwrap();
    let mut comb = patch.subpatches.remove("comb").unwrap();
    comb.panel = Some(ron::from_str(r#"Panel(size: (3, 3), widgets: [Widget(kind: Knob, bind: "cutoff")])"#).unwrap());
    patch.subpatches.clear();
    patch.subpatches.insert("comb".into(), comb);
    patch.modules = vec![PatchModule {
        subpatch: Some("comb".into()),
        ..PatchModule::new(2, SUBPATCH_KIND)
    }];
    patch.cables.clear();
    let (mut controller, mut hierarchy) = load(&patch);
    let before = settled(&mut hierarchy, &mut controller);
    let snapshot = hierarchy.clone();
    let filter = hierarchy.id_at(&ModulePath::top(2), 3).unwrap();
    let removed = hierarchy.remove(controller.graph(), filter);
    hierarchy.sync_without(&mut controller, &removed.modules).unwrap();
    assert!(names(&written(&hierarchy, &controller, &Metadata::default()), "comb").is_empty());
    // The cables come back with the graph, which is the app's part.
    hierarchy.restore(&snapshot);
    let after = settled(&mut hierarchy, &mut controller);
    assert_eq!(after.subpatches["comb"].exposed, before.subpatches["comb"].exposed);
    assert_eq!(panel(&after, "comb"), panel(&before, "comb"));
}

/// The front panel of a file opened on its own is kept, follows a module
/// collapsed out of the top level, and is still there when the file is
/// opened again. A widget goes with the module behind it.
#[test]
fn the_front_panel_travels_with_the_file() {
    let file = r#"Patch(
        version: 1,
        modules: [
            PatchModule(id: 1, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128}),
            PatchModule(id: 2, kind: "core.mod.envelope@1"),
            PatchModule(id: 3, kind: "core.clock.transport@1"),
        ],
        exposed: [
            Exposed(name: "Tone", module: 1, param: "cutoff"),
            Exposed(name: "Glow", module: 2, display: "level"),
        ],
        panel: Some(Panel(size: (9, 4), widgets: [
            Widget(kind: Fader, at: (4, 1), bind: "Tone"),
            Widget(kind: Light, at: (0, 0), bind: "Glow"),
        ], labels: [Label(at: (0, 3), text: "Front")])),
    )"#;
    let mut want = Patch::from_ron(file).unwrap();
    want.settle_panels(&kudelma_modules::registry());
    let (mut controller, mut hierarchy) = load_text(file);
    assert_eq!(settled(&mut hierarchy, &mut controller).panel, want.panel);
    let made = hierarchy
        .collapse(controller.graph(), &ModulePath::root(), &[1])
        .unwrap();
    let patch = settled(&mut hierarchy, &mut controller);
    assert_eq!(patch.panel, want.panel, "after a collapse");
    assert_eq!(patch.exposed[0].module, hierarchy.path_of(made.instance).last());
    let (mut controller, mut hierarchy) = load(&patch);
    assert_eq!(settled(&mut hierarchy, &mut controller).panel, want.panel, "reopened");
    let removed = hierarchy.remove(controller.graph(), ModuleId(2));
    hierarchy.sync_without(&mut controller, &removed.modules).unwrap();
    controller.remove_module(ModuleId(2)).unwrap();
    let patch = settled(&mut hierarchy, &mut controller);
    assert_eq!(patch.panel.unwrap().widgets.len(), 1);
}

/// A sync that changes no panel leaves the definitions as they are, so no
/// surface is looked at again.
#[test]
fn a_sync_that_changes_no_panel_reads_no_surface_again() {
    let (mut controller, mut hierarchy) = load(&Patch::from_ron(DESIGNED).unwrap());
    hierarchy.sync(&mut controller).unwrap();
    let read = hierarchy.surface_map(ModuleId(1));
    hierarchy.sync(&mut controller).unwrap();
    assert!(std::sync::Arc::ptr_eq(&read, &hierarchy.surface_map(ModuleId(1))));
}
