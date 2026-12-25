//! The front panel: what the top level exposes (ADR-0058).

use super::*;
use kudelma_core::param;
use kudelma_modules::filter;

/// A patch with one filter, Multimode Filter, at the top, and `extra` fields.
fn flat(params: &str, extra: &str) -> Patch {
    Patch::from_ron(&format!(
        r#"Patch(version: 1, metadata: Metadata(name: "Front"), modules: [
            PatchModule(id: 1, kind: "core.filter.multimode@2", params: {{{params}}}),
            PatchModule(id: 2, kind: "core.filter.multimode@2"),
        ], {extra})"#
    ))
    .unwrap()
}

/// The names on the front panel, in the order exposed.
fn names(hierarchy: &Hierarchy) -> Vec<String> {
    hierarchy
        .exposed_items(FRONT_PANEL)
        .map(|(_, e)| e.name.clone())
        .collect()
}

/// Exposes `param` of the top-level module `member`.
fn expose(controller: &Controller, hierarchy: &mut Hierarchy, member: u32, param: &str) -> String {
    hierarchy
        .expose(controller.graph(), &ModulePath::root(), member, &ItemRef::param(param))
        .unwrap()
}

/// Expose at the top puts an item on the front panel, found by the same
/// questions as a sub-patch's, and the file keeps it. Unexpose takes it off.
#[test]
fn the_front_panel_exposes_as_a_sub_patch_does() {
    let file = flat("", "");
    let (mut controller, mut hierarchy) = load(&file);
    assert_eq!(expose(&controller, &mut hierarchy, 1, "cutoff"), "Cutoff");
    assert_eq!(
        expose(&controller, &mut hierarchy, 2, "cutoff"),
        "Multimode Filter 2 Cutoff"
    );
    hierarchy.sync(&mut controller).unwrap();
    for read in [true, false] {
        if !read {
            // The same answers from the definitions, with nothing kept.
            hierarchy.top.exposed.reverse();
            hierarchy.top.exposed.reverse();
        }
        assert_eq!(hierarchy.surfaces_are_read(), read);
        let target = hierarchy.exposed_target(FRONT_PANEL, ItemIndex(1)).unwrap();
        assert_eq!((target.module, target.param.as_str()), (ModuleId(2), "cutoff"));
        assert_eq!(hierarchy.surface_map(FRONT_PANEL).widget(ItemIndex(1)), Some(1));
        assert_eq!(
            hierarchy.shown_kind(controller.graph(), FRONT_PANEL, ItemIndex(0)),
            kudelma_core::WidgetKind::Knob
        );
    }
    assert_eq!(
        hierarchy.exposure_of(ModuleId(1), &ItemRef::param("cutoff")),
        Some((FRONT_PANEL, "Cutoff".to_string()))
    );
    assert_eq!(
        hierarchy.outermost_surface(ModuleId(2), "cutoff"),
        Some((FRONT_PANEL, ItemIndex(1)))
    );
    assert_eq!(hierarchy.surface_path(FRONT_PANEL), Some(&ModulePath::root()));
    assert_eq!(hierarchy.surface_tile(&ModulePath::root()), Some(FRONT_PANEL));
    let saved = written(&hierarchy, &controller, &file.metadata);
    let (_, again) = load(&Patch::from_ron(&text(&saved)).unwrap());
    assert_eq!(names(&again), ["Cutoff", "Multimode Filter 2 Cutoff"]);
    assert!(hierarchy.unexpose(&ModulePath::root(), 1, &ItemRef::param("cutoff")));
    assert!(!hierarchy.unexpose(&ModulePath::root(), 1, &ItemRef::param("cutoff")));
    assert_eq!(names(&hierarchy), ["Multimode Filter 2 Cutoff"]);
}

/// A file can put one parameter on the front panel under two names. Taking
/// one name off keeps the other, with its widget, its range, and its place.
#[test]
fn unexposing_one_name_keeps_the_other_on_the_front_panel() {
    let file = flat(
        "",
        r#"panel: Some(Panel(size: (12, 6), widgets: [
            Widget(kind: Knob, at: (0, 0), bind: "Cut A"),
            Widget(kind: Knob, at: (4, 0), bind: "Cut B"),
        ])),
        exposed: [
            Exposed(name: "Cut A", module: 1, param: "cutoff"),
            Exposed(name: "Cut B", module: 1, param: "cutoff", range: Some((100.0, 1000.0))),
        ]"#,
    );
    for (gone, kept) in [("Cut A", "Cut B"), ("Cut B", "Cut A")] {
        let (mut controller, mut hierarchy) = load(&file);
        let root = ModulePath::root();
        assert!(hierarchy.unexpose_name(&root, gone));
        assert!(!hierarchy.unexpose_name(&root, gone), "it is gone");
        hierarchy.sync(&mut controller).unwrap();
        let patch = written(&hierarchy, &controller, &file.metadata);
        let before = file.exposed.iter().filter(|e| e.name == kept);
        assert!(patch.exposed.iter().eq(before), "{kept} is as it was");
        let widgets = &patch.panel.as_ref().expect("a panel").widgets;
        let before = file.panel.as_ref().expect("a panel").widgets.iter();
        assert!(
            widgets.iter().eq(before.filter(|w| w.bind == kept)),
            "{kept}'s widget too"
        );
        // The last name takes the item off.
        assert!(hierarchy.unexpose_name(&root, kept));
        assert!(names(&hierarchy).is_empty());
    }
}

/// Deleting a module takes its items, and their widgets, off the front
/// panel, also when a sub-patch between them goes or stops exposing.
#[test]
fn what_goes_takes_its_front_panel_items_along() {
    let (mut controller, mut hierarchy) = load(&flat("", ""));
    expose(&controller, &mut hierarchy, 1, "cutoff");
    expose(&controller, &mut hierarchy, 2, "resonance");
    hierarchy.top.panel = Some(DesignedPanel::default());
    hierarchy.sync(&mut controller).unwrap();
    assert_eq!(hierarchy.top.panel.as_ref().unwrap().widgets.len(), 2);
    hierarchy.remove(controller.graph(), ModuleId(1));
    assert_eq!(names(&hierarchy), ["Resonance"]);
    assert_eq!(hierarchy.top.panel.as_ref().unwrap().widgets.len(), 1);

    let (controller, mut hierarchy) = load(&nested_example());
    let voice = ModulePath::top(2);
    assert_eq!(expose(&controller, &mut hierarchy, 2, "cutoff"), "cutoff");
    let mut inner = hierarchy.definition_at(&voice).unwrap().exposed.iter();
    let inner = inner.find(|e| e.name == "cutoff").unwrap().clone();
    assert!(hierarchy.unexpose(&voice, inner.module, &inner.item));
    assert!(names(&hierarchy).is_empty());
}

/// The front panel's range is the one MIDI sweeps, and moves no value: the
/// flat patch is the one the file has without it.
#[test]
fn a_front_panel_range_steers_midi_and_moves_no_value() {
    let exposed = r#"exposed: [Exposed(name: "Cutoff", module: 1, param: "cutoff", range: Some((200.0, 2000.0)))],"#;
    let file = flat(r#""cutoff": 8000.0"#, exposed);
    let mut ids = FlatIds::new();
    let flat_patch = file.flatten(&kudelma_modules::registry(), &mut ids).unwrap();
    assert!(flat_patch.warnings.is_empty(), "{:?}", flat_patch.warnings);
    assert_eq!(
        flat_patch.limits.get(&(ModuleId(1), "cutoff".to_string())),
        Some(&(200.0, 2000.0))
    );
    let (controller, hierarchy) = load(&file);
    let node = controller.graph().node(ModuleId(1)).unwrap();
    let index = param!(filter::SVF, "cutoff").index();
    assert_eq!(node.params[index], 8000.0);
    let saved = written(&hierarchy, &controller, &file.metadata);
    assert_eq!(
        saved.modules[0].params.get("cutoff"),
        Some(&kudelma_core::SavedValue::Number(8000.0))
    );
    assert_eq!(saved.exposed, file.exposed);
}

/// A value outside the parameter's own range is moved to the nearest end
/// and said, once for each parameter; a value on no front panel is not said.
#[test]
fn a_value_outside_its_parameter_is_moved_and_said() {
    let exposed = r#"exposed: [
        Exposed(name: "Cutoff", module: 1, param: "cutoff"),
        Exposed(name: "Again", module: 1, param: "cutoff"),
    ],"#;
    let notes = |file: &Patch| {
        let EngineParts { mut controller, .. } = create_engine(kudelma_modules::registry(), EngineConfig::default());
        let notes = file.load_into(&mut controller).unwrap();
        let notes: Vec<_> = notes.into_iter().filter(LoadWarning::is_repair).collect();
        let node = controller.graph().node(ModuleId(1)).unwrap();
        (notes, node.params[param!(filter::SVF, "cutoff").index()])
    };
    let (said, value) = notes(&flat(r#""cutoff": 90000.0"#, exposed));
    assert_eq!(value, 20000.0);
    let said: Vec<String> = said.iter().map(ToString::to_string).collect();
    assert_eq!(said, ["Cutoff was 90000 Hz, above its range, set to 20000 Hz."]);
    let (said, _) = notes(&flat(r#""cutoff": 1.0"#, exposed));
    assert!(
        said[0].to_string().starts_with("Cutoff was 1 Hz, below its range"),
        "{said:?}"
    );
    assert!(notes(&flat(r#""cutoff": 90000.0"#, "")).0.is_empty());
}

/// An entry that stands for nothing is left out and said. The patch opens.
#[test]
fn a_front_panel_entry_for_nothing_is_left_out() {
    let exposed = r#"exposed: [
        Exposed(name: "Gone", module: 9, param: "cutoff"),
        Exposed(name: "Wrong", module: 1, param: "nothing"),
        Exposed(name: "Dark", module: 1, display: "nothing"),
        Exposed(name: "Cutoff", module: 1, param: "cutoff"),
    ],
    panel: Some(Panel(size: (12, 4), widgets: [
        Widget(kind: Knob, at: (0, 0), bind: "Gone"),
        Widget(kind: Knob, at: (3, 0), bind: "Cutoff"),
    ])),"#;
    let file = flat("", exposed);
    let mut ids = FlatIds::new();
    let notes = file.flatten(&kudelma_modules::registry(), &mut ids).unwrap().warnings;
    let nothing = |name: &str| crate::PanelRepair::Nothing(name.to_string());
    assert_eq!(
        notes,
        [LoadWarning::PanelRepaired {
            name: None,
            repairs: vec![nothing("Gone"), nothing("Wrong"), nothing("Dark")],
        }]
    );
    let (_, hierarchy) = load(&file);
    assert_eq!(names(&hierarchy), ["Cutoff"]);
    let panel = hierarchy.panel_of(FRONT_PANEL).unwrap();
    assert_eq!(panel.widgets.len(), 1);
    assert_eq!(hierarchy.surface_map(FRONT_PANEL).item(0), Some(ItemIndex(0)));
}

/// Values that moved are said three at a time, and the rest are counted.
#[test]
fn many_values_that_moved_are_counted() {
    let modules: String = (1..=5)
        .map(|id| format!(r#"PatchModule(id: {id}, kind: "core.filter.multimode@2", params: {{"cutoff": 90000.0}}),"#))
        .collect();
    let exposed: String = (1..=5)
        .map(|id| format!(r#"Exposed(name: "C{id}", module: {id}, param: "cutoff"),"#))
        .collect();
    let file = format!(r#"Patch(version: 1, modules: [{modules}], exposed: [{exposed}])"#);
    let file = Patch::from_ron(&file).unwrap();
    let notes = file
        .flatten(&kudelma_modules::registry(), &mut FlatIds::new())
        .unwrap()
        .warnings;
    assert_eq!(notes.len(), 1);
    assert_eq!(
        notes[0].to_string(),
        "C1 was 90000 Hz, above its range, set to 20000 Hz. C2 was 90000 Hz, above its range, set to 20000 Hz. \
         C3 was 90000 Hz, above its range, set to 20000 Hz. \
         2 more values were outside their ranges and were set to the nearest end."
    );
}

/// No tile can have the front panel's id, whatever it is: a module, a slot
/// with a part, or a sub-patch with nothing in it. A file with one is
/// refused with the id, and so is one whose front panel would show itself
/// without end.
#[test]
fn a_file_cannot_use_the_front_panels_id() {
    let id = FRONT_PANEL.0;
    let part = r#"PatchModule(id: 1, kind: "core.filter.multimode@2"),"#;
    let slot = format!(
        r#"{part} PatchModule(id: {id}, kind: "core.struct.slot@1", slot: Some(Slot(role: "core.role.filter", part: Some(1)))),"#
    );
    let itself = format!(r#"exposed: [Exposed(name: "cutoff", module: {id}, param: "cutoff")],"#);
    let files = [
        (
            format!(r#"PatchModule(id: {id}, kind: "core.filter.multimode@2"),"#),
            "",
        ),
        (slot.clone(), ""),
        (slot, itself.as_str()),
        (
            format!(r#"PatchModule(id: {id}, kind: "core.struct.subpatch@1", subpatch: Some("empty")),"#),
            r#"subpatches: {"empty": SubPatch(metadata: Metadata(name: "Empty"))},"#,
        ),
    ];
    for (modules, extra) in files {
        let text = format!(
            r#"Patch(version: 1, modules: [
                PatchModule(id: 2, kind: "core.clock.transport@1"), {modules}
            ], {extra})"#
        );
        let file = Patch::from_ron(&text).unwrap();
        let refused = |error: crate::PatchError| {
            assert!(
                matches!(
                    error,
                    crate::PatchError::Engine(kudelma_core::KudelmaError::ModuleIdOutOfRange(FRONT_PANEL))
                ),
                "{error:?}"
            );
        };
        let EngineParts { mut controller, .. } = create_engine(kudelma_modules::registry(), EngineConfig::default());
        refused(file.load_into(&mut controller).unwrap_err());
        let prepared = file.prepare(kudelma_modules::registry(), EngineConfig::default(), None);
        refused(prepared.err().expect("refused"));
    }
}

/// An item of a module this build does not know is the file's to say: it
/// stays with its widget through opening, saving, collapsing, and dissolving,
/// also when its value is its default and so is not in the file.
#[test]
fn an_unknown_modules_items_are_kept() {
    let text = r#"Patch(version: 1, metadata: Metadata(name: "Front"), modules: [
            PatchModule(id: 3, kind: "future.shimmer@1"),
            PatchModule(id: 4, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128}),
        ],
        exposed: [
            Exposed(name: "Drive", module: 3, param: "drive"),
            Exposed(name: "Glow", module: 3, display: "glow"),
        ],
        panel: Some(Panel(size: (6, 3), widgets: [
            Widget(kind: Knob, at: (0, 0), bind: "Drive"),
            Widget(kind: Light, at: (3, 0), bind: "Glow"),
        ])),
    )"#;
    let file = Patch::from_ron(text).unwrap();
    let prepared = file
        .clone()
        .prepare(kudelma_modules::registry(), EngineConfig::default(), None)
        .unwrap();
    assert!(
        !prepared.notes.iter().any(LoadWarning::is_repair),
        "{:?}",
        prepared.notes
    );
    let (mut controller, mut hierarchy) = (prepared.parts.controller, prepared.hierarchy);
    let saved = written(&hierarchy, &controller, &file.metadata);
    assert_eq!((&saved.exposed, &saved.panel), (&file.exposed, &file.panel));
    let target = hierarchy.exposed_target(FRONT_PANEL, ItemIndex(0)).unwrap();
    assert_eq!((target.module, target.param.as_str()), (ModuleId(3), "drive"));

    let made = hierarchy
        .collapse(controller.graph(), &ModulePath::root(), &[3, 4])
        .unwrap();
    hierarchy.sync(&mut controller).unwrap();
    assert_eq!(names(&hierarchy), ["Drive", "Glow"]);
    let collapsed = written(&hierarchy, &controller, &file.metadata);
    assert_eq!(collapsed.panel, file.panel);
    let inside = &collapsed.subpatches.values().next().unwrap().exposed;
    assert_eq!(inside.len(), 2, "{inside:?}");
    // The collapsed file opens as it is.
    let (_, again) = load(&collapsed);
    assert_eq!(names(&again), ["Drive", "Glow"]);

    hierarchy.dissolve(controller.graph(), made.instance).unwrap();
    hierarchy.sync(&mut controller).unwrap();
    let dissolved = written(&hierarchy, &controller, &file.metadata);
    assert_eq!((&dissolved.exposed, &dissolved.panel), (&file.exposed, &file.panel));
}

/// A file can put every item of a large sub-patch on the front panel: what
/// the sub-patch has is gathered once, at open and at save, and an item it
/// does not have is left out.
#[test]
fn many_items_of_one_sub_patch_are_looked_up_once() {
    const MANY: u32 = 5_000;
    let mut file = flat("", "");
    let mut inner = flat("", "");
    inner.modules.truncate(1);
    inner.exposed = (0..MANY)
        .map(|n| Exposed {
            hover: None,
            name: format!("Cutoff {n}"),
            module: 1,
            item: ItemRef::param("cutoff"),
            range: None,
            grid: None,
        })
        .collect();
    let (definition, _) = SubPatch::from_patch(&inner, &kudelma_modules::registry(), None);
    file.subpatches.insert("many".into(), definition);
    let mut tile = PatchModule::new(9, SUBPATCH_KIND);
    tile.subpatch = Some("many".into());
    file.modules.push(tile);
    file.exposed = (0..=MANY)
        .map(|n| Exposed {
            hover: None,
            name: format!("Item {n}"),
            module: 9,
            item: ItemRef::param(format!("Cutoff {n}")),
            range: None,
            grid: None,
        })
        .collect();
    let (controller, hierarchy) = load(&file);
    let skip = BTreeSet::new();
    let standing = hierarchy.standing(controller.graph(), &file.exposed, &skip);
    assert_eq!(
        file.exposed.iter().filter(|item| standing.has(item)).count(),
        MANY as usize
    );
    assert_eq!(names(&hierarchy).len(), MANY as usize);
    assert_eq!(
        written(&hierarchy, &controller, &file.metadata).exposed.len(),
        MANY as usize
    );
}

/// Make slot at the top takes the module's displays off the front panel and
/// names them, and what only the part had goes with its widget.
#[test]
fn make_slot_at_the_top_names_the_displays_it_takes_off() {
    let text = r#"Patch(version: 1, metadata: Metadata(name: "Front"), modules: [
            PatchModule(id: 1, kind: "core.mod.envelope@1"),
        ],
        exposed: [
            Exposed(name: "Level", module: 1, display: "level"),
            Exposed(name: "Attack", module: 1, param: "attack"),
        ],
        panel: Some(Panel(size: (6, 3), widgets: [
            Widget(kind: Light, at: (0, 0), bind: "Level"),
            Widget(kind: Knob, at: (3, 0), bind: "Attack"),
        ])),
    )"#;
    let (mut controller, mut hierarchy) = load_text(text);
    let registry = kudelma_modules::registry();
    let role = registry.resolve_role("core.role.envelope").unwrap();
    let made = hierarchy.make_slot(controller.graph(), ModuleId(1), role).unwrap();
    hierarchy.sync(&mut controller).unwrap();
    assert_eq!(
        made_slot_text(role, &made),
        "Envelope slot made. Level was taken off the front panel: displays inside a slot can't be exposed yet."
    );
    assert_eq!(names(&hierarchy), ["Attack"]);
    let panel = hierarchy.panel_of(FRONT_PANEL).unwrap();
    assert_eq!(panel.widgets.len(), 1);
}

/// Only a select has a Member control: one on the front panel, or on the
/// surface around a nested select, goes when the select becomes something
/// else, and is named. The patch it leaves opens with nothing to put right.
#[test]
fn a_member_control_goes_with_its_select() {
    for nested in [false, true] {
        let top = if nested {
            r#"PatchModule(id: 7, kind: "core.struct.subpatch@1", subpatch: Some("box"))"#
        } else {
            r#"PatchModule(id: 7, kind: "core.struct.subpatch@1", subpatch: Some("pick"))"#
        };
        let item = if nested { "Choice" } else { "member" };
        let text = format!(
            r#"Patch(version: 1, metadata: Metadata(name: "Front"), subpatches: {{
                "one": SubPatch(metadata: Metadata(name: "One"),
                    modules: [PatchModule(id: 1, kind: "core.filter.multimode@2")]),
                "pick": SubPatch(metadata: Metadata(name: "Pick"), mode: Select, members: [1],
                    modules: [PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("one"))]),
                "box": SubPatch(metadata: Metadata(name: "Box"),
                    modules: [PatchModule(id: 2, kind: "core.struct.subpatch@1", subpatch: Some("pick"))],
                    exposed: [Exposed(name: "Choice", module: 2, param: "member")]),
            }}, modules: [{top}], exposed: [Exposed(name: "Pick", module: 7, param: "{item}")])"#
        );
        let (mut controller, mut hierarchy) = load_text(&text);
        let path = if nested {
            ModulePath(vec![7, 2])
        } else {
            ModulePath(vec![7])
        };
        let select = hierarchy.ids().get(&path).unwrap();
        let taken_off = hierarchy
            .set_mode(controller.graph(), select, crate::Mode::Layer, &|_| String::new())
            .unwrap()
            .expect("the control was exposed");
        hierarchy.sync(&mut controller).unwrap();
        assert_eq!(
            member_taken_off_text(&taken_off),
            if nested {
                "Choice was taken off Box: only a select has a Member control."
            } else {
                "Pick was taken off the front panel: only a select has a Member control."
            }
        );
        assert!(names(&hierarchy).is_empty());
        let saved = written(&hierarchy, &controller, &Metadata::default());
        let prepared = saved
            .prepare(kudelma_modules::registry(), EngineConfig::default(), None)
            .unwrap();
        assert!(
            !prepared.notes.iter().any(LoadWarning::is_repair),
            "{:?}",
            prepared.notes
        );
    }
}

/// A saved group's `group` mark reads back, is written only when true, and
/// stays through open and save, so a group opened on its own and saved is
/// still a group (sub-patches.md, Saved groups).
#[test]
fn the_group_mark_round_trips_and_is_written_only_when_true() {
    let plain = flat("", "");
    assert!(!plain.group, "a file without the mark is no group");
    assert!(!text(&plain).contains("group"), "a false mark is not written");

    let group = flat("", "group: true");
    assert!(group.group);
    assert!(text(&group).contains("group: true"));
    assert_eq!(Patch::from_ron(&text(&group)).unwrap(), group);

    let (controller, hierarchy) = load(&group);
    let saved = written(&hierarchy, &controller, &group.metadata);
    assert!(saved.group, "the hierarchy keeps the mark through open and save");
    let (controller, hierarchy) = load(&plain);
    assert!(!written(&hierarchy, &controller, &plain.metadata).group);
}
