use super::*;
use loom_core::{LoomError, ModuleId, OutputSafety};

/// The first buffer at the exact slot limit includes the right-hand copy.
/// A smaller slot budget reports the capacity error even with a tiny queue.
#[test]
fn detached_load_at_the_slot_limit_plays_both_stereo_sides() {
    let patch = Patch::from_ron(
        r#"Patch(version: 1,
            modules: [
                PatchModule(id: 1, kind: "loom.math.constant@1", params: {"value": 0.25}),
                PatchModule(id: 2, kind: "loom.math.constant@1", params: {"value": 0.5}),
                PatchModule(id: 3, kind: "loom.mix.join@1"),
                PatchModule(id: 4, kind: "loom.math.mul@1"),
                PatchModule(id: 5, kind: "loom.io.audio-out@1"),
            ],
            modulation: [
                PatchModulation(source: (1, "out"), target: (4, "gain"), depth: 0.8, polarity: Bipolar, enabled: false),
                PatchModulation(source: (2, "out"), target: (4, "gain"), depth: -0.3, enabled: false),
            ],
            cables: [
                PatchCable(from: (1, "out"), to: (3, "left")),
                PatchCable(from: (2, "out"), to: (3, "right")),
                PatchCable(from: (3, "out"), to: (4, "a")),
                PatchCable(from: (4, "out"), to: (5, "in")),
            ],
        )"#,
    )
    .unwrap();
    // Two constants, Join, two Multiply instances and the automatic Transport.
    let config = EngineConfig {
        command_capacity: 1,
        max_modules: 6,
        output_safety: OutputSafety::Off,
        ..EngineConfig::default()
    };
    let registry = loom_modules::registry();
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
    assert_eq!(first.polarity, Some(loom_core::Polarity::Bipolar));
    let (mut left, mut right) = ([0.0; 128], [0.0; 128]);
    let (mut want_left, mut want_right) = (left, right);
    reference.engine.process(&mut want_left, &mut want_right);
    prepared.parts.engine.process(&mut left, &mut right);
    assert_ne!(want_left, want_right);
    assert_eq!((left, right), (want_left, want_right));

    let too_small = EngineConfig {
        max_modules: 5,
        ..config
    };
    assert!(matches!(
        patch.prepare(registry, too_small, None),
        Err(PatchError::Engine(LoomError::TooManyModules(5)))
    ));
}
