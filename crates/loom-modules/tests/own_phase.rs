//! Every module that declares an own phase really runs one
//! ([ADR-0042](../../../docs/adr/0042-unpatched-phase-inputs-are-wired-for-the-player.md)).
//!
//! `PortDefault::OwnPhase` makes the engine feed zeros, and the module must
//! run its own phase while the input has no cable. A module that declares
//! it and forgets the branch reads a constant 0 and plays silence, while its
//! help page still says "own phase". The list comes from the registry, so a
//! new module is checked without anyone adding it here. The Buffer Reader is
//! added by its ID while it is a test module, with the shared test audio
//! (buffer-reader.md, rule 22). It runs its own `Phasor` (rule 3, a departure
//! from ADR-0042 item 2), so it is checked for an own phase that moves and a
//! cable that replaces it, and no check here matches it to a Phase module.

use crate::common::{audio_slots, test_audio};
use loom_core::testing::run_with_context;
use loom_core::{ModuleConfig, ModuleDescriptor, PortDefault, ProcessContext, SlotData};

const RATE: f32 = 48_000.0;
const FRAMES: usize = 4_800;

/// Every registered DSP module with an input that defaults to its own phase,
/// and the index of that input.
fn own_phase_modules() -> Vec<(&'static ModuleDescriptor, usize)> {
    loom_modules::registry()
        .iter()
        .chain(std::iter::once(&loom_modules::sample::READER))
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
fn render(descriptor: &ModuleDescriptor, phase_in: usize, cabled: bool) -> Vec<f32> {
    let zeros = [0.0; FRAMES];
    let cables: &[(usize, &[f32])] = if cabled { &[(phase_in, &zeros)] } else { &[] };
    render_with(descriptor, cables)
}

/// The first output of `descriptor` over [`FRAMES`] frames, with each
/// `(input, signal)` of `cables` on a cable. Every other input has none: a
/// `Value` input reads its value, and any other input reads zeros, what an
/// own phase feeds, and what bar phase, beat phase, and the play gate read
/// on the stopped transport `run` uses.
fn render_with(descriptor: &ModuleDescriptor, cables: &[(usize, &[f32])]) -> Vec<f32> {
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
    let data: Vec<SlotData> = descriptor
        .data
        .iter()
        .map(|slot| {
            if audio_slots(descriptor).any(|name| name == slot.name) {
                test_audio(1)
            } else {
                SlotData::Empty
            }
        })
        .collect();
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

/// Every module that declares a `pm` input has it at input 2, where the
/// shared own-phase code binds it, and it moves the wave: a constant 0.25
/// changes the output, and no cable plays the same as a cable of zeros
/// ([ADR-0071](../../../docs/adr/0071-phase-modulation-in-cycles-after-the-phase-is-chosen.md)).
#[test]
fn every_pm_input_is_input_2_and_moves_the_wave() {
    let modules: Vec<&ModuleDescriptor> = loom_modules::registry()
        .iter()
        .filter(|d| d.role.factory().is_some() && d.input_index("pm").is_some())
        .collect();
    assert!(modules.len() >= 4, "the four oscillators take pm");
    let zeros = [0.0; FRAMES];
    let quarter = [0.25; FRAMES];
    let mut failed = Vec::new();
    for descriptor in modules {
        let pm = descriptor.input_index("pm").unwrap_or_default();
        if pm != 2 {
            failed.push(format!("{}: pm is input {pm}, not 2", descriptor.id));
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
            failed.push(format!("{}: pm 0.25 changes nothing", descriptor.id));
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}
