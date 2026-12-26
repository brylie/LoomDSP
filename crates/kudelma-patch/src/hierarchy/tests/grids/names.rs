//! How a value, a mapping, or an assignment by a part's name finds its
//! grid: on a module this build does not have, and where one grid's name
//! is the start of another's (sub-patches.md, Exposing a whole crossing
//! grid).

use super::*;

/// The kind a missing module has in these files.
const MISSING: &str = "acme.future.router@1";

/// [`GRID`] with a MIDI mapping and an assignment from a Sine, both by the
/// part's name `Routing in1_to_out2`.
fn reached() -> String {
    let sine = kudelma_modules::osc::OSCILLATOR.kind();
    GRID.replace(
        "    subpatches: {",
        "    modulation: [PatchModulation(source: (4, \"out\"), target: (2, \"Routing in1_to_out2\"), depth: 0.25)],\n    midi: [PatchMidiMapping(target: (2, \"Routing in1_to_out2\"), channel: 0, controller: 7)],\n    subpatches: {",
    )
    .replace(
        "    modules: [\n",
        &format!("    modules: [\n        PatchModule(id: 4, kind: \"{sine}\"),\n"),
    )
}

/// The Matrix's parameter that `mapping` or `assignment` reaches.
fn reaches(controller: &Controller, hierarchy: &Hierarchy) -> (usize, usize) {
    let matrix = matrix(hierarchy);
    let (_, mapping) = controller.graph().midi_mappings().next().expect("the mapping");
    let (_, assignment) = controller.graph().assignments().next().expect("the assignment");
    assert_eq!((mapping.target, assignment.target), (matrix, matrix));
    (mapping.param, assignment.param)
}

/// A mapping and an assignment by a part's name, on a grid whose module is
/// missing: the patch opens and saves both, and when the module comes back
/// they reach its crossing.
#[test]
fn a_mapping_and_an_assignment_by_a_parts_name_open_when_the_module_is_missing() {
    let file = Patch::from_ron(&reached().replace(&MATRIX.kind(), MISSING)).unwrap();
    let (controller, hierarchy) = load(&file);
    let placeholder = matrix(&hierarchy);
    assert_eq!(controller.graph().midi_mappings().next().unwrap().1.target, placeholder);
    assert_eq!(controller.graph().assignments().next().unwrap().1.target, placeholder);
    let saved = text(&written(&hierarchy, &controller, &file.metadata));
    let (again, rehierarchy) = load(&Patch::from_ron(&saved).unwrap());
    assert_eq!(text(&written(&rehierarchy, &again, &file.metadata)), saved);
    let back = Patch::from_ron(&saved.replace(MISSING, &MATRIX.kind())).unwrap();
    let (controller, hierarchy) = load(&back);
    let crossing = param!(MATRIX, "in1_to_out2").index();
    assert_eq!(reaches(&controller, &hierarchy), (crossing, crossing));
}

/// A voice whose surface has two grids, "Mix" on module 3 and "Mix A" on
/// module 4, of `kind`, with the value `Mix A in1_to_out2` set.
fn two_grids(kind: &str) -> String {
    format!(
        r#"Patch(
    version: 1,
    modules: [
        PatchModule(id: 2, kind: "core.struct.subpatch@1", params: {{"Mix A in1_to_out2": 0.5}}, subpatch: Some("voice")),
    ],
    subpatches: {{
        "voice": SubPatch(
            metadata: Metadata(name: "Voice"),
            modules: [
                PatchModule(id: 3, kind: "{kind}"),
                PatchModule(id: 4, kind: "{kind}"),
            ],
            exposed: [
                Exposed(name: "Mix", module: 3, control: "crossings"),
                Exposed(name: "Mix A", module: 4, control: "crossings"),
            ],
        ),
    }},
)"#
    )
}

/// The value of the crossing `in1_to_out2` of the Matrix `lid` inside
/// the instance at `path`.
fn crossing(controller: &Controller, hierarchy: &Hierarchy, path: &ModulePath, lid: u32) -> f32 {
    let id = hierarchy.id_at(path, lid).expect("the Matrix");
    controller.graph().node(id).unwrap().params[param!(MATRIX, "in1_to_out2").index()]
}

/// Of "Mix" and "Mix A", the value `Mix A in1_to_out2` sets Mix A's
/// crossing: on modules this build has, and on missing ones, saved and
/// opened again with the modules back.
#[test]
fn a_grid_name_that_starts_another_does_not_take_its_value() {
    let level = ModulePath::top(2);
    let (controller, hierarchy) = load_text(&two_grids(&MATRIX.kind()));
    assert_eq!(crossing(&controller, &hierarchy, &level, 4), 0.5);
    assert_eq!(crossing(&controller, &hierarchy, &level, 3), 0.0);
    let file = Patch::from_ron(&two_grids(MISSING)).unwrap();
    let (controller, hierarchy) = load(&file);
    let names: Vec<&str> = hierarchy
        .surface_items(&level)
        .iter()
        .map(|e| e.name.as_str())
        .collect();
    assert_eq!(names, ["Mix", "Mix A in1_to_out2"], "one part, on Mix A");
    let saved = written(&hierarchy, &controller, &file.metadata);
    assert_eq!(saved.subpatches, file.subpatches, "the definition is unchanged");
    let values = &saved.modules.iter().find(|m| m.id == 2).unwrap().params;
    assert_eq!(values, &file.modules[0].params, "the value is where it was");
    let saved = text(&saved);
    let (controller, hierarchy) = load_text(&saved.replace(MISSING, &MATRIX.kind()));
    assert_eq!(crossing(&controller, &hierarchy, &level, 4), 0.5);
    assert_eq!(crossing(&controller, &hierarchy, &level, 3), 0.0);
}

/// Two voices inside a rack, each exposing its Matrix's grid as Routing,
/// which the rack exposes again as "Mix" and "Mix A": the value
/// `Mix A in1_to_out2` reaches the second voice's Matrix, with the modules
/// present and missing.
#[test]
fn a_nested_grid_name_that_starts_another_does_not_take_its_value() {
    let rack = |kind: &str| {
        format!(
            r#"Patch(
    version: 1,
    modules: [
        PatchModule(id: 1, kind: "core.struct.subpatch@1", params: {{"Mix A in1_to_out2": 0.5}}, subpatch: Some("rack")),
    ],
    subpatches: {{
        "rack": SubPatch(
            metadata: Metadata(name: "Rack"),
            modules: [
                PatchModule(id: 2, kind: "core.struct.subpatch@1", subpatch: Some("voice")),
                PatchModule(id: 5, kind: "core.struct.subpatch@1", subpatch: Some("other")),
            ],
            exposed: [
                Exposed(name: "Mix", module: 2, control: "Routing"),
                Exposed(name: "Mix A", module: 5, control: "Routing"),
            ],
        ),
        "voice": SubPatch(
            metadata: Metadata(name: "Voice"),
            modules: [PatchModule(id: 3, kind: "{kind}")],
            exposed: [Exposed(name: "Routing", module: 3, control: "crossings")],
        ),
        "other": SubPatch(
            metadata: Metadata(name: "Other"),
            modules: [PatchModule(id: 3, kind: "{kind}")],
            exposed: [Exposed(name: "Routing", module: 3, control: "crossings")],
        ),
    }},
)"#
        )
    };
    let first = ModulePath::top(1).child(2);
    let second = ModulePath::top(1).child(5);
    let (controller, hierarchy) = load_text(&rack(&MATRIX.kind()));
    assert_eq!(crossing(&controller, &hierarchy, &second, 3), 0.5);
    assert_eq!(crossing(&controller, &hierarchy, &first, 3), 0.0);
    let file = Patch::from_ron(&rack(MISSING)).unwrap();
    let (controller, hierarchy) = load(&file);
    let saved = text(&written(&hierarchy, &controller, &file.metadata));
    let (controller, hierarchy) = load_text(&saved.replace(MISSING, &MATRIX.kind()));
    assert_eq!(crossing(&controller, &hierarchy, &second, 3), 0.5);
    assert_eq!(crossing(&controller, &hierarchy, &first, 3), 0.0);
}

/// Paste opens a held grid by the copied values: with "Mix" on a missing
/// module and "Mix A" on a Matrix, the value `Mix A in1_to_out2` belongs
/// to Mix A, which is opened already, so Mix opens no part for it and no
/// name is on the surface twice.
#[test]
fn opening_a_held_grid_skips_a_part_of_an_opened_grid() {
    let text = two_grids(&MATRIX.kind()).replacen(
        &format!(r#"id: 3, kind: "{}""#, MATRIX.kind()),
        &format!(r#"id: 3, kind: "{MISSING}""#),
        1,
    );
    let (controller, mut hierarchy) = load_text(&text);
    let instance = hierarchy.id_at(&ModulePath::root(), 2).expect("the tile");
    let names = ["Mix A in1_to_out2".to_string()];
    hierarchy.open_held(controller.graph(), instance, names.iter());
    let items = hierarchy.surface_items(&ModulePath::top(2));
    let mut seen = std::collections::BTreeSet::new();
    for item in items {
        assert!(seen.insert(&item.name), "`{}` twice", item.name);
    }
    assert!(
        items.iter().any(|e| e.name == "Mix" && e.is_control()),
        "Mix stays held"
    );
}
