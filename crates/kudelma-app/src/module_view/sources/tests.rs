use super::*;
use kudelma_core::{EngineConfig, ModuleId, OutputKey, OutputRef, ProbeKind};
use std::collections::{BTreeMap, BTreeSet};

mod lists;
use kudelma_modules::{acoustic, chaos, clock, io, note, osc, phys, sample, transport};
use lists::{QUIET, STEADY};

/// The test run: 2.2 seconds at 48 kHz.
const RUN: usize = 105_600;
/// How long parameters and fades settle before an output is heard.
const SETTLE: usize = 4_800;
/// How much a block must differ for its output to change.
const CHANGE: f32 = 1e-4;

/// Every module of the app with its driven patch, the test modules too.
fn every_module() -> Vec<&'static ModuleDescriptor> {
    crate::registry(true).browsable().collect()
}

/// What an output did over a run.
#[derive(Debug, Clone, Copy, Default)]
struct Heard {
    /// Its largest absolute sample. A one-sample trigger counts.
    peak: f32,
    /// The peak, RMS, and last sample of its first block after the settling.
    first: Option<[f32; 3]>,
    /// Whether a later block differs.
    changes: bool,
}

impl Heard {
    /// Adds a block's peak, RMS, and last sample.
    fn add(&mut self, block: [f32; 3]) {
        self.peak = self.peak.max(block[0]);
        match self.first {
            None => self.first = Some(block),
            Some(first) => {
                let moved = first.iter().zip(block).any(|(a, b)| (a - b).abs() > CHANGE);
                self.changes |= moved;
            }
        }
    }
}

/// Runs a driven module, and gives what each of its outputs did. The
/// engine's own output must stay at 0 throughout.
fn heard(descriptor: &'static ModuleDescriptor) -> BTreeMap<&'static str, Heard> {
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
    // A run that is not in real time builds every table's levels before it
    // plays (wavetables.md, rule 15), so a wavetable plays the same however
    // many tables the process built before.
    parts.controller.build_levels_now().unwrap();
    for event in midi(descriptor) {
        assert!(parts.midi.send(event), "the MIDI queue has room");
    }
    let mut heard: BTreeMap<_, _> = descriptor.outputs.iter().map(|o| (o.name, Heard::default())).collect();
    let block = parts.controller.config().max_block;
    let (mut left, mut right) = (vec![0.0; block], vec![0.0; block]);
    let mut done = 0;
    while done < RUN {
        let n = (RUN - done).min(block);
        parts.engine.process(&mut left[..n], &mut right[..n]);
        assert!(
            left[..n].iter().chain(&right[..n]).all(|&sample| sample == 0.0),
            "{} plays a sound nobody asked for",
            descriptor.id
        );
        for reading in parts.telemetry.meters() {
            if done >= SETTLE
                && let Some(name) = probes.get(&reading.probe)
            {
                let peak = reading.right.map_or(reading.peak, |(right, _)| right.max(reading.peak));
                let output = heard.get_mut(name).expect("an output");
                output.add([peak, reading.rms, reading.last]);
            }
        }
        done += n;
    }
    heard
}

/// Every output of a driven module carries a signal that changes at some
/// time in the run, except two named lists, each of which really is quiet or
/// steady. No driven patch sends a sound to the audio output.
#[test]
fn every_driven_output_carries_a_signal() {
    let named = |list: &[(OutputKey, &'static str)]| -> BTreeSet<_> {
        list.iter()
            .map(|&(output, _)| (output.descriptor().id, output.name()))
            .collect()
    };
    let (mut quiet, mut steady) = (BTreeSet::new(), BTreeSet::new());
    for descriptor in every_module() {
        for (output, heard) in heard(descriptor) {
            if heard.peak <= crate::monitor::ACTIVITY_THRESHOLD {
                quiet.insert((descriptor.id, output));
            } else if !heard.changes {
                steady.insert((descriptor.id, output));
            }
        }
    }
    assert_eq!(quiet, named(QUIET));
    assert_eq!(steady, named(STEADY));
}

/// A driven Audio Out gets a cable, and only zeros come down it: its driven
/// view must not play noise at full scale to the speakers.
#[test]
fn a_driven_audio_out_is_silent() {
    let out = super::super::find(io::AUDIO_OUT.id, false).unwrap();
    let patch = super::super::driven(out);
    let cable = patch.cables.iter().find(|c| c.to == (MODULE, "in".to_owned()));
    let source = cable.map(|c| c.from.0).expect("the jack is patched");
    let source = patch.modules.iter().find(|m| m.id == source).unwrap();
    assert_eq!(source.kind, math::CONSTANT.kind());
    assert_eq!(source.params.get("value"), Some(&kudelma_core::SavedValue::Number(0.0)));
    // `heard` checks that the engine plays zeros.
    assert!(heard(out).is_empty(), "it has no outputs");
    // No other driven patch holds an audio output at all.
    let outputs: BTreeSet<_> = every_module()
        .into_iter()
        .filter(|d| matches!(d.role, ModuleRole::AudioOutput(None)))
        .map(|d| d.kind())
        .collect();
    for descriptor in every_module().into_iter().filter(|d| d.id != out.id) {
        let patch = super::super::driven(descriptor);
        assert!(
            patch.modules.iter().all(|m| !outputs.contains(&m.kind)),
            "{}",
            descriptor.id
        );
    }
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
        "Phase Ratio",
        "Chance",
        "Memory",
    ] {
        let module = every_module()
            .into_iter()
            .find(|d| d.name == name)
            .unwrap_or_else(|| panic!("no module {name}"));
        assert!(QUIET.iter().all(|&(output, _)| !output.is_of(module)), "{name}");
    }
}

/// Every input gets a source of its own, except a reset, the Transport's
/// run, Chord's velocity, the Buffer Reader's trigger, Bounce's drop, and the
/// Cymbal's pedal, and every output
/// a Scope.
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
            // Written out here, not taken from the code it checks.
            let transport = descriptor.id == transport::TRANSPORT.id;
            let chord = descriptor.id == note::CHORD_SEQUENCER.id;
            let reader = descriptor.id == sample::READER.id;
            let hub = descriptor.id == clock::START_RESET.id;
            let bounce = descriptor.id == phys::BOUNCE.id;
            let pendulum = descriptor.id == phys::PENDULUM.id;
            let attractor = descriptor.id == chaos::ATTRACTOR.id || descriptor.id == chaos::ITERATED_MAP.id;
            let chaotic = descriptor.id == chaos::CHAOTIC_SOURCE.id;
            let oscillator = descriptor.id == osc::OSCILLATOR.id;
            let cymbal = descriptor.id == acoustic::CYMBAL.id;
            let left_out: &[&str] = match (transport, chord, reader, bounce) {
                (true, ..) => &["run"],
                _ if hub => &[],
                _ if pendulum => &["release"],
                _ if attractor => &["phase", "reset"],
                _ if chaotic => &["phase", "sync"],
                _ if oscillator => &["phase", "reset"],
                _ if cymbal => &["pedal"],
                (_, true, ..) => &["reset", "velocity"],
                (_, _, true, _) => &["trigger"],
                (.., true) => &["drop"],
                _ => &["reset"],
            };
            let wanted = usize::from(!left_out.contains(&input.name));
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
            let signal = (source.kind.clone(), source.params.clone(), cable.from.1.clone());
            // Gates take three rates in turn, so the fourth is the first again.
            let gates = seen.iter().filter(|(of_type, _)| *of_type == SignalType::Gate).count();
            let again = input.signal == SignalType::Gate && gates >= GATE_RATES.len();
            let signal = (input.signal, signal);
            assert!(again || !seen.contains(&signal), "{} {}", descriptor.id, input.name);
            seen.push(signal);
        }
    }
}

/// The drive rules name values and ports that exist.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "edge: checks that the drive rules name parameters that exist (ADR-0080)"
)]
fn the_values_exist() {
    for descriptor in every_module() {
        for (name, _) in values(descriptor) {
            assert!(descriptor.param_index(name).is_some(), "{} {name}", descriptor.id);
        }
    }
    assert!(!midi(&midi::NOTE_IN).is_empty());
    assert!(!midi(&midi::CONTROLLER_IN).is_empty());
    assert!(!midi(&midi::KEY_STATE).is_empty());
    assert_eq!(midi(&kudelma_modules::display::NOTE_MONITOR).len(), 2);
}
