use super::*;
use loom_core::{EngineConfig, ModuleId, OutputRef, ProbeKind};
use std::collections::{BTreeMap, BTreeSet};

/// The test run: 1.1 seconds at 48 kHz.
const RUN: usize = 52_800;
/// How long parameters and fades settle before an output is heard.
const SETTLE: usize = 4_800;
/// How much a block must differ for its output to change.
const CHANGE: f32 = 1e-4;

/// The outputs that stay at 0 for the whole run, each with its reason.
const QUIET: &[(&str, &str, &str)] = &[
    ("loom.gate.step-select", "gate5", "the cycle has four steps"),
    ("loom.gate.step-select", "gate6", "the cycle has four steps"),
    ("loom.gate.step-select", "gate7", "the cycle has four steps"),
    ("loom.gate.step-select", "gate8", "the cycle has four steps"),
    (
        "loom.logic.shift-register",
        "out3",
        "seed 1 starts its loop with stages 4 and 5 high, which come round to stages 3 and 4 only after the run's six clocks",
    ),
    (
        "loom.logic.shift-register",
        "out4",
        "seed 1 starts its loop with stages 4 and 5 high, which come round to stages 3 and 4 only after the run's six clocks",
    ),
    ("loom.logic.state-machine", "gate5", "the machine has four states"),
    ("loom.logic.state-machine", "gate6", "the machine has four states"),
    ("loom.logic.state-machine", "gate7", "the machine has four states"),
    ("loom.logic.state-machine", "gate8", "the machine has four states"),
    ("loom.math.constant", "out", "a constant, 0 as it comes"),
    ("loom.pitch.constant", "out", "a constant, middle C (0) as it comes"),
    ("loom.struct.input", "out", "at the root nothing feeds a Patch Input"),
    ("loom.io.audio-in", "out", "no audio device in a test"),
    ("loom.io.midi-note", "pressure", "no key pressure in the test message"),
    ("loom.io.midi-note", "timbre", "no timbre message in the test message"),
    (
        "loom.mod.function-generator",
        "end",
        "the clock triggers again before the 0.2 s fall ends",
    ),
    (
        "loom.mod.note-values",
        "b",
        "the driven pitch never lands on this note name",
    ),
    (
        "loom.mod.note-values",
        "d",
        "the driven pitch never lands on this note name",
    ),
    (
        "loom.mod.note-values",
        "e",
        "the driven pitch never lands on this note name",
    ),
    (
        "loom.mod.note-values",
        "f",
        "the driven pitch never lands on this note name",
    ),
    (
        "loom.mod.note-values",
        "f_sharp",
        "the driven pitch never lands on this note name",
    ),
    (
        "loom.mod.note-values",
        "g",
        "the driven pitch never lands on this note name",
    ),
    (
        "loom.mod.note-values",
        "g_sharp",
        "the driven pitch never lands on this note name",
    ),
    ("loom.note.chord", "pressure", "Chord sends no key pressure"),
    ("loom.note.chord", "timbre", "Chord sends no timbre"),
    (
        "loom.note.arpeggiator",
        "pressure",
        "the Arpeggiator sends no key pressure",
    ),
    ("loom.note.arpeggiator", "timbre", "the Arpeggiator sends no timbre"),
    (
        "loom.phase.span",
        "bar_number",
        "the run stays in the first bar of the span",
    ),
    ("loom.phase.span", "trigger", "a span of 4 bars outlasts the run"),
    ("loom.phase.split", "phase5", "the cycle has four parts"),
    ("loom.phase.split", "phase6", "the cycle has four parts"),
    ("loom.phase.split", "phase7", "the cycle has four parts"),
    ("loom.phase.split", "phase8", "the cycle has four parts"),
    ("loom.voice.split", "out2", "one voice comes in"),
    ("loom.voice.split", "out3", "one voice comes in"),
    ("loom.voice.split", "out4", "one voice comes in"),
    ("loom.voice.split", "out5", "one voice comes in"),
    ("loom.voice.split", "out6", "one voice comes in"),
    ("loom.voice.split", "out7", "one voice comes in"),
    ("loom.voice.split", "out8", "one voice comes in"),
    (
        "test.data",
        "table",
        "the app builds no wavetable levels yet, so its slot plays nothing",
    ),
    ("test.linear", "out", "a mirror of its parameter, 0 as it comes"),
    ("test.panel", "bi", "it has an output for its polarity alone"),
    ("test.panel", "uni", "it has an output for its polarity alone"),
    ("test.sequence", "chord", "its pattern holds no chord"),
    ("test.sequence", "notes", "its clip holds no notes"),
    ("test.shape", "out", "it has an output for its colour alone"),
    ("test.smooth", "out", "a mirror of its parameter, 0 as it comes"),
    ("test.steps", "out", "a mirror of its parameter, 0 as it comes"),
];

/// The outputs that hold one value for the whole run, each with its reason.
const STEADY: &[(&str, &str, &str)] = &[
    ("loom.clock.transport", "playing", "the Transport runs throughout"),
    ("loom.level.constant", "out", "a constant, 1 as it comes"),
    (
        "loom.clock.quantise",
        "gate",
        "a rise comes in every grid step, so the gate holds high",
    ),
    ("loom.io.midi-controller", "out", "one control change, held"),
    ("loom.io.midi-note", "gate", "one note, held"),
    (
        "loom.mod.envelope-follower",
        "gate",
        "the driven noise stays above the -30 dB threshold",
    ),
    ("loom.io.midi-note", "pitch", "one note, held"),
    ("loom.io.midi-note", "velocity", "one note, held"),
    (
        "loom.note.chord",
        "velocity",
        "its velocity input keeps its default of 1",
    ),
    (
        "loom.note.strum",
        "pitch",
        "each note takes the next of 8 voices, and the meter reads the first ones, which keep their first notes",
    ),
    (
        "loom.note.hold",
        "pitch",
        "each note takes the next of 8 voices, and the meter reads the first ones, which keep their first notes",
    ),
    ("loom.control.button", "gate", "on throughout"),
    ("loom.control.macro", "out", "one value throughout"),
    (
        "test.follow",
        "notes",
        "no Scale and Tuning module: 12 notes throughout",
    ),
    ("test.log", "out", "a mirror of its parameter"),
    ("test.modulator", "out", "its level, at rate 0 by default"),
];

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
    if let Some(event) = midi(descriptor) {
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
    let named = |list: &[(&'static str, &'static str, &'static str)]| -> BTreeSet<_> {
        list.iter().map(|&(id, output, _)| (id, output)).collect()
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
    let out = super::super::find("loom.io.audio-out", false).unwrap();
    let patch = super::super::driven(out);
    let cable = patch.cables.iter().find(|c| c.to == (MODULE, "in".to_owned()));
    let source = cable.map(|c| c.from.0).expect("the jack is patched");
    let source = patch.modules.iter().find(|m| m.id == source).unwrap();
    assert_eq!(source.kind, math::CONSTANT.kind());
    assert_eq!(source.params.get("value"), Some(&0.0));
    // `heard` checks that the engine plays zeros.
    assert!(heard(out).is_empty(), "it has no outputs");
    // No other driven patch holds an audio output at all.
    let outputs: BTreeSet<_> = every_module()
        .into_iter()
        .filter(|d| matches!(d.role, ModuleRole::AudioOutput))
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

/// Every input gets a source of its own, except a reset, the Transport's
/// run, Chord's velocity, the Buffer Reader's trigger, and Bounce's drop, and every output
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
            let transport = descriptor.id == "loom.clock.transport";
            let chord = descriptor.id == "loom.note.chord";
            let reader = descriptor.id == "loom.sample.reader";
            let hub = descriptor.id == "loom.clock.start-reset";
            let bounce = descriptor.id == "loom.phys.bounce";
            let left_out: &[&str] = match (transport, chord, reader, bounce) {
                (true, ..) => &["run"],
                _ if hub => &[],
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
fn the_values_exist() {
    for descriptor in every_module() {
        for (name, _) in values(descriptor) {
            assert!(descriptor.param_index(name).is_some(), "{} {name}", descriptor.id);
        }
    }
    assert!(midi(&midi::NOTE_IN).is_some());
    assert!(midi(&midi::CONTROLLER_IN).is_some());
}
