//! Note hold (MT-NOTE-06): sets or scales how long notes last, or keeps them
//! sounding after the keys are released (`docs/design/note-effects.md`,
//! Note hold).
//!
//! It is a note source (Rules for sources), built from the shared halves in
//! `crate::note::stream`. A note is keyed by its pitch, so it can outlive the
//! input voice it came on. The sounding notes and their ends wait in a fixed
//! list, so nothing is allocated while the module runs.

pub(crate) mod picture;
#[cfg(test)]
mod tests;

use crate::clock::{NOTE_LENGTHS, rate_index, rate_seconds};
use crate::note::stream::{NotePorts, NoteReader, NoteValues, NoteWriter};
use crate::voice::{NOTE_INPUTS, OLDEST, VOICE_OUTPUTS, allocator_mode, mode_param, voices_param};
use kudelma_core::signal::GateReader;
use kudelma_core::{
    Channels, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel, ParamOptions, ParamSpec, PortDefault, PortIo,
    PortRange, PortSpec, ProcessContext, SignalType, Tempo, Widget, input_index, output_index, param_index,
};
use kudelma_dsp::voice::{MAX_VOICES, Note, NoteId, Waiting};

/// The most notes the list keeps (note effects, Note hold).
pub(crate) const HELD: usize = 32;

/// `core.note.hold` (MT-NOTE-06): sets or scales note lengths, or keeps notes
/// sounding after their keys.
pub static HOLD: ModuleDescriptor = ModuleDescriptor {
    id: "core.note.hold",
    version: 1,
    name: "Note Hold",
    category: "Note",
    family: kudelma_core::Family::NotesAndPitch,
    description: "Sets or scales how long notes last, or keeps them sounding after the keys are released.",
    inputs: &[
        NOTE_INPUTS[0],
        NOTE_INPUTS[1],
        NOTE_INPUTS[2],
        NOTE_INPUTS[3],
        NOTE_INPUTS[4],
        NOTE_INPUTS[5],
        PortSpec {
            name: "hold",
            label: "Hold",
            description: "While high, notes keep sounding after they end, until it falls.",
            signal: SignalType::Gate,
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &VOICE_OUTPUTS,
    params: &[
        ParamSpec {
            name: "length_mode",
            label: "Length mode",
            description: "From input: notes end with their keys. Seconds and Notes: each lasts the set length. Scaled: each lasts Factor times its key's length.",
            min: 0.0,
            max: 3.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["From input", "Seconds", "Notes", "Scaled"]),
        ParamSpec {
            name: "length",
            label: "Length",
            description: "How long each note lasts.",
            min: 0.001,
            max: 10.0,
            default: 0.25,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic()
        .shown_when("length_mode", &[1]),
        ParamSpec {
            name: "note",
            label: "Note length",
            description: "How long each note lasts, as a note length at the tempo when it starts.",
            min: 0.0,
            max: (NOTE_LENGTHS.len() - 1) as f32,
            default: 12.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(NOTE_LENGTHS)
        .shown_when("length_mode", &[2]),
        ParamSpec {
            name: "factor",
            label: "Factor",
            description: "How many times longer than its key each note lasts.",
            min: 1.0,
            max: 8.0,
            default: 2.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .shown_when("length_mode", &[3]),
        ParamSpec {
            name: "latch",
            label: "Latch",
            description: "On: notes keep sounding after their keys are released, until the next key is pressed.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Off", "On"]),
        voices_param(8.0),
        mode_param(OLDEST),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Hold::new(config))),
    panel: Panel::new(16, 10, &[
            Widget::face(0, 0, 16, 4, &picture::HOLD_FACE),
            Widget::select(0, 4, "length_mode").wide(8),
            Widget::select(8, 4, "mode").wide(8),

            // At most one of the three shows, by the mode (ADR-0030). Note
            // is a list, since a face's handle on a choice needs one
            // (module-faces.md, A choice as a handle's twin).
            Widget::knob(0, 7, "length"),
            Widget::select(0, 7, "note").wide(8).captioned("Length"),
            Widget::knob(0, 7, "factor"),
            Widget::number(8, 7, "voices").wide(4),
            Widget::toggle(13, 7, "latch"),
        ]),
    displays: &[],
    data: &[],
    roles: &[],
};

/// What sets a note's length: the choices of `length_mode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LengthMode {
    FromInput,
    Seconds,
    Notes,
    Scaled,
}

impl LengthMode {
    /// The mode a stored value picks. NaN gives From input.
    fn from_value(value: f32) -> Self {
        match value.round() as i32 {
            1 => Self::Seconds,
            2 => Self::Notes,
            3 => Self::Scaled,
            _ => Self::FromInput,
        }
    }
}

/// The length `mode` sets for a note on its rise, in frames and at least
/// one: `length` seconds, or the note length `note`. `None` where the key
/// decides, on its release.
fn set_length(mode: LengthMode, length: f32, note: f32, tempo: Tempo, sample_rate: f32) -> Option<u64> {
    let seconds = match mode {
        LengthMode::Seconds => {
            let seconds = if length.is_finite() {
                length
            } else {
                HOLD.params[Hold::LENGTH].default
            };
            f64::from(seconds.clamp(0.001, 10.0))
        }
        LengthMode::Notes => rate_seconds(rate_index(note), tempo.bpm, tempo.quarters_per_bar),
        LengthMode::FromInput | LengthMode::Scaled => return None,
    };
    // A cast from a float to an integer holds at the ends, and NaN gives 0.
    Some(((seconds * f64::from(sample_rate)).round() as u64).max(1))
}

/// The length of a note whose key was down for `pressed` frames, `factor`
/// times as long and at least one frame.
fn scaled_length(pressed: u64, factor: f64) -> u64 {
    ((pressed as f64 * factor).round() as u64).max(1)
}

/// One note the module plays.
#[derive(Clone, Copy, Debug)]
struct Held {
    /// The note's pitch bits.
    id: NoteId,
    /// The input voice whose key is down for it, while it is.
    input: Option<usize>,
    /// The frame it rose on.
    rise: u64,
    /// The frame it ends on, once known.
    end: Option<u64>,
    /// Its `factor`, read on its rise, for Scaled.
    factor: f64,
    /// Its end has come, and `hold` or `latch` keeps it: a copy of whether
    /// `waiting` holds it, so the check each frame reads one bool.
    waiting: bool,
    /// It is kept by `latch`, not only by `hold`.
    latched: bool,
}

/// Note hold's state, all fixed-size (hard rule 1).
#[derive(Clone)]
struct Hold {
    sample_rate: f32,
    reader: NoteReader,
    writer: NoteWriter,
    hold: GateReader,
    /// The stored length mode, length, note, factor, latch, and mode.
    length_mode: LengthMode,
    length: f32,
    note: f32,
    factor: f32,
    latch: bool,
    mode: usize,
    /// The notes that sound.
    notes: [Option<Held>; HELD],
    /// The frames since the module started.
    now: u64,
    /// The notes whose end has come while `hold` or `latch` keeps them, in
    /// the order they started waiting: the rule MIDI Note's sustain pedal
    /// shares (polyphony.md, The sustain pedal).
    waiting: Waiting<HELD>,
}

impl Hold {
    const PITCH_IN: usize = input_index!(HOLD, "pitch");
    const GATE_IN: usize = input_index!(HOLD, "gate");
    const VELOCITY_IN: usize = input_index!(HOLD, "velocity");
    const PRESSURE_IN: usize = input_index!(HOLD, "pressure");
    const TIMBRE_IN: usize = input_index!(HOLD, "timbre");
    const LEVEL_IN: usize = input_index!(HOLD, "level");
    const HOLD_IN: usize = input_index!(HOLD, "hold");
    const PITCH_OUT: usize = output_index!(HOLD, "pitch");
    const GATE_OUT: usize = output_index!(HOLD, "gate");
    const VELOCITY_OUT: usize = output_index!(HOLD, "velocity");
    const PRESSURE_OUT: usize = output_index!(HOLD, "pressure");
    const TIMBRE_OUT: usize = output_index!(HOLD, "timbre");
    const LENGTH_MODE: usize = param_index!(HOLD, "length_mode");
    const LENGTH: usize = param_index!(HOLD, "length");
    const NOTE: usize = param_index!(HOLD, "note");
    const FACTOR: usize = param_index!(HOLD, "factor");
    const LATCH: usize = param_index!(HOLD, "latch");
    const MODE: usize = param_index!(HOLD, "mode");
    /// The note inputs.
    const NOTE_INPUTS: NotePorts = NotePorts {
        pitch: Self::PITCH_IN,
        gate: Self::GATE_IN,
        velocity: Self::VELOCITY_IN,
        pressure: Self::PRESSURE_IN,
        timbre: Self::TIMBRE_IN,
    };
    /// The note outputs.
    const NOTE_OUTPUTS: NotePorts = NotePorts {
        pitch: Self::PITCH_OUT,
        gate: Self::GATE_OUT,
        velocity: Self::VELOCITY_OUT,
        pressure: Self::PRESSURE_OUT,
        timbre: Self::TIMBRE_OUT,
    };
    /// The note inputs' declared defaults (ADR-0043).
    const DEFAULTS: NoteValues = NoteValues {
        pitch: Self::port_default(Self::PITCH_IN),
        velocity: Self::port_default(Self::VELOCITY_IN),
        pressure: Self::port_default(Self::PRESSURE_IN),
        timbre: Self::port_default(Self::TIMBRE_IN),
    };

    /// An input's fixed-value default.
    #[expect(
        clippy::panic,
        reason = "every caller is a constant, so a default that is not a fixed value stops the build"
    )]
    const fn port_default(port: usize) -> f32 {
        match HOLD.inputs[port].default {
            PortDefault::Value(value) => value,
            _ => panic!("Note hold's note inputs have fixed-value defaults"),
        }
    }

    /// The default of parameter `index`.
    fn default_of(index: usize) -> f32 {
        HOLD.params[index].default
    }

    /// A new Note hold with every parameter at its default and no note.
    fn new(config: &ModuleConfig) -> Self {
        Self {
            sample_rate: config.sample_rate,
            reader: NoteReader::new(Self::DEFAULTS),
            writer: NoteWriter::default(),
            hold: GateReader::new(),
            length_mode: LengthMode::from_value(Self::default_of(Self::LENGTH_MODE)),
            length: Self::default_of(Self::LENGTH),
            note: Self::default_of(Self::NOTE),
            factor: Self::default_of(Self::FACTOR),
            latch: Self::default_of(Self::LATCH) >= 0.5,
            mode: Self::default_of(Self::MODE) as usize,
            notes: [None; HELD],
            now: 0,
            waiting: Waiting::default(),
        }
    }

    /// A `mode` value as a stored choice from 0 to 3. NaN gives the default.
    fn mode_from(value: f32) -> usize {
        if value.is_nan() {
            Self::default_of(Self::MODE) as usize
        } else {
            value.round().clamp(0.0, 3.0) as usize
        }
    }

    /// The note a held entry plays, with input voice `voice`'s values.
    fn note_of(&self, id: NoteId, voice: usize) -> Note {
        Note {
            id,
            ..self.reader.note(voice)
        }
    }

    /// Ends note `slot` on the allocator and forgets it.
    fn end(&mut self, slot: usize) {
        if let Some(held) = self.notes[slot].take() {
            self.waiting.stop(held.id);
            self.writer.allocator().note_off(held.id);
        }
    }

    /// Ends every waiting note that nothing keeps now, in the order they
    /// started waiting: with `hold` low, the ones `latch` does not keep.
    fn end_waiting(&mut self, hold: bool) {
        if hold {
            return;
        }
        loop {
            let notes = &self.notes;
            let Some(id) = self
                .waiting
                .next_free(|id| notes.iter().flatten().any(|h| h.id == id && h.latched))
            else {
                break;
            };
            if let Some(slot) = self.notes.iter().position(|h| h.is_some_and(|h| h.id == id)) {
                self.end(slot);
            }
        }
    }

    /// Lets go of every latched note: it ends now unless `hold` keeps it.
    fn release_latched(&mut self, hold: bool) {
        for held in self.notes.iter_mut().flatten() {
            held.latched = false;
        }
        self.end_waiting(hold);
    }

    /// A free slot for a new note: the slot of the same pitch, an empty
    /// slot, or else the oldest note's, which ends to make room.
    fn slot_for(&mut self, id: NoteId) -> usize {
        if let Some(slot) = self.notes.iter().position(|h| h.is_some_and(|h| h.id == id)) {
            return slot;
        }
        if let Some(slot) = self.notes.iter().position(Option::is_none) {
            return slot;
        }
        let oldest = (0..HELD)
            .min_by_key(|&slot| self.notes[slot].map_or(0, |h| h.rise))
            .unwrap_or(0);
        self.end(oldest);
        oldest
    }
}

impl Module for Hold {
    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let capacity = io.output_width(Self::PITCH_OUT).voices.clamp(1, MAX_VOICES);
        self.reader.begin(io, Self::NOTE_INPUTS);
        let inputs = self.reader.inputs();
        let (length_mode, length, note, factor, latch, mode) = (
            io.param(Self::LENGTH_MODE),
            io.param(Self::LENGTH),
            io.param(Self::NOTE),
            io.param(Self::FACTOR),
            io.param(Self::LATCH),
            io.param(Self::MODE),
        );
        let transport = ctx.transport();
        for frame in 0..io.frames() {
            let now = self.now;
            let mode = mode.map_or(frame, self.mode, Self::mode_from);
            self.writer
                .begin_frame(io, Self::LEVEL_IN, capacity, allocator_mode(mode), 1, frame);
            let edges = self.reader.read(io, Self::NOTE_INPUTS, frame);
            // Whether a key on the cable was down before this frame's edges.
            // It is read after `read`, so a voice past a narrowed cable, which
            // `read` lets go of, does not count.
            let any_down_before = (0..inputs).any(|v| (self.reader.is_high(v) && !edges.rises[v]) || edges.falls[v]);
            let was_held = self.hold.is_high();
            let hold = self.hold.read(io.input(Self::HOLD_IN)[frame]);
            let latch_on = latch.map_or(frame, self.latch, |value| value >= 0.5);
            // The keys released now: From input and Scaled learn their end.
            for voice in (0..MAX_VOICES).filter(|&v| edges.falls[v]) {
                for held in self.notes.iter_mut().flatten().filter(|h| h.input == Some(voice)) {
                    held.input = None;
                    if held.end.is_none() {
                        held.end = Some(held.rise + scaled_length(now - held.rise, held.factor));
                    }
                }
            }
            // The ends due now: a note ends, or waits while hold or latch keeps it.
            for slot in 0..HELD {
                let Some(held) = self.notes[slot] else { continue };
                if held.waiting || held.end.is_none_or(|end| end > now) {
                    continue;
                }
                if hold || latch_on {
                    self.notes[slot] = Some(Held {
                        waiting: true,
                        latched: latch_on,
                        ..held
                    });
                    // The list is as long as `notes`, and each note waits
                    // once, so no note gives its place.
                    let given_up = self.waiting.start(held.id);
                    debug_assert!(given_up.is_none());
                } else {
                    self.end(slot);
                }
            }
            if was_held && !hold {
                self.end_waiting(false);
            }
            if !latch_on {
                self.release_latched(hold);
            }
            // This frame's key presses. The first after every key was up lets
            // go of the latched notes first.
            if (0..inputs).any(|v| edges.rises[v]) {
                if !any_down_before {
                    self.release_latched(hold);
                }
                let mode = length_mode.map_or(frame, self.length_mode, LengthMode::from_value);
                let tempo = Tempo {
                    bpm: transport.tempo(),
                    quarters_per_bar: transport.quarters_per_bar(),
                };
                let length = set_length(
                    mode,
                    length.at_or(frame, self.length),
                    note.map_or(frame, self.note, |value| value),
                    tempo,
                    self.sample_rate,
                );
                let factor = match mode {
                    LengthMode::Scaled => {
                        let value = factor.at_or(frame, self.factor);
                        let value = if value.is_finite() {
                            value
                        } else {
                            Self::default_of(Self::FACTOR)
                        };
                        f64::from(value.clamp(1.0, 8.0))
                    }
                    _ => 1.0,
                };
                for voice in (0..inputs).filter(|&v| edges.rises[v]) {
                    let id = NoteId(u64::from(self.reader.note(voice).pitch.to_bits()));
                    let slot = self.slot_for(id);
                    // A note played again no longer waits.
                    self.waiting.stop(id);
                    self.notes[slot] = Some(Held {
                        id,
                        input: Some(voice),
                        rise: now,
                        end: length.map(|length| now + length),
                        factor,
                        waiting: false,
                        latched: false,
                    });
                    let note = self.note_of(id, voice);
                    self.writer.allocator().note_on(note);
                }
            }
            // Held keys' notes follow their input.
            for held in self.notes.iter().flatten() {
                if let Some(voice) = held.input.filter(|&v| self.reader.is_high(v)) {
                    let note = self.note_of(held.id, voice);
                    self.writer.allocator().update_note(note);
                }
            }
            self.writer.write(io, Self::NOTE_OUTPUTS, frame);
            self.now = self.now.saturating_add(1);
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::LENGTH_MODE => self.length_mode = LengthMode::from_value(value),
            Self::LENGTH => self.length = value,
            Self::NOTE => self.note = value,
            Self::FACTOR => self.factor = value,
            Self::LATCH => self.latch = value >= 0.5,
            Self::MODE => self.mode = Self::mode_from(value),
            _ => {}
        }
    }

    fn reset(&mut self) {
        self.reader.reset();
        self.writer.reset();
        self.hold = GateReader::new();
        self.notes = [None; HELD];
        self.now = 0;
        self.waiting.clear();
    }

    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }
}
