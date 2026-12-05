//! The oscillators' `pm` input (`docs/design/oscillators.md`, rules 10 to
//! 17): phase modulation in cycles, added after the own phase or a phase
//! cable is chosen.

use super::*;
use crate::phase::PHASE;
use loom_core::testing::run;
use loom_dsp::oscillator as shape;

const RATE: f32 = 48_000.0;
const FRAMES: usize = 4_800;

/// The four oscillators, which all take `pm`.
const OSCILLATORS: [&ModuleDescriptor; 4] = [&SINE, &SAW, &PULSE, &TRIANGLE];

/// A new instance of `descriptor` at `RATE`, reset as the controller does.
fn create(descriptor: &ModuleDescriptor, params: &[(&str, f32)], max_block: usize) -> Box<dyn Module> {
    let ModuleRole::Dsp(create) = descriptor.role else {
        unreachable!("DSP modules")
    };
    let mut module = create(&ModuleConfig {
        sample_rate: RATE,
        max_block,
    });
    for &(name, value) in params {
        module.set_param(descriptor.param_index(name).expect("known parameter"), value);
    }
    module.reset();
    module
}

/// Renders an oscillator in one call. `phase` and `pm` are on cables when
/// given; otherwise they read their defaults: the own phase and 0.
fn render(descriptor: &ModuleDescriptor, pitch: &[f32], phase: Option<&[f32]>, pm: Option<&[f32]>) -> Vec<f32> {
    let frames = pitch.len();
    let mut module = create(descriptor, &[], frames);
    let zeros = vec![0.0; frames];
    let mut out = vec![0.0; frames];
    run(
        module.as_mut(),
        RATE,
        &[pitch, phase.unwrap_or(&zeros), pm.unwrap_or(&zeros)],
        &[true, phase.is_some(), pm.is_some()],
        &mut [&mut out],
        &[],
    );
    out
}

/// What a Phase module makes from `pitch`: the own phase, bit for bit
/// (oscillators.md, rule 1).
fn phase_of(pitch: &[f32]) -> Vec<f32> {
    let mut module = create(&PHASE, &[], pitch.len());
    let mut out = vec![0.0; pitch.len()];
    let reset = vec![0.0; pitch.len()];
    run(
        module.as_mut(),
        RATE,
        &[pitch, &reset],
        &[true, false],
        &mut [&mut out],
        &[],
    );
    out
}

/// The raw `loom_dsp` shape of `descriptor` read at `phases`, as the
/// module reads it with nothing added: no `shift`, no `pm`.
fn raw_shape(descriptor: &ModuleDescriptor, phases: &[f32]) -> Vec<f32> {
    match descriptor.id {
        "loom.osc.sine" => phases.iter().map(|&p| shape::sine(p)).collect(),
        "loom.osc.saw" => {
            let mut saw = shape::Saw::new();
            phases.iter().map(|&p| saw.tick(p)).collect()
        }
        "loom.osc.pulse" => {
            let mut pulse = shape::Pulse::new();
            pulse.reset(0.5);
            phases.iter().map(|&p| pulse.tick(p, 0.5)).collect()
        }
        "loom.osc.triangle" => {
            let mut triangle = shape::Triangle::new();
            phases.iter().map(|&p| triangle.tick(p)).collect()
        }
        other => unreachable!("not an oscillator: {other}"),
    }
}

/// A pitch that glides from a fifth below middle C to two octaves above.
fn gliding_pitch() -> Vec<f32> {
    (0..FRAMES)
        .map(|i| -7.0 / 120.0 + 0.25 * i as f32 / FRAMES as f32)
        .collect()
}

/// Asserts two renders are the same, bit for bit.
fn assert_bits(name: &str, got: &[f32], want: &[f32]) {
    assert_eq!(got.len(), want.len(), "{name}: lengths");
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        assert_eq!(g.to_bits(), w.to_bits(), "{name}: frame {i}: {g} against {w}");
    }
}

/// Rule 16: with `pm` unplugged, each oscillator plays the raw shape at the
/// phase it would read without the input, bit for bit, on its own phase
/// and on a phase cable. A cable outside 0 to 1, and one that runs
/// backward, are read the same way too.
#[test]
fn unplugged_pm_changes_no_bit() {
    let pitch = gliding_pitch();
    let own = phase_of(&pitch);
    let cable: Vec<f32> = (0..FRAMES).map(|i| 2.5 - i as f32 * 0.0137).collect();
    for descriptor in OSCILLATORS {
        assert_bits(
            &format!("{} on its own phase", descriptor.id),
            &render(descriptor, &pitch, None, None),
            &raw_shape(descriptor, &own),
        );
        assert_bits(
            &format!("{} on a phase cable", descriptor.id),
            &render(descriptor, &pitch, Some(&cable), None),
            &raw_shape(descriptor, &cable),
        );
    }
}
