//! The Pitch Quantiser in a patch: it follows the Scale and Tuning module on
//! the trigger's sample, in both modes, falls back to 12 equal chromatic with none, keeps
//! its own scale over the patch tuning, reads its own scale through the
//! controller's data path, and runs one copy per voice
//! (`docs/design/p2-modules.md`, Pitch quantiser; `docs/design/scale-and-tuning.md`).

use crate::common::render;
use kudelma_core::scale::{BuiltIn, Tuning};
use kudelma_core::{
    EngineConfig, EngineParts, ImportedTuning, Lane, ModuleId, OutputRef, Pattern, Registry, SlotData, Step,
    TimeSignature, data_index, input, output, output_index, param,
};
use kudelma_modules::pitch::{QUANTISE, SCALE};
use kudelma_modules::{io, lfo, math, phase, pitch, test_modules, voice};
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
/// bar. Gives the Scale module and the bar trigger.
fn major_and_minor(parts: &mut EngineParts) -> (ModuleId, ModuleId) {
    let c = &mut parts.controller;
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
    (scale, bar)
}

/// A constant at `cents` into a quantiser.
fn fed(parts: &mut EngineParts, quantiser: ModuleId, cents: f64) {
    let c = &mut parts.controller;
    let constant = c.add_module(&math::CONSTANT).unwrap();
    c.set(constant, param!(math::CONSTANT, "value"), pitch(cents)).unwrap();
    c.connect_ports(
        constant,
        output!(math::CONSTANT, "out"),
        quantiser,
        input!(pitch::QUANTISE, "in"),
    )
    .unwrap();
}

/// Renders a patch with the key changing on each bar and a quantiser
/// holding 390 cents, sending the Scale module's `scale` output, or the
/// quantiser's `out`, to the audio output. `quantiser_first` gives the
/// quantiser the lower ID. With `on_trigger`, the quantiser is in On trigger
/// mode and the bar trigger that switches the key also reaches its
/// `trigger`.
fn key_changes(block: usize, quantiser_first: bool, on_trigger: bool, from_scale: bool) -> Vec<f32> {
    let mut parts = engine();
    let early = quantiser_first.then(|| parts.controller.add_module(&pitch::QUANTISE).unwrap());
    let (scale, bar) = major_and_minor(&mut parts);
    let quantiser = early.unwrap_or_else(|| parts.controller.add_module(&pitch::QUANTISE).unwrap());
    fed(&mut parts, quantiser, 390.0);
    let c = &mut parts.controller;
    if on_trigger {
        c.set(quantiser, param!(pitch::QUANTISE, "mode"), 1.0).unwrap();
        c.connect_ports(
            bar,
            output!(phase::SCALE, "trigger"),
            quantiser,
            input!(pitch::QUANTISE, "trigger"),
        )
        .unwrap();
    }
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    if from_scale {
        c.connect_ports(scale, output!(pitch::SCALE, "scale"), out, input!(io::AUDIO_OUT, "in"))
            .unwrap();
        let snapped = OutputRef {
            module: quantiser,
            port: output_index!(QUANTISE, "out"),
        };
        c.add_probe(snapped, kudelma_core::ProbeKind::Meter).unwrap();
    } else {
        c.connect_ports(
            quantiser,
            output!(pitch::QUANTISE, "out"),
            out,
            input!(io::AUDIO_OUT, "in"),
        )
        .unwrap();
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
        let scale = key_changes(1, quantiser_first, false, true);
        // The second of two scales is the phase 1/2.
        assert!(scale.contains(&0.0) && scale.contains(&0.5), "{scale:?}");
        for block in [1, 77, 512] {
            let snapped = key_changes(block, quantiser_first, false, false);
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

/// In On trigger mode, an edge on the sample the key changes uses the new
/// scale (scale-and-tuning.md, a module that reads the scale at moments of
/// its own), at block sizes 1, 77, and 512, whichever module has the lower
/// ID. The bar trigger feeds both the Scale module's `next` and the
/// quantiser's `trigger`, so each edge takes E or Eb as the new key says and
/// holds it to the next. The check starts once the output's cable has faded
/// in, and covers at least two more key changes.
#[test]
fn an_edge_on_the_key_change_sample_uses_the_new_scale() {
    for quantiser_first in [true, false] {
        let scale = key_changes(1, quantiser_first, true, true);
        let changes = (SETTLED..scale.len()).filter(|&i| scale[i] != scale[i - 1]).count();
        assert!(changes >= 2, "{changes}");
        for block in [1, 77, 512] {
            let snapped = key_changes(block, quantiser_first, true, false);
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
    let scale = with_scale.then(|| major_and_minor(&mut parts).0);
    let quantiser = parts.controller.add_module(&pitch::QUANTISE).unwrap();
    fed(&mut parts, quantiser, cents);
    let out = parts.controller.add_module(&io::AUDIO_OUT).unwrap();
    parts
        .controller
        .connect_ports(
            quantiser,
            output!(pitch::QUANTISE, "out"),
            out,
            input!(io::AUDIO_OUT, "in"),
        )
        .unwrap();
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
    let (scale, _) = major_and_minor(&mut parts);
    let quantiser = parts.controller.add_module(&pitch::QUANTISE).unwrap();
    fed(&mut parts, quantiser, 390.0);
    let c = &mut parts.controller;
    c.set(quantiser, param!(pitch::QUANTISE, "scale"), 1.0).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(
        quantiser,
        output!(pitch::QUANTISE, "out"),
        out,
        input!(io::AUDIO_OUT, "in"),
    )
    .unwrap();
    c.commit().unwrap();
    let before = render(&mut parts, 1_200, 77, &[]).0;
    assert!(before[SETTLED..].iter().all(|&x| x == note12(4)));
    let nineteen = BuiltIn::ALL.iter().position(|&t| t == BuiltIn::Equal19).unwrap();
    parts
        .controller
        .set(scale, param!(pitch::SCALE, "tuning"), nineteen as f32)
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
        parts
            .controller
            .set(quantiser, param!(pitch::QUANTISE, "scale"), 1.0)
            .unwrap();
    });
    assert!(chromatic[SETTLED..].iter().all(|&x| x == note12(4)));
    let empty = snapped(390.0, false, |parts, quantiser, _| {
        let c = &mut parts.controller;
        c.set(quantiser, param!(pitch::QUANTISE, "scale"), 1.0).unwrap();
        c.set_data(quantiser, data_index!(QUANTISE, "scale"), lanes(&[&[]]))
            .unwrap();
    });
    assert!(
        empty[SETTLED..].iter().all(|&x| x == pitch(390.0)),
        "{:?}",
        &empty[SETTLED..]
    );
}

/// Renders voice `voice` of a quantiser whose `in` is a two-voice bundle:
/// a 1 Hz LFO on voice 1, and the same LFO 120 cents higher on voice 2. In
/// On trigger mode (`on_trigger`), its `trigger` is a two-voice bundle too:
/// voice 1 fires on each bar, and voice 2, held high from the start, never
/// fires. In Continuous mode the LFO is replaced by 40 cents, so voice 1
/// sits at 40 cents and voice 2 at 160.
fn per_voice(voice: usize, block: usize, on_trigger: bool) -> Vec<f32> {
    let mut parts = engine();
    let c = &mut parts.controller;
    let pitches = c.add_module(&test_modules::VOICES).unwrap();
    c.set(pitches, param!(test_modules::VOICES, "voices"), 2.0).unwrap();
    let quantiser = c.add_module(&pitch::QUANTISE).unwrap();
    c.connect_ports(
        pitches,
        output!(test_modules::VOICES, "out"),
        quantiser,
        input!(pitch::QUANTISE, "in"),
    )
    .unwrap();
    if on_trigger {
        c.set(pitches, param!(test_modules::VOICES, "value"), 0.0).unwrap();
        let lfo = c.add_module(&lfo::LFO).unwrap();
        c.connect_ports(
            lfo,
            output!(lfo::LFO, "out"),
            pitches,
            input!(test_modules::VOICES, "in"),
        )
        .unwrap();
        let bar = c.add_module(&phase::SCALE).unwrap();
        let gates = c.add_module(&test_modules::VOICES).unwrap();
        c.set(gates, param!(test_modules::VOICES, "voices"), 2.0).unwrap();
        c.set(gates, param!(test_modules::VOICES, "value"), 0.0).unwrap();
        c.connect_ports(
            bar,
            output!(phase::SCALE, "trigger"),
            gates,
            input!(test_modules::VOICES, "in"),
        )
        .unwrap();
        // Series lifts voice 2 by 1, so it is high from the start and never
        // rises again; voice 1 keeps the bar triggers.
        let spread = c.add_module(&voice::SPREAD).unwrap();
        c.set(spread, param!(voice::SPREAD, "mode"), 1.0).unwrap();
        // 1.0 is past the range a new Spread starts on, so widen it first.
        crate::common::set_wide(c, spread, param!(voice::SPREAD, "amount"), 1.0);
        c.connect_ports(
            gates,
            output!(test_modules::VOICES, "out"),
            spread,
            input!(voice::SPREAD, "in"),
        )
        .unwrap();
        c.set(quantiser, param!(pitch::QUANTISE, "mode"), 1.0).unwrap();
        c.connect_ports(
            spread,
            output!(voice::SPREAD, "out"),
            quantiser,
            input!(pitch::QUANTISE, "trigger"),
        )
        .unwrap();
    } else {
        c.set(pitches, param!(test_modules::VOICES, "value"), pitch(40.0))
            .unwrap();
    }
    let split = c.add_module(&voice::SPLIT).unwrap();
    c.set(split, param!(voice::SPLIT, "first"), (voice + 1) as f32).unwrap();
    c.connect_ports(
        quantiser,
        output!(pitch::QUANTISE, "out"),
        split,
        input!(voice::SPLIT, "in"),
    )
    .unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(split, output!(voice::SPLIT, "out1"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    render(&mut parts, 1_200, block, &[]).0
}

/// A bundle on `in` and on `trigger` runs one copy per voice (polyphony,
/// rules 4 and 7), at block sizes 1, 77, and 512. Each voice reads its own
/// `in`: in Continuous mode, 40 cents gives C on voice 1 and 160 cents gives
/// D on voice 2, where one shared instance would give one note. Each voice
/// holds on its own edges: in On trigger mode, voice 1 moves only on bar
/// triggers, about 333 frames apart, and voice 2 has no edge and holds its
/// first frame's note throughout.
#[test]
fn each_voice_holds_on_its_own_edges() {
    for block in [1, 77, 512] {
        let c = per_voice(0, block, false);
        let d = per_voice(1, block, false);
        assert!(c[SETTLED..].iter().all(|&x| x == note12(0)), "voice 1, block {block}");
        assert!(d[SETTLED..].iter().all(|&x| x == note12(2)), "voice 2, block {block}");
    }
    let first = per_voice(0, 1, true);
    let second = per_voice(1, 1, true);
    for block in [77, 512] {
        assert_eq!(per_voice(0, block, true), first, "voice 1, block {block}");
        assert_eq!(per_voice(1, block, true), second, "voice 2, block {block}");
    }
    // The output's cable fades in over the first frames.
    let second = &second[SETTLED..];
    assert!(second.iter().all(|&x| x == second[0]), "{second:?}");
    let first = &first[SETTLED..];
    let moves: Vec<usize> = (1..first.len()).filter(|&i| first[i] != first[i - 1]).collect();
    assert!(moves.len() >= 2, "{moves:?}");
    assert!(moves.windows(2).all(|pair| pair[1] - pair[0] >= 300), "{moves:?}");
    assert!(first.iter().any(|&x| x != second[0]));
    let tuning = Tuning::EQUAL_12;
    for x in first.iter().chain(second) {
        let cents = f64::from(*x) * 12_000.0;
        let class = (cents / 100.0).round();
        assert_eq!(
            *x,
            tuning.pitch_of(class.rem_euclid(12.0) as usize, (class / 12.0).floor() as i32)
        );
    }
}

/// A 19-note tuning imported through the controller's data path, with
/// Tuning set to Imported, makes the quantiser snap to its 19 classes, at
/// block sizes 1, 77, and 512. 70 cents is class 1 of 19 equal (63.2 cents),
/// and would be class 1 of 12 equal (100 cents) without it.
#[test]
fn an_imported_tuning_reaches_the_quantiser() {
    let pitches: Vec<String> = (1..=19)
        .map(|k| format!("{:.6}", 1200.0 * f64::from(k) / 19.0))
        .collect();
    let imported = ImportedTuning::new("19 equal", &pitches).expect("reads");
    let expected = imported.tuning().pitch_of(1, 0);
    assert!((f64::from(expected) - 1200.0 / 19.0 / 12_000.0).abs() < 1e-6);
    for block in [1, 77, 512] {
        let mut parts = engine();
        let c = &mut parts.controller;
        let scale = c.add_module(&pitch::SCALE).unwrap();
        let quantiser = c.add_module(&pitch::QUANTISE).unwrap();
        fed(&mut parts, quantiser, 70.0);
        let c = &mut parts.controller;
        let out = c.add_module(&io::AUDIO_OUT).unwrap();
        c.connect_ports(
            quantiser,
            output!(pitch::QUANTISE, "out"),
            out,
            input!(io::AUDIO_OUT, "in"),
        )
        .unwrap();
        c.commit().unwrap();
        let before = render(&mut parts, 100, block, &[]).0;
        assert!(before[SETTLED..].iter().all(|&x| x == note12(1)), "12 equal before");

        let c = &mut parts.controller;
        let slot = data_index!(SCALE, "tuning");
        c.set_data(scale, slot, SlotData::Tuning(Arc::new(imported.clone())))
            .unwrap();
        c.set(scale, param!(pitch::SCALE, "tuning"), BuiltIn::ALL.len() as f32)
            .unwrap();
        c.commit().unwrap();
        let after = render(&mut parts, 1_200, block, &[]).0;
        assert!(after.iter().all(|&x| x == expected), "block {block}: {:?}", &after[..4]);
    }
}

/// A quantiser holding 70 cents beside a Scale and Tuning module that picks
/// Imported, with nothing imported yet. Gives the engine and the Scale
/// module.
fn imported_picked(block: usize) -> (EngineParts, ModuleId) {
    let mut parts = engine();
    let c = &mut parts.controller;
    let scale = c.add_module(&pitch::SCALE).unwrap();
    let quantiser = c.add_module(&pitch::QUANTISE).unwrap();
    fed(&mut parts, quantiser, 70.0);
    let c = &mut parts.controller;
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(
        quantiser,
        output!(pitch::QUANTISE, "out"),
        out,
        input!(io::AUDIO_OUT, "in"),
    )
    .unwrap();
    c.set(scale, param!(pitch::SCALE, "tuning"), BuiltIn::ALL.len() as f32)
        .unwrap();
    c.commit().unwrap();
    let none = render(&mut parts, 100, block, &[]).0;
    assert!(none[SETTLED..].iter().all(|&x| x == note12(1)), "12 equal with none");
    (parts, scale)
}

/// With Imported already picked, a change of the tuning slot alone, with no
/// parameter edit, reaches the quantiser: 19 equal, then a tritave, then
/// nothing, at block sizes 1, 77, and 512. This is the path Clear, its undo,
/// and a second import take (`Controller::set_data_all` rebuilds the scale
/// tables). 70 cents is class 1 of 19 equal, 1/1 of the tritave (its next
/// class is 435 cents), and class 1 of 12 equal once the slot is empty.
#[test]
fn a_tuning_change_alone_reaches_the_quantiser() {
    let nineteen: Vec<String> = (1..=19)
        .map(|k| format!("{:.6}", 1200.0 * f64::from(k) / 19.0))
        .collect();
    let nineteen = ImportedTuning::new("19 equal", &nineteen).expect("reads");
    let tritave = ImportedTuning::new("Tritave", &["9/7", "3/1"]).expect("reads");
    let slot = data_index!(SCALE, "tuning");
    for block in [1, 77, 512] {
        let (mut parts, scale) = imported_picked(block);
        let steps = [
            (
                SlotData::Tuning(Arc::new(nineteen.clone())),
                nineteen.tuning().pitch_of(1, 0),
            ),
            (SlotData::Tuning(Arc::new(tritave.clone())), 0.0),
            (SlotData::Empty, note12(1)),
        ];
        for (data, expected) in steps {
            parts.controller.set_data(scale, slot, data).unwrap();
            parts.controller.commit().unwrap();
            let out = render(&mut parts, 600, block, &[]).0;
            assert!(
                out.iter().all(|&x| x == expected),
                "block {block}, {expected}: {:?}",
                &out[..4]
            );
        }
    }
}

/// An imported tritave tuning (9/7, 3/1) snaps the same in every period from
/// -3 to +3, at block sizes 1, 77, and 512. The expected pitch is worked out
/// here from the ratios, 1200 log2(3^o r) cents, not through `Tuning`.
#[test]
fn an_imported_tritave_snaps_in_every_period() {
    let tritave = ImportedTuning::new("Tritave", &["9/7", "3/1"]).expect("reads");
    let slot = data_index!(SCALE, "tuning");
    for block in [1, 77, 512] {
        for period in -3..=3 {
            for ratio in [1.0, 9.0 / 7.0] {
                let cents = 1200.0 * (3f64.powi(period) * ratio).log2();
                let mut parts = engine();
                let c = &mut parts.controller;
                let scale = c.add_module(&pitch::SCALE).unwrap();
                let quantiser = c.add_module(&pitch::QUANTISE).unwrap();
                // 20 cents above the class: nearer it than any other.
                fed(&mut parts, quantiser, cents + 20.0);
                let c = &mut parts.controller;
                let out = c.add_module(&io::AUDIO_OUT).unwrap();
                c.connect_ports(
                    quantiser,
                    output!(pitch::QUANTISE, "out"),
                    out,
                    input!(io::AUDIO_OUT, "in"),
                )
                .unwrap();
                c.set_data(scale, slot, SlotData::Tuning(Arc::new(tritave.clone())))
                    .unwrap();
                c.set(scale, param!(pitch::SCALE, "tuning"), BuiltIn::ALL.len() as f32)
                    .unwrap();
                c.commit().unwrap();
                let out = render(&mut parts, 100, block, &[]).0;
                let expected = cents / 12_000.0;
                for &x in &out[SETTLED..] {
                    assert!(
                        (f64::from(x) - expected).abs() < 1e-6,
                        "block {block}, period {period}, ratio {ratio}: {x} against {expected}"
                    );
                }
            }
        }
    }
}
