//! Edits to a running patch that never allocate on the audio thread.

use super::*;
use kudelma_core::{input, output, param};
use kudelma_modules::{filter, io, lfo, math, osc, phase, structure};

/// Receiving a stream restart command never allocates on the audio thread.
#[test]
fn restarting_the_output_fade_never_allocates() {
    let mut parts = kudelma_core::create_engine(kudelma_modules::registry(), kudelma_core::EngineConfig::default());
    let mut restart = parts.engine.restart_fade_sender();
    let mut left = [0.0; 128];
    let mut right = [0.0; 128];
    restart.request();
    on_audio_thread(|| parts.engine.process(&mut left, &mut right));
}

/// A slot swap and its finish are ordinary graph edits on the control
/// side: the audio thread runs both parts and the swap fade with no
/// allocation, and the finish only swaps a schedule (sub-patches.md,
/// Acceptance criteria, Engine).
#[test]
fn a_slot_swap_never_allocates() {
    use kudelma_patch::{FlatIds, Hierarchy, Layout, Patch};
    let text = r#"Patch(
        version: 1,
        modules: [
            PatchModule(id: 1, kind: "core.osc.noise@1"),
            PatchModule(id: 2, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128, "cutoff": 300.0}),
            PatchModule(id: 3, kind: "core.io.audio-out@1"),
            PatchModule(id: 4, kind: "core.clock.transport@1"),
            PatchModule(id: 9, kind: "core.struct.slot@1", slot: Some(Slot(role: "core.role.filter@1", part: Some(2)))),
        ],
        cables: [
            PatchCable(from: (1, "out"), to: (9, "in")),
            PatchCable(from: (9, "out"), to: (3, "in")),
        ],
    )"#;
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::with_sample_rate(SAMPLE_RATE));
    let patch = Patch::from_ron(text).unwrap();
    let mut ids = FlatIds::new();
    patch.load_with_ids(&mut parts.controller, &mut ids).unwrap();
    let mut hierarchy =
        Hierarchy::from_patch(&patch, parts.controller.graph(), ids, parts.controller.registry()).unwrap();
    let mut left = [0.0; 512];
    let mut right = [0.0; 512];
    on_audio_thread(|| parts.engine.process(&mut left, &mut right));
    let layout = |_: u32| Layout::default();
    hierarchy
        .swap_to_module(
            &mut parts.controller,
            &layout,
            kudelma_core::ModuleId(9),
            &filter::LADDER.kind(),
        )
        .unwrap();
    hierarchy.sync(&mut parts.controller).unwrap();
    parts.controller.commit().unwrap();
    for _ in 0..4 {
        on_audio_thread(|| parts.engine.process(&mut left, &mut right));
    }
    hierarchy.finish_all_fades(&mut parts.controller);
    hierarchy.sync(&mut parts.controller).unwrap();
    parts.controller.commit().unwrap();
    for _ in 0..4 {
        on_audio_thread(|| parts.engine.process(&mut left, &mut right));
    }
    parts.controller.collect_garbage();
}

/// Remove part fades a filter out to the empty slot's thru: the audio
/// thread runs the part, the dry signal, and the Linear fade with no
/// allocation, and the finish only swaps a schedule (sub-patches.md, Empty
/// slots).
#[test]
fn remove_part_never_allocates() {
    use kudelma_patch::{FlatIds, Hierarchy, Layout, Patch};
    let text = r#"Patch(
        version: 1,
        modules: [
            PatchModule(id: 1, kind: "core.osc.noise@1"),
            PatchModule(id: 2, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128, "cutoff": 300.0}),
            PatchModule(id: 3, kind: "core.io.audio-out@1"),
            PatchModule(id: 4, kind: "core.clock.transport@1"),
            PatchModule(id: 9, kind: "core.struct.slot@1", slot: Some(Slot(role: "core.role.filter@1", part: Some(2)))),
        ],
        cables: [
            PatchCable(from: (1, "out"), to: (9, "in")),
            PatchCable(from: (9, "out"), to: (3, "in")),
        ],
    )"#;
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::with_sample_rate(SAMPLE_RATE));
    let patch = Patch::from_ron(text).unwrap();
    let mut ids = FlatIds::new();
    patch.load_with_ids(&mut parts.controller, &mut ids).unwrap();
    let mut hierarchy =
        Hierarchy::from_patch(&patch, parts.controller.graph(), ids, parts.controller.registry()).unwrap();
    let mut left = [0.0; 512];
    let mut right = [0.0; 512];
    on_audio_thread(|| parts.engine.process(&mut left, &mut right));
    let layout = |_: u32| Layout::default();
    hierarchy
        .swap_to_empty(&mut parts.controller, &layout, kudelma_core::ModuleId(9))
        .unwrap();
    hierarchy.sync(&mut parts.controller).unwrap();
    parts.controller.commit().unwrap();
    for _ in 0..4 {
        on_audio_thread(|| parts.engine.process(&mut left, &mut right));
    }
    hierarchy.finish_all_fades(&mut parts.controller);
    hierarchy.sync(&mut parts.controller).unwrap();
    parts.controller.commit().unwrap();
    for _ in 0..4 {
        on_audio_thread(|| parts.engine.process(&mut left, &mut right));
    }
    assert!(left.iter().any(|v| v.abs() > 0.01), "the noise passes through");
    parts.controller.collect_garbage();
}

/// A select change crossfades on the audio thread with no allocation, from
/// a set Member value and from Member modulated at audio rate, and so does
/// a stack whose copies follow one MIDI mapping (sub-patches.md, Acceptance
/// criteria, Engine).
#[test]
fn a_select_change_never_allocates() {
    use kudelma_patch::flatten::{ADDED_STEP, MEMBER_STEP};
    use kudelma_patch::{FlatIds, ModulePath, Patch};
    let member = |key: &str, kind: &str| {
        format!(
            r#""{key}": SubPatch(
                metadata: Metadata(name: "{key}"),
                modules: [
                    PatchModule(id: 1, kind: "{kind}"),
                    PatchModule(id: 2, kind: "core.struct.output@1", label: Some("out")),
                ],
                cables: [PatchCable(from: (1, "out"), to: (2, "in"))],
            ),"#
        )
    };
    let text = format!(
        r#"Patch(
        version: 1,
        subpatches: {{
            "select": SubPatch(
                metadata: Metadata(name: "Select"),
                mode: Select,
                members: [1, 2, 3],
                modules: [
                    PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("a")),
                    PatchModule(id: 2, kind: "core.struct.subpatch@1", subpatch: Some("b")),
                    PatchModule(id: 3, kind: "core.struct.subpatch@1", subpatch: Some("c")),
                ],
            ),
            {}{}{}
        }},
        modules: [
            PatchModule(id: 7, kind: "core.struct.subpatch@1", subpatch: Some("select")),
            PatchModule(id: 8, kind: "core.mod.lfo@1"),
            PatchModule(id: 9, kind: "core.io.audio-out@1"),
            PatchModule(id: 10, kind: "core.clock.transport@1"),
        ],
        cables: [PatchCable(from: (7, "out"), to: (9, "in"))],
        midi: [PatchMidiMapping(target: (7, "member"), channel: 0, controller: 21)],
    )"#,
        member("a", &osc::NOISE.kind()),
        member("b", &math::CONSTANT.kind()),
        member("c", &osc::NOISE.kind()),
    );
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::with_sample_rate(SAMPLE_RATE));
    let mut ids = FlatIds::new();
    Patch::from_ron(&text)
        .unwrap()
        .load_with_ids(&mut parts.controller, &mut ids)
        .unwrap();
    let member = ids.get(&ModulePath(vec![7, ADDED_STEP + MEMBER_STEP])).unwrap();
    let mut left = [0.0; 512];
    let mut right = [0.0; 512];
    on_audio_thread(|| parts.engine.process(&mut left, &mut right));
    for value in [2.0, 3.0, 1.0, 2.0] {
        parts.controller.set_param(member, 0, value).unwrap();
        on_audio_thread(|| parts.engine.process(&mut left[..7], &mut right[..7]));
        on_audio_thread(|| parts.engine.process(&mut left, &mut right));
    }
    assert!(parts.midi.send(kudelma_core::MidiEvent::control_change(0, 0, 21, 127)));
    on_audio_thread(|| parts.engine.process(&mut left, &mut right));
    // Member modulated at audio rate: the fade reverses and waits per sample.
    parts
        .controller
        // Module 8 is the LFO, and `member` the Member in the Select.
        .assign(
            kudelma_core::ModuleId(8),
            output!(lfo::LFO, "out"),
            member,
            param!(structure::modes::MEMBER, "member"),
            1.0,
        )
        .unwrap();
    parts.controller.commit().unwrap();
    for _ in 0..8 {
        on_audio_thread(|| parts.engine.process(&mut left, &mut right));
    }
    parts.controller.collect_garbage();
}

/// Audio Out's Level never allocates on the audio thread, while it glides and
/// while an edit swaps the schedule under it (output-safety.md, rule 12).
#[test]
fn audio_outs_level_never_allocates() {
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::with_sample_rate(SAMPLE_RATE));
    let level = param!(io::AUDIO_OUT, "level");
    let c = &mut parts.controller;
    let saw = c.add_module(&osc::OSCILLATOR).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(saw, output!(osc::OSCILLATOR, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    let mut left = [0.0; 256];
    let mut right = [0.0; 256];
    for value in [0.5, 2.0, 0.0] {
        parts.controller.set(out, level, value).unwrap();
        parts.controller.add_module(&osc::OSCILLATOR).unwrap();
        parts.controller.commit().unwrap();
        for _ in 0..3 {
            on_audio_thread(|| parts.engine.process(&mut left, &mut right));
        }
        parts.controller.collect_garbage();
    }
    // The glide's tail and the DC blocker's are still in it.
    assert!(left.iter().all(|x| x.abs() < 0.02), "Level turned it down");
}

/// Cable fades add no allocation on the audio thread (live patching spec,
/// rule 9): a plug, a pull, and a move, the audio output's cable pulled, an
/// assignment added and removed, a swap during a fade, two swaps before one
/// block, and a panic during a fade.
#[test]
fn cable_fades_never_allocate() {
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::with_sample_rate(SAMPLE_RATE));
    let c = &mut parts.controller;
    let phase = c.add_module(&phase::PHASE).unwrap();
    let sine = c.add_module(&osc::OSCILLATOR).unwrap();
    let svf = c.add_module(&filter::SVF).unwrap();
    let other = c.add_module(&osc::OSCILLATOR).unwrap();
    c.set(other, param!(osc::OSCILLATOR, "shape"), 2.0).unwrap(); // Saw
    let lfo = c.add_module(&lfo::LFO).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(
        phase,
        output!(phase::PHASE, "phase"),
        sine,
        input!(osc::OSCILLATOR, "phase"),
    )
    .unwrap();
    c.connect_ports(svf, output!(filter::SVF, "low_pass"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    let svf_in = c.input(svf, input!(filter::SVF, "in")).unwrap();
    let out_in = c.input(out, input!(io::AUDIO_OUT, "in")).unwrap();
    let mut left = [0.0; 256];
    let mut right = [0.0; 256];
    let play = |parts: &mut kudelma_core::EngineParts| {
        let mut left = [0.0; 256];
        let mut right = [0.0; 256];
        for _ in 0..3 {
            on_audio_thread(|| parts.engine.process(&mut left, &mut right));
        }
        parts.controller.collect_garbage();
    };
    play(&mut parts);
    type Edit = fn(&mut kudelma_core::Controller, [kudelma_core::ModuleId; 5], [InputRef; 2]);
    let edits: [Edit; 7] = [
        |c, [sine, ..], [svf_in, _]| {
            c.connect(c.output(sine, output!(osc::OSCILLATOR, "out")).unwrap(), svf_in)
                .unwrap();
        },
        |c, [_, _, other, ..], [svf_in, _]| {
            c.connect(c.output(other, output!(osc::OSCILLATOR, "out")).unwrap(), svf_in)
                .unwrap();
        },
        |c, _, [svf_in, _]| {
            c.disconnect(svf_in).unwrap();
        },
        |c, [_, svf, _, lfo, _], _| {
            c.assign(lfo, output!(lfo::LFO, "out"), svf, param!(filter::SVF, "cutoff"), 0.5)
                .unwrap();
        },
        |c, _, _| {
            let ids: Vec<_> = c.graph().assignments().map(|(id, _)| id).collect();
            for id in ids {
                c.remove_assignment(id).unwrap();
            }
        },
        |c, _, [_, out_in]| {
            c.disconnect(out_in).unwrap();
        },
        |c, [_, svf, ..], [_, out_in]| {
            c.connect(c.output(svf, output!(filter::SVF, "low_pass")).unwrap(), out_in)
                .unwrap();
        },
    ];
    let modules = [sine, svf, other, lfo, out];
    let inputs = [svf_in, out_in];
    for edit in edits {
        edit(&mut parts.controller, modules, inputs);
        parts.controller.commit().unwrap();
        play(&mut parts);
    }
    // A swap during a fade, and two swaps before one block.
    edits[0](&mut parts.controller, modules, inputs);
    parts.controller.commit().unwrap();
    on_audio_thread(|| parts.engine.process(&mut left[..16], &mut right[..16]));
    edits[1](&mut parts.controller, modules, inputs);
    parts.controller.commit().unwrap();
    edits[2](&mut parts.controller, modules, inputs);
    parts.controller.commit().unwrap();
    play(&mut parts);
    // A panic during a fade ends every fade.
    edits[0](&mut parts.controller, modules, inputs);
    parts.controller.commit().unwrap();
    on_audio_thread(|| parts.engine.process(&mut left[..16], &mut right[..16]));
    parts.controller.panic();
    for _ in 0..200 {
        on_audio_thread(|| parts.engine.process(&mut left, &mut right));
    }
    parts.controller.collect_garbage();
    assert!(
        parts
            .controller
            .stats()
            .cable_fades_settled
            .load(std::sync::atomic::Ordering::Relaxed)
            > 0,
        "the fades settle"
    );
}

/// Assignment changes start setting blends on the audio thread with no
/// allocation: a burst of depth, polarity, and on/off changes during a
/// blend, during a swap's fade, and around a swap that brings back other
/// settings, as undo does (live patching spec, rule 9, #762).
#[test]
fn assignment_changes_never_allocate() {
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::with_sample_rate(SAMPLE_RATE));
    let c = &mut parts.controller;
    let noise = c.add_module(&osc::NOISE).unwrap();
    let svf = c.add_module(&filter::SVF).unwrap();
    let lfo = c.add_module(&lfo::LFO).unwrap();
    let other = c.add_module(&lfo::LFO).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(noise, output!(osc::NOISE, "out"), svf, input!(filter::SVF, "in"))
        .unwrap();
    c.connect_ports(svf, output!(filter::SVF, "low_pass"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    let first = c
        .assign(lfo, output!(lfo::LFO, "out"), svf, param!(filter::SVF, "cutoff"), 0.5)
        .unwrap();
    let second = c
        .assign(
            other,
            output!(lfo::LFO, "out"),
            svf,
            param!(filter::SVF, "resonance"),
            0.3,
        )
        .unwrap();
    c.commit().unwrap();
    let mut left = [0.0; 256];
    let mut right = [0.0; 256];
    for _ in 0..3 {
        on_audio_thread(|| parts.engine.process(&mut left, &mut right));
    }
    let burst = |c: &mut kudelma_core::Controller| {
        for step in 0..16 {
            let depth = step as f32 / 16.0 - 0.5;
            c.set_assignment_depth(first, depth).unwrap();
            c.set_assignment_depth(second, -depth).unwrap();
        }
        c.set_assignment_polarity(first, Some(kudelma_core::Polarity::Unipolar))
            .unwrap();
        c.set_assignment_enabled(second, false).unwrap();
        c.set_assignment_enabled(second, true).unwrap();
    };
    // During a blend: each burst lands 16 frames into the last one's blend.
    for _ in 0..4 {
        burst(&mut parts.controller);
        on_audio_thread(|| parts.engine.process(&mut left[..16], &mut right[..16]));
    }
    // During a swap's fade: a moved source fades, and the burst blends on
    // top of it.
    let to = parts.controller.output(other, output!(lfo::LFO, "out")).unwrap();
    let param = param!(filter::SVF, "cutoff").index();
    parts.controller.retarget_assignment(first, to, svf, param).unwrap();
    parts.controller.commit().unwrap();
    on_audio_thread(|| parts.engine.process(&mut left[..16], &mut right[..16]));
    burst(&mut parts.controller);
    on_audio_thread(|| parts.engine.process(&mut left, &mut right));
    // A swap that brings back other settings, as undo does, in the same
    // batch as a burst.
    let mut assignment = *parts.controller.graph().assignment(second).unwrap();
    parts.controller.remove_assignment(second).unwrap();
    assignment.depth = 0.9;
    parts.controller.restore_assignment(second, assignment).unwrap();
    burst(&mut parts.controller);
    parts.controller.commit().unwrap();
    for _ in 0..3 {
        on_audio_thread(|| parts.engine.process(&mut left, &mut right));
    }
    parts.controller.collect_garbage();
}

/// Phase cable changes add no allocation on the audio thread (live
/// patching spec, rule 9, #763): a phase plugged into a Phase Shift before
/// a Sine, moved, and pulled, and the Sine's own phase cable plugged and
/// pulled, each fading the filter and the assignment the Sine drives, one
/// of them during another's fade.
#[test]
fn phase_cable_changes_never_allocate() {
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::with_sample_rate(SAMPLE_RATE));
    let c = &mut parts.controller;
    let first = c.add_module(&phase::PHASE).unwrap();
    let other = c.add_module(&phase::PHASE).unwrap();
    let shift = c.add_module(&phase::SHIFT).unwrap();
    let sine = c.add_module(&osc::OSCILLATOR).unwrap();
    let svf = c.add_module(&filter::SVF).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(
        shift,
        output!(phase::SHIFT, "phase"),
        sine,
        input!(osc::OSCILLATOR, "phase"),
    )
    .unwrap();
    c.connect_ports(sine, output!(osc::OSCILLATOR, "out"), svf, input!(filter::SVF, "in"))
        .unwrap();
    c.connect_ports(svf, output!(filter::SVF, "low_pass"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.assign(
        sine,
        output!(osc::OSCILLATOR, "out"),
        svf,
        param!(filter::SVF, "cutoff"),
        0.3,
    )
    .unwrap();
    let probe = c.output(other, output!(phase::PHASE, "phase")).unwrap();
    c.add_probe(probe, kudelma_core::ProbeKind::Meter).unwrap();
    c.commit().unwrap();
    let shift_in = c.input(shift, input!(phase::SHIFT, "phase")).unwrap();
    let sine_in = c.input(sine, input!(osc::OSCILLATOR, "phase")).unwrap();
    let mut left = [0.0; 256];
    let mut right = [0.0; 256];
    for _ in 0..3 {
        on_audio_thread(|| parts.engine.process(&mut left, &mut right));
    }
    let edits: [(Option<kudelma_core::ModuleId>, InputRef); 5] = [
        (Some(first), shift_in),
        (Some(other), shift_in),
        (None, shift_in),
        (None, sine_in),
        (Some(other), sine_in),
    ];
    for (from, to) in edits {
        let c = &mut parts.controller;
        match from {
            Some(from) => {
                c.connect(c.output(from, output!(phase::PHASE, "phase")).unwrap(), to)
                    .unwrap();
            }
            None => {
                c.disconnect(to).unwrap();
            }
        }
        assert!(c.commit().unwrap().cable_fades > 0, "the Sine's readers fade");
        // The next edit lands during this one's fade.
        on_audio_thread(|| parts.engine.process(&mut left[..16], &mut right[..16]));
    }
    for _ in 0..3 {
        on_audio_thread(|| parts.engine.process(&mut left, &mut right));
    }
    parts.controller.collect_garbage();
}

/// A swap inside a stack of four, with a spread on the slot's cutoff, adds
/// each copy's part and fade on the control thread: the audio thread
/// allocates nothing through the fade or the finish (ADR-0044), nor
/// through Remove part and a swap back into the empty slot, which fade in
/// every copy too (ADR-0046).
#[test]
fn a_slot_swap_inside_a_stack_never_allocates() {
    use kudelma_patch::{FlatIds, Hierarchy, Layout, ModulePath, Patch};
    let text = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Stacked slot"),
    subpatches: {
        "voice": SubPatch(
            metadata: Metadata(name: "Voice"),
            mode: Stack,
            copies: 4,
            spread: {"cutoff": 0.2},
            modules: [
                PatchModule(id: 1, kind: "core.struct.input@1", label: Some("in")),
                PatchModule(id: 3, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128, "cutoff": 2000.0}),
                PatchModule(id: 4, kind: "core.struct.output@1", label: Some("out")),
                PatchModule(id: 9, kind: "core.struct.slot@1", slot: Some(Slot(role: "core.role.filter@1", part: Some(3)))),
            ],
            cables: [
                PatchCable(from: (1, "out"), to: (9, "in")),
                PatchCable(from: (9, "out"), to: (4, "in")),
            ],
            exposed: [Exposed(name: "cutoff", module: 9, param: "cutoff")],
        ),
    },
    modules: [
        PatchModule(id: 1, kind: "core.osc.oscillator@1"),
        PatchModule(id: 2, kind: "core.struct.subpatch@1", subpatch: Some("voice")),
        PatchModule(id: 3, kind: "core.io.audio-out@1"),
        PatchModule(id: 4, kind: "core.clock.transport@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "in")),
        PatchCable(from: (2, "out"), to: (3, "in")),
    ],
)
"#;
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::with_sample_rate(SAMPLE_RATE));
    let patch = Patch::from_ron(text).unwrap();
    let mut ids = FlatIds::new();
    patch.load_with_ids(&mut parts.controller, &mut ids).unwrap();
    let mut hierarchy =
        Hierarchy::from_patch(&patch, parts.controller.graph(), ids, parts.controller.registry()).unwrap();
    let mut left = [0.0; 512];
    let mut right = [0.0; 512];
    on_audio_thread(|| parts.engine.process(&mut left, &mut right));
    let layout = |_: u32| Layout::default();
    let slot = hierarchy.id_at(&ModulePath::top(2), 9).unwrap();
    hierarchy
        .swap_to_module(&mut parts.controller, &layout, slot, &filter::LADDER.kind())
        .unwrap();
    hierarchy.sync(&mut parts.controller).unwrap();
    parts.controller.commit().unwrap();
    for _ in 0..4 {
        on_audio_thread(|| parts.engine.process(&mut left, &mut right));
    }
    hierarchy.finish_all_fades(&mut parts.controller);
    hierarchy.sync(&mut parts.controller).unwrap();
    parts.controller.commit().unwrap();
    for _ in 0..2 {
        on_audio_thread(|| parts.engine.process(&mut left, &mut right));
    }
    // Out of the slot and back in, each fading in every copy from or to
    // its own thru signal (ADR-0046).
    let emptied = hierarchy.swap_to_empty(&mut parts.controller, &layout, slot).unwrap();
    assert!(emptied.gone.is_empty(), "every copy fades out");
    hierarchy.sync(&mut parts.controller).unwrap();
    parts.controller.commit().unwrap();
    for _ in 0..4 {
        on_audio_thread(|| parts.engine.process(&mut left, &mut right));
    }
    hierarchy.finish_all_fades(&mut parts.controller);
    hierarchy.sync(&mut parts.controller).unwrap();
    parts.controller.commit().unwrap();
    on_audio_thread(|| parts.engine.process(&mut left, &mut right));
    hierarchy
        .swap_to_module(&mut parts.controller, &layout, slot, &filter::SVF.kind())
        .unwrap();
    assert_eq!(hierarchy.fading_slots().len(), 1, "every copy fades in");
    hierarchy.sync(&mut parts.controller).unwrap();
    parts.controller.commit().unwrap();
    for _ in 0..4 {
        on_audio_thread(|| parts.engine.process(&mut left, &mut right));
    }
    hierarchy.finish_all_fades(&mut parts.controller);
    hierarchy.sync(&mut parts.controller).unwrap();
    parts.controller.commit().unwrap();
    for _ in 0..2 {
        on_audio_thread(|| parts.engine.process(&mut left, &mut right));
    }
}

/// Draining an oversized edit and retiring it in batches never allocates or leaks.
#[test]
fn staged_graph_edits_never_allocate_on_the_audio_thread() {
    use std::sync::atomic::Ordering;
    let mut parts = create_engine(
        kudelma_modules::registry(),
        EngineConfig {
            command_capacity: 3,
            ..EngineConfig::default()
        },
    );
    let mut ids = Vec::new();
    for _ in 0..8 {
        ids.push(parts.controller.add_module(&math::CONSTANT).unwrap());
    }
    for removing in [false, true] {
        if removing {
            for &id in &ids {
                parts.controller.remove_module(id).unwrap();
            }
        }
        for _ in 0..8 {
            let finished = parts.controller.commit().is_ok();
            on_audio_thread(|| parts.engine.process(&mut [0.0; 64], &mut [0.0; 64]));
            if finished {
                break;
            }
        }
        assert!(!parts.controller.has_uncommitted_changes());
        assert_eq!(parts.controller.stats().leaked.load(Ordering::Relaxed), 0);
    }
}

/// Key track on each filter that has it allocates nothing: while the note
/// moves, while the switch and the amount glide, and while both are moved by
/// an assignment.
#[test]
fn key_track_never_allocates() {
    use kudelma_modules::filter::{LADDER, ONEPOLE, SVF, key_track, slope};
    for d in [&SVF, &LADDER, &ONEPOLE, &slope::SLOPE] {
        let parts_of = key_track::tracks(d).unwrap();
        let amount = d.params.iter().position(|p| p.name == "key_track_amount").unwrap();
        let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::with_sample_rate(SAMPLE_RATE));
        let c = &mut parts.controller;
        let noise = c.add_module(&osc::NOISE).unwrap();
        let lfo = c.add_module(&lfo::LFO).unwrap();
        let filter = c.add_module(d).unwrap();
        let out = c.add_module(&io::AUDIO_OUT).unwrap();
        let into = |port| kudelma_core::InputRef { module: filter, port };
        let sound = c.output(noise, output!(osc::NOISE, "out")).unwrap();
        let moving = c.output(lfo, output!(lfo::LFO, "out")).unwrap();
        c.connect(sound, into(parts_of.sound)).unwrap();
        c.connect(moving, into(parts_of.pitch)).unwrap();
        let filtered = kudelma_core::OutputRef {
            module: filter,
            port: 0,
        };
        let out_in = c.input(out, input!(io::AUDIO_OUT, "in")).unwrap();
        c.connect(filtered, out_in).unwrap();
        c.commit().unwrap();
        let (mut left, mut right) = ([0.0; 512], [0.0; 512]);
        on_audio_thread(|| parts.engine.process(&mut left, &mut right));
        for (index, value) in [(parts_of.switch, 1.0), (amount, 2.0), (parts_of.switch, 0.0)] {
            parts.controller.set_param(filter, index, value).unwrap();
            on_audio_thread(|| parts.engine.process(&mut left[..7], &mut right[..7]));
            on_audio_thread(|| parts.engine.process(&mut left, &mut right));
        }
        let c = &mut parts.controller;
        for index in [parts_of.switch, amount] {
            c.add_assignment(moving, filter, index, 1.0).unwrap();
        }
        c.commit().unwrap();
        for _ in 0..4 {
            on_audio_thread(|| parts.engine.process(&mut left, &mut right));
        }
        assert!(left.iter().any(|x| *x != 0.0), "{} plays", d.id);
    }
}
