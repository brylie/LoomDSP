//! The patch's Scale and Tuning module and the follow edge
//! (`docs/design/scale-and-tuning.md`). `test.follow` stands in for the
//! pitch quantiser: it writes the root and the note count of the scale it
//! reads on each frame.

use crate::common::render;
use kudelma_core::{
    EngineConfig, EngineParts, InputRef, Lane, ModuleId, OutputRef, Pattern, Registry, SlotData, Step, TimeSignature,
    data_index, input, output, output_index, param,
};
use kudelma_modules::{io, level, math, phase, pitch, test_modules};
use std::sync::Arc;

/// Frames a new cable takes to fade in at 1 kHz, and a margin: the checks
/// on fixed values start after it.
const SETTLED: usize = 20;

/// Pitch of class `k` of 12 equal divisions in octave 0.
fn semitones(k: f32) -> f32 {
    k * 0.1 / 12.0
}

/// An engine at 1 kHz with the built-in and test modules, output safety off,
/// and the transport running one beat to the bar at 180 BPM, so a bar
/// trigger fires about every 333 frames, inside blocks of 77 and 512.
fn engine() -> EngineParts {
    let mut registry = Registry::new();
    kudelma_modules::register_all(&mut registry).unwrap();
    kudelma_modules::test_modules::register(&mut registry).unwrap();
    let config = EngineConfig {
        output_safety: kudelma_core::OutputSafety::Off,
        ..EngineConfig::with_sample_rate(1_000.0)
    };
    let mut parts = kudelma_core::create_engine(Arc::new(registry), config);
    let c = &mut parts.controller;
    c.set_time_signature(TimeSignature::new(1, 4)).unwrap();
    c.set_tempo(180.0).unwrap();
    c.set_running(true).unwrap();
    parts
}

/// A Scale and Tuning module with two scales, rooted on C and G, stepped by
/// a bar trigger.
fn two_keys(parts: &mut EngineParts) -> ModuleId {
    let c = &mut parts.controller;
    let scale = c.add_module(&pitch::SCALE).unwrap();
    let bar = c.add_module(&phase::PHASE_TRIGGER).unwrap();
    c.set(scale, param!(pitch::SCALE, "scales"), 2.0).unwrap();
    c.set(scale, param!(pitch::SCALE, "root2"), 7.0).unwrap();
    c.connect_ports(
        bar,
        output!(phase::PHASE_TRIGGER, "trigger"),
        scale,
        input!(pitch::SCALE, "clock"),
    )
    .unwrap();
    scale
}

/// Renders `frames` frames of a patch with one Scale and Tuning module and
/// one follower, sending `output` of one of them to the audio output.
/// `follower_first` gives the follower the lower ID.
fn follow(block: usize, follower_first: bool, from_scale: bool) -> Vec<f32> {
    let mut parts = engine();
    let early = follower_first.then(|| parts.controller.add_module(&test_modules::FOLLOW).unwrap());
    let scale = two_keys(&mut parts);
    let c = &mut parts.controller;
    let follower = early.unwrap_or_else(|| c.add_module(&test_modules::FOLLOW).unwrap());
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    if from_scale {
        c.connect_ports(scale, output!(pitch::SCALE, "root"), out, input!(io::AUDIO_OUT, "in"))
            .unwrap();
        // Keep the follower live too, with no cable of its own to the output.
        let root = OutputRef {
            module: follower,
            port: 0,
        };
        c.add_probe(root, kudelma_core::ProbeKind::Meter).unwrap();
    } else {
        c.connect_ports(
            follower,
            output!(test_modules::FOLLOW, "root"),
            out,
            input!(io::AUDIO_OUT, "in"),
        )
        .unwrap();
    }
    c.commit().unwrap();
    render(&mut parts, 1_200, block, &[]).0
}

/// Acceptance criteria 3 and 4, at carrier level: a `next` trigger switches
/// the scale, and a follower uses the new scale on the same sample at block
/// sizes 1, 77, and 512, whether its ID is below or above the Scale and
/// Tuning module's (the follow edge orders them).
#[test]
fn a_key_change_reaches_a_follower_on_the_trigger_sample() {
    for follower_first in [true, false] {
        let scale = follow(1, follower_first, true);
        assert!(
            scale.contains(&0.0) && scale.contains(&semitones(7.0)),
            "the key changes: {scale:?}"
        );
        let changes = scale.windows(2).filter(|pair| pair[0] != pair[1]).count();
        assert!(
            changes >= 3,
            "the bar trigger switches the key several times: {changes}"
        );
        for block in [1, 77, 512] {
            let follower = follow(block, follower_first, false);
            assert_eq!(follower, scale, "block {block}, follower first: {follower_first}");
        }
    }
}

/// A loop through the follow edge is broken on its cable, in both ID
/// orders, and the report says it runs through the follow edge.
#[test]
fn a_loop_through_the_follow_edge_delays_its_cable() {
    for follower_first in [true, false] {
        let mut parts = engine();
        let early = follower_first.then(|| parts.controller.add_module(&test_modules::FOLLOW).unwrap());
        let c = &mut parts.controller;
        let scale = c.add_module(&pitch::SCALE).unwrap();
        let follower = early.unwrap_or_else(|| c.add_module(&test_modules::FOLLOW).unwrap());
        let out = c.add_module(&io::AUDIO_OUT).unwrap();
        c.connect_ports(
            follower,
            output!(test_modules::FOLLOW, "root"),
            scale,
            input!(pitch::SCALE, "clock"),
        )
        .unwrap();
        c.connect_ports(
            follower,
            output!(test_modules::FOLLOW, "root"),
            out,
            input!(io::AUDIO_OUT, "in"),
        )
        .unwrap();
        let report = c.commit().unwrap().clone();
        assert_eq!(report.loops.len(), 1, "follower first: {follower_first}");
        let feedback = &report.loops[0];
        assert!(feedback.through_follow);
        let mut modules = vec![scale, follower];
        modules.sort_unstable();
        assert_eq!(feedback.modules, modules);
        assert_eq!(
            feedback.inserted_delays,
            vec![(
                OutputRef {
                    module: follower,
                    port: 0
                },
                InputRef { module: scale, port: 0 }
            )]
        );
        assert!(feedback.inserted_assignment_delays.is_empty());
        assert!(render(&mut parts, 300, 77, &[]).0.iter().all(|x| x.is_finite()));
    }
}

/// A loop through the follow edge with an assignment back into the Scale
/// and tuning module delays the cable and the assignment, each of which
/// lies on a cycle with the follow edge, and nothing else.
#[test]
fn a_loop_through_the_follow_edge_and_an_assignment_delays_each_once() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let scale = c.add_module(&pitch::SCALE).unwrap();
    let follower = c.add_module(&test_modules::FOLLOW).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(
        follower,
        output!(test_modules::FOLLOW, "root"),
        scale,
        input!(pitch::SCALE, "clock"),
    )
    .unwrap();
    c.connect_ports(
        follower,
        output!(test_modules::FOLLOW, "root"),
        out,
        input!(io::AUDIO_OUT, "in"),
    )
    .unwrap();
    let id = c
        .assign(
            follower,
            output!(test_modules::FOLLOW, "notes"),
            scale,
            param!(pitch::SCALE, "mode"),
            0.5,
        )
        .unwrap();
    let report = c.commit().unwrap().clone();
    assert_eq!(report.loops.len(), 1);
    let feedback = &report.loops[0];
    assert!(feedback.through_follow);
    assert_eq!(feedback.inserted_delays.len(), 1);
    assert_eq!(feedback.inserted_delays[0].1, InputRef { module: scale, port: 0 });
    assert_eq!(feedback.inserted_assignment_delays, vec![id]);
}

/// A cable from a follower set to Own into the Scale and Tuning module makes
/// no loop at all.
#[test]
fn only_a_patch_follower_makes_a_follow_edge() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let scale = c.add_module(&pitch::SCALE).unwrap();
    let follower = c.add_module(&test_modules::FOLLOW).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.set(follower, param!(test_modules::FOLLOW, "scale"), 1.0).unwrap();
    c.connect_ports(
        follower,
        output!(test_modules::FOLLOW, "root"),
        scale,
        input!(pitch::SCALE, "clock"),
    )
    .unwrap();
    c.connect_ports(scale, output!(pitch::SCALE, "root"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    let report = c.commit().unwrap().clone();
    assert!(
        report.loops.is_empty(),
        "an Own follower adds no edge: {:?}",
        report.loops
    );
}

/// A Scale and Tuning module with no cables stays scheduled whether a
/// follower is set to Patch or Own: its tile shows the active scale, a
/// display value (FR-GRAPH-09).
#[test]
fn the_scale_module_is_always_scheduled() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let scale = c.add_module(&pitch::SCALE).unwrap();
    let follower = c.add_module(&test_modules::FOLLOW).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(
        follower,
        output!(test_modules::FOLLOW, "root"),
        out,
        input!(io::AUDIO_OUT, "in"),
    )
    .unwrap();
    let report = c.commit().unwrap().clone();
    assert!(!report.skipped.contains(&scale));
    c.set(follower, param!(test_modules::FOLLOW, "scale"), 1.0).unwrap();
    let report = c.commit().unwrap().clone();
    assert!(!report.skipped.contains(&scale));
}

/// Two Scale and Tuning modules: the one with the lowest ID gives the
/// patch its tables, and the report names the other as not used.
#[test]
fn the_lowest_scale_module_wins() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let first = c.add_module(&pitch::SCALE).unwrap();
    let second = c.add_module(&pitch::SCALE).unwrap();
    let follower = c.add_module(&test_modules::FOLLOW).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.set(first, param!(pitch::SCALE, "root1"), 3.0).unwrap();
    c.set(second, param!(pitch::SCALE, "root1"), 5.0).unwrap();
    c.connect_ports(
        follower,
        output!(test_modules::FOLLOW, "root"),
        out,
        input!(io::AUDIO_OUT, "in"),
    )
    .unwrap();
    let report = c.commit().unwrap().clone();
    assert_eq!(report.unused_scales, vec![second]);
    let left = render(&mut parts, 100, 64, &[]).0;
    assert!(left[SETTLED..].iter().all(|&x| x == semitones(3.0)), "{left:?}");

    // With one, the report names none.
    let mut parts = engine();
    two_keys(&mut parts);
    assert!(parts.controller.commit().unwrap().unused_scales.is_empty());
}

/// The Scale and Tuning module runs as one voice: a 4-voice trigger into
/// `next` gives one `scale` buffer, read from voice 0.
#[test]
fn a_poly_next_gives_one_scale_buffer() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let voices = c.add_module(&test_modules::VOICES).unwrap();
    let scale = c.add_module(&pitch::SCALE).unwrap();
    let follower = c.add_module(&test_modules::FOLLOW).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.set(voices, param!(test_modules::VOICES, "voices"), 4.0).unwrap();
    c.connect_ports(
        voices,
        output!(test_modules::VOICES, "out"),
        scale,
        input!(pitch::SCALE, "clock"),
    )
    .unwrap();
    c.connect_ports(
        follower,
        output!(test_modules::FOLLOW, "root"),
        out,
        input!(io::AUDIO_OUT, "in"),
    )
    .unwrap();
    let report = c.commit().unwrap().clone();
    let output = OutputRef {
        module: scale,
        port: output_index!(pitch::SCALE, "scale"),
    };
    assert_eq!(report.width(output).voices, 1);
    assert!(!report.runs_per_channel(scale));
}

/// Acceptance criterion 7, at carrier level: with no Scale and Tuning
/// module, a follower reads 12 equal divisions, every class in, root 0.
#[test]
fn no_scale_module_gives_twelve_equal_divisions_chromatic() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let follower = c.add_module(&test_modules::FOLLOW).unwrap();
    let scaled = c.add_module(&level::SCALE).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.set(scaled, param!(level::SCALE, "factor"), 0.01).unwrap();
    c.connect_ports(
        follower,
        output!(test_modules::FOLLOW, "notes"),
        scaled,
        input!(level::SCALE, "in"),
    )
    .unwrap();
    c.connect_ports(scaled, output!(level::SCALE, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    let left = render(&mut parts, 100, 64, &[]).0;
    assert!(left[SETTLED..].iter().all(|&x| (x - 0.12).abs() < 1e-6), "{left:?}");
}

/// Acceptance criterion 8, at carrier level: a follower set to Own ignores a
/// patch key change, but follows a patch tuning change.
#[test]
fn own_ignores_a_key_change_but_follows_the_tuning() {
    let mut parts = engine();
    let scale = two_keys(&mut parts);
    let c = &mut parts.controller;
    let follower = c.add_module(&test_modules::FOLLOW).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.set(follower, param!(test_modules::FOLLOW, "scale"), 1.0).unwrap();
    c.set(follower, param!(test_modules::FOLLOW, "own_root"), 1.0).unwrap();
    c.connect_ports(
        follower,
        output!(test_modules::FOLLOW, "root"),
        out,
        input!(io::AUDIO_OUT, "in"),
    )
    .unwrap();
    c.commit().unwrap();
    let left = render(&mut parts, 1_000, 77, &[]).0;
    assert!(
        left[SETTLED..].iter().all(|&x| x == semitones(1.0)),
        "Own keeps its root through the key changes"
    );

    // 19 equal divisions: class 1 is 1200 / 19 cents.
    let c = &mut parts.controller;
    c.set(scale, param!(pitch::SCALE, "tuning"), 4.0).unwrap();
    c.commit().unwrap();
    let left = render(&mut parts, 100, 77, &[]).0;
    let expected = (1_200.0 / 19.0 / 12_000.0) as f32;
    assert!(left.iter().all(|&x| (x - expected).abs() < 1e-6), "{:?}", &left[..4]);
}

/// A data edit to the `scales` slot reaches the patch's tables in the same
/// block as the slot itself, with no recompile.
#[test]
fn a_scales_edit_reaches_the_tables_in_the_same_block() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let scale = c.add_module(&pitch::SCALE).unwrap();
    let follower = c.add_module(&test_modules::FOLLOW).unwrap();
    let scaled = c.add_module(&level::SCALE).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.set(scaled, param!(level::SCALE, "factor"), 0.01).unwrap();
    c.connect_ports(
        follower,
        output!(test_modules::FOLLOW, "notes"),
        scaled,
        input!(level::SCALE, "in"),
    )
    .unwrap();
    c.connect_ports(scaled, output!(level::SCALE, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    let before = render(&mut parts, 64, 64, &[]).0;
    assert!(before[SETTLED..].iter().all(|&x| (x - 0.12).abs() < 1e-6));

    // C major: seven classes in.
    let major = [0, 2, 4, 5, 7, 9, 11];
    let steps = (0..12)
        .map(|class| Step {
            on: major.contains(&class),
            ..Step::DEFAULT
        })
        .collect();
    let (pattern, _) = Pattern::new(vec![Lane::Steps(steps)], Vec::new());
    let index = data_index!(pitch::SCALE, "scales");
    let generation = parts.controller.last_report().clone();
    parts
        .controller
        .set_data(scale, index, SlotData::Pattern(Arc::new(pattern)))
        .unwrap();
    assert_eq!(
        *parts.controller.last_report(),
        generation,
        "a data edit does not recompile"
    );
    let after = render(&mut parts, 64, 64, &[]).0;
    assert!(after.iter().all(|&x| (x - 0.07).abs() < 1e-6), "{:?}", &after[..4]);
}

/// The loop breaker first picks a member that does not wait on a follow
/// edge: delaying the cables into a follower that still waits on its follow
/// edge would not let it run. With a follower Q, a module A, and the Scale
/// and Tuning module S, joined by the follow edge S to Q and the cables A to
/// Q, Q to S, A to S, Q to A, and S to A, the loop takes three delays and
/// none on A to Q.
#[test]
fn the_loop_breaker_picks_a_member_that_does_not_wait_on_a_follow_edge() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let q = c.add_module(&test_modules::FOLLOW).unwrap();
    let a = c.add_module(&math::ADD).unwrap();
    let s = c.add_module(&pitch::SCALE).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(a, output!(math::ADD, "out"), q, input!(test_modules::FOLLOW, "in"))
        .unwrap();
    c.connect_ports(
        q,
        output!(test_modules::FOLLOW, "root"),
        s,
        input!(pitch::SCALE, "clock"),
    )
    .unwrap();
    c.connect_ports(a, output!(math::ADD, "out"), s, input!(pitch::SCALE, "select"))
        .unwrap();
    c.connect_ports(q, output!(test_modules::FOLLOW, "root"), a, input!(math::ADD, "a"))
        .unwrap();
    c.connect_ports(s, output!(pitch::SCALE, "root"), a, input!(math::ADD, "b"))
        .unwrap();
    c.connect_ports(
        q,
        output!(test_modules::FOLLOW, "root"),
        out,
        input!(io::AUDIO_OUT, "in"),
    )
    .unwrap();
    let report = c.commit().unwrap().clone();
    assert_eq!(report.loops.len(), 1);
    let feedback = &report.loops[0];
    assert!(feedback.through_follow);
    assert_eq!(feedback.inserted_delays.len(), 3, "{:?}", feedback.inserted_delays);
    assert!(
        !feedback
            .inserted_delays
            .iter()
            .any(|&(from, to)| from.module == a && to.module == q),
        "no delay on A to Q: {:?}",
        feedback.inserted_delays
    );
}

/// Renders a follower in a loop with the Scale and Tuning module: the
/// follower's `root` goes back into the module's `reset`, and its values,
/// all under 0.5, never trigger it. A bar trigger steps the scale. The
/// output is the Scale module's `root` or the follower's.
fn follow_in_a_loop(block: usize, follower_first: bool, from_scale: bool) -> Vec<f32> {
    let mut parts = engine();
    let early = follower_first.then(|| parts.controller.add_module(&test_modules::FOLLOW).unwrap());
    let scale = two_keys(&mut parts);
    let c = &mut parts.controller;
    let follower = early.unwrap_or_else(|| c.add_module(&test_modules::FOLLOW).unwrap());
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(
        follower,
        output!(test_modules::FOLLOW, "root"),
        scale,
        input!(pitch::SCALE, "reset"),
    )
    .unwrap();
    let scale_root = (scale, output!(pitch::SCALE, "root"));
    let follower_root = (follower, output!(test_modules::FOLLOW, "root"));
    let (heard, kept) = if from_scale {
        (scale_root, follower_root)
    } else {
        (follower_root, scale_root)
    };
    c.connect_ports(heard.0, heard.1, out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    let root = c.output(kept.0, kept.1).unwrap();
    c.add_probe(root, kudelma_core::ProbeKind::Meter).unwrap();
    let report = c.commit().unwrap().clone();
    assert_eq!(report.loops.len(), 1);
    assert!(report.loops[0].through_follow);
    render(&mut parts, 1_200, block, &[]).0
}

/// Inside a loop, a follower runs one frame at a time after the Scale and
/// Tuning module and reads the active scale of that frame, not the first
/// frame of the block: its root equals the module's across the key changes,
/// at block sizes 1, 77, and 512, in both ID orders.
#[test]
fn a_follower_in_a_loop_reads_the_scale_of_each_frame() {
    for follower_first in [true, false] {
        let scale = follow_in_a_loop(1, follower_first, true);
        let changes = scale.windows(2).filter(|pair| pair[0] != pair[1]).count();
        assert!(changes >= 2, "at least two key changes: {changes}");
        for block in [1, 77, 512] {
            let follower = follow_in_a_loop(block, follower_first, false);
            assert_eq!(follower, scale, "block {block}, follower first: {follower_first}");
        }
    }
}

/// A loop that does not pass through the follow edge is not reported as
/// running through it, even when a follower is in it.
#[test]
fn a_loop_beside_the_follow_edge_is_not_through_it() {
    let mut parts = engine();
    two_keys(&mut parts);
    let c = &mut parts.controller;
    let follower = c.add_module(&test_modules::FOLLOW).unwrap();
    let add = c.add_module(&math::ADD).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(
        follower,
        output!(test_modules::FOLLOW, "root"),
        add,
        input!(math::ADD, "a"),
    )
    .unwrap();
    c.connect_ports(
        add,
        output!(math::ADD, "out"),
        follower,
        input!(test_modules::FOLLOW, "in"),
    )
    .unwrap();
    c.connect_ports(
        follower,
        output!(test_modules::FOLLOW, "root"),
        out,
        input!(io::AUDIO_OUT, "in"),
    )
    .unwrap();
    let report = c.commit().unwrap().clone();
    assert_eq!(report.loops.len(), 1, "{:?}", report.loops);
    assert!(!report.loops[0].through_follow);
}

/// A data edit to a Scale and Tuning module that is not used, because one
/// with a lower ID is, leaves the patch's tables and the follower as they
/// are.
#[test]
fn a_data_edit_to_an_unused_scale_module_changes_nothing() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let _used = c.add_module(&pitch::SCALE).unwrap();
    let unused = c.add_module(&pitch::SCALE).unwrap();
    let follower = c.add_module(&test_modules::FOLLOW).unwrap();
    let scaled = c.add_module(&level::SCALE).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.set(scaled, param!(level::SCALE, "factor"), 0.01).unwrap();
    c.connect_ports(
        follower,
        output!(test_modules::FOLLOW, "notes"),
        scaled,
        input!(level::SCALE, "in"),
    )
    .unwrap();
    c.connect_ports(scaled, output!(level::SCALE, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    let before = render(&mut parts, 64, 64, &[]).0;
    assert!(before[SETTLED..].iter().all(|&x| (x - 0.12).abs() < 1e-6));
    let steps = (0..12)
        .map(|class| Step {
            on: class % 2 == 0,
            ..Step::DEFAULT
        })
        .collect();
    let (pattern, _) = Pattern::new(vec![Lane::Steps(steps)], Vec::new());
    let index = data_index!(pitch::SCALE, "scales");
    parts
        .controller
        .set_data(unused, index, SlotData::Pattern(Arc::new(pattern)))
        .unwrap();
    let after = render(&mut parts, 64, 64, &[]).0;
    assert!(after.iter().all(|&x| (x - 0.12).abs() < 1e-6), "{:?}", &after[..4]);
}
