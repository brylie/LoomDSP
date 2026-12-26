//! Note repeat (MT-NOTE-04): repeats notes as fading echoes, at a steady
//! rate while held, or faster or slower each time like a bouncing ball
//! (`docs/design/note-effects.md`, Note repeat).
//!
//! It is a note source (Rules for sources), built from the shared halves in
//! `crate::note::stream`. Every copy is a note of its own. The copies of
//! Echo and Bounce are known at the input note's rise and wait in a fixed
//! list ([`pending::Pending`]); a Roll makes its next copy as each one
//! starts. Nothing is allocated while the module runs.

mod pending;
pub(crate) mod picture;
#[cfg(test)]
mod tests;

use crate::clock::{NOTE_LENGTHS, rate_index, rate_seconds};
use crate::note::stream::{NotePorts, NoteReader, NoteValues, NoteWriter};
use crate::pitch::{own_scale, own_scale_slot, scale_param, step_pitch};
use crate::voice::{NOTE_INPUTS, OLDEST, VOICE_OUTPUTS, allocator_mode, mode_param, voices_param};
use kudelma_core::scale::Scale;
use kudelma_core::signal::hold_finite;
use kudelma_core::{
    Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel, ParamOptions, ParamSpec, PortDefault, PortIo,
    ProcessContext, Tempo, Widget, data_index, input_index, output_index, param_index,
};
use kudelma_dsp::voice::{MAX_VOICES, Note, NoteId};
use pending::{Added, Event, Pending};

/// A whole-number parameter of Note repeat.
const fn whole(
    name: &'static str,
    label: &'static str,
    description: &'static str,
    min: f32,
    max: f32,
    default: f32,
) -> ParamSpec {
    ParamSpec {
        name,
        label,
        description,
        min,
        max,
        default,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()
}

/// `core.note.repeat` (MT-NOTE-04): repeats notes.
pub static REPEAT: ModuleDescriptor = ModuleDescriptor {
    id: "core.note.repeat",
    version: 1,
    name: "Note Repeat",
    category: "Note",
    family: kudelma_core::Family::NotesAndPitch,
    description: "Repeats notes as fading echoes, at a steady rate while held, or faster or slower each time like a bouncing ball.",
    inputs: &NOTE_INPUTS,
    outputs: &VOICE_OUTPUTS,
    params: &[
        whole(
            "pattern",
            "Pattern",
            "Echo: a set number of repeats. Roll: repeats while the key is held. Bounce: each gap is Ratio times the last.",
            0.0,
            2.0,
            0.0,
        )
        .choices(&["Echo", "Roll", "Bounce"]),
        whole("time_mode", "Time mode", "Seconds: Time sets the gap. Notes: Note does, at the tempo.", 0.0, 1.0, 0.0)
            .choices(&["Seconds", "Notes"]),
        ParamSpec {
            name: "time",
            label: "Time",
            description: "The gap between repeats.",
            min: 0.01,
            max: 2.0,
            default: 0.25,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic()
        .shown_when("time_mode", &[0]),
        whole(
            "note",
            "Note length",
            "The gap between repeats, as a note length at the tempo when the key is pressed.",
            0.0,
            (NOTE_LENGTHS.len() - 1) as f32,
            15.0,
        )
        .choices(NOTE_LENGTHS)
        .shown_when("time_mode", &[1]),
        whole("repeats", "Repeats", "How many repeats each note gets.", 1.0, 16.0, 4.0).shown_when("pattern", &[0, 2]),
        ParamSpec {
            name: "repeat_velocity",
            label: "Repeat velocity",
            description: "Each repeat's velocity, as a share of the one before.",
            min: 0.0,
            max: 1.0,
            default: 0.7,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent()
        .shown_when("pattern", &[0, 2]),
        ParamSpec {
            name: "ratio",
            label: "Ratio",
            description: "Each gap is this many times the last.",
            min: 0.5,
            max: 2.0,
            default: 0.75,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .shown_when("pattern", &[2]),
        whole(
            "scale_steps",
            "Scale steps",
            "How many notes of the scale each repeat moves from the one before.",
            -7.0,
            7.0,
            0.0,
        )
        .signed(),
        ParamSpec {
            name: "gate_length",
            label: "Gate length",
            description: "How much of a gap each repeat lasts.",
            min: 0.05,
            max: 1.0,
            default: 0.5,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent(),
        scale_param("Patch: scale steps follow the patch's scale. Own: this module's own scale, over the patch tuning."),
        voices_param(8.0),
        mode_param(OLDEST),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Repeat::new(config))),
    panel: Panel::new(18, 15, &[
            Widget::face(0, 0, 18, 6, &picture::REPEAT_FACE),
            Widget::select(0, 6, "pattern"),
            Widget::two_way(6, 6, "time_mode"),
            Widget::select(12, 6, "mode"),
            Widget::number(0, 9, "repeats").wide(6),
            Widget::number(6, 9, "scale_steps").wide(6),
            Widget::number(12, 9, "voices").wide(6),

            // At most one of the two shows, by the mode (ADR-0030). Note is
            // a list, since a face's handle on a choice needs one
            // (module-faces.md, A choice as a handle's twin).
            Widget::knob(0, 12, "time"),
            Widget::select(0, 12, "note").wide(7).captioned("Time"),
            // Repeat velocity stands last, with room for its long name when
            // Ratio is hidden and the row closes up.
            Widget::knob(7, 12, "gate_length"),
            Widget::knob(10, 12, "ratio"),
            Widget::knob(15, 12, "repeat_velocity"),
        ]),
    displays: &[],
    data: &[own_scale_slot(
        "The module's own scale, used when Scale is Own, with one cell per step of the tuning and every note on to start.",
    )],
    roles: &[],
};

/// How many parameters Note repeat has.
const PARAMS: usize = 12;
const _: () = assert!(REPEAT.params.len() == PARAMS);

/// The `pattern` choices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pattern {
    Echo,
    Roll,
    Bounce,
}

impl Pattern {
    /// The pattern a stored value picks. NaN gives Echo.
    fn from_value(value: f32) -> Self {
        match value.round() as i32 {
            1 => Self::Roll,
            2 => Self::Bounce,
            _ => Self::Echo,
        }
    }
}

/// The settings of one input note, read on its rise (note effects, rule 3).
#[derive(Clone, Copy, Debug)]
struct Settings {
    /// The gap, in frames before rounding.
    gap: f64,
    /// A copy's length in frames, at least 1.
    length: u64,
    /// Each copy's velocity as a share of the one before.
    fade: f32,
    /// The scale steps per copy, and the scale they count in.
    steps: i32,
    scale: Scale,
}

impl Settings {
    /// The settings from the parameters `value` gives by index, each finite
    /// and in its range.
    fn new(value: impl Fn(usize) -> f32, tempo: Tempo, sample_rate: f32, scale: Scale) -> Self {
        let seconds = if value(Repeat::TIME_MODE) >= 0.5 {
            rate_seconds(rate_index(value(Repeat::NOTE)), tempo.bpm, tempo.quarters_per_bar)
        } else {
            f64::from(value(Repeat::TIME))
        };
        let gap = seconds * f64::from(sample_rate);
        Self {
            gap,
            length: ((gap * f64::from(value(Repeat::GATE_LENGTH))).round() as u64).max(1),
            fade: value(Repeat::VELOCITY),
            steps: value(Repeat::SCALE_STEPS) as i32,
            scale,
        }
    }
}

/// When the copies of Echo and Bounce start, in frames after the note's
/// rise: each gap is the last one times the ratio, which is 1 for Echo.
struct CopyStarts {
    offset: f64,
    step: f64,
    ratio: f64,
}

impl CopyStarts {
    /// The starts for a first gap of `gap` frames.
    fn new(gap: f64, pattern: Pattern, ratio: f32) -> Self {
        Self {
            offset: 0.0,
            step: gap,
            ratio: if pattern == Pattern::Bounce {
                f64::from(ratio)
            } else {
                1.0
            },
        }
    }
}

impl Iterator for CopyStarts {
    type Item = u64;

    fn next(&mut self) -> Option<u64> {
        self.offset += self.step;
        self.step *= self.ratio;
        Some((self.offset.round() as u64).max(1))
    }
}

/// When copy `copy` of a roll starts, in frames after the note's rise: that
/// many gaps, rounded once, and never two copies on one frame.
fn roll_start(gap: f64, copy: u64) -> u64 {
    ((copy as f64 * gap).round() as u64).max(copy)
}

/// A roll that goes on while its key is down.
#[derive(Clone, Copy, Debug)]
struct Roll {
    /// The input note's serial, for the copies' ids.
    serial: u64,
    /// The next copy's number, from 1.
    copy: u64,
    /// The frame the input note rose on.
    rise: u64,
    /// The input note at its rise.
    note: Note,
    settings: Settings,
}

/// Note repeat's state, all fixed-size (hard rule 1).
#[derive(Clone)]
struct Repeat {
    sample_rate: f32,
    reader: NoteReader,
    writer: NoteWriter,
    pending: Pending,
    /// Each input voice's note serial while its key is down.
    serials: [Option<u64>; MAX_VOICES],
    rolls: [Option<Roll>; MAX_VOICES],
    /// Counts input notes.
    serial: u64,
    /// The stored parameters, by index.
    params: [f32; PARAMS],
    /// The module's own scale, rather than the patch's.
    own: bool,
    /// The frames since the module started.
    now: u64,
}

impl Repeat {
    const PITCH_IN: usize = input_index!(REPEAT, "pitch");
    const GATE_IN: usize = input_index!(REPEAT, "gate");
    const VELOCITY_IN: usize = input_index!(REPEAT, "velocity");
    const PRESSURE_IN: usize = input_index!(REPEAT, "pressure");
    const TIMBRE_IN: usize = input_index!(REPEAT, "timbre");
    const LEVEL_IN: usize = input_index!(REPEAT, "level");
    const PITCH_OUT: usize = output_index!(REPEAT, "pitch");
    const GATE_OUT: usize = output_index!(REPEAT, "gate");
    const VELOCITY_OUT: usize = output_index!(REPEAT, "velocity");
    const PRESSURE_OUT: usize = output_index!(REPEAT, "pressure");
    const TIMBRE_OUT: usize = output_index!(REPEAT, "timbre");
    const PATTERN: usize = param_index!(REPEAT, "pattern");
    const TIME_MODE: usize = param_index!(REPEAT, "time_mode");
    const TIME: usize = param_index!(REPEAT, "time");
    const NOTE: usize = param_index!(REPEAT, "note");
    const REPEATS: usize = param_index!(REPEAT, "repeats");
    const VELOCITY: usize = param_index!(REPEAT, "repeat_velocity");
    const RATIO: usize = param_index!(REPEAT, "ratio");
    const SCALE_STEPS: usize = param_index!(REPEAT, "scale_steps");
    const GATE_LENGTH: usize = param_index!(REPEAT, "gate_length");
    const SCALE: usize = param_index!(REPEAT, "scale");
    const MODE: usize = param_index!(REPEAT, "mode");
    const SCALE_DATA: usize = data_index!(REPEAT, "scale");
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
        match REPEAT.inputs[port].default {
            PortDefault::Value(value) => value,
            _ => panic!("Note repeat's note inputs have fixed-value defaults"),
        }
    }

    /// A new Note repeat with every parameter at its default and no note.
    fn new(config: &ModuleConfig) -> Self {
        let empty = Note {
            id: NoteId(0),
            pitch: 0.0,
            velocity: 0.0,
            pressure: 0.0,
            timbre: 0.0,
        };
        Self {
            sample_rate: config.sample_rate,
            reader: NoteReader::new(Self::DEFAULTS),
            writer: NoteWriter::default(),
            pending: Pending::new(empty),
            serials: [None; MAX_VOICES],
            rolls: [None; MAX_VOICES],
            serial: 0,
            params: std::array::from_fn(|index| REPEAT.params[index].default),
            own: REPEAT.params[Self::SCALE].default >= 0.5,
            now: 0,
        }
    }

    /// Parameter `index` on `frame`: its modulated value, or the stored one,
    /// with a non-finite value read as its default, clamped into its range.
    fn value(io: &PortIo<'_>, stored: &[f32], index: usize, frame: usize) -> f32 {
        let spec = &REPEAT.params[index];
        let value = io.param(index).at_or(frame, stored[index]);
        if value.is_finite() {
            spec.clamp(value)
        } else {
            spec.default
        }
    }

    /// The id of copy `copy` of input note `serial`; copy 0 is the input
    /// note itself.
    fn id(serial: u64, copy: u64) -> NoteId {
        NoteId(serial << 32 | copy.min(u64::from(u32::MAX)))
    }

    /// Copy `copy` of `note`: moved `copy × steps` scale steps, and its
    /// velocity times `fade` to the power `copy`.
    fn copy_of(
        tuning: &kudelma_core::scale::Tuning,
        note: Note,
        serial: u64,
        copy: u64,
        settings: &Settings,
        fades: bool,
    ) -> Note {
        let steps = (copy as i64 * i64::from(settings.steps)).clamp(-1_000, 1_000) as i32;
        let pitch = hold_finite(step_pitch(tuning, settings.scale, f64::from(note.pitch), steps) as f32);
        let velocity = if fades {
            note.velocity * settings.fade.powi(copy.min(64) as i32)
        } else {
            note.velocity
        };
        Note {
            id: Self::id(serial, copy),
            pitch,
            velocity,
            ..note
        }
    }

    /// Starts `note` now, lasting `length` frames.
    fn start(&mut self, note: Note, length: u64) {
        self.writer.allocator().note_on(note);
        self.end_later(note, self.now + length);
    }

    /// Ends `note` on frame `due`, or now if the list is full of ends and
    /// this end, or another due later, has to make room.
    fn end_later(&mut self, note: Note, due: u64) {
        let end = Event {
            due,
            start: false,
            note,
            length: 0,
        };
        if let Added::EndNow(event) = self.pending.add(end) {
            self.writer.allocator().note_off(event.note.id);
        }
    }
}

impl Module for Repeat {
    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let capacity = io.output_width(Self::PITCH_OUT).voices.clamp(1, MAX_VOICES);
        let tuning = *ctx.tuning();
        let count = tuning.count();
        let transport = *ctx.transport();
        let own = self.own.then(|| own_scale(io, Self::SCALE_DATA, count));
        self.reader.begin(io, Self::NOTE_INPUTS);
        let inputs = self.reader.inputs();
        for frame in 0..io.frames() {
            let now = self.now;
            let mode = Self::value(io, &self.params, Self::MODE, frame) as usize;
            self.writer
                .begin_frame(io, Self::LEVEL_IN, capacity, allocator_mode(mode), 1, frame);
            let edges = self.reader.read(io, Self::NOTE_INPUTS, frame);
            // The keys released: the input note ends, and so does a roll.
            for voice in (0..MAX_VOICES).filter(|&v| edges.falls[v]) {
                if let Some(serial) = self.serials[voice].take() {
                    // Roll's input note may still have its end waiting:
                    // take it out, so it frees its place.
                    self.pending.remove_end(Self::id(serial, 0));
                    self.writer.allocator().note_off(Self::id(serial, 0));
                }
                self.rolls[voice] = None;
            }
            // The events due now: ends first, then starts.
            while let Some(event) = self.pending.due(now) {
                if event.start {
                    self.start(event.note, event.length);
                } else {
                    self.writer.allocator().note_off(event.note.id);
                }
            }
            for voice in 0..MAX_VOICES {
                let Some(mut roll) = self.rolls[voice] else { continue };
                // Copy k starts k gaps after the rise, rounded once.
                let next = roll.rise + roll_start(roll.settings.gap, roll.copy);
                if next > now {
                    continue;
                }
                let note = Self::copy_of(&tuning, roll.note, roll.serial, roll.copy, &roll.settings, false);
                self.start(note, roll.settings.length);
                roll.copy += 1;
                self.rolls[voice] = Some(roll);
            }
            // The keys pressed: the input note plays, and its copies are
            // decided with the settings of this frame.
            for voice in (0..inputs).filter(|&v| edges.rises[v]) {
                self.serial += 1;
                let serial = self.serial;
                self.serials[voice] = Some(serial);
                let input = Note {
                    id: Self::id(serial, 0),
                    ..self.reader.note(voice)
                };
                let value = |index: usize| Self::value(io, &self.params, index, frame);
                let pattern = Pattern::from_value(value(Self::PATTERN));
                let tempo = Tempo {
                    bpm: transport.tempo(),
                    quarters_per_bar: transport.quarters_per_bar(),
                };
                let scale = own.unwrap_or_else(|| ctx.scale_at(frame).scale.fit(count));
                let settings = Settings::new(value, tempo, self.sample_rate, scale);
                self.writer.allocator().note_on(input);
                match pattern {
                    Pattern::Roll => {
                        // The input note lasts a copy's length, or to its key's release.
                        self.end_later(input, now + settings.length);
                        self.rolls[voice] = Some(Roll {
                            serial,
                            copy: 1,
                            rise: now,
                            note: input,
                            settings,
                        });
                    }
                    Pattern::Echo | Pattern::Bounce => {
                        let repeats = value(Self::REPEATS) as u64;
                        let starts = CopyStarts::new(settings.gap, pattern, value(Self::RATIO));
                        for (copy, start) in (1..=repeats).zip(starts) {
                            let note = Self::copy_of(&tuning, input, serial, copy, &settings, true);
                            self.pending.add(Event {
                                due: now + start,
                                start: true,
                                note,
                                length: settings.length,
                            });
                        }
                    }
                }
            }
            // Held keys' input notes follow their input.
            for voice in (0..inputs).filter(|&v| self.reader.is_high(v)) {
                if let Some(serial) = self.serials[voice] {
                    let note = Note {
                        id: Self::id(serial, 0),
                        ..self.reader.note(voice)
                    };
                    self.writer.allocator().update_note(note);
                }
            }
            self.writer.write(io, Self::NOTE_OUTPUTS, frame);
            self.now = self.now.saturating_add(1);
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if index == Self::SCALE {
            self.own = value >= 0.5;
        }
        if let Some(stored) = self.params.get_mut(index) {
            *stored = value;
        }
    }

    fn reset(&mut self) {
        self.reader.reset();
        self.writer.reset();
        self.pending.clear();
        self.serials = [None; MAX_VOICES];
        self.rolls = [None; MAX_VOICES];
        self.now = 0;
    }

    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }
}
