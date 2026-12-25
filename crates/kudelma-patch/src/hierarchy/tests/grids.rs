//! A whole crossing grid on a surface: one entry in the file, its values by
//! the grid's name, and the reader's refusals (sub-patches.md, Exposing a
//! whole crossing grid).

use super::*;
use kudelma_core::{SavedValue, param};
use kudelma_modules::route::MATRIX;

/// A sub-patch holding a Matrix whose grid it exposes as Routing, with two
/// of the grid's values set on the instance.
const GRID: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Grid"),
    modules: [
        PatchModule(id: 2, kind: "core.struct.subpatch@1", params: {"Routing in1_to_out2": 0.5, "Routing mute_in3_to_out3": "On"}, subpatch: Some("voice")),
    ],
    subpatches: {
        "voice": SubPatch(
            metadata: Metadata(name: "Voice"),
            modules: [
                PatchModule(id: 3, kind: "core.route.matrix@1"),
            ],
            exposed: [
                Exposed(name: "Routing", module: 3, control: "crossings"),
            ],
        ),
    },
)"#;

/// The Matrix inside [`GRID`]'s instance: its flat id.
fn matrix(hierarchy: &Hierarchy) -> ModuleId {
    hierarchy.id_at(&ModulePath::top(2), 3).expect("the Matrix")
}

/// A file with a grid entry loads, the instance's values reach the
/// Matrix's own parameters and play, and it saves as it was read: one grid
/// entry, and the values by the grid's name.
#[test]
fn a_grid_entry_loads_plays_and_saves_unchanged() {
    let file = Patch::from_ron(GRID).unwrap();
    let (controller, hierarchy) = load(&file);
    let node = controller.graph().node(matrix(&hierarchy)).unwrap();
    assert_eq!(node.params[param!(MATRIX, "in1_to_out2").index()], 0.5);
    assert_eq!(node.params[param!(MATRIX, "mute_in3_to_out3").index()], 1.0);
    let saved = written(&hierarchy, &controller, &file.metadata);
    assert_eq!(saved.subpatches["voice"].exposed, file.subpatches["voice"].exposed);
    let values = &saved.modules.iter().find(|m| m.id == 2).unwrap().params;
    assert_eq!(values.len(), 32, "every value, by the grid's name");
    assert_eq!(values["Routing in1_to_out2"], SavedValue::Number(0.5));
    assert_eq!(values["Routing mute_in3_to_out3"], SavedValue::Choice("On".to_string()));
    // Saved again, it is the same file.
    let (again, rehierarchy) = load(&saved);
    assert_eq!(text(&written(&rehierarchy, &again, &file.metadata)), text(&saved));
}

/// The hierarchy opens the grid into one member for each of the Matrix's
/// parameters, named by the grid's name, each tagged with its grid.
#[test]
fn the_hierarchy_opens_the_grid_into_its_members() {
    let (_, hierarchy) = load_text(GRID);
    let items = hierarchy.surface_items(&ModulePath::top(2));
    assert_eq!(items.len(), 32, "16 levels and 16 mutes");
    let first = &items[0];
    assert_eq!(first.name, "Routing in1_to_out1");
    assert_eq!(first.param(), Some("in1_to_out1"));
    let grid = first.grid.as_ref().expect("a member of the grid");
    assert_eq!((grid.name.as_str(), grid.key.as_str()), ("Routing", "crossings"));
}

/// The grid exposed again on the surface outside, as Mixer: its values are
/// "Mixer" and the Matrix's own parameter, never the inner grid's name too,
/// and they reach the Matrix through both surfaces.
#[test]
fn a_grid_exposed_again_outside_keeps_the_modules_names() {
    let outer = racked();
    let file = Patch::from_ron(&outer).unwrap();
    a_grid_exposed_again_outside_plays(&file);
}

/// [`GRID`]'s voice inside a rack, which exposes its grid again as Mixer,
/// with one value by a part's name.
fn racked() -> String {
    GRID
        .replace(
            r#"PatchModule(id: 2, kind: "core.struct.subpatch@1", params: {"Routing in1_to_out2": 0.5, "Routing mute_in3_to_out3": "On"}, subpatch: Some("voice")),"#,
            r#"PatchModule(id: 1, kind: "core.struct.subpatch@1", params: {"Mixer in1_to_out2": 0.25}, subpatch: Some("rack")),"#,
        )
        .replace(
            r#"    subpatches: {"#,
            r#"    subpatches: {
        "rack": SubPatch(
            metadata: Metadata(name: "Rack"),
            modules: [
                PatchModule(id: 2, kind: "core.struct.subpatch@1", subpatch: Some("voice")),
            ],
            exposed: [
                Exposed(name: "Mixer", module: 2, control: "Routing"),
            ],
        ),"#,
        )
}

/// What [`racked`] plays and saves.
fn a_grid_exposed_again_outside_plays(file: &Patch) {
    let (controller, hierarchy) = load(file);
    let inner = ModulePath::top(1).child(2);
    let matrix = hierarchy.id_at(&inner, 3).expect("the Matrix");
    let node = controller.graph().node(matrix).unwrap();
    assert_eq!(node.params[param!(MATRIX, "in1_to_out2").index()], 0.25);
    let items = hierarchy.surface_items(&ModulePath::top(1));
    assert_eq!(items.len(), 32);
    let member = items
        .iter()
        .find(|e| e.name == "Mixer in1_to_out2")
        .expect("the member");
    assert_eq!(member.param(), Some("Routing in1_to_out2"));
    let saved = written(&hierarchy, &controller, &file.metadata);
    assert_eq!(saved.subpatches["rack"].exposed, file.subpatches["rack"].exposed);
    assert_eq!(saved.subpatches["voice"].exposed, file.subpatches["voice"].exposed);
    let (again, rehierarchy) = load(&saved);
    assert_eq!(text(&written(&rehierarchy, &again, &file.metadata)), text(&saved));
}

/// A grid on a module this build does not have keeps its entry and the
/// instance's values as the file has them (unknown-modules.md).
#[test]
fn a_grid_on_a_placeholder_is_kept_as_written() {
    let file = Patch::from_ron(&GRID.replace(&MATRIX.kind(), "acme.future.router@1")).unwrap();
    let (controller, hierarchy) = load(&file);
    let saved = written(&hierarchy, &controller, &file.metadata);
    assert_eq!(saved.subpatches, file.subpatches, "the definition is as it was");
    let values = &saved.modules.iter().find(|m| m.id == 2).unwrap().params;
    assert_eq!(values, &file.modules[0].params, "the values are the instance's");
}

/// A grid exposed again outside, over a grid on a missing module: the file
/// opens, saves unchanged with the values by their names, and plays them
/// when the module comes back.
#[test]
fn a_grid_exposed_again_over_a_missing_module_is_kept_and_works_again() {
    let missing = racked().replace(&MATRIX.kind(), "acme.future.router@1");
    let file = Patch::from_ron(&missing).unwrap();
    let (controller, hierarchy) = load(&file);
    let saved = written(&hierarchy, &controller, &file.metadata);
    assert_eq!(saved.subpatches, file.subpatches, "the definitions are as they were");
    let values = &saved.modules.iter().find(|m| m.id == 1).unwrap().params;
    assert_eq!(values, &file.modules[0].params, "the values are the instance's");
    let (again, rehierarchy) = load(&saved);
    assert_eq!(text(&written(&rehierarchy, &again, &file.metadata)), text(&saved));
    let back = Patch::from_ron(&text(&saved).replace("acme.future.router@1", &MATRIX.kind())).unwrap();
    let (controller, hierarchy) = load(&back);
    let matrix = hierarchy.id_at(&ModulePath::top(1).child(2), 3).expect("the Matrix");
    let node = controller.graph().node(matrix).unwrap();
    assert_eq!(node.params[param!(MATRIX, "in1_to_out2").index()], 0.25);
}

/// When the missing module comes back, the grid kept on its placeholder
/// opens and plays the values the file kept. The name checks, which cannot
/// run while the names are unknown, run then.
#[test]
fn a_placeholders_grid_works_again_when_its_module_comes_back() {
    let missing = GRID.replace(&MATRIX.kind(), "acme.future.router@1");
    let (controller, hierarchy) = load(&Patch::from_ron(&missing).unwrap());
    let saved = written(&hierarchy, &controller, &Default::default());
    let back = text(&saved).replace("acme.future.router@1", &MATRIX.kind());
    let (controller, hierarchy) = load(&Patch::from_ron(&back).unwrap());
    let node = controller.graph().node(matrix(&hierarchy)).unwrap();
    assert_eq!(node.params[param!(MATRIX, "in1_to_out2").index()], 0.5);
    assert_eq!(node.params[param!(MATRIX, "mute_in3_to_out3").index()], 1.0);
    // A single entry whose name a part of the grid would take loads on
    // the placeholder, and is refused once the module is back.
    let clash = r#"                Exposed(name: "Routing", module: 3, control: "crossings"),
                Exposed(name: "Routing in1_to_out1", module: 3, param: "in2_to_out2"),"#;
    let with_clash = |text: &str| {
        text.replace(
            r#"                Exposed(name: "Routing", module: 3, control: "crossings"),"#,
            clash,
        )
    };
    let held = Patch::from_ron(&with_clash(&missing)).unwrap();
    let EngineParts { mut controller, .. } = create_engine(kudelma_modules::registry(), EngineConfig::default());
    assert!(
        held.load_with_ids(&mut controller, &mut FlatIds::new()).is_ok(),
        "names unknown"
    );
    let error = refusal(clash);
    assert!(
        error.contains("it makes the name `Routing in1_to_out1`, which another item has"),
        "{error}"
    );
}

/// A part the instance does not list takes the inner module's own value,
/// as a single exposed item does.
#[test]
fn a_part_the_instance_does_not_list_takes_the_inner_value() {
    let text = GRID.replace(
        r#"PatchModule(id: 3, kind: "core.route.matrix@1"),"#,
        r#"PatchModule(id: 3, kind: "core.route.matrix@1", params: {"in2_to_out1": 0.75}),"#,
    );
    let (controller, hierarchy) = load(&Patch::from_ron(&text).unwrap());
    let node = controller.graph().node(matrix(&hierarchy)).unwrap();
    assert_eq!(node.params[param!(MATRIX, "in2_to_out1").index()], 0.75);
    assert_eq!(
        node.params[param!(MATRIX, "in1_to_out2").index()],
        0.5,
        "a listed part takes its value"
    );
}

/// A grid with a part missing is never closed up silently: it is not
/// whole, a debug build stops on it, and a release build writes the whole
/// entry.
#[test]
fn a_grid_with_a_part_missing_is_not_whole() {
    let (_, hierarchy) = load(&Patch::from_ron(GRID).unwrap());
    let mut parts = hierarchy.surface_items(&ModulePath::top(2)).to_vec();
    assert!(crate::hierarchy::grids::is_whole(&parts));
    parts.remove(5);
    assert!(!crate::hierarchy::grids::is_whole(&parts));
    let closed = std::panic::catch_unwind(|| crate::hierarchy::grids::close(&parts));
    assert_eq!(closed.is_err(), cfg!(debug_assertions));
    // A release build writes the whole entry, so the file still opens.
    if let Ok(closed) = closed {
        assert_eq!(closed, Patch::from_ron(GRID).unwrap().subpatches["voice"].exposed);
    }
}

/// The error a file with `voice`'s exposed list as `exposed` gives.
fn refusal(exposed: &str) -> String {
    let text = GRID.replace(
        r#"                Exposed(name: "Routing", module: 3, control: "crossings"),"#,
        exposed,
    );
    let EngineParts { mut controller, .. } = create_engine(kudelma_modules::registry(), EngineConfig::default());
    let patch = match Patch::from_ron(&text) {
        Ok(patch) => patch,
        Err(error) => return error.to_string(),
    };
    let error = patch.load_with_ids(&mut controller, &mut FlatIds::new());
    error.expect_err("the file is refused").to_string()
}

/// The reader refuses a bad grid entry and names it: the old `grid` key, a
/// grid with another key, a range on a grid, a grid the module does not have, a grid that
/// overlaps a single entry or itself, and a name that is taken.
#[test]
fn the_reader_refuses_a_bad_grid_entry() {
    let both = refusal(r#"Exposed(name: "Routing", module: 3, param: "in1_to_out1", control: "crossings"),"#);
    assert!(
        both.contains("has more than one of `param`, `display`, `output`, and `control`"),
        "{both}"
    );
    let range = refusal(r#"Exposed(name: "Routing", module: 3, control: "crossings", range: Some((0.0, 0.5))),"#);
    assert!(
        range.contains("exposed item `Routing` is a whole control, and only a parameter has a range"),
        "{range}"
    );
    // A file from before `control` says which key to change, and never
    // opens with the grid's values dropped.
    let old = refusal(r#"Exposed(name: "Routing", module: 3, grid: "crossings"),"#);
    assert!(
        old.contains("exposed item `Routing` uses `grid`, which is now `control`: write `control: \"crossings\"`"),
        "{old}"
    );
    let unknown = refusal(r#"Exposed(name: "Routing", module: 3, control: "levels"),"#);
    assert!(
        unknown.contains("names control `levels`, which module 3 (Matrix) does not have"),
        "{unknown}"
    );
    let overlap = refusal(
        r#"Exposed(name: "Routing", module: 3, control: "crossings"),
                Exposed(name: "In 1 to out 2", module: 3, param: "in1_to_out2"),"#,
    );
    assert_eq!(
        overlap,
        "in sub-patch \"Voice\": exposed items `Routing` and `In 1 to out 2` both expose `in1_to_out2` of module 3 (Matrix)"
    );
    let twice = refusal(
        r#"Exposed(name: "Routing", module: 3, control: "crossings"),
                Exposed(name: "Again", module: 3, control: "crossings"),"#,
    );
    assert!(
        twice.contains("exposed items `Routing` and `Again` both expose"),
        "{twice}"
    );
    let taken = refusal(
        r#"Exposed(name: "Routing", module: 3, control: "crossings"),
                Exposed(name: "Routing in1_to_out1", module: 3, display: "rotation"),"#,
    );
    assert!(
        taken.contains("makes the name `Routing in1_to_out1`, which another item has"),
        "{taken}"
    );
}

/// Two single entries for one parameter stay allowed, as before.
#[test]
fn two_single_entries_for_one_parameter_still_load() {
    let text = GRID
        .replace(
            r#"                Exposed(name: "Routing", module: 3, control: "crossings"),"#,
            r#"                Exposed(name: "A", module: 3, param: "in1_to_out2"),
                Exposed(name: "B", module: 3, param: "in1_to_out2"),"#,
        )
        .replace(
            r#"params: {"Routing in1_to_out2": 0.5, "Routing mute_in3_to_out3": "On"}, "#,
            "",
        );
    let _ = load_text(&text);
}

/// A part of the grid is never renamed, given a range, or unexposed alone,
/// and the whole grid is not exposed from the app yet:
/// its name is the grid's, every cell uses its parameter's full range, and
/// a grid with a hole reads wrong.
#[test]
fn a_part_of_the_grid_is_not_renamed_ranged_or_unexposed_alone() {
    let (controller, mut hierarchy) = load_text(GRID);
    let level = ModulePath::top(2);
    let renamed = hierarchy.rename_exposed(
        controller.graph(),
        controller.registry(),
        &level,
        "Routing in1_to_out2",
        "Wide",
    );
    assert_eq!(renamed, Err(RenameRefusal::GridMember));
    let ranged = hierarchy.set_exposed_range(controller.graph(), &level, "Routing in1_to_out2", Some(0.0), Some(0.5));
    assert_eq!(ranged.err(), Some(RangeRefusal::NoRange));
    assert!(
        !hierarchy.unexpose_name(&level, "Routing in1_to_out2"),
        "not by its name"
    );
    let inner = crate::ItemRef::param("in1_to_out2");
    assert!(
        !hierarchy.unexpose(&level, 3, &inner),
        "not from the crossing's own row"
    );
    assert_eq!(hierarchy.surface_items(&level).len(), 32);
    let grid = crate::ItemRef::control("crossings");
    let exposed = hierarchy.expose(controller.graph(), &level, 3, &grid);
    assert_eq!(exposed, Ok("Routing".to_string()), "exposed already, it keeps its name");
    assert_eq!(hierarchy.surface_items(&level).len(), 32);
}

/// A MIDI mapping on the outside, written by a part's name, moves the
/// Matrix's own parameter, and saves as a mapping on one exposed crossing
/// does: with the module it moves.
#[test]
fn a_mapping_by_a_parts_name_reaches_the_matrix_and_saves_as_for_one_crossing() {
    let mapped = |text: &str, name: &str| {
        text.replace(
            "    subpatches: {",
            &format!(
                "    midi: [PatchMidiMapping(target: (2, \"{name}\"), channel: 0, controller: 7)],\n    subpatches: {{"
            ),
        )
    };
    let file = Patch::from_ron(&mapped(GRID, "Routing in1_to_out2")).unwrap();
    let (controller, hierarchy) = load(&file);
    let (_, mapping) = controller.graph().midi_mappings().next().expect("the mapping");
    assert_eq!(mapping.target, matrix(&hierarchy));
    assert_eq!(mapping.param, param!(MATRIX, "in1_to_out2").index());
    let saved = written(&hierarchy, &controller, &file.metadata);
    let single = GRID
        .replace(r#"control: "crossings""#, r#"param: "in1_to_out2""#)
        .replace(
            r#""Routing in1_to_out2": 0.5, "Routing mute_in3_to_out3": "On""#,
            r#""Routing": 0.5"#,
        );
    let single = Patch::from_ron(&mapped(&single, "Routing")).unwrap();
    let (one, one_hierarchy) = load(&single);
    let one_saved = written(&one_hierarchy, &one, &single.metadata);
    assert_eq!(saved.midi, one_saved.midi);
    assert_eq!(saved.subpatches["voice"].midi, one_saved.subpatches["voice"].midi);
    assert_eq!(saved.subpatches["voice"].midi.len(), 1);
    let (again, _) = load(&saved);
    let (_, mapping) = again.graph().midi_mappings().next().expect("the mapping, reloaded");
    assert_eq!(mapping.param, param!(MATRIX, "in1_to_out2").index());
}

/// An assignment on the outside, written by a part's name, reaches the
/// Matrix's own parameter, and saves back by the same name.
#[test]
fn an_assignment_by_a_parts_name_reaches_the_matrix_and_saves_back() {
    let sine = kudelma_modules::osc::OSCILLATOR.kind();
    let text = GRID.replace(
        "    subpatches: {",
        "    modulation: [PatchModulation(source: (4, \"out\"), target: (2, \"Routing in1_to_out2\"), depth: 0.25)],\n    subpatches: {",
    ).replace(
        "    modules: [\n",
        &format!("    modules: [\n        PatchModule(id: 4, kind: \"{sine}\"),\n"),
    );
    let file = Patch::from_ron(&text).unwrap();
    let (controller, hierarchy) = load(&file);
    let (_, assignment) = controller.graph().assignments().next().expect("the assignment");
    assert_eq!(assignment.target, matrix(&hierarchy));
    assert_eq!(assignment.param, param!(MATRIX, "in1_to_out2").index());
    let saved = written(&hierarchy, &controller, &file.metadata);
    assert_eq!(saved.modulation.len(), 1);
    assert_eq!(saved.modulation[0].target, (2, "Routing in1_to_out2".to_string()));
}

/// A file with a grid on its front panel, made a sub-patch with an
/// assignment from its Transport to a crossing: the grid's part already
/// stands for the crossing, so no single entry is added beside it, and the
/// patch it goes into still opens.
#[test]
fn inserting_a_file_whose_grid_an_assignment_reaches_keeps_one_entry() {
    let file = Patch::from_ron(&format!(
        r#"Patch(
    version: 1,
    modules: [
        PatchModule(id: 3, kind: "{matrix}"),
        PatchModule(id: 9, kind: "{transport}"),
    ],
    modulation: [PatchModulation(source: (9, "bar_phase"), target: (3, "in1_to_out2"), depth: 0.5)],
    exposed: [
        Exposed(name: "Routing", module: 3, control: "crossings"),
    ],
)"#,
        matrix = MATRIX.kind(),
        transport = kudelma_modules::transport::TRANSPORT.kind(),
    ))
    .unwrap();
    let registry = kudelma_modules::registry();
    let (definition, _) = SubPatch::from_patch(&file, &registry, None);
    assert_eq!(definition.exposed, file.exposed, "only the grid");
    let (mut controller, mut hierarchy) = load_text(FLAT);
    let inserted = hierarchy
        .insert(&mut controller, &ModulePath::root(), &file, None)
        .unwrap();
    hierarchy.sync(&mut controller).unwrap();
    let saved = written(&hierarchy, &controller, &Metadata::default());
    let _ = load(&Patch::from_ron(&text(&saved)).unwrap());
    assert_eq!(hierarchy.exposed_items(inserted.instance).count(), 32);
}

mod controls;
mod names;
mod panel;
