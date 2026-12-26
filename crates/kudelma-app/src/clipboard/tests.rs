use super::*;
use kudelma_core::{EngineConfig, EngineParts, KudelmaError, MidiControl, create_engine, input, output, param};
use kudelma_core::{OutputRef, ParamRange};
use kudelma_modules::{io, level, mix, osc, phase};

mod choices;

fn parts() -> EngineParts {
    create_engine(kudelma_modules::registry(), EngineConfig::with_sample_rate(48_000.0))
}

/// Every module at a place of its own.
fn spread(c: &Controller) -> BTreeMap<u32, (f32, f32)> {
    c.graph()
        .nodes()
        .map(|(id, _)| (id.0, (id.0 as f32 * 240.0, 96.0)))
        .collect()
}

fn ids(list: &[ModuleId]) -> BTreeSet<u32> {
    list.iter().map(|id| id.0).collect()
}

/// A voice: phase into a sine into an Amplifier, whose gain two oscillators
/// modulate. Returns (phase, sine, lfo phase, lfo a, lfo b, Amplifier).
fn voice(c: &mut Controller) -> [ModuleId; 6] {
    let phase = c.add_module(&phase::PHASE).unwrap();
    let sine = c.add_module(&osc::OSCILLATOR).unwrap();
    let lfo_phase = c.add_module(&phase::PHASE).unwrap();
    c.set(lfo_phase, param!(phase::PHASE, "tune"), 3.0).unwrap();
    let lfo_a = c.add_module(&osc::OSCILLATOR).unwrap();
    let lfo_b = c.add_module(&osc::OSCILLATOR).unwrap();
    let vca = c.add_module(&level::AMP).unwrap();
    c.connect_ports(
        phase,
        output!(phase::PHASE, "phase"),
        sine,
        input!(osc::OSCILLATOR, "phase"),
    )
    .unwrap();
    c.connect_ports(sine, output!(osc::OSCILLATOR, "out"), vca, input!(level::AMP, "in"))
        .unwrap();
    c.connect_ports(
        lfo_phase,
        output!(phase::PHASE, "phase"),
        lfo_a,
        input!(osc::OSCILLATOR, "phase"),
    )
    .unwrap();
    c.connect_ports(
        lfo_phase,
        output!(phase::PHASE, "phase"),
        lfo_b,
        input!(osc::OSCILLATOR, "phase"),
    )
    .unwrap();
    c.assign(
        lfo_a,
        output!(osc::OSCILLATOR, "out"),
        vca,
        param!(level::AMP, "gain"),
        0.3,
    )
    .unwrap();
    c.assign(
        lfo_b,
        output!(osc::OSCILLATOR, "out"),
        vca,
        param!(level::AMP, "gain"),
        0.2,
    )
    .unwrap();
    [phase, sine, lfo_phase, lfo_a, lfo_b, vca]
}

#[test]
fn copy_writes_a_versioned_patch_with_inside_cables_and_assignments_only() {
    let mut c = parts().controller;
    let [phase, sine, lfo_phase, lfo_a, _, vca] = voice(&mut c);
    c.map_midi(
        MidiControl {
            channel: 0,
            controller: 74,
        },
        vca,
        0,
    )
    .unwrap();
    let positions = spread(&c);
    // The selection leaves out the voice's phase and the second oscillator.
    let selection = ids(&[sine, lfo_phase, lfo_a, vca]);
    let text = Group::from_selection(
        c.graph(),
        c.registry(),
        &flat(c.graph()),
        &root(),
        &positions,
        &selection,
        false,
    )
    .to_text(None);
    let patch = Patch::from_ron(&text).unwrap();

    assert_eq!(patch.version, kudelma_patch::CURRENT_VERSION);
    assert!(patch.metadata.name.is_empty());
    let copied: Vec<u32> = patch.modules.iter().map(|m| m.id).collect();
    assert_eq!(copied, vec![sine.0, lfo_phase.0, lfo_a.0, vca.0]);
    let lfo = patch.modules.iter().find(|m| m.id == lfo_phase.0).unwrap();
    assert_eq!(lfo.params.get("tune"), Some(&kudelma_core::SavedValue::Number(3.0)));
    assert_eq!(lfo.position, Some((lfo_phase.0 as f32 * 240.0, 96.0)));
    // The cable from the outside phase and the assignment from the outside
    // oscillator are dropped.
    assert_eq!(patch.cables.len(), 2);
    assert!(patch.cables.iter().all(|cable| cable.from.0 != phase.0));
    assert_eq!(patch.modulation.len(), 1);
    assert_eq!(patch.modulation[0].source.0, lfo_a.0);
    assert!(patch.midi.is_empty(), "MIDI mappings are never copied");
}

#[test]
fn paste_adds_new_ids_with_values_cables_and_assignments_in_order() {
    let mut c = parts().controller;
    let voice = voice(&mut c);
    c.commit().unwrap();
    let mut positions = spread(&c);
    let text = Group::from_selection(
        c.graph(),
        c.registry(),
        &flat(c.graph()),
        &root(),
        &positions,
        &ids(&voice),
        false,
    )
    .to_text(None);

    let before: BTreeSet<u32> = c.graph().nodes().map(|(id, _)| id.0).collect();
    let group = Group::from_text(&text, c.registry(), None).unwrap();
    group.check(&c).unwrap();
    let new = add_flat(&group, &mut c, &mut positions, (1200.0, 600.0)).unwrap();
    c.commit().unwrap();

    assert_eq!(new.len(), 6);
    assert!(new.iter().all(|id| !before.contains(id)), "every id is new");
    let graph = c.graph();
    // The new modules follow the old ones' order, so the third new one is
    // the tuned phase.
    assert_eq!(
        graph.node(ModuleId(new[2])).unwrap().params,
        graph.node(voice[2]).unwrap().params
    );
    let new_set: BTreeSet<u32> = new.iter().copied().collect();
    let cables = graph.cables().filter(|(_, to)| new_set.contains(&to.module.0)).count();
    assert_eq!(cables, 4);
    let sources: Vec<u32> = graph
        .assignments()
        .filter(|(_, a)| new_set.contains(&a.target.0))
        .map(|(_, a)| a.source.module.0)
        .collect();
    assert_eq!(sources, vec![new[3], new[4]], "assignments keep their order");
    // The group keeps its layout, with its top-left corner at the origin.
    assert_eq!(positions[&new[0]], (1200.0, 600.0));
    assert_eq!(positions[&new[1]], (1440.0, 600.0));
}

#[test]
fn duplicate_keeps_incoming_links_and_drops_outgoing_ones() {
    let mut c = parts().controller;
    let [phase, sine, _, lfo_a, lfo_b, vca] = voice(&mut c);
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(vca, output!(level::AMP, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    let mut positions = spread(&c);
    let original_cables: Vec<_> = c.graph().cables().collect();
    let original_assignments: Vec<_> = c.graph().assignments().map(|(id, a)| (id, *a)).collect();

    // Duplicate the sine and the Amplifier. The phase and the oscillators
    // stay outside; the audio output is outgoing.
    let group = Group::from_selection(
        c.graph(),
        c.registry(),
        &flat(c.graph()),
        &root(),
        &positions,
        &ids(&[sine, vca]),
        true,
    );
    let at = group.top_left().unwrap();
    let new = add_flat(
        &group,
        &mut c,
        &mut positions,
        (at.0 + DUPLICATE_OFFSET, at.1 + DUPLICATE_OFFSET),
    )
    .unwrap();
    c.commit().unwrap();
    let (new_sine, new_vca) = (ModuleId(new[0]), ModuleId(new[1]));
    let graph = c.graph();

    let into = |module: ModuleId| -> Vec<OutputRef> {
        let mut list: Vec<_> = graph
            .cables()
            .filter(|(_, to)| to.module == module)
            .map(|(from, _)| from)
            .collect();
        list.sort();
        list
    };
    assert_eq!(
        into(new_sine),
        vec![OutputRef { module: phase, port: 0 }],
        "incoming kept"
    );
    assert_eq!(
        into(new_vca),
        vec![OutputRef {
            module: new_sine,
            port: 0
        }]
    );
    assert!(
        graph.cables().all(|(from, _)| from.module != new_vca),
        "outgoing dropped"
    );
    let sources: Vec<ModuleId> = graph
        .assignments()
        .filter(|(_, a)| a.target == new_vca)
        .map(|(_, a)| a.source.module)
        .collect();
    assert_eq!(sources, vec![lfo_a, lfo_b], "incoming assignments kept, in order");
    // The original is unchanged.
    for cable in &original_cables {
        assert!(graph.cables().any(|c| c == *cable));
    }
    for (id, assignment) in &original_assignments {
        assert_eq!(
            graph.assignments().find(|(i, _)| i == id).map(|(_, a)| *a),
            Some(*assignment)
        );
    }
    assert_eq!(
        positions[&new_sine.0],
        (
            positions[&sine.0].0 + 2.0 * kudelma_canvas::GRID,
            positions[&sine.0].1 + 2.0 * kudelma_canvas::GRID
        )
    );
}

/// Renders both channels at a block size.
fn render(parts: &mut EngineParts, block: usize) -> (Vec<f32>, Vec<f32>) {
    let frames = 4_096;
    let (mut left, mut right) = (vec![0.0; frames], vec![0.0; frames]);
    let mut at = 0;
    while at < frames {
        let n = block.min(frames - at);
        parts.engine.process(&mut left[at..at + n], &mut right[at..at + n]);
        at += n;
    }
    (left, right)
}

#[test]
fn a_duplicated_voice_sounds_like_one_built_by_hand() {
    for block in [1, 77, 512] {
        let mut by_hand = parts();
        let c = &mut by_hand.controller;
        let first = voice(c);
        let second = voice(c);
        let out = c.add_module(&io::AUDIO_OUT).unwrap();
        let join = c.add_module(&mix::JOIN).unwrap();
        c.connect_ports(join, output!(mix::JOIN, "out"), out, input!(io::AUDIO_OUT, "in"))
            .unwrap();
        // The voice's last module is its Amplifier.
        c.connect_ports(first[5], output!(level::AMP, "out"), join, input!(mix::JOIN, "left"))
            .unwrap();
        c.connect_ports(second[5], output!(level::AMP, "out"), join, input!(mix::JOIN, "right"))
            .unwrap();
        c.commit().unwrap();
        let expected = render(&mut by_hand, block);

        let mut duplicated = parts();
        let c = &mut duplicated.controller;
        let first = voice(c);
        let mut positions = spread(c);
        let group = Group::from_selection(
            c.graph(),
            c.registry(),
            &flat(c.graph()),
            &root(),
            &positions,
            &ids(&first),
            true,
        );
        let new = add_flat(&group, c, &mut positions, (0.0, 0.0)).unwrap();
        let out = c.add_module(&io::AUDIO_OUT).unwrap();
        let join = c.add_module(&mix::JOIN).unwrap();
        c.connect_ports(join, output!(mix::JOIN, "out"), out, input!(io::AUDIO_OUT, "in"))
            .unwrap();
        c.connect_ports(first[5], output!(level::AMP, "out"), join, input!(mix::JOIN, "left"))
            .unwrap();
        c.connect_ports(
            ModuleId(new[5]),
            output!(level::AMP, "out"),
            join,
            input!(mix::JOIN, "right"),
        )
        .unwrap();
        c.commit().unwrap();
        assert_eq!(render(&mut duplicated, block), expected, "block size {block}");
    }
}

#[test]
fn paste_reads_hand_edited_text_and_ignores_midi_mappings() {
    let text = r#"Patch(
        version: 1,
        metadata: Metadata(name: "Somebody's patch"),
        modules: [
            (id: 10, kind: "core.level.amplifier", params: {"gain": 0.25}),
            (id: 20, kind: "core.osc.oscillator"),
        ],
        cables: [(from: (20, "out"), to: (10, "in"))],
        midi: [(target: (10, "gain"), channel: 0, controller: 7)],
    )"#;
    let mut c = parts().controller;
    let mut positions = BTreeMap::new();
    let group = Group::from_text(text, c.registry(), None).unwrap();
    assert_eq!(group.describe(), "2 modules");
    let new = add_flat(&group, &mut c, &mut positions, (48.0, 48.0)).unwrap();
    c.commit().unwrap();
    let gain = c.graph().node(ModuleId(new[0])).unwrap().params[0];
    assert_eq!(gain, 0.25);
    assert_eq!(c.graph().cables().count(), 1);
    assert_eq!(c.graph().midi_mappings().count(), 0);
    // Modules with no position go in a row at the paste point.
    assert_eq!(positions[&new[0]].0, 48.0);
    assert!(positions[&new[1]].0 > positions[&new[0]].0);
}

#[test]
fn paste_refuses_text_it_cannot_add_whole() {
    let c = parts().controller;
    let registry = c.registry();
    let refuse = |text: &str| Group::from_text(text, registry, None).unwrap_err();
    assert_eq!(refuse("hello"), NOTHING_TO_PASTE);
    assert_eq!(refuse("Patch(version: 1)"), NOTHING_TO_PASTE);
    // A sub-patch tile pastes with its definition; one without a
    // definition cannot.
    let nested = r#"Patch(version: 1, subpatches: {"v": SubPatch(metadata: Metadata(name: "Voice"))}, modules: [PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("v"))])"#;
    assert_eq!(Group::from_text(nested, registry, None).unwrap().describe(), "Voice");
    let orphan =
        r#"Patch(version: 1, modules: [PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("v"))])"#;
    assert_eq!(refuse(orphan), "Cannot paste: there is no sub-patch `v`");
    // Only patch-wide modules were copied: nothing to paste.
    let transport = r#"Patch(version: 1, modules: [PatchModule(id: 1, kind: "core.clock.transport@1")])"#;
    assert_eq!(
        refuse(transport),
        "Cannot paste: the copy held only the Transport. A patch has one, at the top level."
    );
    let both = r#"Patch(version: 1, modules: [PatchModule(id: 1, kind: "core.clock.transport@1"), PatchModule(id: 2, kind: "core.pitch.scale@1")])"#;
    assert_eq!(
        refuse(both),
        "Cannot paste: the copy held only the Transport and the Scale and Tuning module. A patch has one of each, at the top level."
    );
    assert!(refuse("Patch(version: 99, modules: [(id: 1, kind: \"core.osc.oscillator\")])").contains("newer"));
    let unknown = refuse("Patch(version: 1, modules: [(id: 1, kind: \"core.none.such\")])");
    assert!(
        // Kept as text (ADR-0080): a module that does not exist, on purpose.
        // ast-grep-ignore: module-id-literal
        unknown.contains("invalid") && unknown.contains("core.none.such"),
        "{unknown}"
    );
    let param = refuse("Patch(version: 1, modules: [(id: 1, kind: \"core.osc.oscillator\", params: {\"nope\": 1.0})])");
    assert!(param.contains("no parameter `nope`"), "{param}");
    let missing = refuse(
        "Patch(version: 1, modules: [(id: 1, kind: \"core.osc.oscillator\")], cables: [(from: (2, \"out\"), to: (1, \"phase\"))])",
    );
    assert!(missing.contains("no module has id 2"), "{missing}");
}

/// A placeholder keeps its saved values and ports even when its cables are not copied.
#[test]
fn copy_and_paste_unknown_module_keeps_unconnected_ports() {
    let mut c = parts().controller;
    let id = ModuleId(71);
    let unknown = kudelma_core::UnknownModule {
        kind: "future.effect@4".into(),
        params: BTreeMap::from([("gain".into(), kudelma_core::SavedValue::Number(0.7))]),
        ranges: BTreeMap::from([("gain".into(), (0.0, 2.0))]),
        data: Default::default(),
        inputs: vec!["audio".into(), "gate".into()],
        outputs: vec!["out".into(), "aux".into()],
        parameters: vec!["gain".into()],
    };
    c.add_unknown_with_id(id, unknown.clone()).unwrap();
    c.set_label(id, Some("Missing".into()));
    let mut positions = spread(&c);
    let text = Group::from_selection(
        c.graph(),
        c.registry(),
        &flat(c.graph()),
        &root(),
        &positions,
        &ids(&[id]),
        false,
    )
    .to_text(None);
    assert!(Patch::from_ron(&text).is_ok(), "clipboard remains patch text");
    let group = Group::from_text(&text, c.registry(), None).unwrap();
    let new = add_flat(&group, &mut c, &mut positions, (1200.0, 600.0)).unwrap();
    assert_eq!(
        c.graph().node(ModuleId(new[0])).unwrap().unknown.as_ref(),
        Some(&unknown)
    );
    assert_eq!(
        c.graph().node(ModuleId(new[0])).unwrap().label.as_deref(),
        Some("Missing")
    );
}

/// Copied links keep their named endpoints when unused ports precede them.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "edge: an unknown module has no descriptor, so its ports and parameters go by name (ADR-0080)"
)]
fn copy_unknown_module_remaps_named_links() {
    let mut c = parts().controller;
    let unknown = ModuleId(71);
    c.add_unknown_with_id(
        unknown,
        kudelma_core::UnknownModule {
            kind: "future.effect@1".into(),
            params: BTreeMap::new(),
            ranges: BTreeMap::new(),
            data: Default::default(),
            inputs: vec!["unused".into(), "in".into()],
            outputs: vec!["unused".into(), "out".into()],
            parameters: vec!["unused".into(), "amount".into()],
        },
    )
    .unwrap();
    let phase = c.add_module(&phase::PHASE).unwrap();
    c.connect_named(phase, "phase", unknown, "in").unwrap();
    c.add_assignment_named(unknown, "out", phase, "tune", 0.5).unwrap();
    c.add_assignment_named(phase, "phase", unknown, "amount", 0.25).unwrap();
    let mut positions = spread(&c);
    let text = Group::from_selection(
        c.graph(),
        c.registry(),
        &flat(c.graph()),
        &root(),
        &positions,
        &ids(&[unknown, phase]),
        false,
    )
    .to_text(None);
    let group = Group::from_text(&text, c.registry(), None).unwrap();
    let added = add_flat(&group, &mut c, &mut positions, (1200.0, 600.0)).unwrap();
    let new_unknown = ModuleId(added[0]);
    let new_phase = ModuleId(added[1]);
    assert_eq!(
        c.graph().source_of(c.input_ref(new_unknown, "in").unwrap()),
        Some(c.output_ref(new_phase, "phase").unwrap())
    );
    assert!(c.graph().assignments().any(|(_, assignment)| assignment.source
        == c.output_ref(new_unknown, "out").unwrap()
        && assignment.target == new_phase));
    assert!(c.graph().assignments().any(|(_, assignment)| assignment.source
        == c.output_ref(new_phase, "phase").unwrap()
        && assignment.target == new_unknown
        && assignment.param == 1));
}

#[test]
fn a_group_too_big_for_the_patch_is_refused_before_anything_is_added() {
    let mut config = EngineConfig::with_sample_rate(48_000.0);
    config.max_modules = 3;
    let mut c = create_engine(kudelma_modules::registry(), config).controller;
    let a = c.add_module(&osc::OSCILLATOR).unwrap();
    let b = c.add_module(&osc::OSCILLATOR).unwrap();
    c.commit().unwrap();
    let group = Group::from_selection(
        c.graph(),
        c.registry(),
        &flat(c.graph()),
        &root(),
        &BTreeMap::new(),
        &ids(&[a, b]),
        false,
    );
    let why = group.check(&c).unwrap_err();
    assert_eq!(why, "the patch has room for 1 more module");
    assert_eq!(c.graph().nodes().count(), 2);
}

/// A paste larger than the command queue goes in over several commits.
/// New modules wait in the controller until a commit sends them (live
/// patching spec, rule 7). A commit sends the ones that fit and reports a
/// full queue; once the engine has drained it, the next commit sends the
/// rest and swaps the schedule in.
#[test]
fn a_paste_larger_than_the_command_queue_goes_in_over_several_commits() {
    let mut config = EngineConfig::with_sample_rate(48_000.0);
    config.command_capacity = 4;
    let mut parts = create_engine(kudelma_modules::registry(), config);
    let mut positions = BTreeMap::new();
    let mut voice_ids = Vec::new();
    for kind in [&phase::PHASE, &osc::OSCILLATOR, &level::AMP] {
        voice_ids.push(parts.controller.add_module(kind).unwrap());
    }
    let c = &mut parts.controller;
    c.connect_ports(
        voice_ids[0],
        output!(phase::PHASE, "phase"),
        voice_ids[1],
        input!(osc::OSCILLATOR, "phase"),
    )
    .unwrap();
    c.connect_ports(
        voice_ids[1],
        output!(osc::OSCILLATOR, "out"),
        voice_ids[2],
        input!(level::AMP, "in"),
    )
    .unwrap();
    c.commit().unwrap();
    parts.engine.process(&mut [0.0; 16], &mut [0.0; 16]);
    let c = &mut parts.controller;
    let before = c.graph().nodes().count();
    let free = c.free_module_slots();

    // Two copies of three modules do not fit in a queue of four.
    let group = Group::from_selection(
        c.graph(),
        c.registry(),
        &flat(c.graph()),
        &root(),
        &positions,
        &ids(&voice_ids),
        false,
    );
    add_flat(&group, c, &mut positions, (0.0, 0.0)).unwrap();
    add_flat(&group, c, &mut positions, (0.0, 0.0)).unwrap();
    assert!(matches!(c.commit(), Err(KudelmaError::QueueFull)));
    assert!(c.has_uncommitted_changes());
    parts.engine.process(&mut [0.0; 16], &mut [0.0; 16]);
    parts.controller.commit().unwrap();
    assert!(!parts.controller.has_uncommitted_changes());
    assert_eq!(parts.controller.graph().nodes().count(), before + 6);
    assert_eq!(parts.controller.free_module_slots(), free - 6);
}

/// A copied module keeps its control range and its value, even a value
/// outside the default range (control-ranges.md).
#[test]
fn copy_and_paste_keep_control_ranges() {
    let mut c = parts().controller;
    let scale = c.add_module(&level::SCALE).unwrap();
    c.set_range(scale, 0, ParamRange::new(-5.0, 5.0)).unwrap();
    c.set_param(scale, 0, 4.0).unwrap();
    let mut positions = spread(&c);
    let text = Group::from_selection(
        c.graph(),
        c.registry(),
        &flat(c.graph()),
        &root(),
        &positions,
        &ids(&[scale]),
        false,
    )
    .to_text(None);
    assert!(text.contains(r#"ranges: {"depth": (-5.0, 5.0)}"#), "{text}");
    let group = Group::from_text(&text, c.registry(), None).unwrap();
    let new = add_flat(&group, &mut c, &mut positions, (1200.0, 600.0)).unwrap();
    let node = c.graph().node(ModuleId(new[0])).unwrap();
    assert_eq!((node.params[0], node.range(0)), (4.0, Some(ParamRange::new(-5.0, 5.0))));
}

/// A known module's label goes with it through copy and paste, and through
/// duplicate, exactly as written (clipboard.md, rule 9).
#[test]
fn copy_paste_and_duplicate_keep_a_known_module_label() {
    let mut c = parts().controller;
    let sine = c.add_module(&osc::OSCILLATOR).unwrap();
    let plain = c.add_module(&osc::OSCILLATOR).unwrap();
    c.set_label(sine, Some(" Lead ".into()));
    c.commit().unwrap();
    let mut positions = spread(&c);
    let label = |c: &Controller, id: u32| c.graph().node(ModuleId(id)).unwrap().label.clone();

    let text = Group::from_selection(
        c.graph(),
        c.registry(),
        &flat(c.graph()),
        &root(),
        &positions,
        &ids(&[sine, plain]),
        false,
    )
    .to_text(None);
    assert!(text.contains(r#"label: Some(" Lead ")"#), "{text}");
    let pasted = Group::from_text(&text, c.registry(), None).unwrap();
    let pasted = add_flat(&pasted, &mut c, &mut positions, (1200.0, 600.0)).unwrap();
    assert_eq!(label(&c, pasted[0]).as_deref(), Some(" Lead "));
    assert_eq!(label(&c, pasted[1]), None);

    let duplicated = Group::from_selection(
        c.graph(),
        c.registry(),
        &flat(c.graph()),
        &root(),
        &positions,
        &ids(&[sine]),
        true,
    );
    let duplicated = add_flat(&duplicated, &mut c, &mut positions, (1400.0, 600.0)).unwrap();
    assert_eq!(label(&c, duplicated[0]).as_deref(), Some(" Lead "));
}

/// The hierarchy of a flat patch over the modules of `graph`.
fn flat(graph: &Graph) -> Hierarchy {
    let mut hierarchy = Hierarchy::flat();
    hierarchy.adopt(graph);
    hierarchy
}

/// The top level.
fn root() -> ModulePath {
    ModulePath::root()
}

/// Adds a group to a flat patch at the top level, as the app does with a
/// patch that has no sub-patch.
fn add_flat(
    group: &Group,
    c: &mut Controller,
    positions: &mut BTreeMap<u32, (f32, f32)>,
    origin: (f32, f32),
) -> Result<Vec<u32>, String> {
    let mut hierarchy = flat(c.graph());
    group
        .add(c, &mut hierarchy, &root(), positions, &mut BTreeMap::new(), origin)
        .map(|added| added.ids)
}

/// A patch with one sub-patch, Voice, between a note and the audio output.
const NESTED: &str = r#"Patch(
    version: 1,
    subpatches: {
        "voice": SubPatch(
            metadata: Metadata(name: "Voice"),
            modules: [
                PatchModule(id: 1, kind: "core.struct.input@1", label: Some("pitch")),
                PatchModule(id: 2, kind: "core.phase.generator@1"),
                PatchModule(id: 3, kind: "core.osc.oscillator@1"),
                PatchModule(id: 4, kind: "core.level.amplifier@1", params: {"gain": 0.5}),
                PatchModule(id: 5, kind: "core.struct.output@1", label: Some("out")),
            ],
            cables: [
                PatchCable(from: (1, "out"), to: (2, "pitch")),
                PatchCable(from: (2, "phase"), to: (3, "phase")),
                PatchCable(from: (3, "out"), to: (4, "in")),
                PatchCable(from: (4, "out"), to: (5, "in")),
            ],
            modulation: [
                PatchModulation(source: (4, "out"), target: (2, "tune"), depth: 0.2),
            ],
            exposed: [
                Exposed(name: "gain", module: 4, param: "gain"),
                Exposed(name: "tune", module: 2, param: "tune"),
            ],
            library: Some("Voices/Voice.ron"),
        ),
    },
    modules: [
        PatchModule(id: 1, kind: "core.io.midi-note@1", position: Some((0.0, 0.0))),
        PatchModule(id: 2, kind: "core.struct.subpatch@1", subpatch: Some("voice"), params: {"gain": 0.25}, position: Some((200.0, 0.0))),
        PatchModule(id: 3, kind: "core.io.audio-out@1", position: Some((400.0, 0.0))),
        PatchModule(id: 4, kind: "core.clock.transport@1"),
        PatchModule(id: 5, kind: "core.mod.lfo@1", position: Some((0.0, 200.0))),
    ],
    cables: [
        PatchCable(from: (1, "pitch"), to: (2, "pitch")),
        PatchCable(from: (2, "out"), to: (3, "in")),
    ],
    modulation: [
        PatchModulation(source: (5, "out"), target: (2, "gain"), depth: 0.5),
    ],
)"#;

/// Copy of a sub-patch tile writes its definition into the text, with the
/// tile's exposed value, its link, the cable into it from a selected
/// module, and the assignment onto its exposed name; an assignment with
/// both ends inside the tile stays the definition's and is not written
/// again outside. Pasted into another patch, the tile comes back with its
/// inside, its value, its link, and each assignment once (clipboard.md,
/// The clipboard text; sub-patches.md, Copies and editing).
#[test]
fn a_sub_patch_tile_copies_with_its_definition_and_pastes_back_whole() {
    let patch = Patch::from_ron(NESTED).unwrap();
    let mut c = parts().controller;
    let mut ids = kudelma_patch::FlatIds::new();
    patch.load_with_ids(&mut c, &mut ids).unwrap();
    let hierarchy = Hierarchy::from_patch(&patch, c.graph(), ids, c.registry()).unwrap();
    let positions = spread(&c);
    let selection: BTreeSet<u32> = [1, 2, 5].into_iter().collect();
    let group = Group::from_selection(
        c.graph(),
        c.registry(),
        &hierarchy,
        &root(),
        &positions,
        &selection,
        false,
    );
    assert_eq!(group.describe(), "3 modules");
    let text = group.to_text(None);
    let copied = Patch::from_ron(&text).unwrap();
    assert_eq!(copied.subpatches.len(), 1);
    assert_eq!(
        copied.subpatches["voice"].library.as_deref(),
        Some("Voices/Voice.ron"),
        "a copy of a linked tile is linked to the same file"
    );
    let tile = copied.modules.iter().find(|m| m.is_instance()).unwrap();
    assert_eq!(tile.params["gain"], kudelma_core::SavedValue::Number(0.25));
    assert_eq!(
        copied.cables.len(),
        1,
        "the cable into the tile; the one out of it is outgoing"
    );
    assert_eq!(
        copied.modulation.len(),
        1,
        "the LFO's; the inner one is the definition's"
    );
    assert_eq!(copied.modulation[0].target, (2, "gain".to_string()));
    assert_eq!(copied.subpatches["voice"].modulation.len(), 1);

    // Into a fresh patch.
    let mut other = parts().controller;
    let mut positions = BTreeMap::new();
    let mut other_hierarchy = flat(other.graph());
    let group = Group::from_text(&text, other.registry(), None).unwrap();
    let added = group
        .add(
            &mut other,
            &mut other_hierarchy,
            &root(),
            &mut positions,
            &mut BTreeMap::new(),
            (0.0, 0.0),
        )
        .unwrap();
    other.commit().unwrap();
    assert_eq!(added.ids.len(), 3);
    let instance = added
        .ids
        .iter()
        .copied()
        .find(|&id| {
            matches!(
                other_hierarchy.tile(other.graph(), ModuleId(id)),
                Some(kudelma_patch::Tile::Instance(_))
            )
        })
        .expect("the tile came back");
    assert_eq!(other_hierarchy.library_of(ModuleId(instance)), Some("Voices/Voice.ron"));
    assert_eq!(other.graph().nodes().count(), 5, "the note, the LFO, and three inside");
    let target = other_hierarchy
        .exposed_target(ModuleId(instance), kudelma_patch::ItemIndex(0))
        .unwrap();
    let node = other.graph().node(target.module).unwrap();
    let gain = node.parameter_index(&target.param).unwrap();
    assert_eq!(
        node.descriptor.saved_values(&node.params)[gain],
        0.25,
        "the exposed value"
    );
    // The note feeds the inner phase generator through the port, and the
    // LFO moves the exposed gain.
    let saved = other_hierarchy.unflatten(other.graph(), |_| Layout::default());
    assert_eq!(saved.cables.len(), 1);
    assert_eq!(saved.modulation.len(), 1);
    assert_eq!(saved.modulation[0].target.1, "gain");
    assert_eq!(
        other.graph().assignments().count(),
        2,
        "the LFO onto the inner Amplifier, and the inner one, once"
    );
}

/// The first inserted slot has a mapping that takes a live control. A
/// refused second slot leaves the original mapping ID and options intact.
#[test]
fn a_refused_slot_paste_keeps_existing_midi_mappings() {
    let mut engine = parts();
    let controller = &mut engine.controller;
    let amp = controller.add_module(&level::AMP).unwrap();
    let control = MidiControl {
        channel: 0,
        controller: 74,
    };
    controller
        .map_midi_param(control, amp, param!(level::AMP, "gain"))
        .unwrap();
    let before: Vec<_> = controller
        .graph()
        .midi_mappings()
        .map(|(id, mapping)| (id, *mapping))
        .collect();
    let patch = r#"Patch(version: 1,
        subpatches: {"effect": SubPatch(metadata: Metadata(name: "Effect"), roles: ["core.role.effect@1"],
            modules: [
                PatchModule(id: 1, kind: "core.struct.input@1", label: Some("in")),
                PatchModule(id: 2, kind: "core.level.amplifier@1"),
                PatchModule(id: 3, kind: "core.struct.output@1", label: Some("out")),
            ],
            cables: [PatchCable(from: (1, "out"), to: (2, "in")), PatchCable(from: (2, "out"), to: (3, "in"))],
            midi: [PatchMidiMapping(target: (2, "gain"), channel: 0, controller: 74)],
        )},
        modules: [
            PatchModule(id: 1, kind: "core.struct.slot@1", slot: Some(Slot(role: "core.role.effect@1", part: Some(2)))),
            PatchModule(id: 2, kind: "core.struct.subpatch@1", subpatch: Some("effect")),
            PatchModule(id: 3, kind: "core.struct.slot@1", slot: Some(Slot(role: "core.role.filter@1", part: Some(4)))),
            PatchModule(id: 4, kind: "core.osc.oscillator@1"),
        ],
    )"#;
    let mut hierarchy = flat(controller.graph());
    let mut positions = BTreeMap::new();
    let mut sizes = BTreeMap::new();
    let group = Group::from_text(patch, controller.registry(), None).unwrap();
    let failure = group.add(
        controller,
        &mut hierarchy.clone(),
        &root(),
        &mut positions,
        &mut sizes,
        (0.0, 0.0),
    );
    assert!(failure.is_err());
    assert_eq!(
        controller
            .graph()
            .midi_mappings()
            .map(|(id, mapping)| (id, *mapping))
            .collect::<Vec<_>>(),
        before
    );

    let mut patch = Patch::from_ron(patch).unwrap();
    patch.modules.truncate(2);
    let valid = Group::from_text(&patch.to_ron().unwrap(), controller.registry(), None).unwrap();
    valid
        .add(
            controller,
            &mut hierarchy,
            &root(),
            &mut positions,
            &mut sizes,
            (0.0, 0.0),
        )
        .unwrap();
    assert_ne!(controller.graph().midi_mapping_on(control).unwrap().1.target, amp);
}

/// Optional role targets are skipped when the slot's part does not have
/// them. Available targets still receive their modulation.
#[test]
fn pasting_a_slot_skips_an_optional_parameter_its_part_lacks() {
    let mut engine = parts();
    let controller = &mut engine.controller;
    let patch = r#"Patch(version: 1,
        modules: [
            PatchModule(id: 1, kind: "core.struct.slot@1", slot: Some(Slot(role: "core.role.filter@1", part: Some(2)))),
            PatchModule(id: 2, kind: "core.filter.gentle@1"),
            PatchModule(id: 3, kind: "core.math.constant@1"),
        ],
        modulation: [
            PatchModulation(source: (3, "out"), target: (1, "resonance"), depth: 0.25),
            PatchModulation(source: (3, "out"), target: (1, "cutoff"), depth: 0.5),
        ],
    )"#;
    let mut hierarchy = flat(controller.graph());
    let group = Group::from_text(patch, controller.registry(), None).unwrap();
    group
        .add(
            controller,
            &mut hierarchy,
            &root(),
            &mut BTreeMap::new(),
            &mut BTreeMap::new(),
            (0.0, 0.0),
        )
        .unwrap();
    let depths: Vec<_> = controller.graph().assignments().map(|(_, a)| a.depth).collect();
    assert_eq!(depths, [0.5]);
}

/// The words of a copy past its limit name the limit in the MB the app counts in,
/// so the default reads 256 MB (clipboard.md, Audio).
#[test]
fn a_copy_past_its_limit_names_it_in_mb() {
    let group = Group {
        lost_audio: vec![LostAudio {
            name: "Wavetable".to_string(),
            ..LostAudio::default()
        }],
        past: Some(crate::clipboard::Copied::default().most),
        ..Group::default()
    };
    let done = group.done("Copied");
    assert!(done.text.ends_with(": it is more than 256 MB"), "{}", done.text);
}

/// Copy and Paste name the one module that lost its audio, by its label when
/// it has one, or count only those that did, after the tiles when not every
/// tile lost it; a paste whose copy left audio out says so without saying
/// whose (clipboard.md, Audio).
#[test]
fn audio_words_name_or_count_only_what_lost_audio() {
    let registry = crate::registry(true);
    let gone = r#"PatchModule(id: 1, kind: "test.data@1", data: {"audio": Buffer(file: "Song.audio/a.flac")})"#;
    let also_gone = r#"PatchModule(id: 3, kind: "test.data@1", data: {"audio": Buffer(file: "Song.audio/b.flac")})"#;
    let saw = r#"PatchModule(id: 2, kind: "core.osc.oscillator@1")"#;
    let pasted = |modules: &[&str], extra: &str| {
        let text = format!("Patch(version: 1, modules: [{}])\n{extra}", modules.join(", "));
        let done = Group::from_text(&text, &registry, None).unwrap().done("Pasted");
        assert!(done.warning, "{}", done.text);
        done.text
    };
    assert_eq!(pasted(&[gone], ""), "Pasted Test Data without its audio");
    assert_eq!(pasted(&[gone, also_gone], ""), "Pasted 2 modules without their audio");
    assert_eq!(
        pasted(&[gone, saw], ""),
        "Pasted 2 modules: Test Data without its audio"
    );
    assert_eq!(
        pasted(&[gone, saw, also_gone], ""),
        "Pasted 3 modules: 2 modules without their audio"
    );
    assert_eq!(
        pasted(&[saw, saw.replace("id: 2", "id: 4").as_str()], NO_AUDIO_COMMENT),
        "Pasted 2 modules: the copy left some audio out"
    );

    // A label names the module, on a tile and inside a sub-patch.
    let kick = gone.replace("kind:", "label: Some(\"Kick\"), kind:");
    assert_eq!(pasted(&[&kick, saw], ""), "Pasted 2 modules: Kick without its audio");
    let snare = also_gone.replace("kind:", "label: Some(\"Snare\"), kind:");
    let text = format!(
        "Patch(version: 1, subpatches: {{\"drums\": SubPatch(metadata: Metadata(name: \"Drums\"), modules: [{snare}])}}, \
         modules: [PatchModule(id: 5, kind: \"core.struct.subpatch@1\", subpatch: Some(\"drums\")), {saw}])"
    );
    let done = Group::from_text(&text, &registry, None).unwrap().done("Pasted");
    assert_eq!(done.text, "Pasted 2 modules: Snare without its audio");
}
