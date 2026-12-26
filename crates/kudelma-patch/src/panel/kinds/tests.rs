use super::*;
use crate::{FlatIds, Hierarchy, ModulePath};
use kudelma_core::{Controller, EngineConfig, EngineParts, ModuleId, create_engine};
use kudelma_modules::{display, env, filter, voice};
use std::path::PathBuf;

/// The facts of parameter, display, or output `item` of the module `kind`.
fn module(kind: &str, item: &ItemRef) -> ItemFacts {
    ItemFacts::of(kudelma_modules::registry().get(kind).unwrap(), item)
}

/// Loads `patch` into an engine, with its hierarchy.
fn load(patch: &Patch) -> (Controller, Hierarchy) {
    let EngineParts { mut controller, .. } = create_engine(kudelma_modules::registry(), EngineConfig::default());
    let mut ids = FlatIds::new();
    patch.load_with_ids(&mut controller, &mut ids).expect("the patch loads");
    let hierarchy = Hierarchy::from_patch(patch, controller.graph(), ids, controller.registry()).unwrap();
    (controller, hierarchy)
}

/// Every example patch that holds a sub-patch.
fn examples() -> Vec<Patch> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut found = Vec::new();
    for folder in ["patch-library/patches", "examples/held", "examples/dev"] {
        let folder = root.join(folder);
        let entries = std::fs::read_dir(&folder).unwrap_or_else(|e| panic!("{}: {e}", folder.display()));
        for entry in entries {
            let path = entry.unwrap_or_else(|e| panic!("{}: {e}", folder.display())).path();
            if path.extension().is_none_or(|e| e != "ron") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            let patch = Patch::from_ron(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            if !patch.subpatches.is_empty() {
                found.push(patch);
            }
        }
    }
    found
}

/// Checks that the file and the live patch agree on every exposed item of
/// `patch`, and returns how many there were.
fn agree(patch: &Patch) -> usize {
    let (controller, mut hierarchy) = load(patch);
    hierarchy.refresh_member_entries();
    let registry = controller.registry();
    let mut checked = 0;
    for (path, id) in hierarchy.ids().paths() {
        let Some(key) = hierarchy.key_at(path) else { continue };
        let file = patch.item_facts(registry, key);
        let live = hierarchy.surface_items(path);
        assert_eq!(file.len(), live.len(), "{key}: the same items");
        for ((name, facts), exposed) in file.iter().zip(live) {
            assert_eq!(*name, exposed.name, "{key}: in the same order");
            let live = hierarchy.item_facts(controller.graph(), path, exposed);
            assert_eq!(*facts, live, "{key}: {name} (tile {})", id.0);
            assert_eq!(facts.size(&facts.own), live.size(&live.own), "{key}: {name}");
            checked += 1;
        }
    }
    checked
}

/// A file and the live patch give the same widget and the same size for
/// every exposed item of the example patches.
#[test]
fn the_file_and_the_live_patch_agree_on_the_examples() {
    let examples = examples();
    assert!(!examples.is_empty(), "there are examples with sub-patches");
    assert!(examples.iter().map(agree).sum::<usize>() > 0);
}

/// They agree on what the examples do not hold too: displays, a nested
/// surface shown as another widget, a select's Member control, a slot, and
/// a module this build does not have.
#[test]
fn the_file_and_the_live_patch_agree_on_every_shape() {
    let patch = Patch::from_ron(
        r#"Patch(
            version: 1,
            subpatches: {
                "outer": SubPatch(
                    modules: [
                        PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("inner")),
                        PatchModule(id: 2, kind: "core.mod.envelope@1"),
                        PatchModule(id: 3, kind: "core.none.such@1", params: {"x": 1.0}),
                        PatchModule(id: 4, kind: "core.struct.subpatch@1", subpatch: Some("pick")),
                        PatchModule(id: 5, kind: "core.struct.slot@1",
                            slot: Some(Slot(role: "core.role.filter@1"))),
                    ],
                    exposed: [
                        Exposed(name: "Cutoff", module: 1, param: "Cutoff"),
                        Exposed(name: "Scope", module: 1, output: "Scope"),
                        Exposed(name: "Level", module: 2, display: "level"),
                        Exposed(name: "Mode", module: 2, param: "mode"),
                        Exposed(name: "Lost", module: 3, param: "x"),
                        Exposed(name: "Member", module: 4, param: "member"),
                        Exposed(name: "Slot cutoff", module: 5, param: "cutoff"),
                    ],
                ),
                "inner": SubPatch(
                    modules: [
                        PatchModule(id: 1, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128}),
                        PatchModule(id: 2, kind: "core.display.scope@1"),
                    ],
                    exposed: [
                        Exposed(name: "Cutoff", module: 1, param: "cutoff"),
                        Exposed(name: "Scope", module: 2, output: "out"),
                    ],
                    panel: Some(Panel(widgets: [
                        Widget(kind: Fader, bind: "Cutoff"),
                        Widget(kind: Meter, bind: "Scope"),
                    ])),
                ),
                "pick": SubPatch(
                    mode: Select,
                    members: [1],
                    modules: [PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("one"))],
                ),
                "one": SubPatch(
                    modules: [PatchModule(id: 1, kind: "core.struct.output@1", label: Some("out"))],
                ),
            },
            modules: [PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("outer"))],
        )"#,
    )
    .unwrap();
    assert_eq!(agree(&patch), 10);
    let facts: BTreeMap<_, _> = patch
        .item_facts(&kudelma_modules::registry(), "outer")
        .into_iter()
        .collect();
    assert_eq!(
        facts["Cutoff"].own,
        WidgetKind::Fader {
            vertical: true,
            meters: None
        },
        "a nested item takes the widget it has on that surface"
    );
    assert_eq!(facts["Scope"].own, WidgetKind::Meter);
    assert_eq!(facts["Lost"].own, WidgetKind::Knob);
    assert_eq!(facts["Slot cutoff"].own, WidgetKind::Knob);
}

/// A sub-patch that contains itself, which no file that plays does, ends.
#[test]
fn a_loop_of_definitions_ends() {
    let patch = Patch::from_ron(
        r#"Patch(
            version: 1,
            subpatches: {"a": SubPatch(
                modules: [PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("a"))],
                exposed: [Exposed(name: "X", module: 1, param: "X")],
                panel: Some(Panel()),
            )},
        )"#,
    )
    .unwrap();
    let registry = kudelma_modules::registry();
    assert_eq!(patch.item_facts(&registry, "a")[0].1.own, WidgetKind::Knob);
    assert_eq!(patch.clone().settle_panels(&registry).len(), 1);
}

/// Show as: a number takes the number widgets and nothing from another
/// group.
#[test]
fn a_number_shows_as_a_number() {
    let cutoff = module(filter::SVF.id, &ItemRef::param("cutoff"));
    for kind in [
        PanelKind::Knob,
        PanelKind::Fader,
        PanelKind::HorizontalFader,
        PanelKind::Number,
    ] {
        assert!(cutoff.shown_as(kind).is_some(), "{kind:?}");
    }
    for kind in [
        PanelKind::Toggle,
        PanelKind::Select,
        PanelKind::Button,
        PanelKind::Light,
        PanelKind::Scope,
        PanelKind::Unknown,
    ] {
        assert_eq!(cutoff.shown_as(kind), None, "{kind:?}");
    }
}

/// A display value takes the display widgets, an output the two that show a
/// signal, and a trigger its light only.
#[test]
fn a_display_shows_as_a_display() {
    let level = module(env::ENVELOPE.id, &ItemRef::display("level"));
    for kind in [PanelKind::Light, PanelKind::Readout, PanelKind::Meter] {
        assert!(level.shown_as(kind).is_some(), "{kind:?}");
    }
    assert_eq!(level.shown_as(PanelKind::Scope), None);
    let scope = module(display::SCOPE.id, &ItemRef::output("out"));
    assert_eq!(scope.own, WidgetKind::Scope);
    assert_eq!(scope.shown_as(PanelKind::Meter), Some(WidgetKind::Meter));
    assert_eq!(scope.shown_as(PanelKind::Light), None);
    let registry = kudelma_modules::registry();
    let trigger = registry
        .iter()
        .flat_map(|d| d.displays.iter().map(move |s| (d, s)))
        .find(|(_, s)| s.kind == kudelma_core::DisplayKind::Trigger);
    let (descriptor, spec) = trigger.expect("a module has a trigger light");
    let facts = ItemFacts::of(descriptor, &ItemRef::display(spec.name));
    assert_eq!(facts.shown_as(PanelKind::Readout), None);
    assert_eq!(facts.shown_as(PanelKind::Light), Some(WidgetKind::Light));
}

/// Every parameter, display, and output in the registry is its own widget,
/// and what a saved panel can show has a size that the widget has.
#[test]
fn every_item_shows_as_its_own_widget() {
    let registry = kudelma_modules::registry();
    for d in registry.iter() {
        let items = d
            .params
            .iter()
            .map(|p| ItemRef::param(p.name))
            .chain(d.displays.iter().map(|s| ItemRef::display(s.name)))
            .chain(d.outputs.iter().map(|o| ItemRef::output(o.name)));
        for item in items {
            let facts = ItemFacts::of(d, &item);
            let kind = kind_of(&facts.own);
            assert_ne!(kind, PanelKind::Unknown, "{}: {item}", d.id);
            assert_eq!(facts.shown_as(kind), Some(facts.own), "{}: {item}", d.id);
            for &(_, kind) in PanelKind::NAMES {
                let Some(shown) = facts.shown_as(kind) else { continue };
                let (w, h) = facts.size(&shown);
                assert!(w > 0 && h > 0 && w <= 64 && h <= 64, "{}: {item} as {kind:?}", d.id);
            }
        }
    }
}

/// Named choices show as a select list for any number, never as a row of
/// buttons (ui-layer.md, rule 9), whatever the module's own widget is.
#[test]
fn choices_show_as_a_select_list() {
    let mut facts = module(voice::MERGE.id, &ItemRef::param("mode"));
    assert_eq!(facts.choices, 5);
    assert_eq!(facts.own, WidgetKind::Select);
    for choices in [2, 4, 5, 6] {
        facts.choices = choices;
        facts.values = choices;
        assert!(facts.shown_as(PanelKind::Select).is_some(), "{choices} choices");
        assert!(facts.shown_as(PanelKind::Knob).is_none(), "{choices} choices");
    }
}

/// A choice of exactly two names, neither held back, shows as a two-way
/// box or a select list, and is saved as `TwoWay`. Three names, or a
/// number, never show as one (panel-widgets.md, Two-way box, On a
/// surface).
#[test]
fn two_names_show_as_a_two_way_box() {
    let two_way = &kudelma_modules::test_modules::TWO_WAY;
    let time_mode = ItemFacts::of(two_way, &ItemRef::param("time_mode"));
    assert_eq!(kind_of(&time_mode.own), PanelKind::TwoWay);
    assert_eq!(time_mode.shown_as(PanelKind::TwoWay), Some(WidgetKind::TwoWay));
    assert_eq!(time_mode.shown_as(PanelKind::Select), Some(WidgetKind::Select));
    let shape = ItemFacts::of(two_way, &ItemRef::param("shape"));
    assert_eq!(shape.shown_as(PanelKind::TwoWay), None, "three names");
    let merge = module(voice::MERGE.id, &ItemRef::param("mode"));
    assert_eq!(merge.shown_as(PanelKind::TwoWay), None, "five names");
    let cutoff = module(filter::SVF.id, &ItemRef::param("cutoff"));
    assert_eq!(cutoff.shown_as(PanelKind::TwoWay), None, "a number");
    assert_eq!(PanelKind::TwoWay.name(), "TwoWay");
    assert_eq!(PanelKind::named("TwoWay"), PanelKind::TwoWay);
}

/// The tile a module id stands for, for the messages above.
#[test]
fn a_path_that_is_no_instance_has_no_items() {
    let (_, hierarchy) = load(&Patch::new("Empty"));
    assert!(hierarchy.surface_items(&ModulePath::top(9)).is_empty());
    assert!(hierarchy.panel_at(&ModulePath::root()).is_none());
    assert!(hierarchy.exposed_items(ModuleId(9)).next().is_none());
}

/// An example with no hand-made panel opens with nothing put right and saves
/// with none. Euclidean rings carries its built-in's designed panel, so it is
/// left out here.
#[test]
fn an_example_without_a_panel_saves_without_one() {
    let designed = |patch: &Patch| patch.panel.is_some() || patch.subpatches.values().any(|sub| sub.panel.is_some());
    for patch in examples().into_iter().filter(|patch| !designed(patch)) {
        let (mut controller, mut hierarchy) = load(&patch);
        hierarchy.sync(&mut controller).unwrap();
        assert!(hierarchy.take_panel_notes().is_empty(), "{}", patch.metadata.name);
        let saved = hierarchy.unflatten(controller.graph(), |_| crate::Layout::default());
        for text in [patch.to_ron().unwrap(), saved.to_ron().unwrap()] {
            assert!(
                !text.contains("panel:") && !text.contains("front:"),
                "{}",
                patch.metadata.name
            );
        }
    }
}

/// The file finds the module behind each of 5,000 items by an index, not by
/// looking at every module for each.
#[test]
fn the_modules_behind_many_items_are_found_by_an_index() {
    const COUNT: u32 = 5_000;
    let mut many = crate::SubPatch::new("Many");
    for id in 1..=COUNT {
        many.modules.push(crate::PatchModule::new(id, filter::SVF.kind()));
        many.exposed.push(Exposed {
            hover: None,
            name: format!("Cutoff {id}"),
            module: id,
            item: ItemRef::param("cutoff"),
            range: None,
            grid: None,
        });
    }
    let mut patch = Patch::new("P");
    patch.subpatches.insert("many".to_string(), many);
    LOOKED.with(|looked| looked.set(0));
    let items = patch.item_facts(&kudelma_modules::registry(), "many");
    assert_eq!(items.len(), COUNT as usize);
    assert_eq!(items[4_999].1, module(filter::SVF.id, &ItemRef::param("cutoff")));
    let looked = LOOKED.with(std::cell::Cell::get);
    assert!(looked > 0 && looked < 4 * COUNT as usize, "{looked}");
}

/// A face that stands for a place counted from 1 shows it as a number
/// readout where it is exposed: the Counter's `step`, Clock
/// Divide's `pulse`, and Step Select's `step`.
/// One that stands for a level shows it as a light: the Envelope's
/// `level` (module-faces.md, Counting steps, The lamp column).
#[test]
fn an_exposed_face_shows_a_step_as_a_number() {
    use kudelma_modules::logic;
    for (kind, name) in [
        (logic::COUNTER.id, "step"),
        (logic::DIVIDE.id, "pulse"),
        (logic::STEP_SELECT.id, "step"),
    ] {
        let facts = module(kind, &ItemRef::display(name));
        assert_eq!(facts.own, NUMBER_READOUT, "{kind}");
    }
    assert_eq!(
        module(env::ENVELOPE.id, &ItemRef::display("level")).own,
        WidgetKind::Light
    );
}
