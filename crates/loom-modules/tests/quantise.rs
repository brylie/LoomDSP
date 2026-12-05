//! The Pitch Quantiser in a patch: it follows the Scale and Tuning module on
//! the trigger's sample, falls back to 12 equal chromatic with none, keeps
//! its own scale over the patch tuning, reads its own scale through the
//! controller's data path, and runs one copy per voice
//! (`docs/design/p2-modules.md`, Pitch quantiser; `docs/design/scale-and-tuning.md`).

use crate::common::render;
use loom_core::scale::{BuiltIn, Tuning};
use loom_core::{
    EngineConfig, EngineParts, Lane, ModuleId, OutputRef, Pattern, Registry, SlotData, Step, TimeSignature,
};
use loom_modules::pitch::{QUANTISE, SCALE};
use std::sync::Arc;

/// C major's classes in a 12-note tuning.
const MAJOR: [usize; 7] = [0, 2, 4, 5, 7, 9, 11];
/// C minor's classes in a 12-note tuning.
const MINOR: [usize; 7] = [0, 2, 3, 5, 7, 8, 10];

/// Frames a new cable takes to fade in at 1 kHz, and a margin.
const SETTLED: usize = 20;

/// A pitch from cents.
fn pitch(cents: f64) -> f32 {
    (cents / 12_000.0) as f32
}

/// The 12-equal pitch of `class` in octave 0.
fn note12(class: usize) -> f32 {
    Tuning::EQUAL_12.pitch_of(class, 0)
}

/// An engine at 1 kHz with output safety off and the `test.` modules, running one beat to the bar
/// at 180 BPM, so a bar trigger fires about every 333 frames.
fn engine() -> EngineParts {
    let mut registry = Registry::new();
    loom_modules::register_all(&mut registry).unwrap();
    loom_modules::test_modules::register(&mut registry).unwrap();
    let config = EngineConfig {
        output_safety: loom_core::OutputSafety::Off,
        ..EngineConfig::with_sample_rate(1_000.0)
    };
    let mut parts = loom_core::create_engine(Arc::new(registry), config);
    let c = &mut parts.controller;
    c.set_time_signature(TimeSignature::new(1, 4)).unwrap();
    c.set_tempo(180.0).unwrap();
    c.set_running(true).unwrap();
    parts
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

/// A Scale and Tuning module switching between C major and C minor on each
/// bar.
fn major_and_minor(parts: &mut EngineParts) -> ModuleId {
    let c = &mut parts.controller;
    let scale = c.add_module("loom.pitch.scale").unwrap();
    let bar = c.add_module("loom.phase.trigger").unwrap();
    c.set_param_named(scale, "scales", 2.0).unwrap();
    c.set_data(scale, SCALE.data_index("scales").unwrap(), lanes(&[&MAJOR, &MINOR]))
        .unwrap();
    c.connect_named(bar, "trigger", scale, "next").unwrap();
    scale
}

/// A constant at `cents` into a quantiser.
fn fed(parts: &mut EngineParts, quantiser: ModuleId, cents: f64) {
    let c = &mut parts.controller;
    let constant = c.add_module("loom.math.constant").unwrap();
    c.set_param_named(constant, "value", pitch(cents)).unwrap();
    c.connect_named(constant, "out", quantiser, "in").unwrap();
}

/// Renders a patch with the key changing on each bar and a quantiser
/// holding 390 cents, sending the Scale module's `scale` output, or the
/// quantiser's `out`, to the audio output. `quantiser_first` gives the
/// quantiser the lower ID.
fn key_changes(block: usize, quantiser_first: bool, from_scale: bool) -> Vec<f32> {
    let mut parts = engine();
    let early = quantiser_first.then(|| parts.controller.add_module("loom.pitch.quantise").unwrap());
    let scale = major_and_minor(&mut parts);
    let quantiser = early.unwrap_or_else(|| parts.controller.add_module("loom.pitch.quantise").unwrap());
    fed(&mut parts, quantiser, 390.0);
    let c = &mut parts.controller;
    let out = c.add_module("loom.io.audio-out").unwrap();
    if from_scale {
        c.connect_named(scale, "scale", out, "in").unwrap();
        let snapped = OutputRef {
            module: quantiser,
            port: QUANTISE.output_index("out").unwrap(),
        };
        c.add_probe(snapped, loom_core::ProbeKind::Meter).unwrap();
    } else {
        c.connect_named(quantiser, "out", out, "in").unwrap();
    }
    c.commit().unwrap();
    render(&mut parts, 1_200, block, &[]).0
}

/// Scale and tuning criteria 3 and 4: a `next` trigger switches the key, and
/// the quantiser uses the new scale on the same sample, at block sizes 1,
/// 77, and 512, whether its ID is below or above the Scale and Tuning
/// module's. 390 cents is E in C major and Eb in C minor.
#[test]
fn a_key_change_reaches_the_quantiser_on_the_trigger_sample() {
    for quantiser_first in [true, false] {
        let scale = key_changes(1, quantiser_first, true);
        assert!(scale.contains(&0.0) && scale.contains(&1.0), "{scale:?}");
        for block in [1, 77, 512] {
            let snapped = key_changes(block, quantiser_first, false);
            for frame in SETTLED..snapped.len() {
                let expected = if scale[frame] == 0.0 { note12(4) } else { note12(3) };
                assert_eq!(
                    snapped[frame], expected,
                    "frame {frame}, block {block}, quantiser first: {quantiser_first}"
                );
            }
        }
    }
}

/// Renders 64 frames of a quantiser holding `cents`, set by `setup`, with an
/// optional Scale and Tuning module, and gives its output.
fn snapped(cents: f64, with_scale: bool, setup: impl FnOnce(&mut EngineParts, ModuleId, Option<ModuleId>)) -> Vec<f32> {
    let mut parts = engine();
    let scale = with_scale.then(|| major_and_minor(&mut parts));
    let quantiser = parts.controller.add_module("loom.pitch.quantise").unwrap();
    fed(&mut parts, quantiser, cents);
    let out = parts.controller.add_module("loom.io.audio-out").unwrap();
    parts.controller.connect_named(quantiser, "out", out, "in").unwrap();
    setup(&mut parts, quantiser, scale);
    parts.controller.commit().unwrap();
    render(&mut parts, 64, 64, &[]).0
}

/// Scale and tuning criterion 7: with no Scale and Tuning module the patch
/// is 12 equal, chromatic, so 110 cents snaps to C#.
#[test]
fn with_no_scale_module_the_quantiser_is_chromatic_in_12_equal() {
    let out = snapped(110.0, false, |_, _, _| {});
    assert!(out[SETTLED..].iter().all(|&x| x == note12(1)), "{:?}", &out[SETTLED..]);
}

/// Scale and tuning criterion 8: a quantiser set to Own ignores the patch's
/// key change, but follows the patch tuning. With every class in, 390 cents
/// is E in 12 equal through both keys, and class 6 of 19 equal (about
/// 378.95 cents) once the patch tuning is 19 equal.
#[test]
fn own_ignores_the_key_but_follows_the_tuning() {
    let mut parts = engine();
    let scale = major_and_minor(&mut parts);
    let quantiser = parts.controller.add_module("loom.pitch.quantise").unwrap();
    fed(&mut parts, quantiser, 390.0);
    let c = &mut parts.controller;
    c.set_param_named(quantiser, "scale", 1.0).unwrap();
    let out = c.add_module("loom.io.audio-out").unwrap();
    c.connect_named(quantiser, "out", out, "in").unwrap();
    c.commit().unwrap();
    let before = render(&mut parts, 1_200, 77, &[]).0;
    assert!(before[SETTLED..].iter().all(|&x| x == note12(4)));
    let nineteen = BuiltIn::ALL.iter().position(|&t| t == BuiltIn::Equal19).unwrap();
    parts
        .controller
        .set_param_named(scale, "tuning", nineteen as f32)
        .unwrap();
    parts.controller.commit().unwrap();
    let after = render(&mut parts, 64, 64, &[]).0;
    let expected = BuiltIn::Equal19.tuning().pitch_of(6, 0);
    assert!(
        after[SETTLED..].iter().all(|&x| x == expected),
        "{:?}",
        &after[SETTLED..]
    );
}

/// The own scale through the controller's data path: a slot never set has
/// every class in, so 390 cents is E; a lane with every cell off is an
/// empty scale, which passes the input through.
#[test]
fn an_all_off_own_lane_set_through_the_controller_passes_the_input() {
    let chromatic = snapped(390.0, false, |parts, quantiser, _| {
        parts.controller.set_param_named(quantiser, "scale", 1.0).unwrap();
    });
    assert!(chromatic[SETTLED..].iter().all(|&x| x == note12(4)));
    let empty = snapped(390.0, false, |parts, quantiser, _| {
        let c = &mut parts.controller;
        c.set_param_named(quantiser, "scale", 1.0).unwrap();
        c.set_data(quantiser, QUANTISE.data_index("scale").unwrap(), lanes(&[&[]]))
            .unwrap();
    });
    assert!(
        empty[SETTLED..].iter().all(|&x| x == pitch(390.0)),
        "{:?}",
        &empty[SETTLED..]
    );
}

/// Renders voice `voice` of a quantiser in On trigger mode whose `trigger`
/// is a two-voice bundle: voice 1 fires on each bar, and voice 2, held high
/// from the start, never fires. Its input, a 1 Hz LFO, is one
/// voice, so every copy reads it.
fn per_voice(voice: usize, block: usize) -> Vec<f32> {
    let mut parts = engine();
    let c = &mut parts.controller;
    let bar = c.add_module("loom.phase.trigger").unwrap();
    let lfo = c.add_module("loom.mod.lfo").unwrap();
    let gates = c.add_module("test.voices").unwrap();
    c.set_param_named(gates, "voices", 2.0).unwrap();
    c.set_param_named(gates, "value", 0.0).unwrap();
    c.connect_named(bar, "trigger", gates, "in").unwrap();
    // Series lifts voice 2 by 1, so it is high from the start and never
    // rises again; voice 1 keeps the bar triggers.
    let spread = c.add_module("loom.voice.spread").unwrap();
    c.set_param_named(spread, "mode", 1.0).unwrap();
    c.set_param_named(spread, "amount", 1.0).unwrap();
    c.connect_named(gates, "out", spread, "in").unwrap();
    let quantiser = c.add_module("loom.pitch.quantise").unwrap();
    c.set_param_named(quantiser, "mode", 1.0).unwrap();
    c.connect_named(lfo, "out", quantiser, "in").unwrap();
    c.connect_named(spread, "out", quantiser, "trigger").unwrap();
    let split = c.add_module("loom.voice.split").unwrap();
    c.set_param_named(split, "first", (voice + 1) as f32).unwrap();
    c.connect_named(quantiser, "out", split, "in").unwrap();
    let out = c.add_module("loom.io.audio-out").unwrap();
    c.connect_named(split, "out1", out, "in").unwrap();
    c.commit().unwrap();
    render(&mut parts, 1_200, block, &[]).0
}

/// A bundle on `trigger` runs one copy per voice (polyphony, rules 4 and
/// 7): each voice holds the input on its own edges, at block sizes 1, 77,
/// and 512. Voice 1 moves only on bar triggers, about 333 frames apart;
/// voice 2 has no edge and holds its first frame's note throughout.
#[test]
fn each_voice_holds_on_its_own_edges() {
    let first = per_voice(0, 1);
    let second = per_voice(1, 1);
    for block in [77, 512] {
        assert_eq!(per_voice(0, block), first, "voice 1, block {block}");
        assert_eq!(per_voice(1, block), second, "voice 2, block {block}");
    }
    assert!(second.iter().all(|&x| x == second[0]), "{second:?}");
    let moves: Vec<usize> = (1..first.len()).filter(|&i| first[i] != first[i - 1]).collect();
    assert!(moves.len() >= 2, "{moves:?}");
    assert!(moves.windows(2).all(|pair| pair[1] - pair[0] >= 300), "{moves:?}");
    assert!(first.iter().any(|&x| x != second[0]));
    let tuning = Tuning::EQUAL_12;
    for x in first.iter().chain(&second) {
        let cents = f64::from(*x) * 12_000.0;
        let class = (cents / 100.0).round();
        assert_eq!(
            *x,
            tuning.pitch_of(class.rem_euclid(12.0) as usize, (class / 12.0).floor() as i32)
        );
    }
}
