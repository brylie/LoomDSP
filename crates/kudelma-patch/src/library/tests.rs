use super::*;
use crate::{FlatIds, Hierarchy, SUBPATCH_KIND};
use kudelma_core::{EngineConfig, EngineParts, create_engine};
use kudelma_modules::{lfo, osc, transport};

/// The registry every test resolves with.
fn registry() -> std::sync::Arc<Registry> {
    kudelma_modules::registry()
}

/// A library item with a Transport and a Scale and Tuning module: the
/// Transport's beat phase drives two sines, an Amplifier drives the
/// Transport's `run`, and the scale module's pitch feeds a phase
/// generator. The Transport's tempo is also modulated from inside.
const ARP: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Arp", authors: ["Ada"]),
    modules: [
        PatchModule(id: 1, kind: "core.struct.input@1", label: Some("gate"), position: Some((0.0, 0.0))),
        PatchModule(id: 2, kind: "core.clock.transport@1", position: Some((0.0, 200.0))),
        PatchModule(id: 3, kind: "core.osc.oscillator@1", position: Some((200.0, 0.0))),
        PatchModule(id: 4, kind: "core.osc.oscillator@1", position: Some((200.0, 100.0))),
        PatchModule(id: 5, kind: "core.level.amplifier@1", position: Some((400.0, 0.0))),
        PatchModule(id: 6, kind: "core.struct.output@1", label: Some("out"), position: Some((600.0, 0.0))),
        PatchModule(id: 7, kind: "core.pitch.scale@1", position: Some((0.0, 300.0))),
        PatchModule(id: 8, kind: "core.phase.generator@1", position: Some((200.0, 300.0))),
    ],
    cables: [
        PatchCable(from: (2, "beat_phase"), to: (3, "phase")),
        PatchCable(from: (2, "beat_phase"), to: (4, "phase")),
        PatchCable(from: (3, "out"), to: (5, "in")),
        PatchCable(from: (4, "out"), to: (5, "level")),
        PatchCable(from: (5, "out"), to: (2, "run")),
        PatchCable(from: (5, "out"), to: (6, "in")),
        PatchCable(from: (7, "pitch"), to: (8, "pitch")),
    ],
    modulation: [
        PatchModulation(source: (2, "on_beat"), target: (5, "gain"), depth: 0.5),
        PatchModulation(source: (3, "out"), target: (2, "tempo"), depth: 0.1),
    ],
    midi: [
        PatchMidiMapping(target: (2, "tempo"), channel: 0, controller: 7),
    ],
    exposed: [Exposed(name: "gain", module: 5, param: "gain")],
)"#;

/// A library item with no patch-wide module: a pitch port into a sine,
/// through an Amplifier whose gain is exposed, out through a port.
const VOICE: &str = r#"Patch(
    version: 1,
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
    exposed: [Exposed(name: "gain", module: 4, param: "gain")],
)"#;

/// A patch whose Voice is linked to `Voices/Voice.ron`, with a stored
/// copy that differs from [`VOICE`] in its gain and in an exposed name
/// the file does not have.
const LINKED: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Linked"),
    subpatches: {
        "voice": SubPatch(
            metadata: Metadata(name: "Voice"),
            modules: [
                PatchModule(id: 1, kind: "core.struct.input@1", label: Some("pitch")),
                PatchModule(id: 2, kind: "core.phase.generator@1"),
                PatchModule(id: 3, kind: "core.osc.oscillator@1"),
                PatchModule(id: 4, kind: "core.level.amplifier@1", params: {"gain": 0.9}),
                PatchModule(id: 5, kind: "core.struct.output@1", label: Some("out")),
            ],
            cables: [
                PatchCable(from: (1, "out"), to: (2, "pitch")),
                PatchCable(from: (2, "phase"), to: (3, "phase")),
                PatchCable(from: (3, "out"), to: (4, "in")),
                PatchCable(from: (4, "out"), to: (5, "in")),
            ],
            exposed: [
                Exposed(name: "gain", module: 4, param: "gain"),
                Exposed(name: "tune", module: 2, param: "tune"),
            ],
            library: Some("Voices/Voice.ron"),
        ),
    },
    modules: [
        PatchModule(id: 1, kind: "core.io.midi-note@1"),
        PatchModule(id: 2, kind: "core.struct.subpatch@1", subpatch: Some("voice"), params: {"gain": 0.25, "tune": 0.2}),
        PatchModule(id: 3, kind: "core.io.audio-out@1"),
        PatchModule(id: 4, kind: "core.clock.transport@1"),
    ],
    cables: [
        PatchCable(from: (1, "pitch"), to: (2, "pitch")),
        PatchCable(from: (2, "out"), to: (3, "in")),
    ],
)"#;

fn patch(text: &str) -> Patch {
    Patch::from_ron(text).unwrap()
}

/// A library holding `items` by path.
fn library(items: &[(&str, &str)]) -> BTreeMap<String, Patch> {
    items
        .iter()
        .map(|(path, text)| (path.to_string(), patch(text)))
        .collect()
}

/// Loads `patch` into a fresh engine, proving it flattens and plays.
fn loads(patch: &Patch) -> (kudelma_core::Controller, Hierarchy) {
    let EngineParts { mut controller, .. } = create_engine(registry(), EngineConfig::default());
    let mut ids = FlatIds::new();
    patch.load_with_ids(&mut controller, &mut ids).expect("the patch loads");
    let hierarchy =
        Hierarchy::from_patch(patch, controller.graph(), ids, controller.registry()).expect("the hierarchy reads");
    (controller, hierarchy)
}

/// The modules of `kind` in a definition.
fn of_kind<'a>(definition: &'a SubPatch, kind: &str) -> Vec<&'a PatchModule> {
    definition.modules.iter().filter(|m| m.kind == kind).collect()
}

/// A file with a Transport and a Scale and Tuning module becomes a
/// definition without them: each cable from one is a Sub-patch Input named
/// after the inner input it fed, shared by the two sines, each cable into
/// one is a Sub-patch Output, an assignment from one exposes its target, an
/// assignment into one gets a Sub-patch Output, and its MIDI mapping goes
/// (sub-patches.md, Library; rule 8).
#[test]
fn from_patch_leaves_patch_wide_modules_out_and_turns_their_cables_into_ports() {
    let file = patch(ARP);
    let (definition, left_out) = SubPatch::from_patch(&file, &registry(), Some("Arp.ron"));
    assert_eq!(definition.metadata, file.metadata);
    assert_eq!(definition.library.as_deref(), Some("Arp.ron"));
    assert!(!definition.modules.iter().any(|m| is_patch_wide(&registry(), &m.kind)));
    assert!(definition.midi.is_empty(), "the mapping on the Transport goes");
    assert!(
        definition.modulation.is_empty(),
        "both assignments touched a patch-wide module"
    );

    let inputs = of_kind(&definition, INPUT_KIND);
    let names: Vec<&str> = inputs.iter().map(|m| m.label.as_deref().unwrap()).collect();
    // The gate port the file had, the beat phase shared by both sines
    // (named after the sine's input), and the scale's pitch.
    assert_eq!(names, ["gate", "Phase", "Pitch"]);
    let phase = inputs[1].id;
    assert!(inputs.iter().all(|m| m.id == 1 || m.id > 8), "new ports take fresh ids");
    let fed_by_phase: Vec<u32> = definition
        .cables
        .iter()
        .filter(|c| c.from == (phase, "out".to_string()))
        .map(|c| c.to.0)
        .collect();
    assert_eq!(fed_by_phase, [3, 4]);
    assert!(
        inputs[1].position.is_some_and(|(x, _)| x < 0.0),
        "a new input port stands left of the modules"
    );

    let outputs = of_kind(&definition, OUTPUT_KIND);
    let names: Vec<&str> = outputs.iter().map(|m| m.label.as_deref().unwrap()).collect();
    // The out port the file had, one for the Amplifier's output into `run`,
    // and one for the sine's output whose assignment moved `tempo`.
    assert_eq!(names, ["out", "Out", "Out 2"]);
    assert_eq!(
        definition
            .cables
            .iter()
            .filter(|c| c.to == (outputs[1].id, "in".to_string()))
            .count(),
        1
    );
    // The port made for the assignment's source is fed by that source,
    // once, as collapsing would feed it.
    let into_out_2: Vec<&PatchCable> = definition
        .cables
        .iter()
        .filter(|c| c.to == (outputs[2].id, "in".to_string()))
        .collect();
    assert_eq!(into_out_2.len(), 1);
    assert_eq!(into_out_2[0].from, (3, "out".to_string()));
    assert!(
        !definition
            .cables
            .iter()
            .any(|c| c.from.0 == 2 || c.to.0 == 2 || c.from.0 == 7),
        "no cable touches a dropped module"
    );
    // The assignment from the Transport's beat onto the gain exposes the
    // gain, which the file exposed already, so nothing is added twice.
    assert_eq!(definition.exposed.len(), 1);

    assert_eq!(left_out.len(), 2);
    assert_eq!(left_out[0].kind, kudelma_core::TRANSPORT_MODULE);
    assert_eq!(left_out[0].ports, ["Phase", "Out", "Out 2"]);
    assert_eq!(
        left_out[0].warning("Arp").to_string(),
        "Arp: its Transport was left out; connect its clock ports."
    );
    assert_eq!(left_out[1].kind, SCALE_MODULE);
    assert_eq!(
        left_out[1].warning("Arp").to_string(),
        "Arp: its Scale and Tuning was left out; connect its pitch ports."
    );
    // The definition flattens: a patch with one instance of it loads.
    let mut nested = Patch::new("Test");
    nested.subpatches.insert("arp".to_string(), definition);
    nested.modules.push(PatchModule {
        id: 1,
        kind: SUBPATCH_KIND.to_string(),
        subpatch: Some("arp".to_string()),
        slot: None,
        label: None,
        params: BTreeMap::new(),
        position: None,
        size: None,
        ranges: BTreeMap::new(),
        data: Default::default(),
    });
    loads(&nested);
}

/// A patch-wide module with no cable leaves no port behind, and its note
/// says only that it was left out.
#[test]
fn a_patch_wide_module_with_no_cables_leaves_no_port() {
    let mut file = patch(VOICE);
    file.modules.push(PatchModule {
        id: 9,
        kind: transport::TRANSPORT.kind(),
        subpatch: None,
        slot: None,
        label: None,
        params: BTreeMap::new(),
        position: None,
        size: None,
        ranges: BTreeMap::new(),
        data: Default::default(),
    });
    let (definition, left_out) = SubPatch::from_patch(&file, &registry(), None);
    assert_eq!(definition.modules.len(), 5);
    assert_eq!(left_out.len(), 1);
    assert!(left_out[0].ports.is_empty());
    assert_eq!(
        left_out[0].warning("Voice").to_string(),
        "Voice: its Transport was left out."
    );
}

/// A file without patch-wide modules becomes the definition as it is,
/// and written back as a file it is the same text: Save to library and
/// Insert are inverses.
#[test]
fn from_patch_and_from_definition_are_inverses() {
    let file = patch(VOICE);
    let (definition, left_out) = SubPatch::from_patch(&file, &registry(), None);
    assert!(left_out.is_empty());
    assert_eq!(definition.modules, file.modules);
    assert_eq!(definition.cables, file.cables);
    assert_eq!(definition.exposed, file.exposed);
    assert_eq!(definition.library, None);
    let back = Patch::from_definition(&definition, &BTreeMap::new());
    assert_eq!(back.to_ron().unwrap(), file.to_ron().unwrap());
}

/// A file written from a definition carries the definitions nested in it,
/// and only those.
#[test]
fn from_definition_carries_the_nested_definitions() {
    let mut inner = SubPatch::new("Inner");
    inner.library = Some("Inner.ron".to_string());
    let mut outer = SubPatch::new("Outer");
    outer.modules.push(PatchModule {
        id: 1,
        kind: SUBPATCH_KIND.to_string(),
        subpatch: Some("inner".to_string()),
        slot: None,
        label: None,
        params: BTreeMap::new(),
        position: None,
        size: None,
        ranges: BTreeMap::new(),
        data: Default::default(),
    });
    let table: BTreeMap<String, SubPatch> = [
        ("inner".to_string(), inner.clone()),
        ("other".to_string(), SubPatch::new("Other")),
    ]
    .into_iter()
    .collect();
    let file = Patch::from_definition(&outer, &table);
    assert_eq!(file.metadata.name, "Outer");
    assert_eq!(file.subpatches.len(), 1);
    assert_eq!(file.subpatches["inner"], inner, "a nested link travels with the file");
    assert_eq!(reachable_keys(&outer, &table), ["inner"]);
}

/// On load, a linked definition whose library file differs is replaced:
/// the instance keeps its exposed values by name, drops the one whose
/// name is gone, and the note names the sub-patch (sub-patches.md, Linked
/// library items). The refreshed patch loads.
#[test]
fn refresh_replaces_a_differing_copy_and_keeps_exposed_values_by_name() {
    let mut linked = patch(LINKED);
    let library = library(&[("Voices/Voice.ron", VOICE)]);
    let notes = linked.refresh_linked(&library, &registry());
    assert_eq!(
        notes.iter().map(ToString::to_string).collect::<Vec<_>>(),
        ["Updated from the library: Voice."]
    );
    let voice = &linked.subpatches["voice"];
    assert_eq!(voice.library.as_deref(), Some("Voices/Voice.ron"));
    assert_eq!(
        voice.modules[3].params["gain"],
        kudelma_core::SavedValue::Number(0.5),
        "the file's copy replaced the stored one"
    );
    assert_eq!(voice.exposed.len(), 1);
    let instance = linked.modules.iter().find(|m| m.id == 2).unwrap();
    assert_eq!(
        instance.params,
        [("gain".to_string(), kudelma_core::SavedValue::Number(0.25))]
            .into_iter()
            .collect(),
        "the value kept by name, the one whose name is gone dropped"
    );
    let (controller, hierarchy) = loads(&linked);
    assert_eq!(
        hierarchy.library_of(kudelma_core::ModuleId(2)),
        Some("Voices/Voice.ron")
    );
    // The instance value reached the inner gain.
    let amp = hierarchy.id_at(&crate::ModulePath::top(2), 4).unwrap();
    let node = controller.graph().node(amp).unwrap();
    use kudelma_core::ModuleNames;
    let gain = node.parameter_index("gain").unwrap();
    assert_eq!(node.descriptor.saved_values(&node.params)[gain], 0.25);
}

/// Preparing a patch at its exact slot limit succeeds with one queue entry.
/// If the refreshed definition needs one more slot, the stored copy gets its own engine.
#[test]
fn prepare_at_the_slot_limit_batches_startup_and_retries_a_larger_link() {
    let stored = patch(LINKED);
    let normal = stored
        .clone()
        .prepare(registry(), EngineConfig::default(), None)
        .unwrap();
    let slots = normal.parts.controller.config().max_modules - normal.parts.controller.free_module_slots();
    let config = EngineConfig {
        command_capacity: 1,
        max_modules: slots,
        ..EngineConfig::default()
    };
    let mut library = library(&[("Voices/Voice.ron", VOICE)]);
    let voice = library.get_mut("Voices/Voice.ron").unwrap();
    let mut extra = voice.modules.iter().find(|module| module.id == 4).unwrap().clone();
    extra.id = 6;
    voice.modules.push(extra);

    let mut prepared = stored.clone().prepare(registry(), config, Some(&library)).unwrap();
    assert_eq!(prepared.patch, stored);
    assert_eq!(prepared.parts.controller.free_module_slots(), 0);
    assert_eq!(prepared.parts.engine.rendered_frames(), 0);
    assert!(
        matches!(&prepared.notes[..], [LoadWarning::LibraryNotUsed { reason }] if reason.contains("too many modules"))
    );
    // The schedule is already installed and the queue has room for a live command.
    prepared.parts.controller.set_running(false).unwrap();
    let mut expected = normal.parts;
    expected.controller.set_running(false).unwrap();
    let mut actual_audio = [0.0; 128];
    let mut expected_audio = [0.0; 128];
    prepared.parts.engine.process(&mut actual_audio, &mut [0.0; 128]);
    expected.engine.process(&mut expected_audio, &mut [0.0; 128]);
    assert!(expected_audio.iter().any(|&sample| sample != 0.0));
    assert_eq!(actual_audio, expected_audio);
}

/// A library file equal to the stored copy changes nothing and says
/// nothing, whatever keys its nested definitions have.
#[test]
fn refresh_leaves_an_equal_copy_alone() {
    let mut linked = patch(LINKED);
    let (same, _) = SubPatch::from_patch(&patch(VOICE), &registry(), Some("Voices/Voice.ron"));
    linked.subpatches.insert("voice".to_string(), same.clone());
    let library = library(&[("Voices/Voice.ron", VOICE)]);
    let notes = linked.refresh_linked(&library, &registry());
    assert!(notes.is_empty());
    assert_eq!(linked.subpatches["voice"], same);
}

/// Two copies of one file compare equal under any nested keys, and differ
/// when a nested definition differs.
#[test]
fn fingerprints_ignore_nested_keys_and_see_nested_changes() {
    let mut inner = SubPatch::new("Inner");
    let mut outer = SubPatch::new("Outer");
    outer.modules.push(PatchModule {
        id: 1,
        kind: SUBPATCH_KIND.to_string(),
        subpatch: Some("a".to_string()),
        slot: None,
        label: None,
        params: BTreeMap::new(),
        position: None,
        size: None,
        ranges: BTreeMap::new(),
        data: Default::default(),
    });
    let table_a: BTreeMap<String, SubPatch> = [("a".to_string(), inner.clone())].into_iter().collect();
    let mut outer_b = outer.clone();
    outer_b.modules[0].subpatch = Some("b".to_string());
    let table_b: BTreeMap<String, SubPatch> = [("b".to_string(), inner.clone())].into_iter().collect();
    assert_eq!(fingerprint(&outer, &table_a), fingerprint(&outer_b, &table_b));
    inner.metadata.name = "Changed".to_string();
    let table_c: BTreeMap<String, SubPatch> = [("b".to_string(), inner)].into_iter().collect();
    assert_ne!(fingerprint(&outer, &table_a), fingerprint(&outer_b, &table_c));
}

/// A missing library file, or one that does not load, leaves the stored
/// copy and says so (rule 5: a patch always opens).
#[test]
fn a_missing_or_unreadable_library_file_keeps_the_stored_copy_with_a_note() {
    let mut linked = patch(LINKED);
    let before = linked.clone();
    let notes = linked.refresh_linked(&NoLibrary, &registry());
    assert_eq!(linked, before);
    assert_eq!(
        notes.iter().map(ToString::to_string).collect::<Vec<_>>(),
        ["Voice: the library file \"Voices/Voice.ron\" is missing, so its stored copy is used."]
    );

    /// A library whose every file is unreadable.
    struct Broken;
    impl Library for Broken {
        fn read(&self, _: &str) -> Result<Patch, LibraryError> {
            Err(LibraryError::Unreadable("invalid patch".to_string()))
        }
    }
    let notes = linked.refresh_linked(&Broken, &registry());
    assert_eq!(linked, before);
    assert_eq!(
        notes[0].to_string(),
        "Voice: the library file \"Voices/Voice.ron\" does not load (invalid patch), so its stored copy is used."
    );
    assert!(!loads(&linked).1.is_flat());
}

/// A linked file that has become a saved group never replaces the
/// sub-patch: the tile keeps its stored copy and its ports, with a note
/// (sub-patches.md, Saved groups).
#[test]
fn a_linked_file_that_is_now_a_group_keeps_the_stored_copy() {
    let mut linked = patch(LINKED);
    let before = linked.clone();
    let group = VOICE.replacen("Patch(", "Patch(group: true, ", 1);
    let notes = linked.refresh_linked(&library(&[("Voices/Voice.ron", &group)]), &registry());
    assert_eq!(linked, before);
    assert_eq!(
        notes.iter().map(ToString::to_string).collect::<Vec<_>>(),
        [
            "Voice: the library file \"Voices/Voice.ron\" does not load (it is a saved group, not a sub-patch), so its stored copy is used."
        ]
    );
}

/// A library file that gained a Transport is refreshed without it: its
/// cables become ports, and the note says so (Linked library items; rule 8).
#[test]
fn refresh_drops_a_transport_the_file_gained_with_a_note() {
    let mut linked = patch(LINKED);
    let mut voice = patch(VOICE);
    voice.modules.push(PatchModule {
        id: 9,
        kind: transport::TRANSPORT.kind(),
        subpatch: None,
        slot: None,
        label: None,
        params: BTreeMap::new(),
        position: None,
        size: None,
        ranges: BTreeMap::new(),
        data: Default::default(),
    });
    voice.cables.push(PatchCable {
        from: (9, "beat_phase".to_string()),
        to: (3, "phase".to_string()),
    });
    let library: BTreeMap<String, Patch> = [("Voices/Voice.ron".to_string(), voice)].into_iter().collect();
    let notes = linked.refresh_linked(&library, &registry());
    assert_eq!(
        notes.iter().map(ToString::to_string).collect::<Vec<_>>(),
        [
            "Voice: its Transport was left out; connect its clock ports.",
            "Updated from the library: Voice.",
        ]
    );
    let voice = &linked.subpatches["voice"];
    assert_eq!(of_kind(voice, INPUT_KIND).len(), 2);
    // The file listed two cables into the sine's phase; as a flat patch it
    // played the later, from the Transport, so the port's cable is the one
    // kept and the phase generator's is gone.
    let into_phase: Vec<&PatchCable> = voice
        .cables
        .iter()
        .filter(|c| c.to == (3, "phase".to_string()))
        .collect();
    assert_eq!(into_phase.len(), 1);
    assert_ne!(into_phase[0].from.0, 2);
    let (controller, _) = loads(&linked);
    assert_eq!(
        controller
            .graph()
            .nodes()
            .filter(|(_, n)| n.descriptor.role.is_transport())
            .count(),
        1,
        "the patch still has one Transport"
    );
}

/// A file whose nested definition has a key the patch already uses comes
/// in under a free key, with its instance pointing at it.
#[test]
fn refresh_gives_the_file_s_nested_definitions_free_keys() {
    let mut linked = patch(LINKED);
    let mut other = SubPatch::new("Other");
    other.modules.push(PatchModule {
        id: 1,
        kind: osc::OSCILLATOR.kind(),
        subpatch: None,
        slot: None,
        label: None,
        params: BTreeMap::new(),
        position: None,
        size: None,
        ranges: BTreeMap::new(),
        data: Default::default(),
    });
    linked.subpatches.insert("filter".to_string(), other.clone());
    linked.modules.push(PatchModule {
        id: 5,
        kind: SUBPATCH_KIND.to_string(),
        subpatch: Some("filter".to_string()),
        slot: None,
        label: None,
        params: BTreeMap::new(),
        position: None,
        size: None,
        ranges: BTreeMap::new(),
        data: Default::default(),
    });
    let mut voice = patch(VOICE);
    voice.subpatches.insert("filter".to_string(), SubPatch::new("Filter"));
    voice.modules.push(PatchModule {
        id: 6,
        kind: SUBPATCH_KIND.to_string(),
        subpatch: Some("filter".to_string()),
        slot: None,
        label: None,
        params: BTreeMap::new(),
        position: None,
        size: None,
        ranges: BTreeMap::new(),
        data: Default::default(),
    });
    let library: BTreeMap<String, Patch> = [("Voices/Voice.ron".to_string(), voice)].into_iter().collect();
    linked.refresh_linked(&library, &registry());
    assert_eq!(linked.subpatches["filter"], other, "the patch's own stays");
    assert_eq!(linked.subpatches["filter 2"].metadata.name, "Filter");
    let nested = linked.subpatches["voice"].modules.iter().find(|m| m.id == 6).unwrap();
    assert_eq!(nested.subpatch.as_deref(), Some("filter 2"));
    loads(&linked);
}

/// A chain of links that comes back to a file on the way in leaves that
/// sub-patch its stored copy, with a note naming the loop, and the patch
/// still loads (sub-patches.md, Patch file; rule 5).
#[test]
fn a_link_loop_keeps_the_stored_copy_with_a_note_naming_the_loop() {
    let mut a = patch(VOICE);
    a.metadata.name = "A".to_string();
    let mut b_def = SubPatch::new("B");
    b_def.library = Some("B.ron".to_string());
    a.subpatches.insert("b".to_string(), b_def);
    a.modules.push(PatchModule {
        id: 9,
        kind: SUBPATCH_KIND.to_string(),
        subpatch: Some("b".to_string()),
        slot: None,
        label: None,
        params: BTreeMap::new(),
        position: None,
        size: None,
        ranges: BTreeMap::new(),
        data: Default::default(),
    });
    let mut b = Patch::new("B");
    let mut a_def = SubPatch::new("A");
    a_def.library = Some("A.ron".to_string());
    b.subpatches.insert("a".to_string(), a_def);
    b.modules.push(PatchModule {
        id: 1,
        kind: SUBPATCH_KIND.to_string(),
        subpatch: Some("a".to_string()),
        slot: None,
        label: None,
        params: BTreeMap::new(),
        position: None,
        size: None,
        ranges: BTreeMap::new(),
        data: Default::default(),
    });
    let library: BTreeMap<String, Patch> = [("A.ron".to_string(), a), ("B.ron".to_string(), b)]
        .into_iter()
        .collect();
    let mut linked = patch(LINKED);
    linked.subpatches.get_mut("voice").unwrap().library = Some("A.ron".to_string());
    let notes = linked.refresh_linked(&library, &registry());
    let texts: Vec<String> = notes.iter().map(ToString::to_string).collect();
    assert!(
        texts.contains(&"A: the library links loop (Voice › B › A), so its stored copy is used.".to_string()),
        "{texts:?}"
    );
    // The outer two levels were taken: Voice is A's copy now, holding B,
    // which holds A's stored copy.
    assert_eq!(linked.subpatches["voice"].metadata.name, "A");
    assert_eq!(linked.subpatches.len(), 3);
    loads(&linked);
    // A file that links to itself is the shortest loop.
    let mut selfish = patch(VOICE);
    let mut me = SubPatch::new("Me");
    me.library = Some("Voices/Voice.ron".to_string());
    selfish.subpatches.insert("me".to_string(), me);
    selfish.modules.push(PatchModule {
        id: 9,
        kind: SUBPATCH_KIND.to_string(),
        subpatch: Some("me".to_string()),
        slot: None,
        label: None,
        params: BTreeMap::new(),
        position: None,
        size: None,
        ranges: BTreeMap::new(),
        data: Default::default(),
    });
    let library: BTreeMap<String, Patch> = [("Voices/Voice.ron".to_string(), selfish)].into_iter().collect();
    let mut linked = patch(LINKED);
    let notes = linked.refresh_linked(&library, &registry());
    assert!(
        notes
            .iter()
            .any(|n| n.to_string() == "Me: the library links loop (Voice › Me), so its stored copy is used."),
        "{notes:?}"
    );
    loads(&linked);
}

/// The Transport and the Scale and Tuning module are patch-wide at any
/// version; nothing else is.
#[test]
fn patch_wide_kinds() {
    assert!(is_patch_wide(&registry(), &transport::TRANSPORT.kind()));
    // Kept as text (ADR-0080): a version no module has, on purpose.
    // ast-grep-ignore: module-id-literal
    assert!(is_patch_wide(&registry(), "core.clock.transport@7"));
    assert!(is_patch_wide(&registry(), SCALE_MODULE));
    assert!(!is_patch_wide(&registry(), &osc::OSCILLATOR.kind()));
    assert!(!is_patch_wide(&registry(), INPUT_KIND));
    assert!(!patch(VOICE).has_links());
    assert!(patch(LINKED).has_links());
}

/// A library file that renamed its output port and its exposed parameter
/// is taken, and everything in the patch that named the old port or name
/// goes with a note: the cable out of the tile, the assignment and the
/// MIDI mapping onto the exposed name, and the instance's value. The
/// patch still loads (sub-patches.md, Linked library items; rule 5).
#[test]
fn refresh_drops_what_names_a_port_or_exposed_name_the_file_no_longer_has() {
    let mut linked = patch(LINKED);
    linked.modules.push(PatchModule {
        id: 5,
        kind: lfo::LFO.kind(),
        subpatch: None,
        slot: None,
        label: None,
        params: BTreeMap::new(),
        position: None,
        size: None,
        ranges: BTreeMap::new(),
        data: Default::default(),
    });
    linked.modulation.push(crate::PatchModulation {
        source: (5, "out".to_string()),
        target: (2, "gain".to_string()),
        depth: 0.5,
        polarity: None,
        enabled: true,
    });
    linked.midi.push(crate::PatchMidiMapping {
        target: (2, "gain".to_string()),
        channel: 0,
        controller: 7,
        mode: crate::PatchMidiMode::Absolute,
        range: (0.0, 1.0),
        invert: false,
    });
    loads(&linked);
    let renamed = VOICE
        .replace("label: Some(\"out\")", "label: Some(\"audio\")")
        .replace("Exposed(name: \"gain\"", "Exposed(name: \"level\"");
    let library = library(&[("Voices/Voice.ron", &renamed)]);
    let notes = linked.refresh_linked(&library, &registry());
    assert_eq!(
        notes.iter().map(ToString::to_string).collect::<Vec<_>>(),
        [
            "Voice: the library file no longer has \"out\"; its cable was removed.",
            "Voice: the library file no longer has \"gain\"; its assignment was removed.",
            "Voice: the library file no longer has \"gain\"; its MIDI mapping was removed.",
            "Updated from the library: Voice.",
        ]
    );
    assert!(
        !linked.cables.iter().any(|c| c.from.0 == 2),
        "the cable out of the tile"
    );
    assert!(
        linked.cables.iter().any(|c| c.to == (2, "pitch".to_string())),
        "the cable into a port the file still has stays"
    );
    assert!(linked.modulation.is_empty());
    assert!(linked.midi.is_empty());
    let instance = linked.modules.iter().find(|m| m.id == 2).unwrap();
    assert!(instance.params.is_empty(), "no value for a name that is gone");
    let (controller, hierarchy) = loads(&linked);
    let (_, outputs) = hierarchy.instance_ports(kudelma_core::ModuleId(2));
    assert_eq!(outputs[0].1, "audio");
    assert_eq!(
        controller.graph().cables().count(),
        3,
        "the note into the generator through the port, and the two inside; nothing out"
    );
}

/// An exposed name gone from a refreshed file goes up the levels: an
/// enclosing definition's entry that re-exposed it, and the value on that
/// definition's instance, go too, and the patch loads.
#[test]
fn refresh_drops_an_enclosing_exposure_of_a_name_the_file_no_longer_has() {
    let text = r#"Patch(
        version: 1,
        subpatches: {
            "rack": SubPatch(
                metadata: Metadata(name: "Rack"),
                modules: [
                    PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("voice"), params: {"gain": 0.3}),
                    PatchModule(id: 2, kind: "core.struct.output@1", label: Some("out")),
                ],
                cables: [PatchCable(from: (1, "out"), to: (2, "in"))],
                exposed: [Exposed(name: "gain", module: 1, param: "gain")],
            ),
            "voice": SubPatch(
                metadata: Metadata(name: "Voice"),
                modules: [
                    PatchModule(id: 1, kind: "core.struct.input@1", label: Some("pitch")),
                    PatchModule(id: 2, kind: "core.phase.generator@1"),
                    PatchModule(id: 3, kind: "core.osc.oscillator@1"),
                    PatchModule(id: 4, kind: "core.level.amplifier@1", params: {"gain": 0.9}),
                    PatchModule(id: 5, kind: "core.struct.output@1", label: Some("out")),
                ],
                cables: [
                    PatchCable(from: (1, "out"), to: (2, "pitch")),
                    PatchCable(from: (2, "phase"), to: (3, "phase")),
                    PatchCable(from: (3, "out"), to: (4, "in")),
                    PatchCable(from: (4, "out"), to: (5, "in")),
                ],
                exposed: [Exposed(name: "gain", module: 4, param: "gain")],
                library: Some("Voices/Voice.ron"),
            ),
        },
        modules: [
            PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("rack"), params: {"gain": 0.1}),
            PatchModule(id: 2, kind: "core.io.audio-out@1"),
            PatchModule(id: 3, kind: "core.clock.transport@1"),
        ],
        cables: [PatchCable(from: (1, "out"), to: (2, "in"))],
        midi: [PatchMidiMapping(target: (1, "gain"), channel: 0, controller: 7)],
    )"#;
    let mut nested = patch(text);
    loads(&nested);
    let renamed = VOICE.replace("Exposed(name: \"gain\"", "Exposed(name: \"level\"");
    let library = library(&[("Voices/Voice.ron", &renamed)]);
    let notes = nested.refresh_linked(&library, &registry());
    assert!(
        notes
            .iter()
            .any(|n| n.to_string()
                == "Voice: the library file no longer has \"gain\"; its exposed parameter was removed."),
        "{notes:?}"
    );
    assert!(
        notes
            .iter()
            .any(|n| n.to_string() == "Voice: the library file no longer has \"gain\"; its MIDI mapping was removed."),
        "the mapping dropped a level up is said too: {notes:?}"
    );
    assert!(nested.subpatches["rack"].exposed.is_empty());
    assert!(nested.subpatches["rack"].modules[0].params.is_empty());
    assert!(nested.modules[0].params.is_empty(), "the value on the Rack's instance");
    assert!(nested.midi.is_empty(), "the mapping on the Rack's exposed name");
    loads(&nested);
}

/// A library file whose exposed name becomes a display is taken, and what
/// used the name as a parameter goes with a note each: the enclosing entry,
/// the values, and the mapping. The patch opens.
#[test]
fn refresh_drops_what_used_a_name_that_became_a_display() {
    let text = r#"Patch(
        version: 1,
        subpatches: {
            "rack": SubPatch(
                metadata: Metadata(name: "Rack"),
                modules: [
                    PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("voice"), params: {"Level": 0.3}),
                ],
                exposed: [Exposed(name: "Level", module: 1, param: "Level")],
            ),
            "voice": SubPatch(
                metadata: Metadata(name: "Voice"),
                modules: [PatchModule(id: 1, kind: "core.mod.envelope@1")],
                exposed: [Exposed(name: "Level", module: 1, param: "sustain")],
                library: Some("Voices/Voice.ron"),
            ),
        },
        modules: [
            PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("rack"), params: {"Level": 0.1}),
            PatchModule(id: 2, kind: "core.clock.transport@1"),
        ],
        midi: [PatchMidiMapping(target: (1, "Level"), channel: 0, controller: 7)],
    )"#;
    let file = r#"Patch(
        version: 1,
        metadata: Metadata(name: "Voice"),
        modules: [PatchModule(id: 1, kind: "core.mod.envelope@1")],
        exposed: [Exposed(name: "Level", module: 1, display: "level")],
    )"#;
    let mut nested = patch(text);
    loads(&nested);
    let notes = nested.refresh_linked(&library(&[("Voices/Voice.ron", file)]), &registry());
    assert_eq!(
        nested.subpatches["voice"].exposed[0].item,
        ItemRef::display("level"),
        "the library update was taken"
    );
    let notes: Vec<String> = notes.iter().map(ToString::to_string).collect();
    for what in ["exposed parameter", "MIDI mapping"] {
        let note = format!("Voice: the library file no longer has \"Level\"; its {what} was removed.");
        assert!(notes.contains(&note), "{notes:?} lacks {note}");
    }
    assert!(nested.subpatches["rack"].exposed.is_empty());
    assert!(nested.subpatches["rack"].modules[0].params.is_empty());
    assert!(nested.modules[0].params.is_empty());
    assert!(nested.midi.is_empty());
    loads(&nested);
}

/// An enclosing stack that spreads a name its linked part no longer exposes
/// loses the spread with the entry, so the patch opens with the update.
#[test]
fn refresh_drops_the_spread_of_an_enclosing_exposure_that_went() {
    let text = r#"Patch(
        version: 1,
        subpatches: {
            "stack": SubPatch(
                metadata: Metadata(name: "Stack"),
                mode: Stack,
                copies: 3,
                spread: {"gain": 0.5},
                modules: [PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("voice"))],
                exposed: [Exposed(name: "gain", module: 1, param: "gain")],
            ),
            "voice": SubPatch(
                metadata: Metadata(name: "Voice"),
                modules: [PatchModule(id: 4, kind: "core.level.amplifier@1")],
                exposed: [Exposed(name: "gain", module: 4, param: "gain")],
                library: Some("Voices/Voice.ron"),
            ),
        },
        modules: [
            PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("stack")),
            PatchModule(id: 2, kind: "core.clock.transport@1"),
        ],
    )"#;
    let file = r#"Patch(
        version: 1,
        metadata: Metadata(name: "Voice"),
        modules: [PatchModule(id: 4, kind: "core.level.amplifier@1")],
        exposed: [Exposed(name: "level", module: 4, param: "gain")],
    )"#;
    let mut nested = patch(text);
    loads(&nested);
    nested.refresh_linked(&library(&[("Voices/Voice.ron", file)]), &registry());
    assert_eq!(
        nested.subpatches["voice"].exposed[0].name, "level",
        "the update was taken"
    );
    assert!(nested.subpatches["stack"].spread.is_empty());
    loads(&nested);
}

/// A library file whose own panel and nested panel need repair is settled
/// before it is compared, so the patch is updated from it once, with a note
/// for each panel that was put right, and opens with no note the second time.
#[test]
fn an_unsettled_library_panel_gives_no_second_note() {
    let file = r#"Patch(
        version: 1,
        metadata: Metadata(name: "Outer"),
        subpatches: {"in": SubPatch(
            metadata: Metadata(name: "Inner"),
            modules: [PatchModule(id: 1, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128})],
            exposed: [Exposed(name: "Cutoff", module: 1, param: "cutoff")],
            panel: Some(Panel(widgets: [Widget(kind: Theremin, at: (-4, 900), bind: "Cutoff")])),
        )},
        modules: [PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("in"))],
        exposed: [Exposed(name: "Tone", module: 1, param: "Cutoff")],
        panel: Some(Panel(widgets: [Widget(kind: Light, bind: "Lost")])),
    )"#;
    let linked = patch(
        r#"Patch(
            version: 1,
            subpatches: {"outer": SubPatch(metadata: Metadata(name: "Outer"), library: Some("Outer.ron"))},
            modules: [
                PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("outer")),
                PatchModule(id: 2, kind: "core.clock.transport@1"),
            ],
        )"#,
    );
    let library = library(&[("Outer.ron", file)]);
    let config = EngineConfig::default();
    let first = linked.prepare(registry(), config, Some(&library)).unwrap();
    let notes: Vec<String> = first.notes.iter().map(ToString::to_string).collect();
    assert_eq!(
        notes,
        [
            "Inner: its panel was put right: \"Cutoff\" was shown as a widget it cannot be, and was changed; \
             \"Cutoff\" moved to a free place.",
            "Outer: its panel was put right: \"Lost\" is not exposed, so its widget was removed; \
             \"Tone\" was added.",
            "Updated from the library: Outer.",
        ]
    );
    let panel = first.patch.subpatches["outer"].panel.as_ref().unwrap();
    assert_eq!(panel.widgets[0].bind, "Tone");
    let saved = patch(&first.patch.to_ron().unwrap());
    let second = saved.prepare(registry(), config, Some(&library)).unwrap();
    assert_eq!(second.notes, []);
    assert_eq!(second.patch, first.patch);
}

/// A refreshed surface that lost an item settles the panel around it, and
/// the note says so beside what was updated.
#[test]
fn a_refresh_settles_the_panels_around_it() {
    let file = r#"Patch(version: 1, metadata: Metadata(name: "Inner"))"#;
    let linked = patch(
        r#"Patch(
            version: 1,
            subpatches: {
                "in": SubPatch(
                    metadata: Metadata(name: "Inner"),
                    modules: [PatchModule(id: 1, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128})],
                    exposed: [Exposed(name: "Cutoff", module: 1, param: "cutoff")],
                    library: Some("Inner.ron"),
                ),
                "out": SubPatch(
                    metadata: Metadata(name: "Outer"),
                    modules: [PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("in"))],
                    exposed: [Exposed(name: "Tone", module: 1, param: "Cutoff")],
                    panel: Some(Panel(size: (3, 3), widgets: [Widget(kind: Knob, bind: "Tone")])),
                ),
            },
            modules: [
                PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("out")),
                PatchModule(id: 2, kind: "core.clock.transport@1"),
            ],
        )"#,
    );
    let library = library(&[("Inner.ron", file)]);
    let prepared = linked
        .prepare(registry(), EngineConfig::default(), Some(&library))
        .unwrap();
    assert!(
        prepared
            .notes
            .iter()
            .any(|n| matches!(n, LoadWarning::PanelRepaired { name: Some(name), .. } if name == "Outer")),
        "{:?}",
        prepared.notes
    );
    assert!(
        prepared.patch.subpatches["out"]
            .panel
            .as_ref()
            .unwrap()
            .widgets
            .is_empty()
    );
}

/// A library file keeps its panel as the sub-patch's, and the other way.
#[test]
fn a_panel_travels_between_a_file_and_a_definition() {
    let mut file = patch(VOICE);
    file.panel = Some(ron::from_str(r#"Panel(size: (3, 3), widgets: [Widget(kind: Knob, bind: "gain")])"#).unwrap());
    let (definition, _) = SubPatch::from_patch(&file, &registry(), None);
    assert_eq!(definition.panel, file.panel);
    assert_eq!(Patch::from_definition(&definition, &BTreeMap::new()).panel, file.panel);
    assert_ne!(
        fingerprint(&definition, &BTreeMap::new()),
        fingerprint(
            &SubPatch {
                panel: None,
                ..definition.clone()
            },
            &BTreeMap::new()
        ),
        "a changed panel is a changed file"
    );
}

/// What a file's front panel shows of a module that stays behind, such as
/// Tempo of its Transport, stays behind too: the file inserts and a linked
/// copy refreshes.
#[test]
fn from_patch_leaves_out_the_items_of_what_stays_behind() {
    let file = patch(
        r#"Patch(version: 1, metadata: Metadata(name: "Timed"), modules: [
            PatchModule(id: 1, kind: "core.clock.transport@1"),
            PatchModule(id: 2, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128}),
        ],
        exposed: [
            Exposed(name: "Tempo", module: 1, param: "tempo"),
            Exposed(name: "Cutoff", module: 2, param: "cutoff"),
        ],
        panel: Some(Panel(size: (6, 3), widgets: [
            Widget(kind: Knob, at: (0, 0), bind: "Tempo"),
            Widget(kind: Knob, at: (3, 0), bind: "Cutoff"),
        ])))"#,
    );
    let (definition, _) = SubPatch::from_patch(&file, &registry(), None);
    let names: Vec<&str> = definition.exposed.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["Cutoff"]);
    let mut host = patch(r#"Patch(version: 1)"#);
    host.subpatches.insert("timed".to_string(), definition);
    let mut tile = PatchModule::new(5, SUBPATCH_KIND);
    tile.subpatch = Some("timed".to_string());
    host.modules.push(tile);
    host.settle_panels(&registry());
    let panel = host.subpatches["timed"].panel.as_ref().unwrap();
    assert_eq!(panel.widgets.len(), 1, "its widget goes with it");
    let (_, hierarchy) = loads(&host);
    assert_eq!(hierarchy.exposed_items(kudelma_core::ModuleId(5)).count(), 1);
}

/// A linked file that shows Tempo of its own Transport refreshes, and what
/// the front panel showed of an item the file no longer has is left out and
/// said, however the file was saved.
#[test]
fn a_refresh_settles_the_front_panel() {
    let file = r#"Patch(version: 1, metadata: Metadata(name: "Inner"), modules: [
            PatchModule(id: 1, kind: "core.clock.transport@1"),
            PatchModule(id: 2, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128}),
        ],
        exposed: [
            Exposed(name: "Tempo", module: 1, param: "tempo"),
            Exposed(name: "Peak", module: 2, param: "resonance"),
        ])"#;
    let linked = patch(
        r#"Patch(
            version: 1,
            subpatches: {
                "in": SubPatch(
                    metadata: Metadata(name: "Inner"),
                    modules: [PatchModule(id: 2, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128})],
                    exposed: [Exposed(name: "Cutoff", module: 2, param: "cutoff")],
                    library: Some("Inner.ron"),
                ),
            },
            modules: [
                PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("in")),
                PatchModule(id: 2, kind: "core.clock.transport@1"),
            ],
            exposed: [Exposed(name: "Tone", module: 1, param: "Cutoff")],
            panel: Some(Panel(size: (3, 3), widgets: [Widget(kind: Knob, bind: "Tone")])),
        )"#,
    );
    let library = library(&[("Inner.ron", file)]);
    let prepared = linked
        .prepare(registry(), EngineConfig::default(), Some(&library))
        .unwrap();
    let notes: Vec<String> = prepared.notes.iter().map(ToString::to_string).collect();
    let said = "Inner: the library file no longer has \"Cutoff\"; its exposed parameter was removed.";
    assert!(notes.iter().any(|note| note == said), "{notes:?}");
    assert!(
        prepared
            .notes
            .iter()
            .any(|n| matches!(n, LoadWarning::LibraryRefreshed { .. })),
        "{notes:?}"
    );
    assert!(prepared.patch.exposed.is_empty());
    assert!(prepared.patch.panel.as_ref().unwrap().widgets.is_empty());
    let names: Vec<&str> = prepared.patch.subpatches["in"]
        .exposed
        .iter()
        .map(|e| e.name.as_str())
        .collect();
    assert_eq!(names, ["Peak"]);
}

/// In a patch written by hand, two linked sub-patches can use one nested sub-patch. When
/// one of them is replaced, the nested one stays for the other. When both are, it goes.
#[test]
fn a_refresh_leaves_what_another_sub_patch_uses() {
    let copy = |name: &str, gain: f32| {
        format!(
            "\"{name}\": SubPatch(metadata: Metadata(name: \"{name}\"), library: Some(\"{name}.ron\"), modules: [\
             (id: 1, kind: \"core.struct.subpatch@1\", subpatch: Some(\"shared\")), \
             (id: 2, kind: \"core.level.amplifier@1\", params: {{\"gain\": {gain}}})])"
        )
    };
    let text = format!(
        "Patch(version: 1, subpatches: {{{}, {}, \"shared\": SubPatch(metadata: Metadata(name: \"Shared\"), \
         modules: [(id: 1, kind: \"core.osc.oscillator@1\")])}}, modules: [\
         (id: 1, kind: \"core.struct.subpatch@1\", subpatch: Some(\"a\")), \
         (id: 2, kind: \"core.struct.subpatch@1\", subpatch: Some(\"b\"))])",
        copy("a", 0.5),
        copy("b", 0.5)
    );
    let item = |name: &str| {
        format!(
            "Patch(version: 1, metadata: Metadata(name: \"{name}\"), modules: [\
             (id: 2, kind: \"core.level.amplifier@1\", params: {{\"gain\": 0.25}})])"
        )
    };
    let refreshed = |names: &[&str]| {
        let mut linked = patch(&text);
        let items: Vec<(String, String)> = names.iter().map(|name| (format!("{name}.ron"), item(name))).collect();
        let items: Vec<(&str, &str)> = items.iter().map(|(path, text)| (&**path, &**text)).collect();
        linked.refresh_linked(&library(&items), &registry());
        linked.subpatches.into_keys().collect::<Vec<String>>()
    };
    assert_eq!(refreshed(&["a"]), ["a", "b", "shared"]);
    assert_eq!(refreshed(&["b"]), ["a", "b", "shared"]);
    assert_eq!(refreshed(&["a", "b"]), ["a", "b"]);
}

/// A library whose items have audio files, of which some are there.
struct WithAudio(BTreeMap<String, Patch>, bool);

impl Library for WithAudio {
    fn read(&self, path: &str) -> Result<Patch, LibraryError> {
        self.0.read(path)
    }

    fn audio_check(&self) -> Box<IsWholeAudio> {
        let there = self.1;
        Box::new(move |_, _| there)
    }
}

/// An item with audio, and a patch with a stored copy of it under other names.
fn voice_with_audio(there: bool) -> (Patch, WithAudio) {
    let named = |base: &str, file: &str| {
        let mut entry = crate::PatchData::from_text(&format!("Buffer(file: \"{file}\")"));
        let crate::PatchData::Buffer(buffer) = &mut entry else {
            unreachable!()
        };
        buffer.base = Some(Path::new(base).into());
        entry
    };
    let mut item = patch(VOICE);
    item.modules[0]
        .data
        .insert("table".into(), named("/library/Voices", "Voice.audio/a-1-table.2.flac"));
    let (mut stored, _) = SubPatch::from_patch(&item, &registry(), Some("Voices/Voice.ron"));
    let module = stored.modules.iter_mut().find(|m| !m.data.is_empty()).unwrap();
    module
        .data
        .insert("table".into(), named("/songs", "Song.audio/a-voice.1-table.5.flac"));
    let mut linked = patch(LINKED);
    linked.subpatches.insert("voice".to_string(), stored);
    let library = BTreeMap::from([("Voices/Voice.ron".to_string(), item)]);
    (linked, WithAudio(library, there))
}

/// A linked copy plays the item's audio, whose file can hold something new
/// under any name. With nothing else changed, nothing is said.
#[test]
fn refresh_follows_the_audio_of_a_library_item_without_a_word() {
    let (mut linked, library) = voice_with_audio(true);
    assert!(linked.refresh_linked(&library, &registry()).is_empty());
    let mut files = Vec::new();
    linked.each_data(|_, _, entry| files.push(entry.file().unwrap()));
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].0, "Voice.audio/a-1-table.2.flac");
    assert_eq!(files[0].1.as_deref(), Some(Path::new("/library/Voices")));
    // And it is what plays.
    let (patch, library) = voice_with_audio(true);
    let mut prepared = patch
        .prepare(registry(), EngineConfig::default(), Some(&library))
        .unwrap();
    prepared
        .patch
        .each_data(|_, _, entry| assert!(entry.file().unwrap().0.starts_with("Voice.audio/")));
}

/// An item whose audio is missing leaves the stored copy, which has its own.
#[test]
fn an_item_without_its_audio_keeps_the_stored_copy() {
    let (mut linked, library) = voice_with_audio(false);
    let before = linked.clone();
    let notes = linked.refresh_linked(&library, &registry());
    assert!(matches!(&notes[..], [LoadWarning::LibraryUnreadable { reason, .. }]
            if reason == "its audio Voice.audio/a-1-table.2.flac is missing or damaged, or there is too much audio to check"));
    assert_eq!(linked, before);
}

/// A library that has room for the items whose audio is in one of these folders, and
/// notes what it was asked: the folder of the stored copy's audio, and of the item's.
struct WithRoom<'a> {
    library: &'a WithAudio,
    fits: &'static [&'static str],
    asked: std::rc::Rc<std::cell::RefCell<Vec<[String; 2]>>>,
}

impl Library for WithRoom<'_> {
    fn read(&self, path: &str) -> Result<Patch, LibraryError> {
        self.library.read(path)
    }

    fn room(&self) -> Box<HasRoom> {
        let (fits, asked) = (self.fits, std::rc::Rc::clone(&self.asked));
        Box::new(move |copy, item| {
            let folders = [copy, item].map(|patch| {
                let mut folder = String::new();
                patch.each_data(|_, _, entry| {
                    let base = entry.file().unwrap().1.unwrap();
                    folder = base.to_string_lossy().into_owned();
                });
                folder
            });
            let has_room = fits.contains(&folders[1].as_str());
            asked.borrow_mut().push(folders);
            has_room
        })
    }
}

/// An item with more audio than the patch has room for leaves the stored copy, and
/// says so. Both are given to tell.
#[test]
fn an_item_without_room_keeps_the_stored_copy() {
    for fits in [&[][..], &["/library/Voices"]] {
        let (mut linked, library) = voice_with_audio(true);
        let before = linked.clone();
        let library = WithRoom {
            library: &library,
            fits,
            asked: Default::default(),
        };
        let notes: Vec<String> = linked
            .refresh_linked(&library, &registry())
            .iter()
            .map(ToString::to_string)
            .collect();
        assert_eq!(*library.asked.borrow(), [["/songs", "/library/Voices"]]);
        if fits.is_empty() {
            assert_eq!(linked, before);
            let said =
                "\"Voice\" in the library now has too much audio for this patch, so the patch keeps its own copy.";
            assert_eq!(notes, [said]);
        } else {
            assert_ne!(linked, before);
            assert_eq!(notes, [""; 0]);
        }
    }
}

/// An item with more than its slots hold is cut when it comes in, and says so
/// then. The stored copy is the same from then on, so the next open says
/// nothing. A stored copy with too much is no reason to say it was updated.
#[test]
fn refresh_cuts_an_item_once() {
    let mut registry = Registry::new();
    kudelma_modules::register_all(&mut registry).unwrap();
    kudelma_modules::test_modules::register(&mut registry).unwrap();
    let item = |steps: &str| {
        patch(&format!(
            "Patch(version: 1, metadata: (name: \"Voice\"), modules: [(id: 1, kind: \"test.sequence@1\", \
             data: {{\"pattern\": Pattern(lanes: [Steps(on: [{steps}])])}})])"
        ))
    };
    let library = BTreeMap::from([("Voices/Voice.ron".to_string(), item("0, 17"))]);
    let linked = |steps: &str| {
        let (stored, _) = SubPatch::from_patch(&item(steps), &registry, Some("Voices/Voice.ron"));
        let mut linked = patch(LINKED);
        linked.subpatches.insert("voice".to_string(), stored);
        linked
    };
    let cut = "Test Sequence \"Steps\": 1 step was left out";
    let told = |linked: &mut Patch| -> Vec<String> {
        let notes = linked.refresh_linked(&library, &registry);
        let told =
            |note: &&LoadWarning| matches!(note, LoadWarning::Data { .. } | LoadWarning::LibraryRefreshed { .. });
        notes.iter().filter(told).map(ToString::to_string).collect()
    };
    let mut older = linked("3");
    let said = told(&mut older);
    assert_eq!(said[0], cut);
    assert!(said[1].contains("Voice"), "{said:?}");
    assert_eq!(said.len(), 2);
    assert_eq!(told(&mut older), [""; 0], "as it is stored now");
    let mut uncut = linked("0, 17");
    assert_eq!(told(&mut uncut), [cut], "cut, and not updated");
    assert_eq!(uncut.fit_data(&registry), [], "it took the item's");
}

/// An item whose data is cut down to its slot's default says so when it comes
/// in, and never again: its own file still has the data, so a save loses nothing.
#[test]
fn refresh_says_once_that_data_became_the_default() {
    let mut registry = Registry::new();
    kudelma_modules::register_all(&mut registry).unwrap();
    kudelma_modules::test_modules::register(&mut registry).unwrap();
    let item = |data: &str| {
        patch(&format!(
            "Patch(version: 1, metadata: (name: \"Voice\"), \
             modules: [(id: 1, kind: \"test.sequence@1\", data: {{{data}}})])"
        ))
    };
    for (before, after, cut) in [
        (
            "\"pattern\": Pattern(lanes: [Steps(on: [3])])",
            "\"pattern\": Pattern(lanes: [Steps(on: [17])])",
            "Test Sequence \"Steps\": 1 step was left out",
        ),
        // The stored copy has the same, as when an earlier build saved it.
        (
            "\"pattern\": Pattern(lanes: [Steps(on: [17])])",
            "\"pattern\": Pattern(lanes: [Steps(on: [17])])",
            "Test Sequence \"Steps\": 1 step was left out",
        ),
        (
            "\"shape\": Curve(points: [(0.0, 1.0, 0.0), (1.0, 1.0, 0.0)])",
            "\"shape\": Curve()",
            "Test Sequence \"Shape\": the curve had fewer than 2 points, so the default is used",
        ),
    ] {
        let library = BTreeMap::from([("Voices/Voice.ron".to_string(), item(after))]);
        let (stored, _) = SubPatch::from_patch(&item(before), &registry, Some("Voices/Voice.ron"));
        let mut linked = patch(LINKED);
        linked.subpatches.insert("voice".to_string(), stored);
        let told = |linked: &mut Patch| -> Vec<String> {
            let notes = linked.refresh_linked(&library, &registry);
            let data = notes.iter().filter(|note| matches!(note, LoadWarning::Data { .. }));
            data.map(ToString::to_string).collect()
        };
        assert_eq!(told(&mut linked), [cut]);
        assert_eq!(linked.fit_data(&registry), [], "the refresh said it");
        // A save does not write the default.
        let mut later = Patch::from_ron(&linked.to_ron().unwrap()).unwrap();
        assert!(!later.has_data(), "{later:?}");
        assert_eq!(told(&mut later), [""; 0], "a later open");
        assert_eq!(later.fit_data(&registry), [], "a later open");
    }
}

/// A patch can link one item very often, with nested definitions that all want the same
/// key. The refresh looks at each level a few times, however many there are, and gives
/// the keys that a refresh of a few gives. The test counts steps, not time, so 2,000
/// links show it as well as 20,000 would: the count is 11 and 15 steps a link at both,
/// and a refresh that went over every link for each link would take 2,000 a link.
#[test]
fn a_refresh_of_many_links_takes_few_steps() {
    const LINKS: u32 = 2_000;
    let item = r#"Patch(version: 1, modules: [PatchModule(id: 1, kind: "core.subpatch@1", subpatch: Some("core"))],
        subpatches: {"core": SubPatch(metadata: Metadata(name: "Core"),
            modules: [PatchModule(id: 1, kind: "core.osc.oscillator@1")])})"#;
    let items = library(&[("a.ron", item)]);
    let mut linked = Patch::new("");
    let definition = patch(
        r#"Patch(version: 1, modules: [PatchModule(id: 1, kind: "core.subpatch@1", subpatch: Some("d"))],
            subpatches: {"d": SubPatch(library: Some("a.ron"), metadata: Metadata(name: "A"))})"#,
    );
    let (definition, module) = (&definition.subpatches["d"], &definition.modules);
    for id in 1..=LINKS {
        let key = format!("d{id:05}");
        let subpatch = Some(key.clone());
        linked.modules.push(PatchModule {
            id,
            subpatch,
            ..module[0].clone()
        });
        linked.subpatches.insert(key, definition.clone());
    }
    for round in 0..2 {
        STEPS.with(|steps| steps.set(0));
        linked.refresh_linked(&items, &registry());
        let steps = STEPS.with(std::cell::Cell::get);
        assert!(steps <= 15 * LINKS as usize, "round {round}: {steps} steps");
        assert_eq!(linked.subpatches.len(), 2 * LINKS as usize);
        assert!(linked.subpatches.contains_key("core"));
        assert!(linked.subpatches.contains_key("core 2"));
        assert!(linked.subpatches.contains_key(&format!("core {LINKS}")));
        // Each copy is an old one for the next round.
        for definition in linked.subpatches.values_mut() {
            definition
                .modules
                .iter_mut()
                .for_each(|module| module.label = Some("Old".into()));
        }
    }
}

/// A built-in table written with other spacing or a comment is the same
/// file: the text a library file was read from is not part of its fingerprint.
#[test]
fn a_builtin_table_s_text_is_not_a_change() {
    let with = |text: &str| {
        let mut definition = SubPatch::new("Voice");
        let mut module = PatchModule::new(6, "test.data@1");
        module.data = BTreeMap::from([("audio".to_string(), PatchData::from_text(text))]);
        definition.modules = vec![module];
        fingerprint(&definition, &BTreeMap::new())
    };
    let plain = with(r#"Buffer(builtin: "harmonics")"#);
    assert_eq!(with(r#"Buffer( builtin: "harmonics" /* x */ )"#), plain);
    assert_ne!(
        with(r#"Buffer(builtin: "pulse_width")"#),
        plain,
        "another table is a change"
    );
}
