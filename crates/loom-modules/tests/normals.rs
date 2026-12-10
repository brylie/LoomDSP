//! Every unconnected input plays its declared normal
//! ([ADR-0043](../../../docs/adr/0043-unpatched-means-normalled.md)).
//!
//! An input with a fixed-value default must play the same with no cable as
//! with a cable that holds that value. A module that checks
//! `is_connected` and makes some other value in code shows one default in
//! its hover text and plays another, and a padded voice of a narrower
//! bundle, which reads the declared default, plays differently from an
//! unpatched input. The list comes from the registry, so a new module is
//! checked without anyone adding it here.
//!
//! The switched inputs ADR-0043 names do something other than read a value
//! when nothing reaches them. They are listed in [`SWITCHED`], each with
//! its reason, and skipped, as are switch jacks, the class ADR-0076 adds
//! ([`switch_jack`]).

use loom_core::testing::{run, run_with_context};
use loom_core::{ModuleConfig, ModuleDescriptor, PortDefault, ProcessContext, SignalType, TRANSPORT_MODULE};

use crate::common::{marker_walk_value, registry_with_reader, slot_data};

const RATE: f32 = 48_000.0;
const FRAMES: usize = 2_400;

/// Inputs that switch to another source, or take no part, when nothing
/// reaches them (ADR-0043, decision 3): `(module id, input name, why)`.
const SWITCHED: &[(&str, &str, &str)] = &[
    ("loom.fx.dynamics", "sidechain", "keys from the module's own input"),
    // Frequency sets what `modulator` plays unplugged (ADR-0078).
    ("loom.fx.ring", "modulator", "plays the module's own sine at Frequency"),
    ("loom.gate.chance", "trigger2", "follows the lane above"),
    ("loom.gate.chance", "trigger3", "follows the lane above"),
    ("loom.gate.chance", "trigger4", "follows the lane above"),
    ("loom.logic.logic", "in1", "an unconnected input does not vote"),
    ("loom.logic.logic", "in2", "an unconnected input does not vote"),
    ("loom.logic.logic", "in3", "an unconnected input does not vote"),
    ("loom.logic.logic", "in4", "an unconnected input does not vote"),
    // A mode picks the source only while `phase` is unplugged; a cable
    // always drives the module (ADR-0066). Their default is the bar
    // phase, which the check below does not test, so they are listed for
    // the record and for `every_unplugged_source_input_is_switched`.
    ("loom.mod.lfo", "phase", "Free mode runs at the rate while unplugged"),
    (
        "loom.gate.euclidean",
        "phase",
        "Clock mode steps on each clock while unplugged",
    ),
    (
        "loom.note.chord",
        "phase",
        "Clock and Select modes read their own input while unplugged",
    ),
    (
        "loom.clock.quantise",
        "phase",
        "Clock mode takes a grid point on each clock while unplugged",
    ),
];

/// True when `input` of `module` is a switched input.
fn switched(module: &str, input: &str) -> bool {
    SWITCHED.iter().any(|&(m, i, _)| m == module && i == input)
}

/// True when `port` is a switch's gate jack, the class of switched inputs
/// ADR-0076 (jacks, rule 4) adds to ADR-0043's: a gate input with the same
/// key as an on and off parameter. While a cable is in it, the gate decides
/// over the switch; pulled, the switch decides. Transport's Run and Reset
/// are in the class, so no module needs a line of its own in [`SWITCHED`].
fn switch_jack(descriptor: &ModuleDescriptor, port: &loom_core::PortSpec) -> bool {
    port.signal == SignalType::Gate
        && descriptor
            .params
            .iter()
            .any(|p| p.name == port.name && p.min == 0.0 && p.max == 1.0 && p.options.integer)
}

/// The switch jacks of every built-in module. A new member of the class is
/// a decision about how a jack and its switch share control (ADR-0076,
/// jacks, rule 4), so it is added here by hand, not found by the test.
const SWITCH_JACKS: &[(&str, &str)] = &[(TRANSPORT_MODULE, "run"), (TRANSPORT_MODULE, "reset")];

/// The switch jacks are exactly [`SWITCH_JACKS`]: Transport's Run and
/// Reset, by the class and not by a line of their own in [`SWITCHED`]. A
/// module that adds one fails here until the list names it. A gate with no
/// switch is not one.
#[test]
fn transport_run_and_reset_are_switch_jacks() {
    let registry = loom_modules::registry();
    let found: Vec<(&str, &str)> = registry
        .iter()
        .flat_map(|d| {
            d.inputs
                .iter()
                .filter(|port| switch_jack(d, port))
                .map(|port| (d.id, port.name))
        })
        .collect();
    assert_eq!(
        found, SWITCH_JACKS,
        "a new switch jack is a decision: add it to SWITCH_JACKS"
    );
    // A gate with no switch of its own reads its normal.
    let shaper = registry.get("loom.gate.shaper").unwrap();
    let gate = &shaper.inputs[shaper.input_index("gate").unwrap()];
    assert!(!switch_jack(shaper, gate));
}

/// A signal for input `k` that is not any port's default and moves, so a
/// module's output depends on it: a slow wave between 0.1 and 0.9, with a
/// different phase per input.
fn driven(k: usize) -> Vec<f32> {
    (0..FRAMES)
        .map(|n| 0.5 + 0.4 * ((n as f32) * 0.003 + k as f32).sin())
        .collect()
}

/// Every output of `descriptor` over [`FRAMES`] frames. Every input but
/// `normal_in` and the own phase inputs carries a cable with [`driven`], so
/// a fallback on any other input cannot hide this one. An own phase input
/// has no cable, so the inputs that steer the own phase count too. `normal_in` holds its default `value`, on a
/// cable when `cabled`. With `moved`, every parameter that does not shape
/// the graph sits at 70% of its travel instead of its default, so an input
/// whose depth or amount defaults to 0 still changes the output.
fn render(descriptor: &ModuleDescriptor, normal_in: usize, value: f32, cabled: bool, moved: bool) -> Vec<Vec<f32>> {
    let Some(create) = descriptor.role.factory() else {
        unreachable!("filtered to DSP modules")
    };
    let mut module = create(&ModuleConfig {
        sample_rate: RATE,
        max_block: FRAMES,
    });
    if moved {
        for (index, spec) in descriptor.params.iter().enumerate() {
            if !spec.options.shapes_graph {
                let value = marker_walk_value(descriptor, spec).unwrap_or_else(|| spec.clamp(spec.denormalize(0.7)));
                module.set_param(index, value);
            }
        }
    }
    module.reset();
    // An own phase input keeps no cable, so the module runs its own phase
    // and the inputs that only steer it (pitch, a trigger) are tested too.
    let own_phase = |k: usize| k != normal_in && descriptor.inputs[k].default == PortDefault::OwnPhase;
    let inputs: Vec<Vec<f32>> = (0..descriptor.inputs.len())
        .map(|k| match k {
            _ if k == normal_in => vec![value; FRAMES],
            _ if own_phase(k) => vec![0.0; FRAMES],
            _ => driven(k),
        })
        .collect();
    let connected: Vec<bool> = (0..descriptor.inputs.len())
        .map(|k| if k == normal_in { cabled } else { !own_phase(k) })
        .collect();
    let inputs: Vec<&[f32]> = inputs.iter().map(Vec::as_slice).collect();
    let mut outputs: Vec<Vec<f32>> = descriptor.outputs.iter().map(|_| vec![0.0; FRAMES]).collect();
    {
        let mut slices: Vec<&mut [f32]> = outputs.iter_mut().map(Vec::as_mut_slice).collect();
        // A module with an audio slot reads the shared test audio (rule 22).
        let data = slot_data(descriptor);
        if data.is_empty() {
            run(module.as_mut(), RATE, &inputs, &connected, &mut slices, &[]);
        } else {
            let ctx = ProcessContext::new(RATE, FRAMES, &[]).with_data(&data);
            run_with_context(module.as_mut(), &ctx, &inputs, &connected, &mut slices);
        }
    }
    outputs
}

/// No module plays something other than its declared default on an
/// unconnected fixed-value input, except the switched inputs: at its
/// default parameters, and again with them moved.
#[test]
fn every_unconnected_input_plays_its_declared_normal() {
    let mut checked = 0;
    let mut failed = Vec::new();
    // The Buffer Reader is walked too, while it is a test module
    // (buffer-reader.md, rule 22).
    for descriptor in registry_with_reader().iter() {
        if descriptor.role.factory().is_none() {
            continue;
        }
        for (k, port) in descriptor.inputs.iter().enumerate() {
            let PortDefault::Value(value) = port.default else {
                // Transport signals are filled by the engine, and an own
                // phase is ADR-0042's switched input.
                continue;
            };
            if switched(descriptor.id, port.name) || switch_jack(descriptor, port) {
                continue;
            }
            checked += 1;
            for moved in [false, true] {
                let unpatched = render(descriptor, k, value, false, moved);
                let cabled = render(descriptor, k, value, true, moved);
                // A reader on a loop of one sample, or on no audio, plays a
                // constant, and the comparison would test nothing (rule 22).
                if !slot_data(descriptor).is_empty() {
                    let out = &cabled[0];
                    assert!(
                        out.iter().any(|&y| y != out[0]),
                        "{} input `{}`: the output is constant",
                        descriptor.id,
                        port.name
                    );
                }
                let same = unpatched
                    .iter()
                    .zip(&cabled)
                    .all(|(a, b)| a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits()));
                if !same {
                    let at = if moved {
                        "moved parameters"
                    } else {
                        "default parameters"
                    };
                    failed.push(format!(
                        "{} input `{}`, at {at}: with no cable it plays something other than its declared default {value}",
                        descriptor.id, port.name
                    ));
                }
            }
        }
    }
    assert!(
        checked > 50,
        "the registry has fixed-value inputs to check, found {checked}"
    );
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// Every switched input names a real input of a registered module, so the
/// list cannot keep an exception for something that is gone.
#[test]
fn every_switched_input_exists() {
    let registry = loom_modules::registry();
    for &(module, input, why) in SWITCHED {
        let descriptor = registry
            .iter()
            .find(|d| d.id == module)
            .unwrap_or_else(|| panic!("{module} is registered ({why})"));
        assert!(
            descriptor.inputs.iter().any(|p| p.name == input),
            "{module} has an input `{input}` ({why})"
        );
    }
}

/// Every input whose unplugged source a mode picks (ADR-0066), or a
/// parameter with no choices sets (ADR-0078), is listed as switched, so the
/// list names every module that does it.
#[test]
fn every_unplugged_source_input_is_switched() {
    for descriptor in loom_modules::registry().iter() {
        for param in descriptor.params {
            if let Some(unplugged) = param.options.unplugged {
                assert!(
                    switched(descriptor.id, unplugged.input),
                    "{} `{}` is in SWITCHED",
                    descriptor.id,
                    unplugged.input
                );
            }
        }
    }
}
