//! When an edit of the voice count reaches the engine: it stays staged while
//! a queue is full or the graph waits for a commit, and then goes in one
//! swap.

use super::*;

/// Initial structural values leave siblings fresh, preserving their first reset.
#[test]
fn fresh_structural_edits_do_not_publish_an_incomplete_graph() {
    use std::sync::atomic::Ordering;
    let mut parts = engine_with(EngineConfig {
        command_capacity: 4,
        output_safety: OutputSafety::Off,
        ..EngineConfig::default()
    });
    let c = &mut parts.controller;
    let source = c.add_module(&test_modules::VOICES).unwrap();
    let smooth = c.add_module(&test_modules::SMOOTH).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.set_params(
        source,
        &[
            (param_index!(test_modules::VOICES, "voices"), 8.0),
            (param_index!(test_modules::VOICES, "value"), 0.02),
        ],
    )
    .unwrap();
    c.set(smooth, param!(test_modules::SMOOTH, "level"), 0.25).unwrap();
    c.connect_ports(
        smooth,
        output!(test_modules::SMOOTH, "out"),
        out,
        input!(io::AUDIO_OUT, "in"),
    )
    .unwrap();
    assert!(c.has_uncommitted_changes());
    assert_eq!(c.stats().schedule_swaps.load(Ordering::Relaxed), 0);
    c.commit().unwrap();
    let mut left = [0.0; 512];
    let mut right = [0.0; 512];
    parts.engine.process(&mut left, &mut right);
    // After the fade, the very first buffer is already at the initial target.
    assert_eq!(left[511], 0.25);
    assert_eq!(parts.controller.stats().schedule_swaps.load(Ordering::Relaxed), 1);
}

/// An ordinary edit reaches copies queued before the swap had room.
#[test]
fn queued_voice_copies_start_with_the_latest_ordinary_value() {
    use kudelma_core::{KudelmaError, ProbeKind};
    let mut parts = engine_with(EngineConfig {
        command_capacity: 3,
        output_safety: OutputSafety::Off,
        ..EngineConfig::default()
    });
    // Audio Out first, so its instance has left the queue.
    let out = parts.controller.add_module(&io::AUDIO_OUT).unwrap();
    parts.controller.commit().unwrap();
    render(&mut parts);
    let c = &mut parts.controller;
    let source = c.add_module(&test_modules::VOICES).unwrap();
    let scale = c.add_module(&level::SCALE).unwrap();
    c.set(source, param!(test_modules::VOICES, "value"), 0.0).unwrap();
    c.connect_ports(
        source,
        output!(test_modules::VOICES, "out"),
        scale,
        input!(level::SCALE, "in"),
    )
    .unwrap();
    c.connect_ports(scale, output!(level::SCALE, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    assert_eq!(render(&mut parts), [0.0; 512]);

    let c = &mut parts.controller;
    let port = c.output(scale, output!(level::SCALE, "out")).unwrap();
    c.add_probe(port, ProbeKind::Scope).unwrap(); // Keep the width edit staged.
    c.set(source, param!(test_modules::VOICES, "voices"), 5.0).unwrap();
    assert!(matches!(c.commit(), Err(KudelmaError::QueueFull)));
    assert_eq!(c.slots_of(scale), 4, "three copies were already queued");
    assert!(matches!(
        c.set(scale, param!(level::SCALE, "offset"), 0.25),
        Err(KudelmaError::QueueFull)
    ));
    let node = c.graph().node(scale).unwrap();
    assert_eq!(node.params[param!(level::SCALE, "offset").index()], 0.0);
    assert_eq!(render(&mut parts), [0.0; 512]);

    let c = &mut parts.controller;
    c.set(scale, param!(level::SCALE, "offset"), 0.125).unwrap();
    assert_eq!(c.commit().unwrap().width(port).voices, 5);
    // The pending edit, one remaining insert, and the swap use all three
    // commands. Every voice, including the three queued early, adds 0.125.
    let sum = (0..5).map(|voice| voice as f32 * 0.01 + 0.125).sum::<f32>();
    assert_eq!(render(&mut parts), [sum; 512]);
}

/// Dirty live graphs keep count edits staged until their owner's explicit commit.
#[test]
fn dirty_live_graphs_do_not_publish_structural_edits_early() {
    use std::sync::atomic::Ordering;
    let mut parts = engine();
    let source = parts.controller.add_module(&test_modules::VOICES).unwrap();
    let out = parts.controller.add_module(&io::AUDIO_OUT).unwrap();
    parts
        .controller
        .connect_ports(
            source,
            output!(test_modules::VOICES, "out"),
            out,
            input!(io::AUDIO_OUT, "in"),
        )
        .unwrap();
    parts.controller.commit().unwrap();
    render(&mut parts);
    let swaps = parts.controller.stats().schedule_swaps.load(Ordering::Relaxed);
    let smooth = parts.controller.add_module(&test_modules::SMOOTH).unwrap();
    parts
        .controller
        .set(source, param!(test_modules::VOICES, "voices"), 8.0)
        .unwrap();
    parts
        .controller
        .set(smooth, param!(test_modules::SMOOTH, "level"), 0.25)
        .unwrap();
    assert_eq!(render(&mut parts), [0.01; 512]);
    assert_eq!(parts.controller.stats().schedule_swaps.load(Ordering::Relaxed), swaps);
    parts.controller.commit().unwrap();
    assert!(render(&mut parts)[511] > 0.3);
}

/// Several non-default source counts load with one swap and a bounded command queue.
#[test]
fn loading_polyphonic_sources_commits_once() {
    use std::sync::atomic::Ordering;
    let patch = kudelma_patch::Patch::from_ron(
        r#"Patch(version: 1, modules: [
        (id: 1, kind: "test.voices@1", params: {"voices": 8.0, "value": 0.02}),
        (id: 2, kind: "test.voices@1", params: {"voices": 8.0, "value": 0.03}),
        (id: 3, kind: "test.voices@1", params: {"voices": 8.0, "value": 0.04})])"#,
    )
    .unwrap();
    let mut parts = engine_with(EngineConfig {
        command_capacity: 5,
        ..EngineConfig::default()
    });
    patch.load_into(&mut parts.controller).unwrap();
    for id in 1..=3 {
        let node = parts
            .controller
            .graph()
            .node(kudelma_core::ModuleId(id))
            .expect("loaded source");
        assert_eq!(node.params[param_index!(test_modules::VOICES, "voices")], 8.0);
        assert_eq!(
            parts
                .controller
                .last_report()
                .width(
                    parts
                        .controller
                        .output(kudelma_core::ModuleId(id), output!(test_modules::VOICES, "out"))
                        .unwrap()
                )
                .voices,
            8
        );
    }
    render(&mut parts);
    assert_eq!(parts.controller.stats().schedule_swaps.load(Ordering::Relaxed), 1);
}

/// Flat insertion stages modules and links without publishing a schedule.
#[test]
fn adding_a_flat_polyphonic_patch_does_not_commit() {
    use std::sync::atomic::Ordering;
    let patch = kudelma_patch::Patch::from_ron(
        r#"Patch(version: 1, modules: [
        (id: 1, kind: "test.voices@1", params: {"voices": 8.0})])"#,
    )
    .unwrap();
    let mut parts = engine();
    let flat = patch
        .flatten(parts.controller.registry(), &mut kudelma_patch::flatten::FlatIds::new())
        .unwrap();
    flat.add_to(&mut parts.controller, &|id| kudelma_core::ModuleId(id.0 + 100))
        .unwrap();
    render(&mut parts);
    assert!(parts.controller.has_uncommitted_changes());
    assert_eq!(parts.controller.stats().schedule_swaps.load(Ordering::Relaxed), 0);
    parts.controller.commit().unwrap();
    render(&mut parts);
    assert_eq!(parts.controller.stats().schedule_swaps.load(Ordering::Relaxed), 1);
}

/// Unsynced MIDI cannot replace a batch's initial value on newly added voice copies.
#[test]
fn structural_batches_compile_the_screen_value_after_midi_feedback() {
    static MIRROR: kudelma_core::ModuleDescriptor = kudelma_core::ModuleDescriptor {
        id: "test.poly-smooth",
        inputs: &[kudelma_core::PortSpec {
            channels: kudelma_core::Channels::Downmix,
            ..test_modules::VOICES.inputs[0]
        }],
        ..test_modules::SMOOTH
    };
    let mut registry = Registry::new();
    register_all(&mut registry).unwrap();
    test_modules::register(&mut registry).unwrap();
    registry.register(&MIRROR).unwrap();
    let mut parts = create_engine(
        Arc::new(registry),
        EngineConfig {
            output_safety: OutputSafety::Off,
            ..EngineConfig::default()
        },
    );
    let c = &mut parts.controller;
    let source = c.add_module(&test_modules::VOICES).unwrap();
    let mirror = c.add_module(&MIRROR).unwrap();
    let split = c.add_module(&voice::SPLIT).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(
        source,
        output!(test_modules::VOICES, "out"),
        mirror,
        input!(MIRROR, "in"),
    )
    .unwrap();
    c.connect_ports(mirror, output!(MIRROR, "out"), split, input!(voice::SPLIT, "in"))
        .unwrap();
    c.connect_ports(split, output!(voice::SPLIT, "out1"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.map_midi_param(
        MidiControl {
            channel: 0,
            controller: 12,
        },
        mirror,
        param!(MIRROR, "level"),
    )
    .unwrap();
    c.commit().unwrap();
    render(&mut parts);
    assert!(parts.midi.send(kudelma_core::MidiEvent::control_change(0, 0, 12, 127)));
    render(&mut parts);
    parts
        .controller
        .set_params_across(&[
            (source, param_index!(test_modules::VOICES, "voices"), 2.0),
            (mirror, param_index!(MIRROR, "level"), 0.25),
        ])
        .unwrap();
    parts.controller.set(split, param!(voice::SPLIT, "first"), 2.0).unwrap();
    let (mut left, mut right) = ([0.0; 512], [0.0; 512]);
    parts.engine.process(&mut left, &mut right);
    assert_eq!(left, [0.25; 512]);
    assert_eq!(
        parts.controller.graph().node(mirror).unwrap().params[param_index!(MIRROR, "level")],
        0.25
    );
}
