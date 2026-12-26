//! The test signals that drive one module: a source of its own for every
//! input, and a Scope on every output, so the engine runs the module
//! (`docs/design/visual-system.md`, The test signals). `--drive` and the
//! module sheet share them.

use super::MODULE;
use kudelma_core::{MidiEvent, ModuleDescriptor, ModuleRole, PortSpec, SignalType, param_index};
use kudelma_modules::{
    acoustic::CYMBAL,
    chaos,
    clock::{CLOCK, START_RESET},
    display, gate,
    lfo::LFO,
    math, midi, mix,
    note::CHORD_SEQUENCER,
    osc, phys,
    pitch::SCALE,
    rand::RANDOM,
    sample,
    seq::LANES,
    transport::TRANSPORT,
    ui,
};
use kudelma_patch::{Patch, PatchCable, PatchModule};

/// How far the Transport, the sources, and the Scopes stand from the module,
/// in grid units, so the opening view does not show them.
pub(crate) const FAR: f32 = 5_000.0;
/// The room from one source or Scope to the next, in grid units.
pub(crate) const APART: f32 = 600.0;
/// The first source's number, after the module and the Transport.
pub(crate) const FIRST: u32 = 3;
/// The Clock rates the gate inputs take in turn: each rises many times in a
/// short run, and no two have the same rises.
const GATE_RATES: [&str; 3] = ["1/8", "1/8 triplet", "1/16"];
/// The Clock rate that triggers a pitch source.
const PITCH_RATE: &str = "1/8";
/// How far a pitch source goes to each side of middle C: one octave.
const PITCH_REACH: f32 = 0.1;
/// What the first slow source's rate adds to its input's number, in Hz. The
/// rates then have no common period in a short run.
const RATE_OFFSET: f32 = 0.3;

/// The octave of the first wave a Scope shows.
const FIRST_OCTAVE: f32 = -1.0;
/// The value a driven Macro has.
const MACRO_VALUE: f32 = 0.7;

/// The channel every test MIDI message uses.
const CHANNEL: u8 = 0;
/// The note a driven MIDI Note and Key State hear: A3, as the Hold note button plays it.
const NOTE: u8 = 57;
/// The key a driven Key State watches: the test note, in semitones from
/// middle C.
const KEY_STATE_KEY: f32 = NOTE as f32 - 60.0;
/// How hard the note is played, and the value of the control change.
const STRENGTH: u8 = 100;
/// The controller a driven MIDI Controller hears: its own default.
const CONTROLLER: u8 = 1;

/// The lane a driven Chord plays: four chords, one a step, so each step
/// moves its notes and its outputs.
const CHORD_LANE: &str = r#"Patch(version: 1, metadata: Metadata(name: "Chord lane"), modules: [
    PatchModule(id: 1, kind: "core.seq.chords@1", data: {"chords": Pattern(lanes: [Chords(chords: {
        0: Chord(root: Name("C"), shape: "major"),
        1: Chord(root: Name("A"), shape: "minor"),
        2: Chord(root: Name("F"), shape: "major"),
        3: Chord(root: Name("G"), shape: "7"),
    })])}),
])"#;

/// The rows a driven Multi-Lane Sequencer plays: every row with gates on
/// and off, values that change, and an accent, so every output moves.
const SEQUENCER_ROWS: &str = r#"Patch(version: 1, metadata: Metadata(name: "Sequencer rows"), modules: [
    PatchModule(id: 1, kind: "core.seq.lanes@1", data: {"pattern": Pattern(lanes: [
        Steps(on: [0, 2, 3, 5], values: [0.2, 0.0, 0.8, 0.4, 0.0, 0.6], accent: [0]),
        Steps(on: [0, 1, 2, 4], values: [0.0, 0.3, 0.1, 0.0, 0.5], accent: [2]),
        Steps(on: [0, 1, 3], values: [0.9, 0.2, 0.0, 0.5], accent: [1]),
        Steps(on: [1, 2, 3], values: [0.0, 0.7, 0.3, 0.6], accent: [3]),
    ])}),
])"#;

/// Cables the test signals into the module.
pub(crate) fn cable(patch: &mut Patch, descriptor: &'static ModuleDescriptor) {
    let mut bench = Bench {
        patch,
        next: FIRST,
        left: 0,
        right: 0,
    };
    for &(name, value) in values(descriptor) {
        bench.patch.modules[0]
            .params
            .insert(name.to_owned(), descriptor.saved(name, value));
    }
    if descriptor.id == CHORD_SEQUENCER.id {
        let mut lane = Patch::from_ron(CHORD_LANE).expect("the driven Chord's lane reads");
        bench.patch.modules[0].data = lane.modules.remove(0).data;
    } else if descriptor.id == LANES.id {
        let mut rows = Patch::from_ron(SEQUENCER_ROWS).expect("the driven sequencer's rows read");
        bench.patch.modules[0].data = rows.modules.remove(0).data;
    }
    let mut seen: Vec<SignalType> = Vec::new();
    for input in descriptor.inputs.iter().filter(|input| driven(descriptor, input)) {
        seen.push(input.signal);
        let k = seen.iter().filter(|signal| **signal == input.signal).count();
        let from = bench.source(descriptor, input.signal, k);
        bench.join(from, (MODULE, input.name));
    }
    for output in descriptor.outputs {
        let scope = bench.add(&display::SCOPE, Side::Right, &[]);
        bench.join((MODULE, output.name), (scope, display::SCOPE.inputs[0].name));
    }
}

/// Holds the module's input `input` at `value`, from a Constant on the left.
/// A value past the top of the Constant's range is reached by multiplying
/// by that top as often as needed, through Multiply modules, so a sheet can
/// show a long number.
pub(crate) fn hold(patch: &mut Patch, input: &str, value: f32) {
    let index = param_index!(math::CONSTANT, "value");
    let top = math::CONSTANT.params[index].max;
    let next = patch
        .modules
        .iter()
        .map(|module| module.id)
        .max()
        .map_or(FIRST, |id| id + 1);
    let mut bench = Bench {
        patch,
        next: next.max(FIRST),
        left: 0,
        right: 0,
    };
    let mut times = 0;
    let mut base = value;
    while base.abs() > top {
        base /= top;
        times += 1;
    }
    let mut from = (bench.add(&math::CONSTANT, Side::Left, &[("value", base)]), "out");
    for _ in 0..times {
        let scale = bench.add(&math::CONSTANT, Side::Left, &[("value", top)]);
        let multiply = bench.add(&math::MUL, Side::Left, &[]);
        bench.join(from, (multiply, math::MUL.inputs[0].name));
        bench.join((scale, "out"), (multiply, math::MUL.inputs[1].name));
        from = (multiply, "out");
    }
    bench.join(from, (MODULE, input));
}

/// Plays a sine of this peak on each side, left then right, into the
/// module's input `input`: for a sheet only, which plays no sound, so an
/// audio output's meter can be seen at work.
pub(crate) fn play(patch: &mut Patch, input: &str, peaks: [f32; 2]) {
    let next = patch.modules.iter().map(|module| module.id + 1).max();
    let mut bench = Bench {
        patch,
        next: next.unwrap_or(FIRST).max(FIRST),
        left: 0,
        right: 0,
    };
    let sine = bench.add(&osc::OSCILLATOR, Side::Left, &[]);
    let join = bench.add(&mix::JOIN, Side::Left, &[]);
    for (side, peak) in mix::JOIN.inputs.iter().zip(peaks) {
        let level = bench.add(&math::CONSTANT, Side::Left, &[("value", 1.0)]);
        // A Constant ends at 1, so a louder side is two of them, added.
        let sum = bench.add(&math::ADD, Side::Left, &[]);
        let over = bench.add(&math::CONSTANT, Side::Left, &[("value", peak - 1.0)]);
        let multiply = bench.add(&math::MUL, Side::Left, &[]);
        bench.join((level, "out"), (sum, math::ADD.inputs[0].name));
        bench.join((over, "out"), (sum, math::ADD.inputs[1].name));
        bench.join((sine, "out"), (multiply, math::MUL.inputs[0].name));
        bench.join((sum, "out"), (multiply, math::MUL.inputs[1].name));
        bench.join((multiply, "out"), (join, side.name));
    }
    bench.join((join, "out"), (MODULE, input));
}

/// The MIDI messages a driven module hears, none if it reads no MIDI. Note
/// Monitor hears a note and a controller, so both of its rows show a value.
pub(crate) fn midi(descriptor: &ModuleDescriptor) -> Vec<MidiEvent> {
    let note = MidiEvent::note_on(0, CHANNEL, NOTE, STRENGTH);
    let controller = MidiEvent::control_change(0, CHANNEL, CONTROLLER, STRENGTH);
    if descriptor.id == midi::NOTE_IN.id || descriptor.id == midi::KEY_STATE.id {
        vec![note]
    } else if descriptor.id == midi::CONTROLLER_IN.id {
        vec![controller]
    } else if descriptor.id == display::NOTE_MONITOR.id {
        vec![note, controller]
    } else {
        Vec::new()
    }
}

/// The values a driven module gets because it has no input to drive,
/// because what it holds as it comes never changes, or, for Bounce, because
/// its default fall is too long for End to fire within the run.
fn values(descriptor: &ModuleDescriptor) -> &'static [(&'static str, f32)] {
    if descriptor.id == ui::BUTTON.id {
        &[("on", 1.0)]
    } else if descriptor.id == ui::MACRO.id {
        &[("value", MACRO_VALUE)]
    } else if descriptor.id == SCALE.id {
        // Four scales on different roots, so each step moves every output.
        &[("scales", 4.0), ("root2", 7.0), ("root3", 5.0), ("root4", 2.0)]
    } else if descriptor.id == gate::MARKOV.id {
        // A seed whose line is off the root when the run ends, so the
        // readout shows a degree that moved.
        &[("seed", 2.0)]
    } else if descriptor.id == midi::KEY_STATE.id {
        // The key the test note plays, in semitones from middle C, so Held
        // goes high as well as Any and Count.
        &[("key", KEY_STATE_KEY)]
    } else if descriptor.id == phys::BOUNCE.id {
        // A short fall, so the ball rests (about 0.39 s) and End fires
        // within the run.
        &[("fall", 0.05)]
    } else if descriptor.id == phys::PENDULUM.id {
        // A fast swing from high up, so the tip tumbles within the run.
        &[("rate", 2.0), ("lift", 0.9)]
    } else if descriptor.id == chaos::ATTRACTOR.id || descriptor.id == chaos::ITERATED_MAP.id {
        // A fast own phase, so the point moves far, or the map steps often,
        // within the run.
        &[("rate", 20.0)]
    } else {
        &[]
    }
}

/// Whether an input gets a source. A reset would restart its sequence each
/// time, and a low gate on the Transport's run would stop it for good. The
/// Transport's reset is driven, so that its position jumps, and the Start and
/// Reset Hub's, since passing resets on is its job. Chord reads its
/// velocity only when a note starts, where a sine source can be below 0 each
/// time, so it keeps its default of 1. The Buffer Reader ignores its trigger
/// while its phase has a cable, so a trigger cable would show an input at
/// work that does nothing (buffer-reader.md, Words). Bounce's drop restarts
/// the fall as a reset does, and a clock on it would drop the ball again
/// before it lands, so it keeps its normal: the Transport starting drops it once.
/// Pendulum's release is the same: the Transport starting lets the arms go
/// once, and they swing. Attractor's and Chaos Steps's phases keep their
/// normal too: their own phase at Rate moves them steadily, where a driven
/// phase would jump back and forth.
/// The Chaotic Source keeps its own phase and leaves Sync unpatched: a slow
/// LFO on its phase would crawl the system at a few hertz, which its DC
/// blocker takes away, and a sync cable would restart it at each wrap.
/// The Oscillator keeps its own phase, so the pitch source plays it and its
/// face names the note: a phase cable would leave it no pitch of its own
/// (module-faces.md, The Waveform face).
/// The Cymbal's Pedal keeps its normal, the knob: a cable there replaces the
/// knob, so each case's foot would be the cable's, and the cases would show
/// one picture under different names.
fn driven(descriptor: &ModuleDescriptor, input: &PortSpec) -> bool {
    if descriptor.id == CYMBAL.id {
        input.name != "pedal"
    } else if descriptor.id == phys::BOUNCE.id {
        input.name != "drop"
    } else if descriptor.id == phys::PENDULUM.id {
        input.name != "release"
    } else if descriptor.id == chaos::ATTRACTOR.id || descriptor.id == chaos::ITERATED_MAP.id {
        !matches!(input.name, "phase" | "reset")
    } else if descriptor.id == chaos::CHAOTIC_SOURCE.id {
        !matches!(input.name, "phase" | "sync")
    } else if descriptor.id == osc::OSCILLATOR.id {
        input.name != "phase"
    } else if descriptor.id == TRANSPORT.id {
        input.name != "run"
    } else if descriptor.id == sample::READER.id {
        input.name != "trigger"
    } else if descriptor.id == START_RESET.id {
        true
    } else if descriptor.id == CHORD_SEQUENCER.id {
        !matches!(input.name, "reset" | "velocity")
    } else {
        input.name != "reset"
    }
}

/// Which side of the module a helper stands on.
#[derive(Clone, Copy)]
enum Side {
    /// The sources, with the Transport in the first place.
    Left,
    /// The Scopes.
    Right,
}

/// The patch while its sources are added.
struct Bench<'a> {
    /// The patch.
    patch: &'a mut Patch,
    /// The next free module number.
    next: u32,
    /// How many sources stand on the left.
    left: u16,
    /// How many Scopes stand on the right.
    right: u16,
}

impl Bench<'_> {
    /// Adds the source for input `k` of its type, and gives its output.
    fn source(&mut self, descriptor: &ModuleDescriptor, signal: SignalType, k: usize) -> (u32, &'static str) {
        let number = k as f32;
        match signal {
            // A driven view never plays a sound nobody asked for: noise at
            // full scale here would go straight to the speakers.
            _ if matches!(descriptor.role, ModuleRole::AudioOutput(_)) => {
                (self.add(&math::CONSTANT, Side::Left, &[("value", 0.0)]), "out")
            }
            SignalType::Audio if [display::SCOPE.id, display::XY.id].contains(&descriptor.id) => {
                let octave = FIRST_OCTAVE + number - 1.0;
                (self.add(&osc::OSCILLATOR, Side::Left, &[("octave", octave)]), "out")
            }
            SignalType::Audio => (self.add(&osc::NOISE, Side::Left, &[("seed", number)]), "out"),
            // A Clock follows the Transport, so it cannot time its reset.
            SignalType::Gate if descriptor.id == TRANSPORT.id => (self.slow(number), "out"),
            SignalType::Modulation => (self.slow(number), "out"),
            SignalType::Phase => (self.slow(number), "phase"),
            SignalType::Gate => (self.clock(GATE_RATES[(k - 1) % GATE_RATES.len()]), "gate"),
            SignalType::Pitch => {
                let clock = self.clock(PITCH_RATE);
                let random = self.add(
                    &RANDOM,
                    Side::Left,
                    &[("low", -PITCH_REACH), ("high", PITCH_REACH), ("seed", number)],
                );
                self.join((clock, "gate"), (random, "trigger"));
                (random, "out")
            }
        }
    }

    /// Adds an LFO: free, a sine, as it comes.
    fn slow(&mut self, number: f32) -> u32 {
        self.add(&LFO, Side::Left, &[("rate", number + RATE_OFFSET)])
    }

    /// Adds a Clock at a rate, high for half of each cycle, as it comes.
    fn clock(&mut self, rate: &str) -> u32 {
        let choices = CLOCK.params[param_index!(CLOCK, "note")].options.choices;
        let index = choices.iter().position(|name| *name == rate).expect("a Clock rate");
        self.add(&CLOCK, Side::Left, &[("note", index as f32)])
    }

    /// Adds a module with these values, and gives its number.
    fn add(&mut self, descriptor: &ModuleDescriptor, side: Side, values: &[(&str, f32)]) -> u32 {
        let id = self.next;
        self.next += 1;
        let (x, row) = match side {
            Side::Left => (-FAR, &mut self.left),
            Side::Right => (FAR, &mut self.right),
        };
        // The Transport has the first place on the left.
        *row += 1;
        let mut module = PatchModule::new(id, descriptor.kind());
        module.position = Some((x, APART * f32::from(*row)));
        module.params = values
            .iter()
            .map(|&(name, value)| (name.to_owned(), descriptor.saved(name, value)))
            .collect();
        self.patch.modules.push(module);
        id
    }

    /// Cables an output to an input.
    fn join(&mut self, from: (u32, &str), to: (u32, &str)) {
        self.patch.cables.push(PatchCable {
            from: (from.0, from.1.to_owned()),
            to: (to.0, to.1.to_owned()),
        });
    }
}

#[cfg(test)]
mod tests;
