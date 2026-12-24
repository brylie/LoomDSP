//! Pitch Math acceptance checks (#997). Spec: `docs/design/note-effects.md`,
//! Pitch math. Every harness test runs at block sizes 1, 77, and 512.

use crate::common::render;
use kudelma_core::scale::{Scale, ScaleSet, Tuning};
use kudelma_core::{
    EngineConfig, EngineParts, Lane, ModuleId, Pattern, Registry, ScaleTables, SlotData, Step, TimeSignature, data,
    data_index, input, output, param,
};
use kudelma_modules::pitch::{MATH, SCALE};
use kudelma_modules::{io, phase, pitch};
use kudelma_test::{Harness, Render, Signal};
use std::sync::Arc;

/// C major's classes in a 12-note tuning.
const MAJOR: [usize; 7] = [0, 2, 4, 5, 7, 9, 11];
/// C minor's classes in a 12-note tuning.
const MINOR: [usize; 7] = [0, 2, 3, 5, 7, 8, 10];

/// A pitch from cents, 0.1 per octave.
fn pitch(cents: f64) -> f32 {
    (cents / 12_000.0) as f32
}

/// The patch tables of 12 equal with one scale of these classes.
fn tables(classes: &[usize]) -> ScaleTables {
    ScaleTables {
        tuning: Tuning::EQUAL_12,
        scales: ScaleSet::new(&[Scale::from_classes(0, classes)]).unwrap(),
    }
}

/// A pattern of gate lanes, each with these classes on.
fn lanes(on: &[&[usize]]) -> SlotData {
    let lane = |on: &&[usize]| {
        Lane::Steps(
            (0..12)
                .map(|class| Step {
                    on: on.contains(&class),
                    ..Step::DEFAULT
                })
                .collect(),
        )
    };
    SlotData::Pattern(Arc::new(Pattern::new(on.iter().map(lane).collect(), Vec::new()).0))
}

/// Asserts that every frame of `port` is within a millionth of a cent's
/// worth of `expected`.
fn all_near(render: &Render, port: kudelma_core::OutputKey, expected: f32) {
    for (frame, &x) in render.output(port).iter().enumerate() {
        assert!(
            (x - expected).abs() < 1e-7,
            "{port} frame {frame}: {x} against {expected}"
        );
    }
}

/// Criterion 1: 2 scale steps in C major move E4 to G4, and E4 bent 20
/// cents up to G4 plus 20 cents.
#[test]
fn two_scale_steps_move_e_to_g_and_keep_a_bend() {
    for (cents, expected) in [(400.0, 700.0), (420.0, 720.0)] {
        let render = Harness::new(&MATH)
            .frames(64)
            .scale_tables(tables(&MAJOR))
            .param(param!(MATH, "scale_steps"), 2.0)
            .input(input!(MATH, "pitch"), Signal::constant(pitch(cents)))
            .check_block_sizes();
        all_near(&render, output!(MATH, "pitch"), pitch(expected));
    }
}

/// Criterion 1: 0 steps, with every other move at its default, leaves any
/// pitch unchanged to the last bit.
#[test]
fn no_moves_leave_the_pitch_unchanged_to_the_bit() {
    // Frame 0 is −0.0, which stays −0.0.
    let wave = |f: usize| {
        if f == 0 {
            -0.0
        } else {
            (f as f32 * 0.0137).sin() * 0.37 + 0.001
        }
    };
    let render = Harness::new(&MATH)
        .frames(300)
        .scale_tables(tables(&MAJOR))
        .input(input!(MATH, "pitch"), Signal::from_fn(wave))
        .check_block_sizes();
    for (frame, &x) in render.output(output!(MATH, "pitch")).iter().enumerate() {
        assert_eq!(x.to_bits(), wave(frame).to_bits(), "frame {frame}");
    }
}

/// Criterion 2: ratio 3 over 2 adds log2(1.5) / 10.
#[test]
fn a_ratio_of_three_over_two_adds_a_just_fifth() {
    let render = Harness::new(&MATH)
        .frames(64)
        .param(param!(MATH, "ratio_top"), 3.0)
        .param(param!(MATH, "ratio_bottom"), 2.0)
        .check_block_sizes();
    all_near(&render, output!(MATH, "pitch"), (1.5f64.log2() / 10.0) as f32);
}

/// Criterion 2: `spread` 100 gives `low` and `high` 100 cents apart, centred
/// on `pitch`.
#[test]
fn spread_sets_low_and_high_apart_around_the_pitch() {
    let render = Harness::new(&MATH)
        .frames(64)
        .param(param!(MATH, "spread"), 100.0)
        .input(input!(MATH, "pitch"), Signal::constant(pitch(300.0)))
        .check_block_sizes();
    all_near(&render, output!(MATH, "pitch"), pitch(300.0));
    all_near(&render, output!(MATH, "low"), pitch(250.0));
    all_near(&render, output!(MATH, "high"), pitch(350.0));
}

/// Octaves and semitones are plain offsets, and `add` is summed in: one
/// octave up and 12 semitones down cancel, and `add` moves the result.
#[test]
fn octave_semitones_and_add_are_offsets() {
    let render = Harness::new(&MATH)
        .frames(64)
        .param(param!(MATH, "octave"), 1.0)
        .param(param!(MATH, "semitones"), -12.0)
        .input(input!(MATH, "pitch"), Signal::constant(pitch(200.0)))
        .input(input!(MATH, "add"), Signal::constant(pitch(700.0)))
        .check_block_sizes();
    all_near(&render, output!(MATH, "pitch"), pitch(900.0));
    let up = Harness::new(&MATH)
        .frames(64)
        .param(param!(MATH, "octave"), -2.0)
        .param(param!(MATH, "semitones"), 7.0)
        .check_block_sizes();
    all_near(&up, output!(MATH, "pitch"), pitch(-1_700.0));
}

/// Scale steps come first, counted on the input's own note: with 1 scale
/// step and 1 semitone in C major, D moves to E and then to F, not from the
/// Eb a semitone first would give.
#[test]
fn scale_steps_count_on_the_input_note() {
    let render = Harness::new(&MATH)
        .frames(64)
        .scale_tables(tables(&MAJOR))
        .param(param!(MATH, "scale_steps"), 1.0)
        .param(param!(MATH, "semitones"), 1.0)
        .input(input!(MATH, "pitch"), Signal::constant(pitch(200.0)))
        .check_block_sizes();
    all_near(&render, output!(MATH, "pitch"), pitch(500.0));
}

/// One scale step from F5, as the `f32` pitch a keyboard sends, gives G5.
/// F5's `f32` lands a hair under F5, and the move must still count from F
/// and not from the E below it (`ANCHOR_TOLERANCE` in `kudelma_theory::snap`).
#[test]
fn one_step_from_f5_gives_g5() {
    let tuning = Tuning::EQUAL_12;
    let render = Harness::new(&MATH)
        .frames(64)
        .scale_tables(tables(&MAJOR))
        .param(param!(MATH, "scale_steps"), 1.0)
        .input(input!(MATH, "pitch"), Signal::constant(tuning.pitch_of(5, 1)))
        .check_block_sizes();
    all_near(&render, output!(MATH, "pitch"), tuning.pitch_of(7, 1));
}

/// With `scale` Own, the slot's scale is used and the patch scale is not:
/// 2 steps from C in an own C minor give Eb while the patch is C major.
#[test]
fn own_uses_the_slot_and_not_the_patch_scale() {
    let render = Harness::new(&MATH)
        .frames(64)
        .scale_tables(tables(&MAJOR))
        .param(param!(MATH, "scale"), 1.0)
        .data(data!(MATH, "scale"), lanes(&[&MINOR]))
        .param(param!(MATH, "scale_steps"), 2.0)
        .check_block_sizes();
    all_near(&render, output!(MATH, "pitch"), pitch(300.0));
    // A slot never set has every class in: 2 steps are 2 semitones.
    let every = Harness::new(&MATH)
        .frames(64)
        .scale_tables(tables(&MAJOR))
        .param(param!(MATH, "scale"), 1.0)
        .param(param!(MATH, "scale_steps"), 2.0)
        .check_block_sizes();
    all_near(&every, output!(MATH, "pitch"), pitch(200.0));
}

/// A non-finite `pitch` or `add` reads as 0 for that frame (rule 6).
#[test]
fn a_non_finite_input_reads_as_zero() {
    let render = Harness::new(&MATH)
        .frames(64)
        .param(param!(MATH, "semitones"), 1.0)
        .input(input!(MATH, "pitch"), Signal::constant(f32::NAN))
        .input(input!(MATH, "add"), Signal::constant(f32::INFINITY))
        .check_block_sizes();
    all_near(&render, output!(MATH, "pitch"), pitch(100.0));
}

/// An engine at 1 kHz with output safety off, running one beat to the bar
/// at 180 BPM, so a bar trigger fires about every 333 frames.
fn engine() -> EngineParts {
    let mut registry = Registry::new();
    kudelma_modules::register_all(&mut registry).unwrap();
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

/// Frames a new cable takes to fade in at 1 kHz, and a margin.
const SETTLED: usize = 20;

/// A patch whose key switches between C major and C minor on each bar, with
/// `module` added before or after the Scale and Tuning module. Gives the
/// module, so the caller can set it up, and the Scale module.
fn key_changes(
    parts: &mut EngineParts,
    kind: &'static kudelma_core::ModuleDescriptor,
    module_first: bool,
) -> (ModuleId, ModuleId) {
    let c = &mut parts.controller;
    let early = module_first.then(|| c.add_module(kind).unwrap());
    let scale = c.add_module(&pitch::SCALE).unwrap();
    let bar = c.add_module(&phase::PHASE_TRIGGER).unwrap();
    c.set(scale, param!(pitch::SCALE, "scales"), 2.0).unwrap();
    c.set_data(scale, data_index!(SCALE, "scales"), lanes(&[&MAJOR, &MINOR]))
        .unwrap();
    c.connect_ports(
        bar,
        output!(phase::PHASE_TRIGGER, "trigger"),
        scale,
        input!(pitch::SCALE, "clock"),
    )
    .unwrap();
    let module = early.unwrap_or_else(|| c.add_module(kind).unwrap());
    (module, scale)
}

/// Renders Pitch Math at 2 scale steps from C while the key switches each
/// bar, and the Scale module's `scale` output beside it.
fn moved_by_key(block: usize, math_first: bool, from_scale: bool) -> Vec<f32> {
    let mut parts = engine();
    let (math, scale) = key_changes(&mut parts, &pitch::MATH, math_first);
    let c = &mut parts.controller;
    c.set(math, param!(pitch::MATH, "scale_steps"), 2.0).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    if from_scale {
        c.connect_ports(scale, output!(pitch::SCALE, "scale"), out, input!(io::AUDIO_OUT, "in"))
            .unwrap();
    } else {
        c.connect_ports(math, output!(pitch::MATH, "pitch"), out, input!(io::AUDIO_OUT, "in"))
            .unwrap();
    }
    c.commit().unwrap();
    render(&mut parts, 1_200, block, &[]).0
}

/// Criterion 3: a patch scale switch moves the output on its sample, at
/// block sizes 1, 77, and 512, whether Pitch Math's ID is below or above
/// the Scale and Tuning module's. 2 steps from C are E in C major and Eb in
/// C minor.
#[test]
fn a_key_change_reaches_pitch_math_on_its_sample() {
    for math_first in [true, false] {
        let scale = moved_by_key(1, math_first, true);
        assert!(scale.contains(&0.0) && scale.contains(&0.5), "{scale:?}");
        for block in [1, 77, 512] {
            let moved = moved_by_key(block, math_first, false);
            for frame in SETTLED..moved.len() {
                let expected = if scale[frame] == 0.0 {
                    pitch(400.0)
                } else {
                    pitch(300.0)
                };
                assert!(
                    (moved[frame] - expected).abs() < 1e-7,
                    "frame {frame}, block {block}, math first: {math_first}: {}",
                    moved[frame]
                );
            }
        }
    }
}

/// The patch scale's root changes nothing (note effects, rule 5): the same
/// classes with each of the 12 roots give bit-identical outputs.
#[test]
fn every_root_of_the_patch_scale_moves_alike() {
    let moved = |root: u8| {
        Harness::new(&MATH)
            .frames(300)
            .scale_tables(ScaleTables {
                tuning: Tuning::EQUAL_12,
                scales: ScaleSet::new(&[Scale::from_classes(root, &MAJOR)]).unwrap(),
            })
            .param(param!(MATH, "scale_steps"), -3.0)
            .input(
                input!(MATH, "pitch"),
                Signal::from_fn(|f| (f as f32 * 0.021).sin() * 0.2),
            )
            .check_block_sizes()
            .output(output!(MATH, "pitch"))
            .to_vec()
    };
    let on_c = moved(0);
    for root in 1..12 {
        assert_eq!(moved(root), on_c, "root {root}");
    }
}
