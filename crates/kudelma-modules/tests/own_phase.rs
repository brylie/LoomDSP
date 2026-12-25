//! Every module that declares an own phase really runs one
//! ([ADR-0042](../../../docs/adr/0042-unpatched-phase-inputs-are-wired-for-the-player.md)).
//!
//! `PortDefault::OwnPhase` makes the engine feed zeros, and the module must
//! run its own phase while the input has no cable. A module that declares
//! it and forgets the branch reads a constant 0 and plays silence, while its
//! help page still says "own phase". The list comes from the registry, so a
//! new module is checked without anyone adding it here. The Buffer Reader and
//! the Wavetable oscillator are added by their IDs while they are test
//! modules, with the shared test audio and Basic (buffer-reader.md, rule 22). It runs its own `Phasor` (rule 3, a departure
//! from ADR-0042 item 2), so it is checked for an own phase that moves and a
//! cable that replaces it, and no check here matches it to a Phase Generator.

use crate::common::slot_data;
use kudelma_core::shared_names::own_phase::PHASE_MOD;
use kudelma_core::testing::run_with_context;
use kudelma_core::{ModuleConfig, ModuleDescriptor, PortDefault, ProcessContext, SignalType};
use kudelma_modules::sample;

const RATE: f32 = 48_000.0;
/// One second, so a module that steps once per cycle of its own phase moves
/// at its default rate (Chaos Steps steps at 2 Hz).
const FRAMES: usize = 48_000;

/// Every registered DSP module with an input that defaults to its own phase,
/// and the index of that input.
fn own_phase_modules() -> Vec<(&'static ModuleDescriptor, usize)> {
    kudelma_modules::registry()
        .iter()
        .chain([&sample::READER, &kudelma_modules::osc::WAVETABLE])
        .filter(|d| d.role.factory().is_some())
        .filter_map(|d| {
            d.inputs
                .iter()
                .position(|p| p.default == PortDefault::OwnPhase)
                .map(|i| (d, i))
        })
        .collect()
}

/// The first output of `descriptor` over [`FRAMES`] frames, with `phase_in`
/// on a cable of zeros when `cabled`.
fn render(descriptor: &'static ModuleDescriptor, phase_in: usize, cabled: bool) -> Vec<f32> {
    let zeros = vec![0.0; FRAMES];
    let cables: &[(usize, &[f32])] = if cabled { &[(phase_in, &zeros)] } else { &[] };
    render_with(descriptor, cables)
}

/// The first output of `descriptor` over [`FRAMES`] frames, with each
/// `(input, signal)` of `cables` on a cable. Every other input has none: an
/// audio input reads a 440 Hz sine, so an effect swept by its own phase,
/// such as the Phaser, has a sound to move; another `Value` input reads its
/// value, and any other input reads zeros, what an own phase feeds, and
/// what bar phase, beat phase, and the play gate read on the stopped
/// transport `run` uses.
fn render_with(descriptor: &'static ModuleDescriptor, cables: &[(usize, &[f32])]) -> Vec<f32> {
    let Some(create) = descriptor.role.factory() else {
        unreachable!("filtered to DSP modules")
    };
    let mut module = create(&ModuleConfig {
        sample_rate: RATE,
        max_block: FRAMES,
    });
    module.reset();
    let inputs: Vec<Vec<f32>> = descriptor
        .inputs
        .iter()
        .map(|p| match p.default {
            PortDefault::Value(_) if p.signal == SignalType::Audio => (0..FRAMES)
                .map(|n| (0.5 * (core::f64::consts::TAU * 440.0 * n as f64 / f64::from(RATE)).sin()) as f32)
                .collect(),
            PortDefault::Value(v) => vec![v; FRAMES],
            _ => vec![0.0; FRAMES],
        })
        .collect();
    let mut inputs: Vec<&[f32]> = inputs.iter().map(Vec::as_slice).collect();
    let mut connected = vec![false; descriptor.inputs.len()];
    for &(input, signal) in cables {
        inputs[input] = signal;
        connected[input] = true;
    }
    let mut outputs: Vec<Vec<f32>> = descriptor.outputs.iter().map(|_| vec![0.0; FRAMES]).collect();
    let mut outputs: Vec<&mut [f32]> = outputs.iter_mut().map(Vec::as_mut_slice).collect();
    let data = slot_data(descriptor);
    let ctx = ProcessContext::new(RATE, FRAMES, &[]).with_data(&data);
    run_with_context(module.as_mut(), &ctx, &inputs, &connected, &mut outputs);
    outputs[0].to_vec()
}

/// With no cable, a module with an own phase moves; with a cable of zeros,
/// it plays something else. Both fail for a module that ignores the cable
/// test and reads the engine's zeros.
#[test]
fn every_own_phase_module_runs_its_own_phase() {
    let modules = own_phase_modules();
    assert!(!modules.is_empty(), "the oscillators declare an own phase");
    let mut failed = Vec::new();
    for (descriptor, phase_in) in modules {
        let own = render(descriptor, phase_in, false);
        let cabled = render(descriptor, phase_in, true);
        if own.iter().all(|&v| v == own[0]) {
            failed.push(format!(
                "{}: with no phase cable the output does not move",
                descriptor.id
            ));
        }
        if own == cabled {
            failed.push(format!(
                "{}: a cable of zeros plays the same as no cable, so the own phase never runs",
                descriptor.id
            ));
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// Every module that declares a `phase_mod` input has it at input 2, where the
/// shared own-phase code binds it, and it moves the wave: a constant 0.25
/// changes the output, and no cable plays the same as a cable of zeros
/// ([ADR-0071](../../../docs/adr/0071-phase-modulation-in-cycles-after-the-phase-is-chosen.md)).
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "edge: finds every module with the shared own-phase `phase_mod` input (ADR-0080)"
)]
fn every_pm_input_is_input_2_and_moves_the_wave() {
    let modules: Vec<&ModuleDescriptor> = kudelma_modules::registry()
        .iter()
        .filter(|d| d.role.factory().is_some() && d.input_index(PHASE_MOD).is_some())
        .collect();
    assert!(modules.len() >= 4, "the four oscillators take phase_mod");
    let zeros = vec![0.0; FRAMES];
    let quarter = vec![0.25; FRAMES];
    let mut failed = Vec::new();
    for descriptor in modules {
        let pm = descriptor.input_index(PHASE_MOD).unwrap_or_default();
        if pm != 2 {
            failed.push(format!("{}: phase_mod is input {pm}, not 2", descriptor.id));
            continue;
        }
        let unplugged = render_with(descriptor, &[]);
        if render_with(descriptor, &[(pm, &zeros)]) != unplugged {
            failed.push(format!(
                "{}: a cable of zeros plays differently from no cable",
                descriptor.id
            ));
        }
        if render_with(descriptor, &[(pm, &quarter)]) == unplugged {
            failed.push(format!("{}: phase_mod 0.25 changes nothing", descriptor.id));
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}
