use super::*;
use loom_core::{EngineConfig, ModuleId, OutputRef, ProbeKind};
use std::collections::{BTreeMap, BTreeSet};

/// The test run: 1.1 seconds at 48 kHz.
const RUN: usize = 52_800;

/// The outputs that stay at 0 for the whole run, each with its reason.
const QUIET: &[(&str, &str, &str)] = &[
    ("loom.math.constant", "out", "a constant, 0 as it comes"),
    ("loom.pitch.constant", "out", "a constant, middle C (0) as it comes"),
    ("loom.struct.input", "out", "at the root nothing feeds a Patch Input"),
    ("loom.io.audio-in", "out", "no audio device in a test"),
    ("loom.midi.note", "pressure", "no key pressure in the test message"),
    ("loom.midi.note", "timbre", "no timbre message in the test message"),
    ("loom.voice.split", "out2", "one voice comes in"),
    ("loom.voice.split", "out3", "one voice comes in"),
    ("loom.voice.split", "out4", "one voice comes in"),
    ("loom.voice.split", "out5", "one voice comes in"),
    ("loom.voice.split", "out6", "one voice comes in"),
    ("loom.voice.split", "out7", "one voice comes in"),
    ("loom.voice.split", "out8", "one voice comes in"),
    ("test.linear", "out", "a mirror of its parameter, 0 as it comes"),
    ("test.panel", "bi", "it has an output for its polarity alone"),
    ("test.panel", "uni", "it has an output for its polarity alone"),
    ("test.smooth", "out", "a mirror of its parameter, 0 as it comes"),
    ("test.steps", "out", "a mirror of its parameter, 0 as it comes"),
];

/// Every module of the app with its driven patch, the test modules too.
fn every_module() -> Vec<&'static ModuleDescriptor> {
    crate::registry(true).browsable().collect()
}

/// The largest absolute sample of each output of a driven module, over the
/// whole run. A one-sample trigger counts.
fn peaks(descriptor: &'static ModuleDescriptor) -> BTreeMap<&'static str, f32> {
    let patch = super::super::driven(descriptor);
    let mut parts = patch
        .prepare(crate::registry(true), EngineConfig::with_sample_rate(48_000.0), None)
        .unwrap_or_else(|e| panic!("{}: {e}", descriptor.id))
        .parts;
    let probes: BTreeMap<_, _> = descriptor
        .outputs
        .iter()
        .enumerate()
        .map(|(port, output)| {
            let output_ref = OutputRef {
                module: ModuleId(MODULE),
                port,
            };
            let probe = parts.controller.add_probe(output_ref, ProbeKind::Meter).unwrap();
            (probe, output.name)
        })
        .collect();
    parts.controller.commit().unwrap();
    if let Some(event) = midi(descriptor) {
        assert!(parts.midi.send(event), "the MIDI queue has room");
    }
    let mut peaks: BTreeMap<_, _> = descriptor.outputs.iter().map(|o| (o.name, 0.0)).collect();
    let block = parts.controller.config().max_block;
    let (mut left, mut right) = (vec![0.0; block], vec![0.0; block]);
    let mut remaining = RUN;
    while remaining > 0 {
        let n = remaining.min(block);
        parts.engine.process(&mut left[..n], &mut right[..n]);
        for reading in parts.telemetry.meters() {
            if let Some(name) = probes.get(&reading.probe) {
                let peak = peaks.get_mut(name).expect("an output");
                *peak = f32::max(*peak, reading.peak);
                *peak = reading.right.map_or(*peak, |(right, _)| peak.max(right));
            }
        }
        remaining -= n;
    }
    peaks
}

/// Every output of a driven module carries a signal at some time in the
/// run, except the named list, each of which really is quiet.
#[test]
fn every_driven_output_carries_a_signal() {
    let quiet: BTreeSet<_> = QUIET.iter().map(|&(id, output, _)| (id, output)).collect();
    let mut found = BTreeSet::new();
    for descriptor in every_module() {
        for (output, peak) in peaks(descriptor) {
            if peak <= crate::monitor::ACTIVITY_THRESHOLD {
                found.insert((descriptor.id, output));
            }
        }
    }
    assert_eq!(found, quiet);
}

/// The modules whose outputs are one-sample triggers are not on the list of
/// quiet outputs, nor is Memory, whose reset wins when both gates rise.
#[test]
fn triggers_and_memory_need_no_exception() {
    for name in [
        "Clock",
        "Transport",
        "Euclidean Rhythm",
        "Divide",
        "Phase Trigger",
        "Chance",
        "Memory",
    ] {
        let module = every_module()
            .into_iter()
            .find(|d| d.name == name)
            .unwrap_or_else(|| panic!("no module {name}"));
        assert!(QUIET.iter().all(|&(id, ..)| id != module.id), "{name}");
    }
}

/// Every input gets a source of its own, except a reset and the Transport's
/// run, and every output a Scope.
#[test]
fn every_input_gets_a_source_of_its_own() {
    for descriptor in every_module() {
        let patch = super::super::driven(descriptor);
        let mut sources = BTreeSet::new();
        for input in descriptor.inputs {
            let cables: Vec<_> = patch
                .cables
                .iter()
                .filter(|c| c.to == (MODULE, input.name.to_owned()))
                .collect();
            let wanted = usize::from(driven(descriptor, input));
            assert_eq!(cables.len(), wanted, "{} {}", descriptor.id, input.name);
            for cable in cables {
                assert!(sources.insert(cable.from.clone()), "{} shares a source", descriptor.id);
            }
        }
        for output in descriptor.outputs {
            let from = (MODULE, output.name.to_owned());
            assert!(patch.cables.iter().any(|c| c.from == from), "{}", descriptor.id);
        }
        // Each module's number is its own.
        let ids: BTreeSet<_> = patch.modules.iter().map(|m| m.id).collect();
        assert_eq!(ids.len(), patch.modules.len(), "{}", descriptor.id);
    }
}

/// Two inputs of one type never get the same signal: their sources differ
/// in kind or in a value.
#[test]
fn two_inputs_of_one_type_differ() {
    for descriptor in every_module() {
        let patch = super::super::driven(descriptor);
        let module = |id: u32| patch.modules.iter().find(|m| m.id == id).expect("a source");
        let mut seen = Vec::new();
        for input in descriptor.inputs.iter().filter(|input| driven(descriptor, input)) {
            let cable = patch
                .cables
                .iter()
                .find(|c| c.to == (MODULE, input.name.to_owned()))
                .expect("a cable");
            let source = module(cable.from.0);
            // Gates take three rates in turn, so the fourth is the first again.
            if input.signal == SignalType::Gate {
                continue;
            }
            let signal = (source.kind.clone(), source.params.clone(), cable.from.1.clone());
            assert!(!seen.contains(&signal), "{} {}", descriptor.id, input.name);
            seen.push(signal);
        }
    }
}

/// The drive rules name values and ports that exist.
#[test]
fn the_values_exist() {
    for descriptor in every_module() {
        for (name, _) in values(descriptor) {
            assert!(descriptor.param_index(name).is_some(), "{} {name}", descriptor.id);
        }
    }
    assert!(midi(&midi::NOTE_IN).is_some());
    assert!(midi(&midi::CONTROLLER_IN).is_some());
}
