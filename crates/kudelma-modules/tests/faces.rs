//! The module side of the response curve faces (module-faces.md): the
//! `cutoff` display value the live curve and the band read, and each face's magnitude against
//! the sound.

use crate::common;

use common::*;
use kudelma_core::{
    DisplayKey, EngineConfig, EngineParts, FaceDraw, InputKey, ModuleDescriptor, ModuleId, ParamKey, input, output,
    param,
};
use kudelma_modules::filter::{
    CROSSOVER, LADDER, ONEPOLE, SVF, all_pass_stage::ALL_PASS_STAGE, comb::COMB, slope::SLOPE,
};
use kudelma_modules::{
    acoustic, clock, display, distort, env, eq, filter, fx, gate, io, level, lfo, logic, math, note, osc, phase, pitch,
    rand, time, transport, ui, voice,
};

/// What [`filter_with_a_ramp`] wires on one filter: its cutoff knob, its
/// cutoff and audio inputs, and its `cutoff` display value.
#[derive(Clone, Copy)]
struct Filter {
    cutoff: ParamKey,
    cutoff_in: InputKey,
    input: InputKey,
    display: DisplayKey,
}

/// The [`Filter`] keys of filter `$d`.
macro_rules! filter {
    ($d:path) => {
        filter!($d, "cutoff")
    };
    ($d:path, $cutoff:literal) => {
        Filter {
            cutoff: kudelma_core::param!($d, $cutoff),
            cutoff_in: kudelma_core::input!($d, $cutoff),
            input: kudelma_core::input!($d, "in"),
            display: kudelma_core::display!($d, $cutoff),
        }
    };
}

/// An engine with `filter` fed a sine, its cutoff knob at `cutoff`, and a
/// moving modulator on its cutoff input: a saw, scaled to a twentieth,
/// so the cutoff ramps up and down an octave around the knob. Returns the
/// engine and the filter.
fn filter_with_a_ramp(filter: Filter, cutoff: f32) -> (EngineParts, ModuleId) {
    let descriptor = filter.cutoff.descriptor();
    let mut parts =
        kudelma_core::create_engine(kudelma_modules::registry(), EngineConfig::with_sample_rate(SAMPLE_RATE));
    let c = &mut parts.controller;
    let module = c.add_module(descriptor).unwrap();
    let ramp = c.add_module(&osc::OSCILLATOR).unwrap();
    c.set(ramp, param!(osc::OSCILLATOR, "shape"), 2.0).unwrap(); // Saw
    let scale = c.add_module(&level::SCALE).unwrap();
    let sine = c.add_module(&osc::OSCILLATOR).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.set(scale, param!(level::SCALE, "depth"), 0.05).unwrap();
    c.set(module, filter.cutoff, cutoff).unwrap();
    c.connect_ports(ramp, output!(osc::OSCILLATOR, "out"), scale, input!(level::SCALE, "in"))
        .unwrap();
    c.connect_ports(scale, output!(level::SCALE, "out"), module, filter.cutoff_in)
        .unwrap();
    c.connect_ports(sine, output!(osc::OSCILLATOR, "out"), module, filter.input)
        .unwrap();
    let output = descriptor.output_keys().next().expect("a filter has an output");
    c.connect_ports(module, output, out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    (parts, module)
}

/// Multimode Filter, Ladder, Gentle Filter, and Slope Filter publish `cutoff`, and Comb Filter
/// and All-Pass Stage their `frequency`: the cutoff the last sample used, after the cutoff input. With the cutoff moving under a ramp, the
/// value is the same bits at block sizes 1, 77, and 512, and lies within the
/// octave around the knob (module-faces.md, The band; hard rule 2).
#[test]
fn a_filter_publishes_the_cutoff_it_uses() {
    for filter in [
        filter!(SVF),
        filter!(LADDER),
        filter!(ONEPOLE),
        filter!(SLOPE),
        filter!(COMB, "frequency"),
        filter!(ALL_PASS_STAGE, "frequency"),
    ] {
        let id = filter.cutoff.descriptor().id;
        let mut seen = Vec::new();
        for block in [1, 77, 512] {
            let (mut parts, module) = filter_with_a_ramp(filter, 700.0);
            let index = display_index(&parts, module, filter.display);
            render(&mut parts, 4_001, block, &[]);
            let value = parts.controller.display(module, index).expect("a display value");
            assert!((349.0..=1_401.0).contains(&value), "{id} at block {block}: {value}");
            assert_ne!(value, 700.0, "{id}: the ramp moves it off the knob");
            seen.push(value.to_bits());
        }
        assert!(seen.windows(2).all(|w| w[0] == w[1]), "{id}: {seen:?}");
    }
}

/// Comb Filter publishes the feedback its last sample used, the knob's plus
/// the input's, held at the ends of its range, at every block size
/// (module-faces.md, The live curve; hard rule 2).
#[test]
fn the_comb_publishes_the_feedback_it_uses() {
    for (added, used) in [(-1.0, -0.1), (0.05, 0.95), (1.0, 1.0)] {
        for block in [1, 77, 512] {
            let mut parts =
                kudelma_core::create_engine(kudelma_modules::registry(), EngineConfig::with_sample_rate(SAMPLE_RATE));
            let c = &mut parts.controller;
            let comb = c.add_module(&COMB).unwrap();
            let constant = c.add_module(&math::CONSTANT).unwrap();
            c.set(constant, param!(math::CONSTANT, "value"), added).unwrap();
            c.connect_ports(constant, output!(math::CONSTANT, "out"), comb, input!(COMB, "feedback"))
                .unwrap();
            c.commit().unwrap();
            let index = display_index(&parts, comb, kudelma_core::display!(COMB, "feedback"));
            render(&mut parts, 4_001, block, &[]);
            let value = parts.controller.display(comb, index).expect("a display value");
            assert!((value - used).abs() < 1e-3, "{added} at block {block}: {value}");
        }
    }
}

/// Each face's magnitude, for each response its module draws, matches a
/// quiet sine measured through the module, within 0.2 dB where the response
/// is above -40 dB: the face draws what the module does.
/// One case of [`each_face_draws_what_its_module_does`]: the module, its
/// audio input, and the settings to measure at.
type FaceCase = (&'static ModuleDescriptor, InputKey, &'static [(ParamKey, f32)]);

#[test]
fn each_face_draws_what_its_module_does() {
    use kudelma_core::{input, param};
    let cases: [FaceCase; 9] = [
        (
            &SVF,
            input!(SVF, "in"),
            &[(param!(SVF, "cutoff"), 800.0), (param!(SVF, "resonance"), 0.6)],
        ),
        (&ONEPOLE, input!(ONEPOLE, "in"), &[(param!(ONEPOLE, "cutoff"), 300.0)]),
        (
            &LADDER,
            input!(LADDER, "in"),
            &[
                (param!(LADDER, "cutoff"), 900.0),
                (param!(LADDER, "resonance"), 0.5),
                (param!(LADDER, "slope"), 1.0),
            ],
        ),
        (
            &CROSSOVER,
            input!(CROSSOVER, "in"),
            &[
                (param!(CROSSOVER, "low_split"), 250.0),
                (param!(CROSSOVER, "high_split"), 3_000.0),
            ],
        ),
        (
            &SLOPE,
            input!(SLOPE, "in"),
            &[
                (param!(SLOPE, "response"), 0.0),
                (param!(SLOPE, "slope"), 3.0),
                (param!(SLOPE, "cutoff"), 1_000.0),
            ],
        ),
        (
            &SLOPE,
            input!(SLOPE, "in"),
            &[
                (param!(SLOPE, "response"), 1.0),
                (param!(SLOPE, "slope"), 0.0),
                (param!(SLOPE, "cutoff"), 500.0),
            ],
        ),
        (
            &COMB,
            input!(COMB, "in"),
            &[
                (param!(COMB, "form"), 0.0),
                (param!(COMB, "frequency"), 200.0),
                (param!(COMB, "feedback"), 0.8),
                (param!(COMB, "damping"), 0.3),
            ],
        ),
        (
            &COMB,
            input!(COMB, "in"),
            &[
                (param!(COMB, "form"), 0.0),
                (param!(COMB, "frequency"), 300.0),
                (param!(COMB, "feedback"), -0.6),
                (param!(COMB, "damping"), 0.0),
            ],
        ),
        (
            &COMB,
            input!(COMB, "in"),
            &[
                (param!(COMB, "form"), 1.0),
                (param!(COMB, "frequency"), 700.0),
                (param!(COMB, "depth"), 0.7),
                (param!(COMB, "damping"), 0.2),
            ],
        ),
    ];
    let mut compared = 0;
    for (descriptor, input, settings) in cases {
        let (_, face) = descriptor.face().expect("a face");
        let FaceDraw::ResponseCurve {
            responses, magnitude, ..
        } = face.draws
        else {
            panic!("{} computes its curve", descriptor.id);
        };
        let params: Vec<f32> = descriptor
            .param_keys()
            .map(|key| {
                settings
                    .iter()
                    .find(|(changed, _)| *changed == key)
                    .map_or(key.spec().default, |(_, v)| *v)
            })
            .collect();
        for (index, output) in responses.iter().enumerate() {
            for hz in [60.0f32, 400.0, 1_200.0, 6_000.0] {
                let drawn = magnitude(&params, index, hz, SAMPLE_RATE);
                // NaN, a response not there in this mode, is skipped too.
                if drawn.is_nan() || drawn <= -40.0 {
                    continue;
                }
                let step = std::f32::consts::TAU * hz / SAMPLE_RATE;
                let mut harness = kudelma_test::Harness::new(descriptor).seconds(0.5).input(
                    input,
                    kudelma_test::Signal::from_fn(move |f| 0.01 * (f as f32 * step).sin()),
                );
                for (key, value) in descriptor.param_keys().zip(&params) {
                    harness = harness.param(key, *value);
                }
                let render = harness.render();
                // The face names its responses by output name, as data.
                let key = descriptor
                    .output_keys()
                    .find(|key| key.name() == *output)
                    .expect("a face names its own outputs");
                let out = render.output(key);
                let tail = &out[out.len() - 12_000..];
                let power: f32 = tail.iter().map(|x| x * x).sum::<f32>() / tail.len() as f32;
                // A sine of amplitude 0.01 has a power of 0.00005.
                let heard = 10.0 * (power / 0.000_05).log10();
                assert!(
                    (heard - drawn).abs() < 0.2,
                    "{} {output} at {hz} Hz: heard {heard}, drawn {drawn}",
                    descriptor.id
                );
                compared += 1;
            }
        }
    }
    assert!(compared >= 42, "only {compared} comparisons ran");
}

/// Every face's magnitude gives a number or NaN, never a panic, for a
/// parameter that is NaN or zero, and every response of every mode at
/// once, so a broken value in a patch cannot stop the face drawing.
#[test]
fn a_faces_magnitude_survives_nan_and_zero() {
    for descriptor in kudelma_modules::registry().iter() {
        let Some((_, face)) = descriptor.face() else { continue };
        let FaceDraw::ResponseCurve {
            responses, magnitude, ..
        } = face.draws
        else {
            continue;
        };
        for bad in [f32::NAN, 0.0] {
            let params = vec![bad; descriptor.params.len()];
            for index in 0..responses.len() {
                for hz in [20.0, 1_000.0, 20_000.0] {
                    // The check is that this returns: a debug build
                    // asserts a positive cutoff deep in the filter math.
                    std::hint::black_box(magnitude(&params, index, hz, SAMPLE_RATE));
                }
            }
        }
    }
}

/// The built modules for each face match the archetype each descriptor
/// names, as the spec's table of built modules lists them: the response
/// curve on Multimode Filter, Gentle Filter, Ladder, Slope Filter, Comb Filter, All-Pass Stage, EQ, Crossover,
/// Formant, and Spectrum, and the
/// number line on Add, Subtract, Divide, Depth and Offset, Remap, the three constants,
/// Convert, Macro, and Phase Wrap and Fold (G22); and the phase ring on
/// Phase Generator, Phase Mirror, Reset, Reverse, Ratio, Shift, and Trigger, Clock,
/// Clock to Phase, Phase Split, Phase Span, Transport, and Euclidean Rhythm; and the taps face on the
/// Simple Delay, the Diffuser, the Delay, and the Reverb (The taps face); the
/// level form on Dynamics (The level form); the body form on Bars and
/// Bells, Drum, Plucked String, and Shaker; and the time trace
/// on Compare, Slew, Random, and Sample and Hold; and the note picture on
/// Note Hold, Note Repeat, Strum, and Note Variation; and the shape form on
/// Attractor, Chaos Steps, Pendulum, Drifting Cells, and Escape-Time
/// Fractal; the slice form on Stutter; and the stems form on the Resonant
/// Body. Spectrum's face draws its
/// spectrum, so its panel has no Spectrum widget beside it
/// (module-faces.md, A face on a tile).
#[test]
fn the_built_faces_match_their_archetype() {
    use kudelma_core::FaceKind::{
        Bar, Body, Chain, ChordKeys, Contour, Fan, Fork, Lamps, Notes, NumberLine, Parts, PhaseRing, ResponseCurve,
        Rows, Slice, Slopes, Split, Splits, StateSpace, Sweep, Taps, TimeTrace, Transfer, Voices, Waveform,
    };
    let built = [
        (env::ENVELOPE.id, Contour),
        (note::HOLD.id, Notes),
        (note::REPEAT.id, Notes),
        (note::STRUM.id, Notes),
        (note::VARIATION.id, Notes),
        (note::ARPEGGIATOR.id, Notes),
        (acoustic::BARS.id, Body),
        (acoustic::BELLS.id, Body),
        (acoustic::DRUM.id, Body),
        (acoustic::CYMBAL.id, Body),
        (acoustic::SHAKER.id, Body),
        (acoustic::BOWED_STRING.id, Body),
        (acoustic::STRING_SECTION.id, Body),
        (acoustic::PLUCKED_STRING.id, Body),
        (filter::SVF.id, ResponseCurve),
        (filter::ONEPOLE.id, ResponseCurve),
        (filter::LADDER.id, ResponseCurve),
        (filter::formant::FORMANT.id, ResponseCurve),
        (eq::EQ.id, ResponseCurve),
        (filter::CROSSOVER.id, ResponseCurve),
        (SLOPE.id, ResponseCurve),
        (ALL_PASS_STAGE.id, ResponseCurve),
        (COMB.id, ResponseCurve),
        (filter::bank::BANK.id, ResponseCurve),
        (display::SPECTRUM.id, ResponseCurve),
        (math::ADD.id, NumberLine),
        (math::SUB.id, NumberLine),
        (math::DIV.id, NumberLine),
        (level::SCALE.id, NumberLine),
        (level::REMAP.id, NumberLine),
        (math::CONVERT.id, NumberLine),
        (ui::MACRO.id, NumberLine),
        (phase::WRAP.id, NumberLine),
        (kudelma_modules::pitch::MATH.id, NumberLine),
        (kudelma_modules::pitch::QUANTISE.id, NumberLine),
        (phase::PHASE.id, PhaseRing),
        (phase::MIRROR.id, Waveform),
        (phase::SCALE.id, PhaseRing),
        (phase::SHIFT.id, PhaseRing),
        (phase::FROM_CLOCK.id, PhaseRing),
        (phase::SPLIT.id, PhaseRing),
        (phase::COUPLED.id, PhaseRing),
        (phase::SPAN.id, PhaseRing),
        (clock::CLOCK.id, PhaseRing),
        (transport::TRANSPORT.id, Bar),
        (logic::COUNTER.id, Bar),
        (logic::DIVIDE.id, Bar),
        (gate::EUCLID.id, PhaseRing),
        (gate::MARKOV.id, Chain),
        (gate::AUTOMATON.id, Rows),
        (pitch::CHORD.id, ChordKeys),
        (logic::STEP_SELECT.id, Lamps),
        (kudelma_modules::route::SELECTOR.id, Lamps),
        (kudelma_modules::route::DISTRIBUTOR.id, Lamps),
        (logic::STATE_MACHINE.id, Lamps),
        (logic::TO_BITS.id, Lamps),
        (logic::FROM_BITS.id, Lamps),
        (kudelma_modules::note::NOTE_VALUES.id, Lamps),
        (rand::CHANCE.id, Fork),
        (logic::LOGIC.id, Lamps),
        (time::DELAY.id, Taps),
        (time::ALLPASS.id, Taps),
        (fx::delay::DELAY.id, Taps),
        (fx::modulated_delay::MODULATED_DELAY.id, Taps),
        (fx::reverb::REVERB.id, Taps),
        (kudelma_modules::dynamics::DYNAMICS.id, Transfer),
        (kudelma_modules::distort::drive::DRIVE.id, Transfer),
        (kudelma_modules::distort::shaper::SHAPER.id, Transfer),
        (lfo::LFO.id, Waveform),
        (osc::OSCILLATOR.id, Waveform),
        (fx::subharmonic::SUBHARMONIC.id, Waveform),
        (distort::reducer::REDUCER.id, Waveform),
        (osc::ADDITIVE.id, Waveform),
        (osc::WAVETABLE.id, Waveform),
        (logic::COMPARE.id, TimeTrace),
        (level::SLEW.id, TimeTrace),
        (rand::RANDOM.id, TimeTrace),
        (rand::SAMPLE_HOLD.id, TimeTrace),
        (fx::ring::RING.id, Split),
        (osc::NOISE.id, Slopes),
        (osc::SWEEP.id, Sweep),
        (fx::buffer_repeat::BUFFER_REPEAT.id, Slice),
        (osc::MODAL.id, ResponseCurve),
        (math::MUL.id, TimeTrace),
        (kudelma_modules::chaos::ATTRACTOR.id, StateSpace),
        (voice::MERGE.id, Voices),
        (voice::PARTS.id, Parts),
        (voice::SPLIT.id, Lamps),
        (voice::SPREAD.id, Fan),
        (kudelma_modules::chaos::CHAOTIC_SOURCE.id, Splits),
        (kudelma_modules::chaos::ITERATED_MAP.id, StateSpace),
        (kudelma_modules::phys::PENDULUM.id, StateSpace),
        (kudelma_modules::field::VORONOI.id, StateSpace),
        (kudelma_modules::pattern::ESCAPE_TIME.id, StateSpace),
    ];
    let registry = kudelma_modules::registry();
    let mut found = Vec::new();
    for d in registry.iter() {
        let Some((_, face)) = d.face() else { continue };
        found.push((d.id, face.kind));
    }
    found.sort_unstable_by_key(|(id, _)| *id);
    let mut expected = built.to_vec();
    expected.sort_unstable_by_key(|(id, _)| *id);
    assert_eq!(found, expected);
    let spectrum = &display::SPECTRUM;
    assert!(
        !spectrum
            .panel
            .widgets
            .iter()
            .any(|w| matches!(w.kind, kudelma_core::WidgetKind::Spectrum)),
        "no Spectrum widget beside the face"
    );
}

/// A handle's axis hides with its twin under every mode: for every built-in
/// face and every value of every choice parameter, each handle parameter's
/// knob twin shows exactly when the parameter is used, so the face has
/// handles only for the parameters its mode uses (module-faces.md, Modes).
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "edge: reads names from each descriptor's own panel and face data (ADR-0080)"
)]
fn a_handles_axis_hides_with_its_twin_under_every_mode() {
    for d in kudelma_modules::registry().iter() {
        let Some((_, face)) = d.face() else { continue };
        let defaults: Vec<f32> = d.params.iter().map(|p| p.default).collect();
        for (mode, spec) in d
            .params
            .iter()
            .enumerate()
            .filter(|(_, p)| !p.options.choices.is_empty())
        {
            for option in 0..spec.options.choices.len() {
                let mut values = defaults.clone();
                values[mode] = spec.min + option as f32;
                for param in face.handle_params() {
                    let index = d.param_index(param).expect("a handle's parameter");
                    let twin = d.panel.widgets.iter().find(|w| w.is_twin_of(param)).expect("a twin");
                    assert_eq!(
                        d.is_widget_shown(twin, &values),
                        d.is_shown(index, &values),
                        "{}: {param} with {} at {option}",
                        d.id,
                        spec.name
                    );
                }
            }
        }
    }
}

/// Each number line has exactly the handles of module-faces.md's table,
/// Handles on the number line and the phase ring, each on one axis with a
/// twin on its panel (the registry checks the twin).
#[test]
fn the_number_lines_have_exactly_their_handles() {
    for (d, handles) in [
        (&math::ADD, &[][..]),
        (&math::SUB, &[]),
        (&math::DIV, &[]),
        (&level::SCALE, &[param!(level::SCALE, "offset")]),
        (
            &level::REMAP,
            &[
                param!(level::REMAP, "in_low"),
                param!(level::REMAP, "in_high"),
                param!(level::REMAP, "out_low"),
                param!(level::REMAP, "out_high"),
            ],
        ),
        (&math::CONVERT, &[]),
        (&ui::MACRO, &[param!(ui::MACRO, "value")]),
        (&phase::WRAP, &[]),
    ] {
        let id = d.id;
        let (_, face) = d.face().expect("a face");
        let found: Vec<&str> = face.handles.iter().map(|h| h.along).collect();
        let handles: Vec<&str> = handles.iter().map(|key| key.name()).collect();
        assert_eq!(found, handles, "{id}");
        assert!(face.handles.iter().all(|h| h.across.is_none()), "{id}: one axis");
    }
}

/// Convert's face maps an input as the module does: its `map` is the
/// module's own conversion, in every mode, so the output ruler cannot
/// disagree with the sound (module-faces.md, G26).
#[test]
fn converts_map_is_the_modules_output() {
    use kudelma_core::{FaceDraw, LineForm, testing::run};
    let d = &math::CONVERT;
    let FaceDraw::NumberLine {
        form: LineForm::Convert { map, .. },
    } = d.face().unwrap().1.draws
    else {
        panic!("Convert draws two rulers");
    };
    let inputs = [-0.4, -0.1, 0.0, 0.05, 0.3, 0.9];
    for mode in 0..4 {
        let params = [mode as f32];
        let config = kudelma_core::ModuleConfig {
            sample_rate: SAMPLE_RATE,
            max_block: inputs.len(),
        };
        let mut module = d.role.factory().unwrap()(&config);
        module.set_param(0, mode as f32);
        let mut out = vec![0.0; inputs.len()];
        run(module.as_mut(), SAMPLE_RATE, &[&inputs], &[true], &mut [&mut out], &[]);
        for (x, y) in inputs.iter().zip(&out) {
            let mapped = map(&params, *x);
            assert!(
                mapped.to_bits() == y.to_bits() || (mapped - y).abs() <= y.abs() * 1e-6,
                "mode {mode}, {x}: face {mapped}, module {y}"
            );
        }
    }
}

/// Builds a Euclidean Rhythm with `steps`, `hits`, and `rotation`, in
/// Phase (0) or Clock (1) mode.
fn euclid(source: f32, steps: f32, hits: f32, rotation: f32) -> Box<dyn kudelma_core::Module> {
    let d = &gate::EUCLID;
    let config = kudelma_core::ModuleConfig {
        sample_rate: SAMPLE_RATE,
        max_block: 512,
    };
    let mut module = d.role.factory().unwrap()(&config);
    for (key, value) in [
        (param!(gate::EUCLID, "source"), source),
        (param!(gate::EUCLID, "steps"), steps),
        (param!(gate::EUCLID, "hits"), hits),
        (param!(gate::EUCLID, "rotation"), rotation),
    ] {
        module.set_param(key.index(), value);
    }
    module
}

/// Euclidean Rhythm's face draws the module's own pattern: each step the
/// face marks as a hit is a step whose gate is high, for several settings
/// (module-faces.md, Which phase ring is which; G21).
#[test]
fn the_euclid_faces_pattern_is_the_modules_gates() {
    use kudelma_core::{FaceDraw, RingForm, testing::run};
    let d = &gate::EUCLID;
    let FaceDraw::PhaseRing {
        form: RingForm::Euclid { pattern, .. },
    } = d.face().unwrap().1.draws
    else {
        panic!("Euclidean Rhythm draws a ring of steps");
    };
    for (steps, hits, rotation) in [(16.0, 4.0, 0.0), (8.0, 3.0, 2.0), (13.0, 5.0, 7.0), (32.0, 31.0, 1.0)] {
        let (count, bits) = pattern(&[0.0, steps, hits, rotation]);
        assert_eq!(count, steps as u32);
        let mut module = euclid(0.0, steps, hits, rotation);
        // A phase that dwells in each step's middle for a while.
        let per = 64;
        let phase: Vec<f32> = (0..count as usize * per)
            .map(|i| ((i / per) as f32 + 0.5) / count as f32)
            .collect();
        let (mut trigger, mut gate, mut accent) =
            (vec![0.0; phase.len()], vec![0.0; phase.len()], vec![0.0; phase.len()]);
        let zeros = vec![0.0; phase.len()];
        run(
            module.as_mut(),
            SAMPLE_RATE,
            &[&phase, &zeros, &zeros],
            &[true, false, false],
            &mut [&mut trigger, &mut gate, &mut accent],
            &[],
        );
        for step in 0..count as usize {
            let high = gate[step * per + per / 2] > 0.5;
            assert_eq!(high, bits >> step & 1 == 1, "{steps} {hits} {rotation}: step {step}");
        }
    }
}

/// In Clock mode Euclidean Rhythm publishes the step it is on, counted
/// from 1, the same at block sizes 1, 77, and 512 (module-faces.md, Which
/// phase ring is which).
#[test]
fn euclid_publishes_the_step_it_is_on() {
    use kudelma_core::testing::run;
    let n = 2_048;
    // Five rising edges.
    let clock: Vec<f32> = (0..n)
        .map(|i| if i % 400 < 10 && i < 2_000 { 1.0 } else { 0.0 })
        .collect();
    let phase = vec![0.0; n];
    let zeros = vec![0.0; n];
    for block in [1, 77, 512] {
        let mut module = euclid(1.0, 16.0, 4.0, 0.0);
        let mut displays = [0.0];
        module.displays(&mut displays);
        assert_eq!(displays[0], 0.0, "before the first step");
        for start in (0..n).step_by(block) {
            let end = (start + block).min(n);
            let mut outs = [vec![0.0; end - start], vec![0.0; end - start], vec![0.0; end - start]];
            let [a, b, c] = &mut outs;
            run(
                module.as_mut(),
                SAMPLE_RATE,
                &[&phase[start..end], &clock[start..end], &zeros[start..end]],
                &[false, true, false],
                &mut [a, b, c],
                &[],
            );
        }
        module.displays(&mut displays);
        assert_eq!(displays[0], 5.0, "five clocks: step 5, block {block}");
    }
}

/// Each phase ring has exactly the handles of module-faces.md's table:
/// Phase Shift's Offset, Phase Ratio's Multiply, Phase Split's Parts, and
/// Euclidean Rhythm's Rotation, each on one axis, and none on the others.
#[test]
fn the_phase_rings_have_exactly_their_handles() {
    for (d, handles) in [
        (&phase::PHASE, &[][..]),
        (&phase::SCALE, &[param!(phase::SCALE, "multiply")]),
        (&phase::SPLIT, &[param!(phase::SPLIT, "parts")]),
        (&phase::COUPLED, &[]),
        (&phase::SHIFT, &[param!(phase::SHIFT, "offset")]),
        (&phase::FROM_CLOCK, &[]),
        (&clock::CLOCK, &[]),
        (&transport::TRANSPORT, &[]),
        (&gate::EUCLID, &[param!(gate::EUCLID, "rotation")]),
    ] {
        let id = d.id;
        let (_, face) = d.face().expect("a face");
        let found: Vec<&str> = face.handles.iter().map(|h| h.along).collect();
        let handles: Vec<&str> = handles.iter().map(|key| key.name()).collect();
        assert_eq!(found, handles, "{id}");
        assert!(face.handles.iter().all(|h| h.across.is_none()), "{id}: one axis");
    }
}
