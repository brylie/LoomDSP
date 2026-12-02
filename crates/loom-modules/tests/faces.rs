//! The module side of the response curve faces (module-faces.md): the
//! `cutoff` display value the band reads, and each face's magnitude against
//! the sound.

use crate::common;

use common::*;
use loom_core::{EngineConfig, EngineParts, FaceDraw, ModuleDescriptor, ModuleId};
use loom_modules::filter::{CROSSOVER, LADDER, ONEPOLE, SVF};

/// An engine with `filter` fed a sine, its cutoff knob at `cutoff`, and a
/// moving modulator on its cutoff input: a saw, scaled to a twentieth,
/// so the cutoff ramps up and down an octave around the knob. Returns the
/// engine and the filter.
fn filter_with_a_ramp(filter: &str, cutoff: f32) -> (EngineParts, ModuleId) {
    let mut parts = loom_core::create_engine(loom_modules::registry(), EngineConfig::with_sample_rate(SAMPLE_RATE));
    let c = &mut parts.controller;
    let module = c.add_module(filter).unwrap();
    let ramp = c.add_module("loom.osc.saw").unwrap();
    let scale = c.add_module("loom.math.mul").unwrap();
    let sine = c.add_module("loom.osc.sine").unwrap();
    let out = c.add_module("loom.io.audio-out").unwrap();
    c.set_param_named(scale, "gain", 0.05).unwrap();
    c.set_param_named(module, "cutoff", cutoff).unwrap();
    c.connect_named(ramp, "out", scale, "a").unwrap();
    c.connect_named(scale, "out", module, "cutoff").unwrap();
    c.connect_named(sine, "out", module, "in").unwrap();
    let output = c.graph().node(module).unwrap().descriptor.outputs[0].name;
    c.connect_named(module, output, out, "in").unwrap();
    c.commit().unwrap();
    (parts, module)
}

/// SVF, Ladder, and One-Pole publish `cutoff`: the cutoff the last sample
/// used, after the cutoff input. With the cutoff moving under a ramp, the
/// value is the same bits at block sizes 1, 77, and 512, and lies within the
/// octave around the knob (module-faces.md, The band; hard rule 2).
#[test]
fn a_filter_publishes_the_cutoff_it_uses() {
    for id in ["loom.filter.svf", "loom.filter.ladder", "loom.filter.onepole"] {
        let mut seen = Vec::new();
        for block in [1, 77, 512] {
            let (mut parts, module) = filter_with_a_ramp(id, 700.0);
            let index = display_index(&parts, module, "cutoff");
            render(&mut parts, 4_001, block, &[]);
            let value = parts.controller.display(module, index).expect("a display value");
            assert!((349.0..=1_401.0).contains(&value), "{id} at block {block}: {value}");
            assert_ne!(value, 700.0, "{id}: the ramp moves it off the knob");
            seen.push(value.to_bits());
        }
        assert!(seen.windows(2).all(|w| w[0] == w[1]), "{id}: {seen:?}");
    }
}

/// Each face's magnitude, for each response its module draws, matches a
/// quiet sine measured through the module, within 0.2 dB where the response
/// is above -40 dB: the face draws what the module does.
#[test]
fn each_face_draws_what_its_module_does() {
    let cases: [(&ModuleDescriptor, &[(&str, f32)]); 4] = [
        (&SVF, &[("cutoff", 800.0), ("resonance", 0.6)]),
        (&ONEPOLE, &[("cutoff", 300.0)]),
        (&LADDER, &[("cutoff", 900.0), ("resonance", 0.5), ("slope", 1.0)]),
        (&CROSSOVER, &[("low_split", 250.0), ("high_split", 3_000.0)]),
    ];
    let mut compared = 0;
    for (descriptor, settings) in cases {
        let (_, face) = descriptor.face().expect("a face");
        let FaceDraw::ResponseCurve {
            responses, magnitude, ..
        } = face.draws
        else {
            panic!("{} computes its curve", descriptor.id);
        };
        let params: Vec<f32> = descriptor
            .params
            .iter()
            .map(|p| {
                settings
                    .iter()
                    .find(|(n, _)| *n == p.name)
                    .map_or(p.default, |(_, v)| *v)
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
                let mut harness = loom_test::Harness::new(descriptor).seconds(0.5).input(
                    "in",
                    loom_test::Signal::from_fn(move |f| 0.01 * (f as f32 * step).sin()),
                );
                for (spec, value) in descriptor.params.iter().zip(&params) {
                    harness = harness.param(spec.name, *value);
                }
                let render = harness.render();
                let out = render.output(output);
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
    assert!(compared >= 25, "only {compared} comparisons ran");
}

/// Every face's magnitude gives a number or NaN, never a panic, for a
/// parameter that is NaN or zero, and every response of every mode at
/// once, so a broken value in a patch cannot stop the face drawing.
#[test]
fn a_faces_magnitude_survives_nan_and_zero() {
    for descriptor in loom_modules::registry().iter() {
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
