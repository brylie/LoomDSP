use super::*;
use kudelma_core::{Controller, EngineConfig, MidiControl, ParamRange, create_engine, output, param};
use kudelma_modules::{filter, level, math, osc, transport, ui};

const SIMPLE: &str = r#"
// Comments are allowed.
Patch(
    version: 1,
    metadata: Metadata(name: "Simple sine"),
    modules: [
        (id: 3, kind: "core.osc.oscillator@1"),
        (id: 1, kind: "core.io.midi-note@1"),
        (id: 2, kind: "core.phase.generator@1", params: {"tune": 12.0}),
        (id: 4, kind: "core.io.audio-out@1"),
        (id: 5, kind: "core.clock.transport@1"),
    ],
    cables: [
        (from: (2, "phase"), to: (3, "phase")),
        (from: (1, "pitch"), to: (2, "pitch")),
        (from: (3, "out"), to: (4, "in")),
    ],
)
"#;

/// Loads `text` into a new engine. Returns the controller and the notes,
/// without the note that a Transport was added.
fn load_text(text: &str) -> (Controller, Vec<String>) {
    let patch = Patch::from_ron(text).unwrap();
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
    let notes = patch.load_into(&mut parts.controller).unwrap();
    let notes = notes
        .iter()
        .filter(|note| !matches!(note, LoadWarning::TransportAdded { .. }))
        .map(ToString::to_string)
        .collect();
    (parts.controller, notes)
}

/// clock.md: a patch without a Transport gets one on load, with a note.
/// One with two fails with an error that names both. The settings of
/// the one it has, and its run state, survive a save and a load; its
/// transient `reset` is never saved.
#[test]
fn every_patch_loads_with_exactly_one_transport() {
    let patch = Patch::from_ron(r#"Patch(version: 1, modules: [(id: 3, kind: "core.math.multiply@1")])"#).unwrap();
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
    let notes = patch.load_into(&mut parts.controller).unwrap();
    assert_eq!(notes, [LoadWarning::TransportAdded { module: 4 }]);
    assert_eq!(parts.controller.transport_module(), Some(ModuleId(4)));

    let two = Patch::from_ron(
        r#"Patch(version: 1, modules: [
                (id: 2, kind: "core.clock.transport@1"),
                (id: 7, kind: "core.clock.transport@1"),
            ])"#,
    )
    .unwrap();
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
    let error = two.load_into(&mut parts.controller).unwrap_err();
    assert!(matches!(error, PatchError::TwoTransports { first: 2, second: 7 }));
    let message = error.to_string();
    assert!(message.contains('2') && message.contains('7'), "{message}");

    // The version is not looked at: a Transport from another build is
    // still a second Transport.
    let versions = Patch::from_ron(
        r#"Patch(version: 1, modules: [
                (id: 2, kind: "core.clock.transport@1"),
                (id: 7, kind: "core.clock.transport@2"),
            ])"#,
    )
    .unwrap();
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
    let error = versions.load_into(&mut parts.controller).unwrap_err();
    assert!(matches!(error, PatchError::TwoTransports { first: 2, second: 7 }));

    // A Transport at a version this build does not know loads as a
    // placeholder, and a working Transport is added beside it.
    let newer = Patch::from_ron(r#"Patch(version: 1, modules: [(id: 2, kind: "core.clock.transport@2")])"#).unwrap();
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
    let notes = newer.load_into(&mut parts.controller).unwrap();
    assert!(notes.contains(&LoadWarning::TransportAdded { module: 3 }), "{notes:?}");
    assert_eq!(parts.controller.transport_module(), Some(ModuleId(3)));

    let (mut c, notes) = load_text(SIMPLE);
    assert!(notes.is_empty());
    let transport = ModuleId(5);
    c.set(transport, param!(transport::TRANSPORT, "tempo"), 96.0).unwrap();
    c.set(transport, param!(transport::TRANSPORT, "beats"), 7.0).unwrap();
    c.set(transport, param!(transport::TRANSPORT, "beat_unit"), 3.0)
        .unwrap();
    c.set(transport, param!(transport::TRANSPORT, "run"), 0.0).unwrap();
    c.set(transport, param!(transport::TRANSPORT, "reset"), 1.0).unwrap();
    let text = Patch::from_graph("saved", c.graph()).to_ron().unwrap();
    assert!(!text.contains("reset"), "{text}");
    let (reloaded, notes) = load_text(&text);
    assert!(notes.is_empty());
    let node = reloaded.graph().node(transport).unwrap();
    let value = |key: kudelma_core::ParamKey| node.params[key.index()];
    assert_eq!(
        (
            value(param!(transport::TRANSPORT, "tempo")),
            value(param!(transport::TRANSPORT, "beats")),
            value(param!(transport::TRANSPORT, "beat_unit")),
            value(param!(transport::TRANSPORT, "run")),
            value(param!(transport::TRANSPORT, "reset"))
        ),
        (96.0, 7.0, 3.0, 0.0, 0.0)
    );
}

/// Value and selected range of Scale #1's depth.
fn depth(controller: &Controller) -> (f32, Option<ParamRange>) {
    let node = controller.graph().node(ModuleId(1)).unwrap();
    (node.params[0], node.range(0))
}

/// control-ranges.md: a selected range saves next to the values and
/// loads back. The default range is not written.
#[test]
fn ranges_save_and_reload() {
    let (mut c, notes) = load_text(
        r#"Patch(version: 1, modules: [(id: 1, kind: "core.level.depth-offset@1"), (id: 2, kind: "core.level.depth-offset@1")])"#,
    );
    assert!(notes.is_empty());
    assert_eq!(depth(&c), (1.0, Some(ParamRange::new(-1.0, 1.0))), "the default range");
    c.set_range(ModuleId(1), 0, ParamRange::new(-0.1, 0.1)).unwrap();
    c.set_param(ModuleId(1), 0, 0.08).unwrap();
    let text = Patch::from_graph("ranges", c.graph()).to_ron().unwrap();
    assert!(text.contains(r#"ranges: {"depth": (-0.1, 0.1)}"#), "{text}");
    assert_eq!(
        text.matches("ranges: {").count(),
        1,
        "module 2 keeps the default range: {text}"
    );

    let (reloaded, notes) = load_text(&text);
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(depth(&reloaded), (0.08, Some(ParamRange::new(-0.1, 0.1))));
    // Two instances keep separate ranges.
    let other = reloaded.graph().node(ModuleId(2)).unwrap();
    assert_eq!(other.range(0), Some(ParamRange::new(-1.0, 1.0)));
}

/// Rule 7: a value outside the default range loads unchanged, with the
/// smallest range that holds it. A saved range that does not hold the
/// value does the same, with a note.
#[test]
fn a_range_never_changes_a_loaded_value() {
    let (c, notes) = load_text(
        r#"Patch(version: 1, modules: [(id: 1, kind: "core.level.depth-offset@1", params: {"depth": 5.0})])"#,
    );
    assert!(notes.is_empty());
    assert_eq!(depth(&c), (5.0, Some(ParamRange::new(-5.0, 5.0))));

    let (c, notes) = load_text(
        r#"Patch(version: 1, modules: [(id: 1, kind: "core.level.depth-offset@1", params: {"depth": 5.0}, ranges: {"depth": (-0.1, 0.1)})])"#,
    );
    assert_eq!(depth(&c), (5.0, Some(ParamRange::new(-5.0, 5.0))));
    assert_eq!(notes.len(), 1);
    assert!(
        notes[0].contains("-0.1 to 0.1") && notes[0].contains("-5 to 5"),
        "{notes:?}"
    );

    let (c, notes) = load_text(
        r#"Patch(version: 1, modules: [(id: 1, kind: "core.level.depth-offset@1", params: {"depth": 0.5}, ranges: {"depth": (-2.0, 2.0)})])"#,
    );
    assert_eq!(depth(&c), (0.5, Some(ParamRange::new(-1.0, 1.0))));
    assert!(notes[0].contains("does not offer"), "{notes:?}");

    // A range for a parameter the module does not have is an error, as
    // for a value.
    let patch = Patch::from_ron(
        r#"Patch(version: 1, modules: [(id: 1, kind: "core.math.multiply@1", ranges: {"nope": (0.0, 1.0)})])"#,
    )
    .unwrap();
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
    let error = patch.load_into(&mut parts.controller).unwrap_err();
    assert!(matches!(error, PatchError::UnknownParam { module: 1, .. }), "{error}");

    // A range on a parameter that offers none is ignored, with a note.
    let (_, notes) = load_text(
        r#"Patch(version: 1, modules: [(id: 1, kind: "core.math.convert@1", ranges: {"mode": (0.0, 1.0)})])"#,
    );
    assert!(notes.iter().any(|n| n.contains("offers no ranges")), "{notes:?}");
}

/// Every example patch loads with the values in its file.
/// A range widget's two parameters load with one control range, and no saved
/// value changes. Saved ranges that differ are said once for the pair
/// (control-ranges.md, Ranges on a range widget).
#[test]
fn a_range_widgets_parameters_load_with_one_control_range() {
    let ranges = |c: &Controller| {
        let node = c.graph().nodes().next().unwrap().1;
        let low = param!(level::CLAMP, "low").index();
        let high = param!(level::CLAMP, "high").index();
        (node.range(low), node.range(high), node.params[low], node.params[high])
    };
    let one = Some(ParamRange::new(-1.0, 1.0));
    let (c, notes) = load_text(r#"Patch(version: 1, modules: [(id: 1, kind: "core.level.clamp@1")])"#);
    assert_eq!(ranges(&c), (one, one, -1.0, 1.0), "the default");
    assert!(notes.is_empty(), "{notes:?}");

    let (c, notes) =
        load_text(r#"Patch(version: 1, modules: [(id: 1, kind: "core.level.clamp@1", params: {"high": 3.0})])"#);
    let five = Some(ParamRange::new(-5.0, 5.0));
    assert_eq!(ranges(&c), (five, five, -1.0, 3.0), "the smallest that holds both");
    assert!(notes.is_empty(), "{notes:?}");

    let (c, notes) = load_text(
        r#"Patch(version: 1, modules: [(id: 1, kind: "core.level.clamp@1", ranges: {"low": (-1.0, 1.0), "high": (-5.0, 5.0)})])"#,
    );
    assert_eq!(ranges(&c), (one, one, -1.0, 1.0), "saved ranges that differ");
    assert_eq!(notes.len(), 1, "one note for the pair: {notes:?}");
    assert!(notes[0].contains("share a range"), "{notes:?}");
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "edge: checks each value an example patch file names (ADR-0080)"
)]
fn example_patches_keep_their_values() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for entry in ["patch-library/patches", "examples/held"]
        .iter()
        .flat_map(|f| std::fs::read_dir(dir.join(f)).unwrap())
    {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "ron") {
            continue;
        }
        let patch = Patch::from_ron(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
        let notes = patch.load_into(&mut parts.controller).unwrap();
        assert!(notes.is_empty(), "{}: {notes:?}", path.display());
        // An instance is no module of the graph; its values go inside.
        for module in patch.modules.iter().filter(|m| !m.is_instance()) {
            let node = parts.controller.graph().node(ModuleId(module.id)).unwrap();
            for (name, value) in &module.params {
                let index = node.descriptor.param_index(name).unwrap();
                let spec = &node.descriptor.params[index];
                let expected = spec.clamp(spec.read_saved(value).unwrap());
                assert_eq!(node.params[index], expected, "{}: {} {name}", path.display(), module.id);
            }
        }
    }
}

/// The patches of the library, and those kept outside it in `examples/held`.
fn library_patches() -> Vec<std::path::PathBuf> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut paths: Vec<_> = ["patch-library/patches", "examples/held"]
        .iter()
        .flat_map(|f| std::fs::read_dir(dir.join(f)).unwrap())
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "ron"))
        .collect();
    paths.sort();
    paths
}

/// Every library patch fills in the metadata the patch library spec asks
/// for: a name, a description, tidy tags, `CC0-1.0`, and `Kudelma
/// contributors` as its only author (docs/design/patch-library.md, In the
/// repository, rules 1 and 2).
#[test]
fn library_patches_carry_the_library_metadata() {
    let paths = library_patches();
    assert!(!paths.is_empty(), "patch-library/patches holds patches");
    for path in paths {
        let patch = Patch::from_ron(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let meta = &patch.metadata;
        let file = path.display();
        assert!(!meta.name.trim().is_empty(), "{file}: a name");
        assert!(!meta.description.trim().is_empty(), "{file}: a description");
        assert!(!meta.tags.is_empty(), "{file}: at least one tag");
        for tag in &meta.tags {
            assert_eq!(
                metadata::tidy_tag(tag).as_deref(),
                Some(tag.as_str()),
                "{file}: tag {tag:?} is tidy"
            );
        }
        assert_eq!(meta.license.as_deref(), Some("CC0-1.0"), "{file}: the library licence");
        assert_eq!(meta.authors, ["Kudelma contributors"], "{file}: the library's authors");
        assert!(
            meta.self_playing || !meta.featured,
            "{file}: a featured patch plays itself"
        );
    }
}

/// `examples/patches` stays gone: the patches moved to `patch-library/patches`
/// (ADR-0084). A branch made before the move that adds a patch there fails
/// here once it merges `main`, instead of leaving the file where nothing
/// loads it.
#[test]
fn the_old_examples_patch_folder_is_gone() {
    let old = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/patches");
    assert!(
        !old.exists(),
        "move the files in examples/patches to patch-library/patches"
    );
}

/// A held momentary Button saves no `hold`, and a saved `hold` loads as
/// released and is listed for `kudelma check` (transient-params.md).
#[test]
fn a_transient_hold_is_never_saved_or_loaded() {
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
    let c = &mut parts.controller;
    let id = c.add_module(&ui::BUTTON).unwrap();
    c.set(id, param!(ui::BUTTON, "mode"), 1.0).unwrap();
    c.set(id, param!(ui::BUTTON, "hold"), 1.0).unwrap();
    c.commit().unwrap();
    let saved = Patch::from_graph("held", c.graph());
    let text = saved.to_ron().unwrap();
    assert!(!text.contains("hold"), "{text}");
    assert!(text.contains("mode"), "{text}");

    let file =
        r#"Patch(version: 1, modules: [(id: 1, kind: "core.control.button@1", params: {"hold": 1.0, "on": "On"})])"#;
    let patch = Patch::from_ron(file).unwrap();
    let registry = kudelma_modules::registry();
    assert_eq!(patch.transient_values(&registry), vec![(1, "hold".to_string())]);
    let mut parts = create_engine(registry, EngineConfig::default());
    patch.load_into(&mut parts.controller).unwrap();
    let node = parts.controller.graph().node(ModuleId(1)).unwrap();
    let hold = param!(ui::BUTTON, "hold").index();
    let on = param!(ui::BUTTON, "on").index();
    assert_eq!(node.params[hold], 0.0);
    assert_eq!(node.params[on], 1.0);
}

/// Tile size is optional in old patches and survives RON serialization.
#[test]
fn tile_size_round_trips_and_old_patches_load() {
    let mut patch = Patch::from_ron(SIMPLE).unwrap();
    assert!(patch.modules.iter().all(|m| m.size.is_none()));
    patch.modules[0].size = Some((24, 16));
    let text = patch.to_ron().unwrap();
    assert!(text.contains("size: (24, 16)"));
    let parsed = Patch::from_ron(&text).unwrap();
    assert_eq!(parsed.modules.iter().find(|m| m.id == 3).unwrap().size, Some((24, 16)));
}

/// Unknown module data, ports, assignments, and MIDI mappings survive a graph round trip.
#[test]
fn unknown_module_preserves_named_links_and_settings() {
    let text = r#"Patch(
            version: 1, metadata: Metadata(name: "Missing"),
            modules: [
                (id: 1, kind: "future.effect@3", label: Some("Future"), params: {"amount": 0.3}, ranges: {"amount": (0.0, 2.0)}),
                (id: 2, kind: "core.phase.generator@1"),
                (id: 3, kind: "core.clock.transport@1"),
            ],
            cables: [(from: (2, "phase"), to: (1, "input"))],
            modulation: [
                (source: (1, "output"), target: (2, "tune"), depth: 0.5),
                (source: (2, "phase"), target: (1, "other"), depth: 0.25),
            ],
            midi: [(target: (1, "amount"), channel: 0, controller: 74)],
        )"#;
    let patch = Patch::from_ron(text).unwrap();
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
    let notes = patch.load_into(&mut parts.controller).unwrap();
    assert!(notes.iter().any(
        |note| matches!(note, LoadWarning::UnknownModules { kinds } if kinds.iter().any(|k| k.contains("future.effect@3")))
    ));
    let node = parts.controller.graph().node(ModuleId(1)).unwrap();
    let unknown = node.unknown.as_ref().unwrap();
    assert_eq!(unknown.inputs, ["input"]);
    assert_eq!(unknown.outputs, ["output"]);
    let saved = Patch::from_graph("Missing", parts.controller.graph());
    let mut expected = patch;
    expected.canonicalise();
    assert_eq!(saved, expected);
}

/// Unknown versions become placeholders, but malformed kinds still fail.
#[test]
fn unknown_version_and_malformed_kind() {
    // Kept as text (ADR-0080): a version no module has, on purpose.
    // ast-grep-ignore: module-id-literal
    let patch = Patch::from_ron(&SIMPLE.replace(&osc::OSCILLATOR.kind(), "core.osc.oscillator@2")).unwrap();
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
    patch.load_into(&mut parts.controller).unwrap();
    assert_eq!(
        parts
            .controller
            .graph()
            .node(ModuleId(3))
            .unwrap()
            .unknown
            .as_ref()
            .unwrap()
            .kind,
        // Kept as text (ADR-0080): a version no module has, on purpose.
        // ast-grep-ignore: module-id-literal
        "core.osc.oscillator@2"
    );
    for kind in [osc::OSCILLATOR.id, "@2", "unknown@bad"] {
        let patch = Patch::from_ron(&SIMPLE.replace(&osc::OSCILLATOR.kind(), kind)).unwrap();
        let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
        assert!(patch.load_into(&mut parts.controller).is_err(), "{kind}");
    }
}

#[test]
fn loads_and_round_trips() {
    let patch = Patch::from_ron(SIMPLE).unwrap();
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
    patch.load_into(&mut parts.controller).unwrap();

    let saved = Patch::from_graph("Simple sine", parts.controller.graph());
    let mut expected = patch.clone();
    expected.canonicalise();
    assert_eq!(saved, expected);

    // Canonical text is stable across a parse/print cycle.
    let text = saved.to_ron().unwrap();
    assert_eq!(Patch::from_ron(&text).unwrap().to_ron().unwrap(), text);
}

#[test]
fn rejects_newer_versions() {
    let text = SIMPLE.replace("version: 1", "version: 99");
    assert!(matches!(
        Patch::from_ron(&text),
        Err(PatchError::TooNew { found: 99, .. })
    ));
}

const MODULATED: &str = r#"
Patch(
    version: 1,
    metadata: Metadata(name: "Modulated"),
    modules: [
        (id: 1, kind: "core.math.constant@1", params: {"value": 1.0}),
        (id: 2, kind: "core.mod.envelope@1"),
        (id: 3, kind: "core.filter.multimode@2"),
        (id: 4, kind: "core.clock.transport@1"),
    ],
    modulation: [
        (source: (2, "out"), target: (3, "resonance"), depth: 0.4, polarity: Unipolar, enabled: false),
        (source: (1, "out"), target: (3, "cutoff"), depth: 0.25),
    ],
)
"#;

#[test]
fn modulation_round_trips_and_old_patches_load() {
    let old = Patch::from_ron(SIMPLE).unwrap();
    assert!(old.modulation.is_empty());
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
    old.load_into(&mut parts.controller).unwrap();
    let saved = Patch::from_graph("Simple sine", parts.controller.graph());
    assert!(saved.modulation.is_empty());
    assert!(!saved.to_ron().unwrap().contains("modulation"));

    let patch = Patch::from_ron(MODULATED).unwrap();
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
    patch.load_into(&mut parts.controller).unwrap();
    let saved = Patch::from_graph("Modulated", parts.controller.graph());
    let mut expected = patch.clone();
    expected.canonicalise();
    assert_eq!(saved, expected);
    // File order is kept, not sorted by target.
    assert_eq!(saved.modulation[0].target.1, "resonance");
    assert_eq!(saved.modulation[0].polarity, Some(PatchPolarity::Unipolar));
    assert!(!saved.modulation[0].enabled);
    assert_eq!(saved.modulation[1].target.1, "cutoff");
    assert!(saved.modulation[1].polarity.is_none());
    assert!(saved.modulation[1].enabled);

    let text = saved.to_ron().unwrap();
    assert!(text.contains("modulation:"));
    assert!(text.contains("enabled: false"));
    assert!(!text.contains("enabled: true"));
    assert_eq!(Patch::from_ron(&text).unwrap().to_ron().unwrap(), text);
}

/// The engine adds assignments on one parameter in id order. Float sums
/// depend on order, so a reloaded patch must keep it (review on #133).
#[test]
fn assignment_order_survives_save_and_load() {
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
    let controller = &mut parts.controller;
    let low = controller.add_module(&math::CONSTANT).unwrap();
    let high = controller.add_module(&math::CONSTANT).unwrap();
    let filter = controller.add_module(&filter::SVF).unwrap();
    // Made from the higher module id first, so sorting by source would
    // swap them.
    controller
        .assign(
            high,
            output!(math::CONSTANT, "out"),
            filter,
            param!(filter::SVF, "cutoff"),
            0.5,
        )
        .unwrap();
    controller
        .assign(
            low,
            output!(math::CONSTANT, "out"),
            filter,
            param!(filter::SVF, "cutoff"),
            -0.25,
        )
        .unwrap();
    let order =
        |graph: &Graph| -> Vec<(OutputRef, f32)> { graph.assignments().map(|(_, a)| (a.source, a.depth)).collect() };
    let before = order(controller.graph());

    let text = Patch::from_graph("Order", controller.graph()).to_ron().unwrap();
    let mut reloaded = create_engine(kudelma_modules::registry(), EngineConfig::default());
    Patch::from_ron(&text)
        .unwrap()
        .load_into(&mut reloaded.controller)
        .unwrap();
    assert_eq!(order(reloaded.controller.graph()), before);
}

const MAPPED: &str = r#"
Patch(
    version: 1,
    metadata: Metadata(name: "Mapped"),
    modules: [
        (id: 1, kind: "core.filter.multimode@2"),
        (id: 2, kind: "core.clock.transport@1"),
    ],
    midi: [
        (target: (1, "resonance"), channel: 0, controller: 71),
        (target: (1, "cutoff"), channel: 2, controller: 74),
    ],
)
"#;

#[test]
fn midi_mappings_round_trip_and_old_patches_load() {
    let old = Patch::from_ron(SIMPLE).unwrap();
    assert!(old.midi.is_empty());
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
    old.load_into(&mut parts.controller).unwrap();
    assert_eq!(parts.controller.graph().midi_mappings().count(), 0);
    let text = Patch::from_graph("Simple sine", parts.controller.graph())
        .to_ron()
        .unwrap();
    assert!(!text.contains("midi:"));

    let patch = Patch::from_ron(MAPPED).unwrap();
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
    patch.load_into(&mut parts.controller).unwrap();
    let saved = Patch::from_graph("Mapped", parts.controller.graph());
    let mut expected = patch.clone();
    expected.canonicalise();
    assert_eq!(saved, expected);
    // Sorted by target.
    assert_eq!(saved.midi[0].target.1, "cutoff");
    assert_eq!((saved.midi[0].channel, saved.midi[0].controller), (2, 74));
    let text = saved.to_ron().unwrap();
    assert_eq!(Patch::from_ron(&text).unwrap().to_ron().unwrap(), text);
}

#[test]
fn rejects_bad_midi_mappings() {
    let load = |text: &str| {
        let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
        Patch::from_ron(text).unwrap().load_into(&mut parts.controller)
    };
    let same_param = MAPPED.replace("\"resonance\"", "\"cutoff\"");
    assert!(matches!(
        load(&same_param),
        Err(PatchError::DuplicateMidiMapping { .. })
    ));
    let same_control = MAPPED.replace("channel: 2, controller: 74", "channel: 0, controller: 71");
    assert!(matches!(
        load(&same_control),
        Err(PatchError::DuplicateMidiMapping { .. })
    ));
    let unknown = MAPPED.replace("\"cutoff\"", "\"cut\"");
    assert!(matches!(
        load(&unknown),
        Err(PatchError::UnknownParam { module: 1, .. })
    ));
    let bad_channel = MAPPED.replace("channel: 2", "channel: 16");
    assert!(matches!(
        load(&bad_channel),
        Err(PatchError::Engine(KudelmaError::InvalidMidiControl(_)))
    ));
}

#[test]
fn rejects_unknown_params() {
    let text = SIMPLE.replace("\"tune\"", "\"tuning\"");
    let patch = Patch::from_ron(&text).unwrap();
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
    assert!(matches!(
        patch.load_into(&mut parts.controller),
        Err(PatchError::UnknownParam { module: 2, .. })
    ));
}

/// An engine with the built-in modules.
fn engine() -> kudelma_core::EngineParts {
    create_engine(kudelma_modules::registry(), EngineConfig::default())
}

/// A patch with a mapping in each mode, as `midi-learn.md` writes them.
const MAPPING_MODES: &str = r#"Patch(
    version: 1,
    modules: [(id: 1, kind: "core.filter.multimode@2")],
    midi: [
        (target: (1, "cutoff"), channel: 0, controller: 74, mode: Pickup, range: (0.2, 0.8), invert: true),
        (target: (1, "resonance"), channel: 0, controller: 20, mode: Relative(Offset64)),
    ],
)"#;

/// Modes, ranges, and invert save and load, and a mapping with none writes
/// no new fields (midi-learn.md, Acceptance criteria: mapping modes).
#[test]
fn mapping_modes_round_trip() {
    let patch = Patch::from_ron(MAPPING_MODES).unwrap();
    let mut parts = engine();
    patch.load_into(&mut parts.controller).unwrap();
    let graph = parts.controller.graph();
    let cutoff = graph
        .midi_mapping_on(MidiControl {
            channel: 0,
            controller: 74,
        })
        .unwrap()
        .1;
    assert_eq!(cutoff.options.mode, MidiMode::Pickup);
    assert_eq!(
        (cutoff.options.low, cutoff.options.high, cutoff.options.invert),
        (0.2, 0.8, true)
    );
    let resonance = graph
        .midi_mapping_on(MidiControl {
            channel: 0,
            controller: 20,
        })
        .unwrap()
        .1;
    assert_eq!(resonance.options.mode, MidiMode::Relative(MidiEncoding::Offset64));
    let text = Patch::from_graph("t", graph).to_ron().unwrap();
    assert!(text.contains("mode: Pickup"), "{text}");
    assert!(text.contains("range: (0.2, 0.8)"), "{text}");
    assert!(text.contains("invert: true"), "{text}");
    assert!(text.contains("mode: Relative(Offset64)"), "{text}");

    let plain = Patch::from_ron(
        r#"Patch(version: 1, modules: [(id: 1, kind: "core.filter.multimode@2")],
           midi: [(target: (1, "cutoff"), channel: 0, controller: 74)])"#,
    )
    .unwrap();
    let mut parts = engine();
    plain.load_into(&mut parts.controller).unwrap();
    let text = Patch::from_graph("t", parts.controller.graph()).to_ron().unwrap();
    assert!(!text.contains("mode:"), "{text}");
    assert!(!text.contains("range:"), "{text}");
    assert!(!text.contains("invert:"), "{text}");
}

/// A bad range, or a range or invert on Relative, is a load error that names
/// the mapping (midi-learn.md, Mapping modes).
#[test]
fn bad_mapping_options_do_not_load() {
    for fields in [
        "range: (0.8, 0.2)",
        "range: (0.5, 0.5)",
        "range: (-0.5, 0.5)",
        "mode: Relative(SignBit), range: (0.2, 0.8)",
        "mode: Relative(SignBit), invert: true",
    ] {
        let text = format!(
            r#"Patch(version: 1, modules: [(id: 1, kind: "core.filter.multimode@2")],
               midi: [(target: (1, "cutoff"), channel: 0, controller: 74, {fields})])"#
        );
        let patch = Patch::from_ron(&text).unwrap();
        let mut parts = engine();
        let error = patch.load_into(&mut parts.controller).unwrap_err();
        assert!(
            matches!(error, PatchError::InvalidMidiMapping { .. }),
            "{fields}: {error}"
        );
        assert!(error.to_string().contains("cutoff"), "{error}");
    }
}

/// A label on a known module or a placeholder loads onto the node and saves
/// back exactly as written, spaces included (clipboard.md, rule 9).
#[test]
fn labels_survive_load_and_save_exactly() {
    let text = r#"Patch(version: 1, modules: [
        (id: 1, kind: "core.math.multiply@1", label: Some("Bass filter")),
        (id: 2, kind: "core.osc.oscillator@1", label: Some(" ")),
        (id: 3, kind: "future.effect@9", label: Some("Shimmer")),
        (id: 4, kind: "core.osc.oscillator@1"),
        (id: 5, kind: "core.clock.transport@1"),
    ])"#;
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
    Patch::from_ron(text).unwrap().load_into(&mut parts.controller).unwrap();
    let label = |id| parts.controller.graph().node(ModuleId(id)).unwrap().label.clone();
    assert_eq!(label(1).as_deref(), Some("Bass filter"));
    assert_eq!(
        label(3).as_deref(),
        Some("Shimmer"),
        "a placeholder's label is on its node"
    );
    let saved = Patch::from_graph("", parts.controller.graph());
    let labels: Vec<(u32, Option<&str>)> = saved.modules.iter().map(|m| (m.id, m.label.as_deref())).collect();
    assert_eq!(
        labels,
        [
            (1, Some("Bass filter")),
            (2, Some(" ")),
            (3, Some("Shimmer")),
            (4, None),
            (5, None)
        ]
    );
}

/// An empty label is no label: it loads as none and saves with no label
/// (clipboard.md, rule 9). A label of spaces is kept.
#[test]
fn an_empty_label_loads_as_no_label() {
    let text = r#"Patch(version: 1, modules: [
        (id: 1, kind: "core.osc.oscillator@1", label: Some("")),
        (id: 2, kind: "future.effect@9", label: Some("")),
        (id: 3, kind: "core.clock.transport@1"),
    ])"#;
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
    Patch::from_ron(text).unwrap().load_into(&mut parts.controller).unwrap();
    for id in [1, 2] {
        assert_eq!(parts.controller.graph().node(ModuleId(id)).unwrap().label, None);
    }
    let saved = Patch::from_graph("", parts.controller.graph()).to_ron().unwrap();
    assert!(!saved.contains("label"), "{saved}");
}

/// An old key fails to load, with an error that names it, and a version
/// that changed its saved values opens as an unknown module instead of
/// loading an old number with a new meaning. A set by name on the control
/// channel refuses the old key too (ADR-0076; port-and-parameter-text.md,
/// Levels and saved values).
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "edge: sets an old parameter name on purpose (ADR-0080)"
)]
fn an_old_key_or_an_old_version_does_not_load_as_the_new_one() {
    // rename-keys: old on purpose. The patches below keep the old keys.
    let load = |text: &str| {
        let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
        let result = Patch::from_ron(text).unwrap().load_into(&mut parts.controller);
        (parts, result)
    };
    let (_, result) =
        load(r#"Patch(version: 1, modules: [(id: 1, kind: "core.clock.transport@1", params: {"numerator": 3.0})])"#);
    let error = result.unwrap_err();
    assert!(
        matches!(&error, PatchError::UnknownParam { module: 1, param } if param == "numerator"),
        "{error}"
    );

    let (_, result) = load(
        r#"Patch(version: 1, modules: [(id: 1, kind: "core.clock.transport@1"), (id: 2, kind: "core.phase.ratio@1")],
            cables: [(from: (1, "bar-phase"), to: (2, "phase"))])"#,
    );
    let error = result.unwrap_err();
    assert!(error.to_string().contains("bar-phase"), "{error}");

    let (parts, result) =
        load(r#"Patch(version: 1, modules: [(id: 1, kind: "core.fx.delay@1", params: {"mix": 0.3})])"#);
    let notes = result.unwrap();
    assert!(
        notes.iter().any(
            // Kept as text (ADR-0080): an old version, on purpose.
            // ast-grep-ignore: module-id-literal
            |note| matches!(note, LoadWarning::UnknownModules { kinds } if kinds.iter().any(|k| k.contains("core.fx.delay@1")))
        ),
        "{notes:?}"
    );
    assert!(parts.controller.graph().node(ModuleId(1)).unwrap().unknown.is_some());

    let (mut parts, result) = load(r#"Patch(version: 1, modules: [(id: 1, kind: "core.clock.transport@1")])"#);
    result.unwrap();
    let error = parts
        .controller
        .set_param_named(ModuleId(1), "numerator", 3.0)
        .unwrap_err();
    assert!(error.to_string().contains("numerator"), "{error}");
}

/// Version 1 of the Additive opens as an unknown module and the rest of the
/// patch loads (sound-sources.md, Additive oscillator).
#[test]
fn the_first_additive_opens_as_unknown() {
    // Kept as text (ADR-0080): a version no module has any more.
    // ast-grep-ignore: module-id-literal
    let old = "core.osc.additive@1";
    let patch = Patch::from_ron(&SIMPLE.replace(&osc::OSCILLATOR.kind(), old)).unwrap();
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
    patch.load_into(&mut parts.controller).unwrap();
    let graph = parts.controller.graph();
    let unknown = graph.nodes().filter_map(|(_, node)| node.unknown.as_ref());
    assert_eq!(unknown.map(|u| u.kind.as_str()).collect::<Vec<_>>(), [old]);
}

/// A drawing nobody touched is not in the file, so its patch stays small.
#[test]
fn an_untouched_drawing_is_not_saved() {
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
    parts.controller.add_module(&osc::ADDITIVE).unwrap();
    let text = Patch::from_graph("New", parts.controller.graph()).to_ron().unwrap();
    assert!(
        text.contains(&osc::ADDITIVE.kind()) && !text.contains("levels"),
        "{text}"
    );
}
