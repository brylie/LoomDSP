//! The front panel: what the top level exposes (ADR-0058).

use super::*;

/// A patch with one filter, SVF, at the top, and `extra` fields.
fn flat(params: &str, extra: &str) -> Patch {
    Patch::from_ron(&format!(
        r#"Patch(version: 1, metadata: Metadata(name: "Front"), modules: [
            PatchModule(id: 1, kind: "loom.filter.svf@1", params: {{{params}}}),
            PatchModule(id: 2, kind: "loom.filter.svf@1"),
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
    assert_eq!(expose(&controller, &mut hierarchy, 2, "cutoff"), "SVF 2 Cutoff");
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
            loom_core::WidgetKind::Knob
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
    assert_eq!(names(&again), ["Cutoff", "SVF 2 Cutoff"]);
    assert!(hierarchy.unexpose(&ModulePath::root(), 1, &ItemRef::param("cutoff")));
    assert!(!hierarchy.unexpose(&ModulePath::root(), 1, &ItemRef::param("cutoff")));
    assert_eq!(names(&hierarchy), ["SVF 2 Cutoff"]);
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
    let flat_patch = file.flatten(&loom_modules::registry(), &mut ids).unwrap();
    assert!(flat_patch.warnings.is_empty(), "{:?}", flat_patch.warnings);
    assert_eq!(
        flat_patch.limits.get(&(ModuleId(1), "cutoff".to_string())),
        Some(&(200.0, 2000.0))
    );
    let (controller, hierarchy) = load(&file);
    let node = controller.graph().node(ModuleId(1)).unwrap();
    let index = node.parameter_index("cutoff").unwrap();
    assert_eq!(node.params[index], 8000.0);
    let saved = written(&hierarchy, &controller, &file.metadata);
    assert_eq!(saved.modules[0].params.get("cutoff"), Some(&8000.0));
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
        let EngineParts { mut controller, .. } = create_engine(loom_modules::registry(), EngineConfig::default());
        let notes = file.load_into(&mut controller).unwrap();
        let notes: Vec<_> = notes.into_iter().filter(LoadWarning::is_repair).collect();
        let node = controller.graph().node(ModuleId(1)).unwrap();
        (notes, node.params[node.parameter_index("cutoff").unwrap()])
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
    let notes = file.flatten(&loom_modules::registry(), &mut ids).unwrap().warnings;
    let dropped: Vec<&str> = notes
        .iter()
        .filter_map(|note| match note {
            LoadWarning::FrontItemDropped { name } => Some(name.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(dropped, ["Gone", "Wrong", "Dark"]);
    let (_, hierarchy) = load(&file);
    assert_eq!(names(&hierarchy), ["Cutoff"]);
    let panel = hierarchy.panel_of(FRONT_PANEL).unwrap();
    assert_eq!(panel.widgets.len(), 1);
    assert_eq!(hierarchy.surface_map(FRONT_PANEL).item(0), Some(ItemIndex(0)));
}

/// No module can have the front panel's id: a file with one is refused.
#[test]
fn a_file_cannot_use_the_front_panels_id() {
    let text = format!(
        r#"Patch(version: 1, metadata: Metadata(name: "Bad"), modules: [
            PatchModule(id: {}, kind: "loom.filter.svf@1"),
        ])"#,
        FRONT_PANEL.0
    );
    let file = Patch::from_ron(&text).unwrap();
    let EngineParts { mut controller, .. } = create_engine(loom_modules::registry(), EngineConfig::default());
    assert!(file.load_into(&mut controller).is_err());
}
