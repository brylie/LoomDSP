//! Exposed displays: every edit that moves, drops, or keeps one, and the
//! file it saves.

use super::*;
use crate::{Mode, PatchError};

/// A Voice with an envelope, a scope, and a filter of its own, and a nested
/// Env whose light the Voice exposes again.
const SHOWN: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Shown"),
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
            cables: [
                PatchCable(from: (2, "out"), to: (5, "in")),
                PatchCable(from: (3, "low_pass"), to: (2, "in")),
            ],
            exposed: [
                Exposed(name: "Cutoff", module: 3, param: "cutoff"),
                Exposed(name: "Level", module: 1, display: "level"),
                Exposed(name: "Scope", module: 2, output: "out"),
                Exposed(name: "Inner level", module: 4, display: "Level"),
            ],
        ),
        "env": SubPatch(
            metadata: Metadata(name: "Env"),
            modules: [PatchModule(id: 1, kind: "core.mod.envelope@1")],
            exposed: [Exposed(name: "Level", module: 1, display: "level")],
        ),
    },
    modules: [
        PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("voice")),
        PatchModule(id: 2, kind: "core.io.audio-out@1"),
        PatchModule(id: 3, kind: "core.clock.transport@1"),
    ],
    cables: [PatchCable(from: (1, "out"), to: (2, "in"))],
)"#;

/// The saved patch, checked to load again.
fn saved(hierarchy: &Hierarchy, controller: &Controller) -> Patch {
    let patch = written(hierarchy, controller, &Metadata::default());
    let (again, reread) = load(&patch);
    assert_eq!(
        text(&written(&reread, &again, &Metadata::default())),
        text(&patch),
        "the saved file opens and saves the same"
    );
    patch
}

/// What the definition `key` of `patch` exposes: name, module, and item.
fn items(patch: &Patch, key: &str) -> Vec<(String, u32, ItemRef)> {
    patch.subpatches[key]
        .exposed
        .iter()
        .map(|e| (e.name.clone(), e.module, e.item.clone()))
        .collect()
}

/// The Voice's path.
fn voice() -> ModulePath {
    ModulePath::top(1)
}

/// A file with displays opens and saves the same, and a display adds
/// nothing to the flat graph: no module, no assignment, no limit.
#[test]
fn a_file_with_displays_opens_and_saves_the_same() {
    let (controller, hierarchy) = load_text(SHOWN);
    let patch = saved(&hierarchy, &controller);
    assert_eq!(text(&patch).matches("display: \"").count(), 3);
    assert_eq!(text(&patch).matches("output: \"out\"").count(), 1);
    let mut plain = Patch::from_ron(SHOWN).unwrap();
    for definition in plain.subpatches.values_mut() {
        definition.exposed.retain(|e| e.param().is_some());
    }
    let (without, _) = load(&plain);
    assert_eq!(controller.graph().nodes().count(), without.graph().nodes().count());
    assert_eq!(cables(&controller), cables(&without));
}

/// A display has no value, no target, and no row: everything about
/// parameters passes it by.
#[test]
fn a_display_has_no_parameter_behind_it() {
    let (controller, hierarchy) = load_text(SHOWN);
    let path = voice();
    let definition = hierarchy.definition_at(&path).unwrap().clone();
    for exposed in definition.exposed.iter().filter(|e| e.param().is_none()) {
        assert_eq!(hierarchy.resolve_exposed(&path, exposed), None);
        assert_eq!(hierarchy.exposed_value(controller.graph(), &path, exposed), None);
        let index = hierarchy.exposed_index(ModuleId(1), &exposed.name).unwrap();
        assert!(hierarchy.exposed_target(ModuleId(1), index).is_none());
    }
    assert_eq!(
        hierarchy
            .instance_values(controller.graph(), &path)
            .keys()
            .collect::<Vec<_>>(),
        ["Cutoff"]
    );
}

/// Expose puts a light and a scope on the surface under their labels, finds
/// the one already there, and refuses what no widget on the tile shows.
#[test]
fn a_display_is_exposed_by_its_widget() {
    let (mut controller, mut hierarchy) = load_text(SHOWN);
    let path = voice();
    let graph = controller.graph();
    for item in [ItemRef::display("level"), ItemRef::output("out")] {
        let module = if item.kind == ItemKind::Output { 2 } else { 1 };
        assert!(hierarchy.unexpose(&path, module, &item));
        assert!(!hierarchy.unexpose(&path, module, &item));
    }
    let level = hierarchy.expose(graph, &path, 1, &ItemRef::display("level")).unwrap();
    assert_eq!(level, "Level");
    assert_eq!(
        hierarchy.expose(graph, &path, 1, &ItemRef::display("level")),
        Ok(level),
        "already there"
    );
    let scope = hierarchy.expose(graph, &path, 2, &ItemRef::output("out")).unwrap();
    assert_eq!(
        hierarchy.exposure_of(hierarchy.id_at(&path, 2).unwrap(), &ItemRef::output("out")),
        Some((ModuleId(1), scope))
    );
    for (member, item, words) in [
        (1, ItemRef::display("nothing"), "Envelope shows no display `nothing`"),
        (1, ItemRef::output("out"), "Envelope shows no output `out`"),
        (4, ItemRef::display("gone"), "Env exposes no display `gone`"),
        (4, ItemRef::output("Level"), "Env exposes no output `Level`"),
        (5, ItemRef::output("out"), "a port has no displays"),
        (9, ItemRef::output("out"), "there is no module 9"),
    ] {
        assert_eq!(hierarchy.expose(graph, &path, member, &item), Err(words.to_string()));
    }
    assert_eq!(
        hierarchy.expose(graph, &path, 4, &ItemRef::param("Level")),
        Err("Env exposes no `Level`".to_string()),
        "a display is not a parameter of that name"
    );
    hierarchy.sync(&mut controller).unwrap();
    saved(&hierarchy, &controller);
}

/// Taking a display off an inner surface takes it off every surface that
/// exposed it again, and leaves the others.
#[test]
fn unexposing_a_display_takes_it_off_every_surface_above() {
    let (controller, mut hierarchy) = load_text(SHOWN);
    assert!(hierarchy.unexpose(&voice().child(4), 1, &ItemRef::display("level")));
    let patch = saved(&hierarchy, &controller);
    let names: Vec<String> = items(&patch, "voice").into_iter().map(|(name, ..)| name).collect();
    assert_eq!(names, ["Cutoff", "Level", "Scope"]);
    assert!(items(&patch, "env").is_empty());
}

/// A parameter and a display can have one name on one module. Dropping one
/// keeps the other.
#[test]
fn a_parameter_and_a_display_of_one_name_are_two_items() {
    let file = r#"Patch(
        version: 1,
        subpatches: { "d": SubPatch(
            metadata: Metadata(name: "Def"),
            modules: [PatchModule(id: 1, kind: "acme.future.thing@1", params: {"level": 0.5})],
            exposed: [
                Exposed(name: "Level", module: 1, param: "level"),
                Exposed(name: "Level light", module: 1, display: "level"),
            ],
        )},
        modules: [PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("d"))],
    )"#;
    for (gone, left) in [
        (ItemRef::param("level"), "Level light"),
        (ItemRef::display("level"), "Level"),
    ] {
        let (controller, mut hierarchy) = load_text(file);
        assert!(hierarchy.unexpose(&voice(), 1, &gone));
        let patch = saved(&hierarchy, &controller);
        let items = items(&patch, "d");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].0, left);
        assert_eq!(
            patch.subpatches["d"].modules[0].params.get("level"),
            Some(&kudelma_core::SavedValue::Number(0.5)),
            "the inner value stays"
        );
    }
}

/// Collapsing around a display carries it through the new sub-patch, and
/// dissolving brings it back.
#[test]
fn collapse_and_dissolve_carry_a_display() {
    let (mut controller, mut hierarchy) = load_text(SHOWN);
    let before = items(&saved(&hierarchy, &controller), "voice");
    let path = voice();
    let members: Vec<u32> = [1, 2, 4]
        .iter()
        .map(|lid| hierarchy.id_at(&path, *lid).unwrap().0)
        .collect();
    let made = hierarchy.collapse(controller.graph(), &path, &members).unwrap();
    hierarchy.sync(&mut controller).unwrap();
    let patch = saved(&hierarchy, &controller);
    let new = hierarchy.path_of(made.instance).last();
    assert_eq!(
        items(&patch, "voice")[1..],
        [
            ("Level".to_string(), new, ItemRef::display("Level")),
            ("Scope".to_string(), new, ItemRef::output("Scope")),
            ("Inner level".to_string(), new, ItemRef::display("Inner level")),
        ]
    );
    let inner = items(&patch, "sub-patch");
    assert_eq!(inner.len(), 3);
    assert_eq!(inner[1].2, ItemRef::output("out"));
    hierarchy.dissolve(controller.graph(), made.instance).unwrap();
    hierarchy.sync(&mut controller).unwrap();
    let after = items(&saved(&hierarchy, &controller), "voice");
    let kinds = |items: &[(String, u32, ItemRef)]| -> Vec<(String, ItemRef)> {
        items
            .iter()
            .map(|(name, _, item)| (name.clone(), item.clone()))
            .collect()
    };
    assert_eq!(kinds(&after), kinds(&before));
}

/// Dissolving the nested sub-patch leaves its display on the Voice, now from
/// the module itself.
#[test]
fn dissolving_a_nested_sub_patch_keeps_its_display() {
    let (mut controller, mut hierarchy) = load_text(SHOWN);
    let nested = hierarchy.id_at(&voice(), 4).unwrap();
    hierarchy.dissolve(controller.graph(), nested).unwrap();
    hierarchy.sync(&mut controller).unwrap();
    let patch = saved(&hierarchy, &controller);
    let last = items(&patch, "voice").pop().unwrap();
    assert_eq!((last.0.as_str(), last.2), ("Inner level", ItemRef::display("level")));
}

/// A single sub-patch made a layer exposes its displays through its one
/// member, and made single again, as before.
#[test]
fn single_to_layer_and_back_keeps_the_displays() {
    let (mut controller, mut hierarchy) = load_text(SHOWN);
    let before = items(&saved(&hierarchy, &controller), "voice");
    let role = |kind: &str| kind.to_string();
    let instance = ModuleId(1);
    hierarchy
        .set_mode(controller.graph(), instance, Mode::Layer, &role)
        .unwrap();
    hierarchy.sync(&mut controller).unwrap();
    controller.commit().unwrap();
    let layer = items(&saved(&hierarchy, &controller), "voice");
    assert_eq!(layer[1].2, ItemRef::display("Level"));
    assert_eq!(layer[2].2, ItemRef::output("Scope"));
    hierarchy
        .set_mode(controller.graph(), instance, Mode::Single, &role)
        .unwrap();
    hierarchy.sync(&mut controller).unwrap();
    controller.commit().unwrap();
    assert_eq!(items(&saved(&hierarchy, &controller), "voice"), before);
}

/// A slot exposes no displays: exposing one is refused with the player's
/// words, making a slot drops them with the surfaces above, and the rest of
/// the surface stays.
#[test]
fn a_slot_exposes_no_displays() {
    // Scopes everywhere: a filter whose own output is not shown.
    let (mut controller, mut hierarchy) = load_text(SHOWN);
    let path = voice();
    // A display entry on the filter, as a hand-written file could have for a
    // filter with a meter.
    let key = hierarchy.instances[&path].key.clone();
    hierarchy.definitions.get_mut(&key).unwrap().exposed.push(Exposed {
        hover: None,
        name: "Filter out".into(),
        module: 3,
        item: ItemRef::output("low_pass"),
        range: None,
        grid: None,
    });
    let filter = hierarchy.id_at(&path, 3).unwrap();
    let made = hierarchy
        .make_slot(controller.graph(), filter, &kudelma_core::roles::FILTER)
        .unwrap();
    assert_eq!(
        made_slot_text(&kudelma_core::roles::FILTER, &made),
        "Filter slot made. Filter out was taken off Voice: displays inside a slot can't be exposed yet."
    );
    hierarchy.sync(&mut controller).unwrap();
    let patch = saved(&hierarchy, &controller);
    let names: Vec<String> = items(&patch, "voice").into_iter().map(|(name, ..)| name).collect();
    assert_eq!(names, ["Cutoff", "Level", "Scope", "Inner level"]);
    let slot = hierarchy.path_of(made.slot).last();
    for member in [slot, 3] {
        assert_eq!(
            hierarchy.expose(controller.graph(), &path, member, &ItemRef::output("low_pass")),
            Err(DISPLAY_IN_SLOT.to_string())
        );
    }
    hierarchy.dissolve_slot(controller.graph(), made.slot).unwrap();
    hierarchy.sync(&mut controller).unwrap();
    let names: Vec<String> = items(&saved(&hierarchy, &controller), "voice")
        .into_iter()
        .map(|(name, ..)| name)
        .collect();
    assert_eq!(names, ["Cutoff", "Level", "Scope", "Inner level"]);
}

/// The displays a file cannot have, each refused with a reason: one the
/// module, nested sub-patch, slot, or port lacks, and a name used twice
/// across kinds.
#[test]
fn a_file_is_refused_a_display_that_stands_for_nothing() {
    let cases = [
        (r#"module: 1, display: "nothing""#, "module 1 has no display `nothing`"),
        (r#"module: 1, output: "nothing""#, "module 1 has no output `nothing`"),
        (r#"module: 4, output: "Level""#, "sub-patch 4 exposes no output `Level`"),
        (r#"module: 4, param: "Level""#, "sub-patch 4 exposes no `Level`"),
        (r#"module: 5, output: "out""#, "module 5 is a port and has no displays"),
        (r#"module: 9, display: "level""#, "there is no module 9"),
    ];
    let refused = |text: String| -> String {
        let EngineParts { mut controller, .. } = create_engine(kudelma_modules::registry(), EngineConfig::default());
        let error: PatchError = Patch::from_ron(&text)
            .unwrap()
            .load_with_ids(&mut controller, &mut FlatIds::new())
            .unwrap_err();
        error.to_string()
    };
    let with = |entry: &str| {
        SHOWN.replace(
            r#"Exposed(name: "Inner level", module: 4, display: "Level"),"#,
            &format!("Exposed({entry}),"),
        )
    };
    for (entry, reason) in cases {
        let error = refused(with(&format!(r#"name: "Bad", {entry}"#)));
        assert_eq!(error, format!("in sub-patch \"Voice\": exposed item `Bad`: {reason}"));
    }
    for entry in [
        r#"name: "Level", module: 1, param: "attack""#,
        r#"name: "Cutoff", module: 1, display: "level""#,
    ] {
        let error = refused(with(entry));
        assert!(error.contains("it is exposed twice"), "{error}");
    }
}

/// Only a parameter takes an instance value, an assignment, or a MIDI
/// mapping: a file that puts one on a display is refused.
#[test]
fn a_file_is_refused_a_value_or_a_link_on_a_display() {
    let top = r#"PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("voice")"#;
    let with_value = SHOWN.replace(top, &format!("{top}, params: {{\"Level\": 0.5}}"));
    let links = |list: &str| {
        SHOWN.replace(
            "    cables: [PatchCable(from: (1, \"out\"), to: (2, \"in\"))],\n)",
            &format!("    {list},\n)"),
        )
    };
    let assigned = links(r#"modulation: [PatchModulation(source: (1, "out"), target: (1, "Level"), depth: 0.5)]"#);
    let mapped = links(r#"midi: [PatchMidiMapping(target: (1, "Level"), channel: 0, controller: 7)]"#);
    for file in [with_value, assigned, mapped] {
        let EngineParts { mut controller, .. } = create_engine(kudelma_modules::registry(), EngineConfig::default());
        let patch = Patch::from_ron(&file).unwrap();
        assert!(
            patch.load_with_ids(&mut controller, &mut FlatIds::new()).is_err(),
            "{file}"
        );
        // The same file with the parameter's name opens, so the display is
        // what it was refused for.
        let good = Patch::from_ron(
            &file
                .replace(r#"(1, "Level"), depth"#, r#"(1, "Cutoff"), depth"#)
                .replace(r#"(1, "Level"), channel"#, r#"(1, "Cutoff"), channel"#)
                .replace(r#"{"Level": 0.5}"#, r#"{"Cutoff": 500.0}"#),
        )
        .unwrap();
        good.load_with_ids(&mut controller, &mut FlatIds::new()).unwrap();
    }
}

/// A file can expose one item under two names. Taking one name off a surface
/// keeps the other, its spread, its stored value, and what exposes it again
/// on the surface above.
#[test]
fn unexposing_one_name_keeps_the_other() {
    let file = r#"Patch(
        version: 1,
        subpatches: {
            "in": SubPatch(
                metadata: Metadata(name: "Inner"),
                mode: Stack,
                copies: 2,
                modules: [
                    PatchModule(id: 1, kind: "core.display.meter@1"),
                    PatchModule(id: 2, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128}),
                ],
                exposed: [
                    Exposed(name: "Meter A", module: 1, output: "out"),
                    Exposed(name: "Meter B", module: 1, output: "out"),
                    Exposed(name: "Cut A", module: 2, param: "cutoff"),
                    Exposed(name: "Cut B", module: 2, param: "cutoff"),
                ],
                spread: {"Cut A": 0.2, "Cut B": 0.4},
            ),
            "out": SubPatch(
                metadata: Metadata(name: "Outer"),
                modules: [PatchModule(id: 4, kind: "core.struct.subpatch@1", subpatch: Some("in"))],
                exposed: [
                    Exposed(name: "Top A", module: 4, output: "Meter A"),
                    Exposed(name: "Top B", module: 4, output: "Meter B"),
                    Exposed(name: "Top cut B", module: 4, param: "Cut B"),
                ],
            ),
        },
        modules: [PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("out"))],
    )"#;
    let (mut controller, mut hierarchy) = load_text(file);
    let inner = voice().child(4);
    let stored = hierarchy.definition_at(&inner).unwrap().defaults.len();
    for name in ["Meter A", "Cut A"] {
        assert!(hierarchy.unexpose_name(&inner, name));
        assert!(!hierarchy.unexpose_name(&inner, name));
    }
    assert_eq!(hierarchy.definition_at(&inner).unwrap().defaults.len(), stored);
    hierarchy.sync(&mut controller).unwrap();
    let patch = saved(&hierarchy, &controller);
    let names = |key: &str| -> Vec<String> { items(&patch, key).into_iter().map(|(name, ..)| name).collect() };
    assert_eq!(names("in"), ["Meter B", "Cut B"]);
    assert_eq!(names("out"), ["Top B", "Top cut B"]);
    let spread: Vec<_> = patch.subpatches["in"].spread.keys().cloned().collect();
    assert_eq!(spread, ["Cut B"]);
    assert!(hierarchy.unexpose_name(&inner, "Cut B"));
    assert_eq!(hierarchy.definition_at(&inner).unwrap().defaults.len(), 0);
}

/// Deleting a member takes every value stored for it, also one for a
/// parameter that is not exposed. Unexposing takes only its own.
#[test]
fn a_deleted_member_leaves_no_stored_value() {
    let (controller, mut hierarchy) = load_text(SHOWN);
    let path = voice();
    let cutoff = hierarchy.definition_at(&path).unwrap().exposed[0].clone();
    assert_eq!(cutoff.name, "Cutoff");
    let member = cutoff.module;
    let key = hierarchy.instances.get(&path).unwrap().key.clone();
    let stray = (member, "stray".to_string());
    let defaults = &mut hierarchy.definitions.get_mut(&key).unwrap().defaults;
    defaults.insert(stray.clone(), Stored::default());
    assert!(defaults.keys().filter(|(m, _)| *m == member).count() > 1);

    let mut unexposed = hierarchy.clone();
    assert!(unexposed.unexpose_name(&path, "Cutoff"));
    let left: Vec<_> = (unexposed.definitions[&key].defaults.keys())
        .filter(|(m, _)| *m == member)
        .collect();
    assert_eq!(left, [&stray]);

    let id = hierarchy.id_at(&path, member).unwrap();
    hierarchy.remove(controller.graph(), id);
    assert!(hierarchy.definitions[&key].defaults.keys().all(|(m, _)| *m != member));
}

/// A face that stands for a display offers it for exposure: the
/// Transport's bar face its `beat`, the Counter's its `step`, the
/// Envelope's contour its `level`; a face that stands for none offers
/// nothing (module-faces.md, The bar form, Counting steps, and The contour
/// form).
#[test]
fn a_face_stands_for_its_display() {
    use kudelma_modules::{clock, env, logic, transport};
    let face = |d: &'static kudelma_core::ModuleDescriptor| {
        let widget = d.panel.widgets.iter().find(|w| w.face_spec().is_some()).unwrap();
        crate::shown_item(d, widget)
    };
    assert_eq!(face(&transport::TRANSPORT), Some(ItemRef::display("beat")));
    assert_eq!(face(&logic::COUNTER), Some(ItemRef::display("step")));
    assert_eq!(face(&env::ENVELOPE), Some(ItemRef::display("level")));
    assert_eq!(face(&clock::CLOCK), None);
}
