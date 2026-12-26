//! Note Variation acceptance checks (#997). Spec:
//! `docs/design/note-effects.md`, Note variation. Every harness test runs at
//! block sizes 1, 77, and 512.

use crate::common::render;
use kudelma_core::scale::{Scale, ScaleSet, Tuning};
use kudelma_core::{
    EngineConfig, EngineParts, Lane, Pattern, Registry, ScaleTables, SlotData, Step, TimeSignature, data, data_index,
    input, output, param,
};
use kudelma_modules::note::VARIATION;
use kudelma_modules::pitch::SCALE;
use kudelma_modules::{io, math, note, phase, pitch};
use kudelma_test::{Harness, Render, Signal};
use std::sync::Arc;

/// C major's classes in a 12-note tuning.
const MAJOR: [usize; 7] = [0, 2, 4, 5, 7, 9, 11];
/// C minor's classes in a 12-note tuning.
const MINOR: [usize; 7] = [0, 2, 3, 5, 7, 8, 10];

/// The frames of a render.
const FRAMES: usize = 4_000;

/// A pitch from cents, 0.1 per octave.
fn pitch(cents: f64) -> f32 {
    (cents / 12_000.0) as f32
}

/// Twenty notes of 100 frames, one every 200 frames from frame 10.
fn notes() -> Signal {
    Signal::from_fn(|f| if f >= 10 && (f - 10) % 200 < 100 { 1.0 } else { 0.0 })
}

/// A slow pitch wave and a stepped velocity, so a pass-through shows.
fn played(harness: Harness) -> Harness {
    harness
        .frames(FRAMES)
        .input(
            input!(VARIATION, "pitch"),
            Signal::from_fn(|f| (f as f32 * 0.003).sin() * 0.05),
        )
        .input(
            input!(VARIATION, "velocity"),
            Signal::from_fn(|f| 0.4 + (f / 300) as f32 * 0.04),
        )
        .input(input!(VARIATION, "gate"), notes())
}

/// The patch tables of 12 equal with one scale of these classes.
fn tables(classes: &[usize]) -> ScaleTables {
    ScaleTables {
        tuning: Tuning::EQUAL_12,
        scales: ScaleSet::new(&[Scale::from_classes(0, classes)]).unwrap(),
    }
}

/// The rises and falls of a gate: each note's first and one-past-last frame.
fn note_spans(gate: &[f32]) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut start = None;
    for (frame, &x) in gate.iter().enumerate() {
        match (x > 0.5, start) {
            (true, None) => start = Some(frame),
            (false, Some(s)) => {
                spans.push((s, frame));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        spans.push((s, gate.len()));
    }
    spans
}

/// Criterion: as added, the module plays every note on time and at its own
/// pitch, each up to 25% softer, and not all alike.
#[test]
fn the_defaults_only_soften_the_notes() {
    let render = Harness::new(&VARIATION)
        .frames(FRAMES)
        .input(input!(VARIATION, "pitch"), Signal::constant(pitch(400.0)))
        .input(input!(VARIATION, "gate"), notes())
        .check_block_sizes();
    let spans = note_spans(render.output(output!(VARIATION, "gate")));
    let on_time: Vec<(usize, usize)> = (0..20).map(|n| (10 + n * 200, 110 + n * 200)).collect();
    assert_eq!(spans, on_time);
    let pitches = render.output(output!(VARIATION, "pitch"));
    assert!(spans.iter().all(|&(start, _)| pitches[start] == pitch(400.0)));
    let velocities = render.output(output!(VARIATION, "velocity"));
    let played: Vec<f32> = spans.iter().map(|&(start, _)| velocities[start]).collect();
    assert!(played.iter().all(|v| (0.75..=1.0).contains(v)), "{played:?}");
    assert!(played.iter().any(|&v| v != played[0]), "{played:?}");
}

/// Criterion: chance 1 with every amount at 0 is the input, bit for bit.
#[test]
fn every_amount_at_zero_passes_the_notes_through() {
    let render = played(Harness::new(&VARIATION))
        .param(param!(VARIATION, "velocity"), 0.0)
        .check_block_sizes();
    for frame in 0..FRAMES {
        let wave = (frame as f32 * 0.003).sin() * 0.05;
        let velocity = 0.4 + (frame / 300) as f32 * 0.04;
        let on = if frame >= 10 && (frame - 10) % 200 < 100 {
            1.0
        } else {
            0.0
        };
        assert_eq!(
            render.output(output!(VARIATION, "pitch"))[frame].to_bits(),
            wave.to_bits(),
            "pitch {frame}"
        );
        assert_eq!(
            render.output(output!(VARIATION, "velocity"))[frame].to_bits(),
            velocity.to_bits(),
            "velocity {frame}"
        );
        assert_eq!(render.output(output!(VARIATION, "gate"))[frame], on, "gate {frame}");
    }
}

/// Criterion: chance 0 plays nothing, and leaves the pitch and velocity as
/// they are.
#[test]
fn chance_zero_plays_nothing() {
    let render = played(Harness::new(&VARIATION))
        .param(param!(VARIATION, "chance"), 0.0)
        .param(param!(VARIATION, "scale_steps"), 3.0)
        .param(param!(VARIATION, "velocity"), 1.0)
        .check_block_sizes();
    assert!(render.output(output!(VARIATION, "gate")).iter().all(|&x| x == 0.0));
    for frame in 0..FRAMES {
        assert_eq!(
            render.output(output!(VARIATION, "pitch"))[frame],
            (frame as f32 * 0.003).sin() * 0.05
        );
    }
}

/// Renders the notes at a held pitch of E with every amount turned up, at
/// `chance`.
fn varied(chance: f32) -> Render {
    Harness::new(&VARIATION)
        .frames(FRAMES)
        .scale_tables(tables(&MAJOR))
        .param(param!(VARIATION, "chance"), chance)
        .param(param!(VARIATION, "delay"), 0.002)
        .param(param!(VARIATION, "scale_steps"), 2.0)
        .param(param!(VARIATION, "velocity"), 0.5)
        .param(param!(VARIATION, "seed"), 7.0)
        .input(input!(VARIATION, "pitch"), Signal::constant(pitch(400.0)))
        .input(input!(VARIATION, "gate"), notes())
        .check_block_sizes()
}

/// Criterion: changing `chance` keeps the delays, pitches, and velocities
/// of the notes that still play, since every rise draws every number.
#[test]
fn a_lower_chance_keeps_the_notes_that_still_play() {
    // 48 kHz: a delay of 2 ms is up to 96 frames, under the 100-frame gap.
    let all = varied(1.0);
    let some = varied(0.5);
    let every = note_spans(all.output(output!(VARIATION, "gate")));
    let kept = note_spans(some.output(output!(VARIATION, "gate")));
    assert_eq!(every.len(), 20);
    assert!(
        !kept.is_empty() && kept.len() < every.len(),
        "{} of 20 play",
        kept.len()
    );
    for &(start, end) in &kept {
        assert!(every.contains(&(start, end)), "note at {start} to {end}");
        assert_eq!(
            some.output(output!(VARIATION, "pitch"))[start],
            all.output(output!(VARIATION, "pitch"))[start],
            "pitch at {start}"
        );
        assert_eq!(
            some.output(output!(VARIATION, "velocity"))[start],
            all.output(output!(VARIATION, "velocity"))[start]
        );
    }
    // The amounts do something: the notes are late, moved, and softer.
    assert!(every.iter().any(|&(start, _)| (start - 10) % 200 != 0));
    assert!(
        every
            .iter()
            .any(|&(start, _)| all.output(output!(VARIATION, "pitch"))[start] != pitch(400.0))
    );
    assert!(
        every
            .iter()
            .all(|&(start, _)| all.output(output!(VARIATION, "velocity"))[start] <= 1.0)
    );
    assert!(
        every
            .iter()
            .any(|&(start, _)| all.output(output!(VARIATION, "velocity"))[start] < 1.0)
    );
}

/// A moved note lands on the scale, within `scale_steps` of the input:
/// from E in C major, 2 steps reach C, D, E, F, or G.
#[test]
fn moved_notes_stay_on_the_scale() {
    let all = varied(1.0);
    let allowed = [0.0, 200.0, 400.0, 500.0, 700.0].map(pitch);
    for (start, _) in note_spans(all.output(output!(VARIATION, "gate"))) {
        let moved = all.output(output!(VARIATION, "pitch"))[start];
        assert!(allowed.iter().any(|&p| (p - moved).abs() < 1e-7), "{moved} at {start}");
    }
}

/// Criterion: a late note keeps its length.
#[test]
fn a_late_note_keeps_its_length() {
    let all = varied(1.0);
    for (start, end) in note_spans(all.output(output!(VARIATION, "gate"))) {
        assert_eq!(end - start, 100, "note at {start}");
    }
}

/// Criterion: a new rise while a late note sounds gives a one-sample low
/// first. Notes 6 frames apart and late by up to 48 frames (1 ms, the
/// time mapping's floor) overlap often, but no more than 9 wait at once, so
/// none is dropped. Without the low
/// sample two notes would merge into one span, so the output has exactly
/// as many notes as the input.
#[test]
fn a_note_due_while_a_late_one_sounds_gets_a_low_sample() {
    // 250 notes of 5 frames, 6 frames apart, then silence for the late
    // ones to finish.
    let gate = Signal::from_fn(|f| if f < 1_500 && f % 6 < 5 { 1.0 } else { 0.0 });
    let rises = (0..1_500).filter(|f| f % 6 == 0).count();
    let render = Harness::new(&VARIATION)
        .frames(2_000)
        .param(param!(VARIATION, "delay"), 0.001)
        .param(param!(VARIATION, "seed"), 3.0)
        .input(input!(VARIATION, "gate"), gate)
        .check_block_sizes();
    let spans = note_spans(render.output(output!(VARIATION, "gate")));
    assert_eq!(rises, 250);
    assert_eq!(spans.len(), rises, "{spans:?}");
    // Some notes were cut short by a note that fell due.
    assert!(spans.iter().any(|&(start, end)| end - start < 5), "{spans:?}");
}

/// Criterion: two voices of one bundle vary apart, and the same seed plays
/// the same way (each render is checked at three block sizes).
#[test]
fn two_voices_vary_apart() {
    let voice = |v: usize| {
        Harness::new(&VARIATION)
            .frames(FRAMES)
            .voice(v, 2)
            .param(param!(VARIATION, "delay"), 0.002)
            .param(param!(VARIATION, "seed"), 7.0)
            .input(input!(VARIATION, "gate"), notes())
            .check_block_sizes()
    };
    let (one, two) = (voice(1), voice(2));
    assert_ne!(
        note_spans(one.output(output!(VARIATION, "gate"))),
        note_spans(two.output(output!(VARIATION, "gate")))
    );
    assert_eq!(
        note_spans(one.output(output!(VARIATION, "gate"))),
        note_spans(voice(1).output(output!(VARIATION, "gate")))
    );
}

/// `reset` starts the streams again from the seed: the notes after a reset
/// vary as the first notes did.
#[test]
fn reset_starts_the_choices_again() {
    let render = Harness::new(&VARIATION)
        .frames(FRAMES)
        .param(param!(VARIATION, "delay"), 0.002)
        .param(param!(VARIATION, "seed"), 7.0)
        .input(input!(VARIATION, "gate"), notes())
        // Just before the eleventh note's rise at frame 2,010.
        .input(
            input!(VARIATION, "reset"),
            Signal::from_fn(|f| if (2_000..2_005).contains(&f) { 1.0 } else { 0.0 }),
        )
        .check_block_sizes();
    let spans = note_spans(render.output(output!(VARIATION, "gate")));
    let delays: Vec<usize> = spans.iter().map(|&(start, _)| (start - 10) % 200).collect();
    assert_eq!(delays.len(), 20);
    assert_eq!(delays[..10], delays[10..], "{delays:?}");
}

/// A reset on the same frame as a rise acts first (M2 rule 2): the rise
/// draws the first numbers of the seed, so the note after the reset is
/// as late as the first note.
#[test]
fn a_reset_on_a_rise_acts_before_the_draw() {
    let render = Harness::new(&VARIATION)
        .frames(FRAMES)
        .param(param!(VARIATION, "delay"), 0.002)
        .param(param!(VARIATION, "seed"), 7.0)
        .input(input!(VARIATION, "gate"), notes())
        // Rises on the eleventh note's rise, frame 2,010.
        .input(
            input!(VARIATION, "reset"),
            Signal::from_fn(|f| if (2_010..2_015).contains(&f) { 1.0 } else { 0.0 }),
        )
        .check_block_sizes();
    let spans = note_spans(render.output(output!(VARIATION, "gate")));
    let delays: Vec<usize> = spans.iter().map(|&(start, _)| (start - 10) % 200).collect();
    assert_eq!(delays.len(), 20);
    assert_eq!(delays[..10], delays[10..], "{delays:?}");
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

/// Frames a new cable takes to fade in at 1 kHz, and a margin.
const SETTLED: usize = 20;

/// Renders Note Variation at 1 scale step from E, its gate rising on each
/// bar trigger that also switches the key between C major and C minor, and
/// the Scale module's `scale` output beside it.
fn moved_by_key(block: usize, variation_first: bool, from_scale: bool) -> Vec<f32> {
    let mut registry = Registry::new();
    kudelma_modules::register_all(&mut registry).unwrap();
    let config = EngineConfig {
        output_safety: kudelma_core::OutputSafety::Off,
        ..EngineConfig::with_sample_rate(1_000.0)
    };
    let mut parts: EngineParts = kudelma_core::create_engine(Arc::new(registry), config);
    let c = &mut parts.controller;
    c.set_time_signature(TimeSignature::new(1, 4)).unwrap();
    c.set_tempo(180.0).unwrap();
    c.set_running(true).unwrap();
    let early = variation_first.then(|| c.add_module(&note::VARIATION).unwrap());
    let scale = c.add_module(&pitch::SCALE).unwrap();
    let bar = c.add_module(&phase::SCALE).unwrap();
    c.set(scale, param!(pitch::SCALE, "scales"), 2.0).unwrap();
    c.set_data(scale, data_index!(SCALE, "scales"), lanes(&[&MAJOR, &MINOR]))
        .unwrap();
    c.connect_ports(
        bar,
        output!(phase::SCALE, "trigger"),
        scale,
        input!(pitch::SCALE, "trigger"),
    )
    .unwrap();
    let variation = early.unwrap_or_else(|| c.add_module(&note::VARIATION).unwrap());
    c.set(variation, param!(note::VARIATION, "scale_steps"), 1.0).unwrap();
    c.connect_ports(
        bar,
        output!(phase::SCALE, "trigger"),
        variation,
        input!(note::VARIATION, "gate"),
    )
    .unwrap();
    let constant = c.add_module(&math::CONSTANT).unwrap();
    c.set(constant, param!(math::CONSTANT, "value"), pitch(400.0)).unwrap();
    c.connect_ports(
        constant,
        output!(math::CONSTANT, "out"),
        variation,
        input!(note::VARIATION, "pitch"),
    )
    .unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    if from_scale {
        c.connect_ports(scale, output!(pitch::SCALE, "scale"), out, input!(io::AUDIO_OUT, "in"))
            .unwrap();
    } else {
        c.connect_ports(
            variation,
            output!(note::VARIATION, "pitch"),
            out,
            input!(io::AUDIO_OUT, "in"),
        )
        .unwrap();
    }
    c.commit().unwrap();
    render(&mut parts, 12_000, block, &[]).0
}

/// Criterion: a patch scale switch reaches Note Variation on its sample, at
/// block sizes 1, 77, and 512, whether its ID is below or above the Scale
/// and Tuning module's. Each note rises on the switch, so its move uses the
/// new key: 1 step from E is D, E, or F in C major, and from E (Eb bent up
/// 100 cents) is D, E, or F, each 100 cents up, in C minor.
#[test]
fn a_key_change_reaches_note_variation_on_its_sample() {
    let major = [200.0, 400.0, 500.0].map(pitch);
    let minor = [300.0, 400.0, 600.0].map(pitch);
    for variation_first in [true, false] {
        let scale = moved_by_key(1, variation_first, true);
        for block in [1, 77, 512] {
            let moved = moved_by_key(block, variation_first, false);
            let mut seen = [false; 2];
            for frame in SETTLED..moved.len() {
                let (allowed, key) = if scale[frame] == 0.0 { (&major, 0) } else { (&minor, 1) };
                assert!(
                    allowed.iter().any(|&p| (p - moved[frame]).abs() < 1e-7),
                    "frame {frame}, block {block}, first: {variation_first}: {}",
                    moved[frame]
                );
                seen[key] |= moved[frame] != pitch(400.0);
            }
            assert_eq!(seen, [true, true], "both keys moved a note");
        }
    }
}

/// With `scale` Own, the slot's scale is used and the patch scale is not:
/// an own scale of C alone moves E by whole octaves, where the patch's C
/// major would give D or F.
#[test]
fn own_uses_the_slot_and_not_the_patch_scale() {
    let render = Harness::new(&VARIATION)
        .frames(FRAMES)
        .scale_tables(tables(&MAJOR))
        .param(param!(VARIATION, "scale"), 1.0)
        .data(data!(VARIATION, "scale"), lanes(&[&[0]]))
        .param(param!(VARIATION, "scale_steps"), 1.0)
        .param(param!(VARIATION, "seed"), 5.0)
        .input(input!(VARIATION, "pitch"), Signal::constant(pitch(400.0)))
        .input(input!(VARIATION, "gate"), notes())
        .check_block_sizes();
    let allowed = [-800.0, 400.0, 1_600.0].map(pitch);
    let starts: Vec<usize> = note_spans(render.output(output!(VARIATION, "gate")))
        .iter()
        .map(|&(s, _)| s)
        .collect();
    assert_eq!(starts.len(), 20);
    for &start in &starts {
        let moved = render.output(output!(VARIATION, "pitch"))[start];
        assert!(allowed.iter().any(|&p| (p - moved).abs() < 1e-7), "{moved} at {start}");
    }
    assert!(
        starts
            .iter()
            .any(|&s| render.output(output!(VARIATION, "pitch"))[s] != pitch(400.0))
    );
}

/// Renders a burst of 100 one-frame notes, then five later notes, with the
/// delay at 50 ms, or at 0 during the burst when `burst_on_time` is set.
fn burst_then_notes(burst_on_time: bool) -> Render {
    let gate = Signal::from_fn(|f| {
        let burst = f < 200 && f % 2 == 0;
        let later = (5_000..7_000).contains(&f) && (f - 5_000) % 400 < 100;
        if burst || later { 1.0 } else { 0.0 }
    });
    let mut harness = Harness::new(&VARIATION)
        .frames(10_000)
        .param(param!(VARIATION, "delay"), if burst_on_time { 0.0 } else { 0.05 })
        .param(param!(VARIATION, "seed"), 9.0)
        .input(input!(VARIATION, "gate"), gate);
    if burst_on_time {
        harness = harness.param_at(0.05, param!(VARIATION, "delay"), 0.05);
    }
    harness.check_block_sizes()
}

/// At most 32 notes wait at once: a burst of 100 late notes drops some,
/// with no panic, and every dropped rise still draws its numbers, so the
/// notes after the burst play as they do when no note was dropped.
#[test]
fn a_full_queue_drops_the_note_but_keeps_its_draws() {
    let full = burst_then_notes(false);
    let on_time = burst_then_notes(true);
    let burst = |render: &Render| note_spans(&render.output(output!(VARIATION, "gate"))[..4_900]).len();
    assert_eq!(burst(&on_time), 100);
    let played = burst(&full);
    assert!((32..100).contains(&played), "{played} of 100 burst notes play");
    assert_eq!(
        &full.output(output!(VARIATION, "gate"))[4_900..],
        &on_time.output(output!(VARIATION, "gate"))[4_900..]
    );
    assert!(full.output(output!(VARIATION, "gate"))[4_900..].contains(&1.0));
}

/// `reset` restarts the streams but does not end a note that sounds.
#[test]
fn reset_does_not_end_a_note() {
    let render = Harness::new(&VARIATION)
        .frames(1_000)
        .input(
            input!(VARIATION, "gate"),
            Signal::from_fn(|f| if (10..900).contains(&f) { 1.0 } else { 0.0 }),
        )
        .input(
            input!(VARIATION, "reset"),
            Signal::from_fn(|f| if (400..410).contains(&f) { 1.0 } else { 0.0 }),
        )
        .check_block_sizes();
    assert_eq!(note_spans(render.output(output!(VARIATION, "gate"))), vec![(10, 900)]);
}

/// Before a late note plays, the pitch output already carries its move
/// from the frame its input rose.
#[test]
fn the_pitch_moves_before_a_late_note_starts() {
    let mut checked = 0;
    for seed in 1..=20 {
        let render = Harness::new(&VARIATION)
            .frames(400)
            .scale_tables(tables(&MAJOR))
            .param(param!(VARIATION, "delay"), 0.004)
            .param(param!(VARIATION, "scale_steps"), 2.0)
            .param(param!(VARIATION, "seed"), seed as f32)
            .input(input!(VARIATION, "pitch"), Signal::constant(pitch(400.0)))
            .input(
                input!(VARIATION, "gate"),
                Signal::from_fn(|f| if (10..110).contains(&f) { 1.0 } else { 0.0 }),
            )
            .check_block_sizes();
        let [(start, _)] = note_spans(render.output(output!(VARIATION, "gate")))[..] else {
            panic!("one note");
        };
        let out = render.output(output!(VARIATION, "pitch"));
        assert_eq!(out[10], out[start], "seed {seed}");
        assert_eq!(out[9], pitch(400.0));
        if start > 10 && out[start] != pitch(400.0) {
            checked += 1;
        }
    }
    assert!(checked > 0, "no seed gave a late, moved note");
}

/// A non-finite pitch or velocity keeps its last finite value, and a
/// non-finite amount reads its default (rule 6).
#[test]
fn a_non_finite_value_keeps_the_last_finite_one() {
    let render = Harness::new(&VARIATION)
        .frames(200)
        .input(
            input!(VARIATION, "pitch"),
            Signal::from_fn(|f| if f < 100 { 0.25 } else { f32::NAN }),
        )
        .input(
            input!(VARIATION, "velocity"),
            Signal::from_fn(|f| if f < 100 { 0.5 } else { f32::INFINITY }),
        )
        .input(
            input!(VARIATION, "gate"),
            Signal::from_fn(|f| if (10..150).contains(&f) { 1.0 } else { 0.0 }),
        )
        .param(param!(VARIATION, "velocity"), 0.0)
        .check_block_sizes();
    assert!(render.output(output!(VARIATION, "pitch")).iter().all(|&x| x == 0.25));
    assert!(render.output(output!(VARIATION, "velocity")).iter().all(|&x| x == 0.5));
}

/// The patch scale's root changes nothing (rule 5): the same classes with
/// each of the 12 roots give bit-identical outputs.
#[test]
fn every_root_of_the_patch_scale_moves_alike() {
    let moved = |root: u8| {
        Harness::new(&VARIATION)
            .frames(FRAMES)
            .scale_tables(ScaleTables {
                tuning: Tuning::EQUAL_12,
                scales: ScaleSet::new(&[Scale::from_classes(root, &MAJOR)]).unwrap(),
            })
            .param(param!(VARIATION, "scale_steps"), 3.0)
            .param(param!(VARIATION, "seed"), 4.0)
            .input(
                input!(VARIATION, "pitch"),
                Signal::from_fn(|f| (f as f32 * 0.003).sin() * 0.05),
            )
            .input(input!(VARIATION, "gate"), notes())
            .check_block_sizes()
            .output(output!(VARIATION, "pitch"))
            .to_vec()
    };
    let on_c = moved(0);
    assert!(
        on_c.iter()
            .enumerate()
            .any(|(f, &x)| x != (f as f32 * 0.003).sin() * 0.05)
    );
    for root in 1..12 {
        assert_eq!(moved(root), on_c, "root {root}");
    }
}
