//! Editing, boundary wiring, and exposed parameters.

use super::*;
use kudelma_core::param;
use kudelma_modules::filter;

/// Collapsing the phase generator, the saw, and the filter, which two
/// cables feed and one cable leaves, gives a tile with two inputs and one
/// output. The graph does not change, and the file the hierarchy writes
/// flattens back to the same cables.
#[test]
fn collapsing_three_modules_gives_two_inputs_and_one_output() {
    let (mut controller, mut hierarchy) = load_text(FLAT);
    let before = cables(&controller);
    let made = hierarchy
        .collapse(controller.graph(), &ModulePath::root(), &[2, 3, 4])
        .unwrap();
    assert_eq!(made.inputs.len(), 2, "{made:?}");
    assert_eq!(made.outputs.len(), 1, "{made:?}");
    assert_eq!(made.members.len(), 3);
    let (inputs, outputs) = hierarchy.instance_ports(made.instance);
    assert_eq!(
        inputs.iter().map(|(_, name)| name.as_str()).collect::<Vec<_>>(),
        ["Pitch", "Cutoff"]
    );
    assert_eq!(outputs[0].1, "Low-pass");
    // The members kept their ids and moved inside.
    assert_eq!(hierarchy.level_of(ModuleId(3)), hierarchy.path_of(made.instance));
    assert_eq!(hierarchy.path_of(ModuleId(3)).last(), 3);
    hierarchy.sync(&mut controller).unwrap();
    assert_eq!(cables(&controller), before, "collapsing changes no cable");
    // The file: both levels, and the fan-out from the filter stays
    // outside as two cables from the one output port.
    let saved = written(&hierarchy, &controller, &Metadata::default());
    assert_eq!(saved.subpatches.len(), 1);
    let definition = saved.subpatches.values().next().unwrap();
    assert_eq!(definition.metadata.name, DEFAULT_NAME);
    assert_eq!(definition.modules.len(), 6);
    assert_eq!(saved.cables.iter().filter(|c| c.from.0 == made.instance.0).count(), 2);
    let (again, again_h) = load(&saved);
    assert_eq!(
        cables_by_path(&again, &again_h),
        cables_by_path(&controller, &hierarchy)
    );
}

/// Dissolving the sub-patch gives back the same modules and cables as
/// the flat file (Collapsing, point 7, in reverse).
#[test]
fn dissolving_gives_back_the_same_modules_and_cables() {
    let file = Patch::from_ron(FLAT).unwrap();
    let (mut controller, mut hierarchy) = load(&file);
    let made = hierarchy
        .collapse(controller.graph(), &ModulePath::root(), &[2, 3, 4])
        .unwrap();
    hierarchy.sync(&mut controller).unwrap();
    let undone = hierarchy.dissolve(controller.graph(), made.instance).unwrap();
    assert_eq!(undone.name, DEFAULT_NAME);
    assert_eq!(undone.members, vec![ModuleId(2), ModuleId(3), ModuleId(4)]);
    assert_eq!(undone.removed.len(), 4);
    hierarchy.sync(&mut controller).unwrap();
    assert!(hierarchy.is_flat());
    assert_eq!(text(&written(&hierarchy, &controller, &file.metadata)), text(&file));
}

/// An assignment from outside onto a parameter inside becomes an exposed
/// parameter, and the file targets the exposed name (Collapsing, point 4).
#[test]
fn an_outside_assignment_becomes_an_exposed_parameter() {
    let (mut controller, mut hierarchy) = load_text(FLAT);
    let lfo = OutputRef {
        module: ModuleId(5),
        port: 0,
    };
    let cutoff = param!(filter::SVF, "cutoff").index();
    controller.add_assignment(lfo, ModuleId(4), cutoff, 0.5).unwrap();
    controller.commit().unwrap();
    let made = hierarchy
        .collapse(controller.graph(), &ModulePath::root(), &[2, 3, 4])
        .unwrap();
    let definition = hierarchy.definition_of(made.instance).unwrap();
    assert_eq!(definition.exposed.len(), 1);
    assert_eq!(definition.exposed[0].name, "Cutoff");
    assert_eq!(definition.exposed[0].module, 4);
    assert_eq!(definition.exposed[0].item.name, "cutoff");
    assert_eq!(
        definition.defaults[&(4, "cutoff".to_string())].value,
        Some(kudelma_core::SavedValue::Number(800.0))
    );
    hierarchy.sync(&mut controller).unwrap();
    let saved = written(&hierarchy, &controller, &Metadata::default());
    assert_eq!(saved.modulation.len(), 1);
    assert_eq!(saved.modulation[0].target, (made.instance.0, "Cutoff".to_string()));
    let instance = saved.modules.iter().find(|m| m.id == made.instance.0).unwrap();
    assert_eq!(
        instance.params.get("Cutoff"),
        Some(&kudelma_core::SavedValue::Number(800.0))
    );
    // The file plays the same assignment.
    let (again, again_h) = load(&saved);
    let assignments: Vec<_> = again.graph().assignments().map(|(_, a)| *a).collect();
    assert_eq!(assignments.len(), 1);
    assert_eq!(
        again_h.path_of(assignments[0].target),
        ModulePath(vec![made.instance.0, 4])
    );
    assert_eq!(assignments[0].source, lfo);
}

/// An assignment from inside to a parameter outside gets an output port
/// for its source, and the file's assignment starts at that port.
#[test]
fn an_inside_assignment_gets_an_output_port() {
    let (mut controller, mut hierarchy) = load_text(FLAT);
    let lfo = OutputRef {
        module: ModuleId(5),
        port: 0,
    };
    let cutoff = param!(filter::SVF, "cutoff").index();
    controller.add_assignment(lfo, ModuleId(4), cutoff, 0.5).unwrap();
    controller.commit().unwrap();
    let made = hierarchy
        .collapse(controller.graph(), &ModulePath::root(), &[5])
        .unwrap();
    assert_eq!(made.outputs.len(), 1);
    hierarchy.sync(&mut controller).unwrap();
    let saved = written(&hierarchy, &controller, &Metadata::default());
    assert_eq!(saved.modulation[0].source, (made.instance.0, "Out".to_string()));
    let (again, again_h) = load(&saved);
    let assignments: Vec<_> = again.graph().assignments().map(|(_, a)| *a).collect();
    assert_eq!(assignments.len(), 1);
    assert_eq!(
        again_h.path_of(assignments[0].source.module),
        ModulePath(vec![made.instance.0, 5])
    );
    assert_eq!(assignments[0].target, ModuleId(4));
}

/// The Transport and a top-level Sub-patch Input count as outside: their
/// cables into the selection become ports, and selecting only them is
/// refused with the message (Collapsing, point 6).
#[test]
fn the_transport_and_top_level_ports_stay_outside() {
    let text = r#"Patch(
        version: 1,
        modules: [
            PatchModule(id: 1, kind: "core.struct.input@1"),
            PatchModule(id: 2, kind: "core.math.multiply@1"),
            PatchModule(id: 3, kind: "core.io.audio-out@1"),
            PatchModule(id: 4, kind: "core.clock.transport@1"),
            PatchModule(id: 5, kind: "core.osc.oscillator@1"),
        ],
        cables: [
            PatchCable(from: (1, "out"), to: (2, "a")),
            PatchCable(from: (4, "beat_phase"), to: (5, "phase")),
            PatchCable(from: (5, "out"), to: (2, "b")),
            PatchCable(from: (2, "out"), to: (3, "in")),
        ],
    )"#;
    let (mut controller, mut hierarchy) = load_text(text);
    assert_eq!(
        hierarchy
            .collapse(controller.graph(), &ModulePath::root(), &[4, 1])
            .unwrap_err(),
        NOTHING_TO_COLLAPSE
    );
    let made = hierarchy
        .collapse(controller.graph(), &ModulePath::root(), &[1, 2, 4, 5])
        .unwrap();
    assert_eq!(made.members, vec![ModuleId(2), ModuleId(5)]);
    assert_eq!(made.inputs.len(), 2, "the Sub-patch Input's and the Transport's cables");
    assert_eq!(hierarchy.level_of(ModuleId(1)), ModulePath::root());
    assert_eq!(hierarchy.level_of(ModuleId(4)), ModulePath::root());
    let before = cables(&controller);
    hierarchy.sync(&mut controller).unwrap();
    assert_eq!(cables(&controller), before);
}

/// The Scale and Tuning module counts as outside, as the Transport does: its
/// cable into the selection becomes a port, and selecting only it is
/// refused with the message (Collapsing, point 6; rule 8).
#[test]
fn the_scale_module_stays_outside() {
    let text = r#"Patch(
        version: 1,
        modules: [
            PatchModule(id: 1, kind: "core.pitch.scale@1"),
            PatchModule(id: 2, kind: "core.osc.oscillator@1"),
            PatchModule(id: 3, kind: "core.io.audio-out@1"),
        ],
        cables: [
            PatchCable(from: (1, "root"), to: (2, "pitch")),
            PatchCable(from: (2, "out"), to: (3, "in")),
        ],
    )"#;
    let (mut controller, mut hierarchy) = load_text(text);
    assert_eq!(
        hierarchy
            .collapse(controller.graph(), &ModulePath::root(), &[1])
            .unwrap_err(),
        NOTHING_TO_COLLAPSE
    );
    let made = hierarchy
        .collapse(controller.graph(), &ModulePath::root(), &[1, 2])
        .unwrap();
    assert_eq!(made.members, vec![ModuleId(2)]);
    assert_eq!(made.inputs.len(), 1, "the Scale and Tuning module's cable");
    assert_eq!(hierarchy.level_of(ModuleId(1)), ModulePath::root());
    let before = cables(&controller);
    hierarchy.sync(&mut controller).unwrap();
    assert_eq!(cables(&controller), before);
}

/// A Scale and Tuning module at a version this build does not know loads as
/// a placeholder, and still stays outside a collapse, since flattening
/// refuses one inside a sub-patch at any version.
#[test]
fn a_scale_module_of_another_version_stays_outside() {
    let text = r#"Patch(
        version: 1,
        modules: [
            PatchModule(id: 1, kind: "core.pitch.scale@2"),
            PatchModule(id: 2, kind: "core.osc.oscillator@1"),
            PatchModule(id: 3, kind: "core.io.audio-out@1"),
        ],
        cables: [
            PatchCable(from: (1, "root"), to: (2, "pitch")),
            PatchCable(from: (2, "out"), to: (3, "in")),
        ],
    )"#;
    let (mut controller, mut hierarchy) = load_text(text);
    assert!(controller.graph().node(ModuleId(1)).unwrap().unknown.is_some());
    assert_eq!(
        hierarchy
            .collapse(controller.graph(), &ModulePath::root(), &[1])
            .unwrap_err(),
        NOTHING_TO_COLLAPSE
    );
    let made = hierarchy
        .collapse(controller.graph(), &ModulePath::root(), &[1, 2])
        .unwrap();
    assert_eq!(made.members, vec![ModuleId(2)]);
    assert_eq!(hierarchy.level_of(ModuleId(1)), ModulePath::root());
    hierarchy.sync(&mut controller).unwrap();
}

/// A sub-patch can hold a sub-patch: collapsing an instance with a module
/// keeps the inner one, and the file flattens back to the same cables.
#[test]
fn a_nested_collapse_keeps_the_inner_instance() {
    let (mut controller, mut hierarchy) = load_text(FLAT);
    let before = cables(&controller);
    let inner = hierarchy
        .collapse(controller.graph(), &ModulePath::root(), &[2, 3])
        .unwrap();
    hierarchy.sync(&mut controller).unwrap();
    let outer = hierarchy
        .collapse(controller.graph(), &ModulePath::root(), &[inner.instance.0, 4])
        .unwrap();
    hierarchy.sync(&mut controller).unwrap();
    assert_eq!(cables(&controller), before);
    assert_eq!(hierarchy.level_of(inner.instance), hierarchy.path_of(outer.instance));
    assert_eq!(
        hierarchy.path_names(&hierarchy.path_of(inner.instance)),
        vec!["Sub-patch 2".to_string(), "Sub-patch".to_string()]
    );
    let saved = written(&hierarchy, &controller, &Metadata::default());
    assert_eq!(saved.subpatches.len(), 2);
    let (again, again_h) = load(&saved);
    assert_eq!(
        cables_by_path(&again, &again_h),
        cables_by_path(&controller, &hierarchy)
    );
    // And back out, twice.
    hierarchy.dissolve(controller.graph(), outer.instance).unwrap();
    hierarchy.sync(&mut controller).unwrap();
    hierarchy.dissolve(controller.graph(), inner.instance).unwrap();
    hierarchy.sync(&mut controller).unwrap();
    assert!(hierarchy.is_flat());
    assert_eq!(cables(&controller), before);
}

/// Inside a definition, a Sub-patch Input cabled straight to a Sub-patch Output is
/// a pass-through: syncing joins what feeds the instance to what it feeds.
#[test]
fn a_pass_through_made_by_hand_joins_the_outside_cables() {
    let (mut controller, mut hierarchy) = load_text(FLAT);
    let made = hierarchy
        .collapse(controller.graph(), &ModulePath::root(), &[3, 4])
        .unwrap();
    hierarchy.sync(&mut controller).unwrap();
    let inside = hierarchy.path_of(made.instance);
    let phase_in = hierarchy.path_of(made.inputs[0]).last();
    let out = hierarchy.path_of(made.outputs[0]).last();
    hierarchy.connect(&inside, (phase_in, "out".to_string()), (out, "in".to_string()));
    hierarchy.sync(&mut controller).unwrap();
    let now = cables(&controller);
    assert!(now.contains(&((2, "phase".to_string()), (9, "in".to_string()))));
    assert!(now.contains(&((2, "phase".to_string()), (11, "in".to_string()))));
    assert!(!now.contains(&((4, "low_pass".to_string()), (9, "in".to_string()))));
    assert!(hierarchy.is_implied(
        controller.graph(),
        OutputRef {
            module: ModuleId(2),
            port: 0
        },
        InputRef {
            module: ModuleId(9),
            port: 0
        }
    ));
    let saved = written(&hierarchy, &controller, &Metadata::default());
    let (again, again_h) = load(&saved);
    assert_eq!(
        cables_by_path(&again, &again_h),
        cables_by_path(&controller, &hierarchy)
    );
}

/// Outside, a new cable into an instance port replaces the one there, and
/// inside, taking the port's cable away leaves the input unfed.
#[test]
fn links_replace_and_remove_the_cables_they_imply() {
    let (mut controller, mut hierarchy) = load_text(FLAT);
    let made = hierarchy
        .collapse(controller.graph(), &ModulePath::root(), &[2, 3, 4])
        .unwrap();
    hierarchy.sync(&mut controller).unwrap();
    let instance = hierarchy.path_of(made.instance).last();
    // The LFO now feeds the pitch port instead of the note.
    hierarchy.connect(
        &ModulePath::root(),
        (5, "out".to_string()),
        (instance, "Pitch".to_string()),
    );
    hierarchy.sync(&mut controller).unwrap();
    let now = cables(&controller);
    assert!(now.contains(&((5, "out".to_string()), (2, "pitch".to_string()))));
    assert!(!now.contains(&((1, "pitch".to_string()), (2, "pitch".to_string()))));
    // Inside, the cutoff port no longer feeds the filter.
    let inside = hierarchy.path_of(made.instance);
    assert!(hierarchy.disconnect(&inside, &(4, "cutoff".to_string())));
    hierarchy.sync(&mut controller).unwrap();
    let now = cables(&controller);
    assert!(!now.contains(&((5, "out".to_string()), (4, "cutoff".to_string()))));
    assert!(!hierarchy.disconnect(&inside, &(4, "cutoff".to_string())));
}

/// Removing an instance takes every module inside it, its ports, and the
/// cables through them.
#[test]
fn removing_an_instance_removes_everything_inside() {
    let (mut controller, mut hierarchy) = load_text(FLAT);
    let made = hierarchy
        .collapse(controller.graph(), &ModulePath::root(), &[2, 3, 4])
        .unwrap();
    hierarchy.sync(&mut controller).unwrap();
    let removed = hierarchy.remove(controller.graph(), made.instance);
    assert_eq!(removed.modules, vec![ModuleId(2), ModuleId(3), ModuleId(4)]);
    assert_eq!(removed.tiles.len(), 7, "{removed:?}");
    for id in &removed.modules {
        controller.remove_module(*id).unwrap();
    }
    hierarchy.sync(&mut controller).unwrap();
    assert!(hierarchy.is_flat());
    assert!(
        cables(&controller)
            .iter()
            .all(|(from, to)| [1, 5, 9, 10, 11].contains(&from.0) && [1, 5, 9, 10, 11].contains(&to.0))
    );
    assert_eq!(hierarchy.tile(controller.graph(), made.instance), None);
}

/// A restored snapshot keeps the ids handed out since, so no id is ever
/// given out twice (undo.md, rule 5).
#[test]
fn restoring_a_snapshot_keeps_the_ids_handed_out_since() {
    let (controller, mut hierarchy) = load_text(FLAT);
    let snapshot = hierarchy.clone();
    let (_, added) = hierarchy.new_module(&ModulePath::root()).unwrap();
    assert_eq!(added, ModuleId(12));
    hierarchy.restore(&snapshot);
    assert_eq!(hierarchy.ids().next_free(), 13);
    assert_eq!(hierarchy.new_module(&ModulePath::root()).unwrap().1, ModuleId(13));
    assert_eq!(hierarchy.level_of(ModuleId(13)), ModulePath::root());
    assert_eq!(
        hierarchy.tile(controller.graph(), ModuleId(13)),
        None,
        "not in the graph yet"
    );
}

/// At the top level a new module's level id is its flat id; inside, the
/// level id is the definition's next and the flat id the table's.
#[test]
fn new_modules_take_ids_from_the_table() {
    let (mut controller, mut hierarchy) = load_text(FLAT);
    let made = hierarchy
        .collapse(controller.graph(), &ModulePath::root(), &[2, 3, 4])
        .unwrap();
    hierarchy.sync(&mut controller).unwrap();
    let inside = hierarchy.path_of(made.instance);
    let (path, id) = hierarchy.new_module(&inside).unwrap();
    assert_eq!(path.parent(), Some(inside.clone()));
    assert_eq!(path.last(), 8, "after the members 2, 3, 4 and the ports 5, 6, 7");
    assert!(id.0 > 11, "{id:?}");
    assert_ne!(path.last(), id.0);
    let (top_path, top_id) = hierarchy.new_module(&ModulePath::root()).unwrap();
    assert_eq!(top_path, ModulePath::top(top_id.0));
    // A port added inside gets a unique name.
    let port = hierarchy.add_port(&inside, Direction::Input, "Pitch").unwrap();
    assert_eq!(
        hierarchy.tile(controller.graph(), port),
        Some(Tile::Port(Direction::Input, "Pitch 2".to_string()))
    );
    assert!(hierarchy.add_port(&ModulePath::root(), Direction::Input, "in").is_err());
}

/// The names along a path, for the breadcrumb, and what each tile is.
#[test]
fn the_breadcrumb_names_and_tiles_follow_the_path() {
    let (controller, hierarchy) = load(&nested_example());
    let filter = hierarchy.path_of(hierarchy.id_at(&ModulePath::top(2), 5).unwrap());
    assert_eq!(filter, ModulePath(vec![2, 5]));
    assert_eq!(
        hierarchy.path_names(&filter),
        vec!["Voice".to_string(), "Filter".to_string()]
    );
    assert_eq!(hierarchy.path_names(&ModulePath::root()), Vec::<String>::new());
    assert_eq!(
        hierarchy.tile(controller.graph(), ModuleId(2)),
        Some(Tile::Instance("voice".to_string()))
    );
    let tiles = hierarchy.structural_tiles(&filter);
    assert_eq!(tiles.len(), 3);
    assert_eq!(tiles[0].1, Tile::Port(Direction::Input, "in".to_string()));
    assert_eq!(tiles[2].1, Tile::Port(Direction::Output, "out".to_string()));
    // The cables the Filter level shows: five, two of them links from the
    // ports and one into the output port.
    let shown = hierarchy.level_cables(controller.graph(), &filter);
    assert_eq!(shown.len(), 5);
    assert_eq!(shown.iter().filter(|c| c.link).count(), 3);
    // Behind the Voice's pitch port stands the saw's pitch input; behind
    // its out port, the VCA.
    let (inputs, outputs) = hierarchy.instance_ports(ModuleId(2));
    assert_eq!(inputs.len(), 2);
    assert_eq!(outputs.len(), 2);
    let voice = ModulePath::top(2);
    let behind = hierarchy.inputs_behind(controller.graph(), &ModulePath::root(), &(2, "pitch".to_string()));
    assert_eq!(behind, vec![(hierarchy.id_at(&voice, 4).unwrap(), "pitch".to_string())]);
    let behind = hierarchy.source_behind(controller.graph(), &ModulePath::root(), &(2, "out".to_string()));
    assert_eq!(behind, Some((hierarchy.id_at(&voice, 7).unwrap(), "out".to_string())));
}

/// The live cutoff of the state variable filter in the nested example,
/// wherever it now sits, in a freshly loaded engine.
fn reloaded_cutoff(saved: &Patch) -> f32 {
    let (again, _) = load(saved);
    let graph = again.graph();
    let (id, node) = graph
        .nodes()
        .find(|(_, node)| node.descriptor.id == filter::SVF.id)
        .expect("the filter is still there");
    let index = param!(filter::SVF, "cutoff").index();
    let _ = id;
    node.params[index]
}

/// Dissolving the Filter inside the Voice, whose definition exposes the
/// Filter's cutoff, keeps that exposure: it now names the filter module
/// itself, the saved file loads, and the top instance's 300 Hz still
/// reaches the filter.
#[test]
fn dissolving_inside_a_sub_patch_keeps_the_outer_exposure() {
    let file = nested_example();
    let (mut controller, mut hierarchy) = load(&file);
    let before = cables_by_path(&controller, &hierarchy);
    let voice = ModulePath::top(2);
    let filter = hierarchy.id_at(&voice, 5).unwrap();
    hierarchy.dissolve(controller.graph(), filter).unwrap();
    hierarchy.sync(&mut controller).unwrap();
    assert_eq!(cables(&controller).len(), before.len());
    let saved = written(&hierarchy, &controller, &file.metadata);
    assert_eq!(saved.subpatches.len(), 1);
    let definition = &saved.subpatches["voice"];
    let svf = definition
        .modules
        .iter()
        .find(|m| m.kind == filter::SVF.kind())
        .expect("the filter is in the Voice now");
    assert_eq!(definition.exposed.len(), 1);
    assert_eq!(definition.exposed[0].module, svf.id);
    assert_eq!(definition.exposed[0].item.name, "cutoff");
    assert_eq!(
        definition.exposed[0].range,
        Some((20.0, 20000.0)),
        "the inner range carried up"
    );
    assert_eq!(
        svf.params.get("cutoff"),
        Some(&kudelma_core::SavedValue::Number(1000.0)),
        "the stored value stays the definition's"
    );
    assert_eq!(reloaded_cutoff(&saved), 300.0);
}

/// Collapsing the Filter and the saw inside the Voice carries the Voice's
/// exposure of the cutoff through the new sub-patch, and the file loads
/// with the same cutoff.
#[test]
fn collapsing_inside_a_sub_patch_keeps_the_outer_exposure() {
    let file = nested_example();
    let (mut controller, mut hierarchy) = load(&file);
    let voice = ModulePath::top(2);
    let filter = hierarchy.id_at(&voice, 5).unwrap();
    let saw = hierarchy.id_at(&voice, 4).unwrap();
    let made = hierarchy
        .collapse(controller.graph(), &voice, &[filter.0, saw.0])
        .unwrap();
    hierarchy.sync(&mut controller).unwrap();
    let saved = written(&hierarchy, &controller, &file.metadata);
    assert_eq!(saved.subpatches.len(), 3);
    let voice_def = &saved.subpatches["voice"];
    assert_eq!(voice_def.exposed.len(), 1);
    assert_eq!(voice_def.exposed[0].module, hierarchy.path_of(made.instance).last());
    assert_eq!(voice_def.exposed[0].item.name, "cutoff");
    let new_def = &saved.subpatches["sub-patch"];
    assert_eq!(new_def.exposed.len(), 1);
    assert_eq!(new_def.exposed[0].name, "cutoff");
    assert_eq!(
        (new_def.exposed[0].module, new_def.exposed[0].item.name.as_str()),
        (5, "cutoff")
    );
    assert_eq!(reloaded_cutoff(&saved), 300.0);
    // The instance between stores no value of its own.
    let between = voice_def.modules.iter().find(|m| m.is_instance()).unwrap();
    assert!(between.params.is_empty());
}

/// Removing a module whose parameter is exposed takes the exposure with
/// it, and every re-exposure above: the saved file loads again.
#[test]
fn removing_an_exposed_module_drops_its_exposure_at_every_level() {
    let file = nested_example();
    let (mut controller, mut hierarchy) = load(&file);
    let svf = hierarchy.id_at(&ModulePath(vec![2, 5]), 3).unwrap();
    let removed = hierarchy.remove(controller.graph(), svf);
    assert_eq!(removed.modules, vec![svf]);
    hierarchy.sync_without(&mut controller, &removed.modules).unwrap();
    controller.remove_module(svf).unwrap();
    let saved = written(&hierarchy, &controller, &file.metadata);
    assert!(saved.subpatches["filter"].exposed.is_empty());
    assert!(saved.subpatches["voice"].exposed.is_empty());
    let top = saved.modules.iter().find(|m| m.id == 2).unwrap();
    assert!(top.params.is_empty(), "no value for a parameter that is gone");
    let (again, _) = load(&saved);
    assert!(again.graph().nodes().all(|(_, n)| n.descriptor.id != filter::SVF.id));
    // Later edits still work.
    hierarchy
        .collapse(controller.graph(), &ModulePath::root(), &[1])
        .unwrap();
    hierarchy.sync(&mut controller).unwrap();
}

/// Removing a connected port takes the cables through it on both sides,
/// and the saved file loads again.
#[test]
fn removing_a_connected_port_drops_the_cables_through_it() {
    let file = nested_example();
    let (mut controller, mut hierarchy) = load(&file);
    let voice = ModulePath::top(2);
    let pitch = hierarchy.id_at(&voice, 1).unwrap();
    let removed = hierarchy.remove(controller.graph(), pitch);
    assert!(removed.modules.is_empty());
    hierarchy.sync(&mut controller).unwrap();
    let saw = hierarchy.id_at(&voice, 4).unwrap();
    assert!(
        !cables(&controller)
            .iter()
            .any(|(from, to)| from.0 == 1 && to.0 == saw.0),
        "the note no longer reaches the saw"
    );
    let saved = written(&hierarchy, &controller, &file.metadata);
    assert!(!saved.cables.iter().any(|c| c.to == (2, "pitch".to_string())));
    let (inputs, _) = hierarchy.instance_ports(ModuleId(2));
    assert_eq!(inputs.len(), 1);
    load(&saved);
}

/// Two assignments onto one inner parameter expose it once, and both
/// saved assignments target that one name.
#[test]
fn two_assignments_to_one_parameter_expose_it_once() {
    let (mut controller, mut hierarchy) = load_text(FLAT);
    let cutoff = param!(filter::SVF, "cutoff").index();
    for source in [1, 5] {
        controller
            .add_assignment(
                OutputRef {
                    module: ModuleId(source),
                    port: 0,
                },
                ModuleId(4),
                cutoff,
                0.5,
            )
            .unwrap();
    }
    controller.commit().unwrap();
    let made = hierarchy
        .collapse(controller.graph(), &ModulePath::root(), &[2, 3, 4])
        .unwrap();
    hierarchy.sync(&mut controller).unwrap();
    let definition = hierarchy.definition_of(made.instance).unwrap();
    assert_eq!(definition.exposed.len(), 1);
    let saved = written(&hierarchy, &controller, &Metadata::default());
    assert_eq!(saved.modulation.len(), 2);
    assert!(
        saved
            .modulation
            .iter()
            .all(|a| a.target == (made.instance.0, "Cutoff".to_string()))
    );
    let (again, _) = load(&saved);
    assert_eq!(again.graph().assignments().count(), 2);
}

/// Expose, as the inspector does it: the envelope's attack inside the
/// Voice gets a surface name from its label, its own value is stored for
/// the file, the instance carries the live value, and the saved file
/// loads with the new surface entry. Unexpose takes it off again and the
/// file is back to what was loaded.
#[test]
fn exposing_and_unexposing_a_parameter_round_trip_through_the_file() {
    let file = nested_example();
    let (mut controller, mut hierarchy) = load(&file);
    let voice = ModulePath::top(2);
    assert_eq!(
        hierarchy.expose(controller.graph(), &ModulePath::top(9), 2, &ItemRef::param("cutoff")),
        Err(EXPOSE_NO_LEVEL.to_string())
    );
    assert!(
        hierarchy
            .expose(controller.graph(), &voice, 6, &ItemRef::param("nothing"))
            .is_err()
    );
    assert!(
        hierarchy
            .expose(controller.graph(), &voice, 1, &ItemRef::param("out"))
            .is_err(),
        "a port"
    );
    let name = hierarchy
        .expose(controller.graph(), &voice, 6, &ItemRef::param("attack"))
        .unwrap();
    assert_eq!(name, "Attack");
    // Exposing it again changes nothing.
    assert_eq!(
        hierarchy
            .expose(controller.graph(), &voice, 6, &ItemRef::param("attack"))
            .unwrap(),
        "Attack"
    );
    let definition = hierarchy.definition_at(&voice).unwrap();
    assert_eq!(definition.exposed.len(), 2);
    assert_eq!(
        definition.defaults[&(6, "attack".to_string())].value,
        Some(kudelma_core::SavedValue::Number(0.005))
    );
    hierarchy.sync(&mut controller).unwrap();
    let saved = written(&hierarchy, &controller, &file.metadata);
    let instance = saved.modules.iter().find(|m| m.id == 2).unwrap();
    assert_eq!(
        instance.params.get("Attack"),
        Some(&kudelma_core::SavedValue::Number(0.005))
    );
    let envelope = saved.subpatches["voice"].modules.iter().find(|m| m.id == 6).unwrap();
    assert!(envelope.ranges.is_empty(), "a default control range is not written");
    assert!(
        saved.subpatches["voice"]
            .exposed
            .iter()
            .any(|e| e.name == "Attack" && e.module == 6 && e.param() == Some("attack"))
    );
    let (_, again) = load(&saved);
    assert_eq!(
        again.exposed_target(ModuleId(2), ItemIndex(1)).map(|t| t.param),
        Some("attack".to_string())
    );

    assert!(hierarchy.unexpose(&voice, 6, &ItemRef::param("attack")));
    assert!(!hierarchy.unexpose(&voice, 6, &ItemRef::param("attack")));
    let definition = hierarchy.definition_at(&voice).unwrap();
    assert_eq!(definition.exposed.len(), 1);
    assert!(!definition.defaults.contains_key(&(6, "attack".to_string())));
    hierarchy.sync(&mut controller).unwrap();
    assert_eq!(text(&written(&hierarchy, &controller, &file.metadata)), text(&file));
}

/// Unexposing on the Voice takes the filter's cutoff off the Voice's
/// surface and leaves the Filter's own exposure; the inner instance then
/// carries the live value, so the sound stays. Unexposing inside the
/// Filter takes both off, since the Voice's entry had nothing left to
/// stand for, and the filter module keeps the live value.
#[test]
fn unexposing_at_one_level_leaves_the_exposures_below() {
    let file = nested_example();
    let voice = ModulePath::top(2);
    let filter = voice.child(5);

    let (mut controller, mut hierarchy) = load(&file);
    assert!(
        !hierarchy.unexpose(&ModulePath::root(), 2, &ItemRef::param("cutoff")),
        "the top has no surface"
    );
    assert!(hierarchy.unexpose(&voice, 5, &ItemRef::param("cutoff")));
    assert!(hierarchy.definition_at(&voice).unwrap().exposed.is_empty());
    assert_eq!(hierarchy.definition_at(&filter).unwrap().exposed.len(), 1);
    hierarchy.sync(&mut controller).unwrap();
    let saved = written(&hierarchy, &controller, &file.metadata);
    assert!(saved.modules.iter().find(|m| m.id == 2).unwrap().params.is_empty());
    let inner_instance = saved.subpatches["voice"].modules.iter().find(|m| m.id == 5).unwrap();
    assert_eq!(
        inner_instance.params.get("cutoff"),
        Some(&kudelma_core::SavedValue::Number(300.0))
    );
    assert_eq!(reloaded_cutoff(&saved), 300.0);

    let (mut controller, mut hierarchy) = load(&file);
    assert!(hierarchy.unexpose(&filter, 3, &ItemRef::param("cutoff")));
    assert!(hierarchy.definition_at(&voice).unwrap().exposed.is_empty());
    assert!(hierarchy.definition_at(&filter).unwrap().exposed.is_empty());
    hierarchy.sync(&mut controller).unwrap();
    let saved = written(&hierarchy, &controller, &file.metadata);
    let svf = saved.subpatches["filter"].modules.iter().find(|m| m.id == 3).unwrap();
    assert_eq!(svf.params.get("cutoff"), Some(&kudelma_core::SavedValue::Number(300.0)));
    assert_eq!(reloaded_cutoff(&saved), 300.0);
}

/// What a surface control stands for, and the way back: the Voice's one
/// surface entry is the filter's cutoff two levels down, with the range
/// the Filter gives it; the filter's cutoff is exposed on the Filter tile,
/// and that on the Voice tile; and from the top level the filter's cutoff
/// is reached through the Voice tile's first control.
#[test]
fn surface_lookups_resolve_through_levels() {
    let (_, hierarchy) = load(&nested_example());
    let voice = ModulePath::top(2);
    let filter_tile = hierarchy.id_at(&voice, 5).unwrap();
    let svf = hierarchy.id_at(&voice.child(5), 3).unwrap();
    let target = hierarchy.exposed_target(ModuleId(2), ItemIndex(0)).unwrap();
    assert_eq!(
        (target.module, target.param.as_str(), target.range),
        (svf, "cutoff", Some((20.0, 20000.0)))
    );
    assert!(hierarchy.exposed_target(ModuleId(2), ItemIndex(1)).is_none());
    assert!(
        hierarchy.exposed_target(svf, ItemIndex(0)).is_none(),
        "a module has no surface"
    );
    assert_eq!(
        hierarchy.exposure_of(svf, &ItemRef::param("cutoff")),
        Some((filter_tile, "cutoff".to_string()))
    );
    assert_eq!(
        hierarchy.exposure_of(filter_tile, &ItemRef::param("cutoff")),
        Some((ModuleId(2), "cutoff".to_string()))
    );
    assert_eq!(hierarchy.exposure_of(svf, &ItemRef::param("resonance")), None);
    assert_eq!(
        hierarchy.exposure_of(ModuleId(2), &ItemRef::param("cutoff")),
        None,
        "the top has no surface"
    );
    let cutoff = (svf, "cutoff".to_string());
    assert_eq!(
        hierarchy.surface_for(&ModulePath::root(), &cutoff),
        Some((ModuleId(2), ItemIndex(0)))
    );
    assert_eq!(
        hierarchy.surface_for(&voice, &cutoff),
        Some((filter_tile, ItemIndex(0)))
    );
    assert_eq!(hierarchy.surface_for(&voice.child(5), &cutoff), None, "its own level");
    assert_eq!(
        hierarchy.surface_for(&ModulePath::root(), &(svf, "resonance".to_string())),
        None
    );
}

/// Ranges through levels: the surface range is the overlap of each
/// level's range, and the value is clamped to each in turn, which gives
/// the same number. Ranges that do not overlap give the innermost one.
#[test]
fn exposed_ranges_overlap_outer_then_inner() {
    let mut file = nested_example();
    file.subpatches.get_mut("voice").unwrap().exposed[0].range = Some((100.0, 500.0));
    file.modules
        .iter_mut()
        .find(|m| m.id == 2)
        .unwrap()
        .params
        .insert("cutoff".into(), 5000.0_f32.into());
    let (controller, hierarchy) = load(&file);
    let voice = ModulePath::top(2);
    // The Voice's entry: its own range, then the Filter's behind it.
    let exposed = hierarchy.definition_at(&voice).unwrap().exposed[0].clone();
    assert_eq!(hierarchy.exposed_range(&voice, &exposed), Some((100.0, 500.0)));
    assert_eq!(
        hierarchy.exposed_value(controller.graph(), &voice, &exposed),
        Some(500.0)
    );
    assert_eq!(
        hierarchy.exposed_target(ModuleId(2), ItemIndex(0)).unwrap().range,
        Some((100.0, 500.0))
    );
    // The Filter's own entry is only its own range.
    let inner = hierarchy.definition_at(&voice.child(5)).unwrap().exposed[0].clone();
    assert_eq!(hierarchy.exposed_range(&voice.child(5), &inner), Some((20.0, 20000.0)));

    file.subpatches.get_mut("voice").unwrap().exposed[0].range = Some((1.0, 10.0));
    file.modules
        .iter_mut()
        .find(|m| m.id == 2)
        .unwrap()
        .params
        .insert("cutoff".into(), 5.0_f32.into());
    let (_, hierarchy) = load(&file);
    let exposed = hierarchy.definition_at(&voice).unwrap().exposed[0].clone();
    assert_eq!(
        hierarchy.exposed_range(&voice, &exposed),
        Some((20.0, 20000.0)),
        "disjoint ranges: the inner clamp is applied last"
    );
    assert_eq!(
        hierarchy.exposed_target(ModuleId(2), ItemIndex(0)).unwrap().range,
        Some((20.0, 20000.0))
    );
}

/// Two filters and an envelope in a Voice that exposes nothing.
const TWINS: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Twins"),
    subpatches: {
        "voice": SubPatch(
            metadata: Metadata(name: "Voice"),
            modules: [
                PatchModule(id: 1, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128}),
                PatchModule(id: 2, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128}),
                PatchModule(id: 3, kind: "core.mod.envelope@1"),
                PatchModule(id: 4, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128}),
                PatchModule(id: 5, kind: "core.struct.subpatch@1", subpatch: Some("part")),
            ],
        ),
        "part": SubPatch(
            metadata: Metadata(name: "Part"),
            modules: [PatchModule(id: 1, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128})],
            exposed: [Exposed(name: "Cutoff", module: 1, param: "cutoff")],
        ),
    },
    modules: [PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("voice"))],
)"#;

/// An exposed name that is taken gets the tile's name in front: the type's
/// name and its number where the level shows more than one, or a nested
/// sub-patch's own name. The first item keeps its name. A number follows
/// where that is taken too (sub-patches.md, Exposing).
#[test]
fn an_exposed_name_that_is_taken_gets_the_tiles_name_in_front() {
    let (controller, mut hierarchy) = load(&Patch::from_ron(TWINS).unwrap());
    let graph = controller.graph();
    let voice = ModulePath::root().child(1);
    let mut expose = |member, name: &str| hierarchy.expose(graph, &voice, member, &ItemRef::param(name)).unwrap();
    assert_eq!(expose(1, "cutoff"), "Cutoff");
    assert_eq!(expose(2, "cutoff"), "Multimode Filter 2 Cutoff");
    assert_eq!(expose(5, "Cutoff"), "Part Cutoff");
    assert_eq!(expose(3, "attack"), "Attack", "a free name has no module name");
    assert_eq!(expose(2, "cutoff"), "Multimode Filter 2 Cutoff", "already there");
    let definition = hierarchy.definitions.get_mut("voice").unwrap();
    definition.exposed[1].name = "Other".to_string();
    definition.exposed[2].name = "Multimode Filter 4 Cutoff".to_string();
    assert_eq!(
        hierarchy.expose(graph, &voice, 4, &ItemRef::param("cutoff")),
        Ok("Multimode Filter 4 Cutoff 2".to_string())
    );
}
