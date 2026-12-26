use super::*;
use kudelma_core::{KudelmaError, ModuleId, OutputSafety};

/// The first buffer at the exact slot limit includes the right-hand copy.
/// A smaller slot budget reports the capacity error even with a tiny queue.
#[test]
fn detached_load_at_the_slot_limit_plays_both_stereo_sides() {
    let patch = Patch::from_ron(
        r#"Patch(version: 1,
            modules: [
                PatchModule(id: 1, kind: "core.math.constant@1", params: {"value": 0.25}),
                PatchModule(id: 2, kind: "core.math.constant@1", params: {"value": 0.5}),
                PatchModule(id: 3, kind: "core.mix.stereo-join@1"),
                PatchModule(id: 4, kind: "core.level.amplifier@1"),
                PatchModule(id: 5, kind: "core.io.audio-out@1"),
            ],
            modulation: [
                PatchModulation(source: (1, "out"), target: (4, "gain"), depth: 0.8, polarity: Bipolar, enabled: false),
                PatchModulation(source: (2, "out"), target: (4, "gain"), depth: -0.3, enabled: false),
            ],
            cables: [
                PatchCable(from: (1, "out"), to: (3, "left")),
                PatchCable(from: (2, "out"), to: (3, "right")),
                PatchCable(from: (3, "out"), to: (4, "in")),
                PatchCable(from: (4, "out"), to: (5, "in")),
            ],
        )"#,
    )
    .unwrap();
    // Two constants, Join, two Amplifier instances, Audio Out, and the
    // automatic Transport.
    let config = EngineConfig {
        command_capacity: 1,
        max_modules: 7,
        output_safety: OutputSafety::Off,
        ..EngineConfig::default()
    };
    let registry = kudelma_modules::registry();
    let mut reference = create_engine(
        registry.clone(),
        EngineConfig {
            command_capacity: 32,
            ..config
        },
    );
    let mut unmodulated = patch.clone();
    unmodulated.modulation.clear();
    unmodulated.load_into(&mut reference.controller).unwrap();
    let mut prepared = patch.clone().prepare(registry.clone(), config, None).unwrap();
    assert_eq!(prepared.parts.controller.slots_of(ModuleId(4)), 2);
    assert_eq!(prepared.parts.controller.free_module_slots(), 0);
    assert_eq!(prepared.parts.engine.rendered_frames(), 0);
    assert_eq!(
        prepared
            .parts
            .controller
            .graph()
            .assignments()
            .filter(|(_, a)| !a.enabled)
            .count(),
        2
    );
    let first = prepared.parts.controller.graph().assignments().next().unwrap().1;
    assert_eq!(first.polarity, Some(kudelma_core::Polarity::Bipolar));
    let (mut left, mut right) = ([0.0; 128], [0.0; 128]);
    let (mut want_left, mut want_right) = (left, right);
    reference.engine.process(&mut want_left, &mut want_right);
    prepared.parts.engine.process(&mut left, &mut right);
    assert_ne!(want_left, want_right);
    assert_eq!((left, right), (want_left, want_right));

    let too_small = EngineConfig {
        max_modules: 6,
        ..config
    };
    assert!(matches!(
        patch.prepare(registry, too_small, None),
        Err(PatchError::Engine(KudelmaError::TooManyModules(6)))
    ));
}

/// A patch with more modules than the engine holds is refused before any is
/// built, also when a sub-patch has them. Slots, ports,
/// and modules of a sub-patch that nothing uses do not count.
#[test]
fn too_many_modules_are_refused_first() {
    let modules = |count: u32| -> String {
        let one = |id| format!(r#"PatchModule(id: {id}, kind: "core.math.constant@1"),"#);
        (1..=count).map(one).collect()
    };
    let prepare = |text: &str, most| {
        let registry = kudelma_modules::registry();
        Patch::from_ron(text).unwrap().check_modules(&registry, most)
    };
    let flat = format!("Patch(version: 1, modules: [{}])", modules(5));
    assert!(prepare(&flat, 5).is_ok());
    assert!(matches!(
        prepare(&flat, 4),
        Err(PatchError::Engine(KudelmaError::TooManyModules(4)))
    ));
    let nested = format!(
        r#"Patch(version: 1, modules: [
                PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("a")),
                PatchModule(id: 2, kind: "core.struct.slot@1"),
                PatchModule(id: 3, kind: "core.io.audio-out@1"),
            ],
            subpatches: {{
                "a": SubPatch(modules: [{}
                    PatchModule(id: 8, kind: "core.struct.input@1"),
                    PatchModule(id: 9, kind: "core.struct.output@1"),
                ]),
                "unused": SubPatch(modules: [{}]),
            }},
        )"#,
        modules(5),
        modules(7)
    );
    assert!(prepare(&nested, 6).is_ok());
    assert!(matches!(
        prepare(&nested, 5),
        Err(PatchError::Engine(KudelmaError::TooManyModules(5)))
    ));
}

/// A patch that fills the engine to its last module opens: a placeholder
/// takes a place there, and so does the Audio Out, for its Level. One more module is refused.
#[test]
fn a_patch_with_every_module_the_engine_holds_opens() {
    let patch = Patch::from_ron(
        r#"Patch(version: 1, modules: [
            PatchModule(id: 1, kind: "future.one@1"),
            PatchModule(id: 2, kind: "future.two@1"),
            PatchModule(id: 3, kind: "core.math.constant@1"),
            PatchModule(id: 4, kind: "core.clock.transport@1"),
            PatchModule(id: 5, kind: "core.io.audio-out@1"),
        ])"#,
    )
    .unwrap();
    let prepare = |most| {
        let config = EngineConfig {
            max_modules: most,
            ..EngineConfig::default()
        };
        patch.clone().prepare(kudelma_modules::registry(), config, None)
    };
    assert_eq!(prepare(5).unwrap().parts.controller.free_module_slots(), 0);
    assert!(matches!(
        prepare(4),
        Err(PatchError::Engine(KudelmaError::TooManyModules(4)))
    ));
}
