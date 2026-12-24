//! The two halves every note source shares: reading a note bundle, and
//! handing notes to its own voices (`docs/design/note-effects.md`, The shared
//! halves of a note source; `docs/design/polyphony.md`, Voice assigner).
//!
//! [`NoteReader`] reads the note inputs of every input voice, up to the widest
//! of them, and gives each frame's rises, falls, and latest finite values.
//! [`NoteWriter`] holds the allocator and writes the five note outputs. Voice
//! assigner is built from both, and the note effects that are sources are too,
//! so every source agrees on what a note is.

use crate::voice::{UNUSED_PITCH, stereo_mean};
use kudelma_core::signal::GateReader;
use kudelma_core::{BlockFlag, PortIo};
use kudelma_dsp::voice::{Allocator, MAX_VOICES, Mode, Note, NoteId};

/// The indices of a source's five note ports, inputs or outputs, looked up
/// by name in its descriptor.
#[derive(Clone, Copy, Debug)]
pub(crate) struct NotePorts {
    /// The `pitch` port.
    pub pitch: usize,
    /// The `gate` port.
    pub gate: usize,
    /// The `velocity` port.
    pub velocity: usize,
    /// The `pressure` port.
    pub pressure: usize,
    /// The `timbre` port.
    pub timbre: usize,
}

impl NotePorts {
    /// The five ports, in the order of polyphony rule 28.
    const fn all(self) -> [usize; 5] {
        [self.pitch, self.gate, self.velocity, self.pressure, self.timbre]
    }
}

/// One input voice's latest finite note values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct NoteValues {
    /// Pitch, 0.1 per octave.
    pub pitch: f32,
    /// Velocity, 0 to 1.
    pub velocity: f32,
    /// Pressure, 0 to 1.
    pub pressure: f32,
    /// Timbre, 0 to 1.
    pub timbre: f32,
}

/// What one frame of input brought: which input voices rose and fell.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct NoteEdges {
    /// Input voices whose gate rose on this frame.
    pub rises: [bool; MAX_VOICES],
    /// Input voices whose gate fell on this frame, including, on the first
    /// frame of a call, held input voices that a narrower cable dropped.
    pub falls: [bool; MAX_VOICES],
}

/// The input half of a note source: one gate reader and one set of latest
/// finite values per input voice. All fixed-size (hard rule 1).
#[derive(Clone, Debug)]
pub(crate) struct NoteReader {
    /// Each input voice's gate, read with the gate thresholds (ADR-0068).
    gates: [GateReader; MAX_VOICES],
    /// Each input voice's latest finite values, held after its note-off.
    last: [NoteValues; MAX_VOICES],
    /// The ports' declared defaults, which `last` starts from (ADR-0043).
    defaults: NoteValues,
    /// How many input voices this call reads: the widest note input.
    inputs: usize,
}

impl NoteReader {
    /// A reader whose values start from the ports' declared `defaults`.
    pub(crate) fn new(defaults: NoteValues) -> Self {
        Self {
            gates: [GateReader::new(); MAX_VOICES],
            last: [defaults; MAX_VOICES],
            defaults,
            inputs: 1,
        }
    }

    /// Starts a call: the input count is the widest of the five note inputs
    /// (polyphony, Voice assigner, "How many input voices can play"). An
    /// unpatched input has width 1, so it never widens the count.
    pub(crate) fn begin(&mut self, io: &PortIo<'_>, ports: NotePorts) {
        self.inputs = ports
            .all()
            .iter()
            .map(|&port| io.input_width(port).voices)
            .max()
            .unwrap_or(1)
            .clamp(1, MAX_VOICES);
    }

    /// How many input voices this call reads.
    pub(crate) fn inputs(&self) -> usize {
        self.inputs
    }

    /// Reads one frame of every input voice: its gate edges, and its latest
    /// finite pitch, velocity, pressure, and timbre. On the first frame of a
    /// call, every held input voice past the input count falls and is set low,
    /// so a narrower cable releases the notes it no longer carries.
    pub(crate) fn read(&mut self, io: &PortIo<'_>, ports: NotePorts, frame: usize) -> NoteEdges {
        let mut edges = NoteEdges::default();
        if frame == 0 {
            for voice in self.inputs..MAX_VOICES {
                edges.falls[voice] = self.gates[voice].is_high();
                self.gates[voice].reset();
            }
        }
        for voice in 0..self.inputs {
            let gate = io.voice_input(ports.gate, voice, 0)[frame].max(io.voice_input(ports.gate, voice, 1)[frame]);
            let was_high = self.gates[voice].is_high();
            let high = self.gates[voice].read(gate);
            edges.rises[voice] = high && !was_high;
            edges.falls[voice] = !high && was_high;
            let values = &mut self.last[voice];
            for (port, value) in [
                (ports.pitch, &mut values.pitch),
                (ports.velocity, &mut values.velocity),
                (ports.pressure, &mut values.pressure),
                (ports.timbre, &mut values.timbre),
            ] {
                let read = stereo_mean(io, port, voice, frame);
                if read.is_finite() {
                    *value = read;
                }
            }
        }
        edges
    }

    /// Whether input voice `voice`'s gate is high.
    pub(crate) fn is_high(&self, voice: usize) -> bool {
        self.gates[voice].is_high()
    }

    /// Input voice `voice`'s note, keyed by the input voice it arrives on.
    pub(crate) fn note(&self, voice: usize) -> Note {
        let values = self.last[voice];
        Note {
            id: NoteId(voice as u64),
            pitch: values.pitch,
            velocity: values.velocity,
            pressure: values.pressure,
            timbre: values.timbre,
        }
    }

    /// Back to the state of a new reader: every gate low, every value at its
    /// port default.
    pub(crate) fn reset(&mut self) {
        self.gates = [GateReader::new(); MAX_VOICES];
        self.last = [self.defaults; MAX_VOICES];
    }
}

/// The output half of a note source: the shared allocator, and the five
/// outputs written from its voices.
#[derive(Clone, Debug, Default)]
pub(crate) struct NoteWriter {
    allocator: Allocator,
    /// Whether any voice's gate was high at a frame written since the last
    /// take, for a `gate` lamp.
    lit: BlockFlag,
}

impl NoteWriter {
    /// Begins a frame: configures the allocator for `capacity` voices, `mode`,
    /// and `unison`, then begins its frame with each output voice's `level`
    /// when the `level` input reads a cable, so Quietest steals by this
    /// frame's levels and acts as Oldest without one (polyphony, rule 20).
    pub(crate) fn begin_frame(
        &mut self,
        io: &PortIo<'_>,
        level: usize,
        capacity: usize,
        mode: Mode,
        unison: usize,
        frame: usize,
    ) {
        self.allocator.configure(capacity, mode, unison);
        let mut levels = [0.0; MAX_VOICES];
        for (voice, value) in levels[..capacity].iter_mut().enumerate() {
            *value = stereo_mean(io, level, voice, frame);
        }
        let patched = !io.uses_default(level);
        self.allocator.begin_frame(patched.then_some(&levels[..capacity]));
    }

    /// The allocator, to send note-ons, note-offs, and updates to.
    pub(crate) fn allocator(&mut self) -> &mut Allocator {
        &mut self.allocator
    }

    /// 1.0 if any voice's gate was high at a frame written since the last
    /// take, else 0.0, for a `gate` lamp of the Gate kind. Clears it.
    pub(crate) fn take_lit(&self) -> f32 {
        self.lit.take()
    }

    /// Writes the five outputs of every voice for `frame`. A voice that never
    /// had a note writes what Note input writes for one.
    pub(crate) fn write(&self, io: &mut PortIo<'_>, outputs: NotePorts, frame: usize) {
        for (voice, state) in self.allocator.voices().iter().enumerate() {
            let note = state.note;
            io.voice_output(outputs.pitch, voice, 0)[frame] = note.map_or(UNUSED_PITCH, |note| note.pitch);
            io.voice_output(outputs.gate, voice, 0)[frame] = if state.gate { 1.0 } else { 0.0 };
            self.lit.record(state.gate);
            io.voice_output(outputs.velocity, voice, 0)[frame] = note.map_or(0.0, |note| note.velocity);
            io.voice_output(outputs.pressure, voice, 0)[frame] = note.map_or(0.0, |note| note.pressure);
            io.voice_output(outputs.timbre, voice, 0)[frame] = note.map_or(0.0, |note| note.timbre);
        }
    }

    /// Forgets every note, and a gate not yet shown.
    pub(crate) fn reset(&mut self) {
        self.allocator.reset();
        // Defensive: the engine takes the flag after each block, so it is
        // almost always empty here (telemetry.md, Gate values, rule 6).
        self.lit.clear();
    }
}
