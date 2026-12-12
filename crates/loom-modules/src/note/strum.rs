//! Strum (MT-NOTE-03): spreads the notes of a chord in time, from low to high
//! or high to low (`docs/design/note-effects.md`, Strum).
//!
//! It is a note source (Rules for sources), built from the shared halves in
//! `crate::note::stream`. A chord is the keys that rise on one frame. Each
//! note of the chord gets a start frame, and a note that is not due yet waits
//! in a fixed list of one start per input voice, so nothing is allocated
//! while the module runs.

use crate::note::stream::{NotePorts, NoteReader, NoteValues, NoteWriter};
use crate::rand::{STRUM_STREAM, seed_from, seed_param, stream};
use crate::voice::{NOTE_INPUTS, OLDEST, VOICE_OUTPUTS, allocator_mode, mode_param, voices_param};
use loom_core::signal::EdgeDetector;
use loom_core::{
    Channels, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel, ParamOptions, ParamSpec, PortDefault, PortIo,
    PortRange, PortSpec, ProcessContext, SignalType, Widget,
};
use loom_dsp::random::Rng;
use loom_dsp::voice::{MAX_VOICES, NoteId};

#[cfg(test)]
mod tests;

/// `loom.note.strum` (MT-NOTE-03): spreads the notes of a chord in time.
pub static STRUM: ModuleDescriptor = ModuleDescriptor {
    id: "loom.note.strum",
    version: 1,
    name: "Strum",
    category: "Note",
    family: loom_core::Family::NotesAndPitch,
    description: "Spreads the notes of a chord in time, from low to high or high to low.",
    inputs: &[
        NOTE_INPUTS[0],
        NOTE_INPUTS[1],
        NOTE_INPUTS[2],
        NOTE_INPUTS[3],
        NOTE_INPUTS[4],
        NOTE_INPUTS[5],
        PortSpec {
            name: "reset",
            label: "Reset",
            description: "A rising edge starts the random order again from the seed, and Alternate again from Up.",
            signal: SignalType::Gate,
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &VOICE_OUTPUTS,
    params: &[
        ParamSpec {
            name: "time",
            label: "Time",
            description: "Time between two notes of a strum.",
            min: 0.0,
            max: 0.25,
            default: 0.03,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .time(),
        ParamSpec {
            name: "direction",
            label: "Direction",
            description: "Up: from the lowest note. Down: from the highest. Alternate: up, then down. Random: a new order for each chord.",
            min: 0.0,
            max: 3.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Up", "Down", "Alternate", "Random"]),
        seed_param("Picks the random orders. The same seed plays the same way each time.").shown_when("direction", &[3]),
        voices_param(8.0),
        mode_param(OLDEST),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Strum::new(config))),
    panel: Panel::new(
        16,
        4,
        &[
            Widget::select(0, 0, "direction"),
            Widget::select(6, 0, "mode"),
            Widget::number(0, 2, "voices").wide(6),
            Widget::number(6, 2, "seed").wide(6),
            Widget::knob(12, 0, "time"),
        ],
    ),
    displays: &[],
    data: &[],
    roles: &[],
};

/// The order of one chord, from the `direction` choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Direction {
    Up,
    Down,
    Alternate,
    Random,
}

impl Direction {
    /// The direction a stored `direction` value picks. NaN gives Up.
    fn from_value(value: f32) -> Self {
        match value.round() as i32 {
            1 => Self::Down,
            2 => Self::Alternate,
            3 => Self::Random,
            _ => Self::Up,
        }
    }
}

/// Strum's state, all fixed-size (hard rule 1).
#[derive(Clone)]
struct Strum {
    sample_rate: f32,
    reader: NoteReader,
    writer: NoteWriter,
    reset_in: EdgeDetector,
    /// The Random stream.
    rng: Rng,
    /// The knob's base seed. Only `set_param` writes it.
    seed: u32,
    /// The seed the stream last started from.
    active: u32,
    /// The stored time, direction, and mode.
    time: f32,
    direction: Direction,
    mode: usize,
    /// True when the next Alternate chord goes down.
    down_next: bool,
    /// The frames since the module started.
    now: u64,
    /// Each input voice's start, while its note waits: its frame, and the
    /// number it was queued as, so starts due on one frame keep the order
    /// they were queued in, across chords and inside one (rule 3).
    waiting: [Option<(u64, u64)>; MAX_VOICES],
    /// Counts the starts queued, for the order of equal frames.
    queued: u64,
}

impl Strum {
    const PITCH_IN: usize = STRUM.input_index("pitch").unwrap();
    const GATE_IN: usize = STRUM.input_index("gate").unwrap();
    const VELOCITY_IN: usize = STRUM.input_index("velocity").unwrap();
    const PRESSURE_IN: usize = STRUM.input_index("pressure").unwrap();
    const TIMBRE_IN: usize = STRUM.input_index("timbre").unwrap();
    const LEVEL_IN: usize = STRUM.input_index("level").unwrap();
    const RESET_IN: usize = STRUM.input_index("reset").unwrap();
    const PITCH_OUT: usize = STRUM.output_index("pitch").unwrap();
    const GATE_OUT: usize = STRUM.output_index("gate").unwrap();
    const VELOCITY_OUT: usize = STRUM.output_index("velocity").unwrap();
    const PRESSURE_OUT: usize = STRUM.output_index("pressure").unwrap();
    const TIMBRE_OUT: usize = STRUM.output_index("timbre").unwrap();
    const TIME: usize = STRUM.param_index("time").unwrap();
    const DIRECTION: usize = STRUM.param_index("direction").unwrap();
    const SEED: usize = STRUM.param_index("seed").unwrap();
    const MODE: usize = STRUM.param_index("mode").unwrap();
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
    const fn port_default(port: usize) -> f32 {
        match STRUM.inputs[port].default {
            PortDefault::Value(value) => value,
            _ => panic!("Strum's note inputs have fixed-value defaults"),
        }
    }

    /// A new Strum with every parameter at its default and no note.
    fn new(config: &ModuleConfig) -> Self {
        let seed = STRUM.params[Self::SEED].default as u32;
        Self {
            sample_rate: config.sample_rate,
            reader: NoteReader::new(Self::DEFAULTS),
            writer: NoteWriter::default(),
            reset_in: EdgeDetector::new(),
            rng: stream(seed, 0, STRUM_STREAM),
            seed,
            active: seed,
            time: STRUM.params[Self::TIME].default,
            direction: Direction::from_value(STRUM.params[Self::DIRECTION].default),
            mode: STRUM.params[Self::MODE].default as usize,
            down_next: false,
            now: 0,
            waiting: [None; MAX_VOICES],
            queued: 0,
        }
    }

    /// A `mode` value as a stored choice from 0 to 3. NaN gives the default.
    fn mode_from(value: f32) -> usize {
        if value.is_nan() {
            STRUM.params[Self::MODE].default as usize
        } else {
            value.round().clamp(0.0, 3.0) as usize
        }
    }

    /// Starts the Random stream from `seed`, and Alternate from Up.
    fn restart(&mut self, seed: u32) {
        self.active = seed;
        self.rng = stream(seed, 0, STRUM_STREAM);
        self.down_next = false;
    }

    /// Orders the input voices that rose on this frame, `chord[..len]`, for
    /// `direction`: by pitch, equal pitches in input voice order, then
    /// reversed for Down, or shuffled for Random.
    fn order(&mut self, chord: &mut [usize; MAX_VOICES], len: usize, direction: Direction) {
        let chord = &mut chord[..len];
        let down = match direction {
            Direction::Up | Direction::Random => false,
            Direction::Down => true,
            Direction::Alternate => {
                let down = self.down_next;
                self.down_next = !down;
                down
            }
        };
        let pitch = |voice: usize, reader: &NoteReader| reader.note(voice).pitch;
        // An insertion sort by pitch, low first or high first: stable, so
        // equal pitches keep input voice order both ways, and at most 16
        // notes.
        for i in 1..chord.len() {
            let mut j = i;
            while j > 0 && {
                let (a, b) = (pitch(chord[j - 1], &self.reader), pitch(chord[j], &self.reader));
                if down { a < b } else { a > b }
            } {
                chord.swap(j - 1, j);
                j -= 1;
            }
        }
        if direction == Direction::Random {
            // Fisher-Yates over the Up order, one draw per note, from the
            // last place down.
            for i in (1..chord.len()).rev() {
                let j = ((self.rng.draw() * (i + 1) as f32) as usize).min(i);
                chord.swap(i, j);
            }
            // The first note's place is fixed once the others are, but it
            // still takes its draw, so a chord of n notes draws n.
            if !chord.is_empty() {
                self.rng.draw();
            }
        }
    }
}

impl Module for Strum {
    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let capacity = io.output_width(Self::PITCH_OUT).voices.clamp(1, MAX_VOICES);
        self.reader.begin(io, Self::NOTE_INPUTS);
        let inputs = self.reader.inputs();
        let (time, direction, seed, mode) = (
            io.param(Self::TIME),
            io.param(Self::DIRECTION),
            io.param(Self::SEED),
            io.param(Self::MODE),
        );
        for frame in 0..io.frames() {
            let next = seed.map_or(frame, self.seed, seed_from);
            if self.reset_in.rising(io.input(Self::RESET_IN)[frame]) || next != self.active {
                self.restart(next);
            }
            let mode = mode.map_or(frame, self.mode, Self::mode_from);
            self.writer
                .begin_frame(io, Self::LEVEL_IN, capacity, allocator_mode(mode), 1, frame);
            let edges = self.reader.read(io, Self::NOTE_INPUTS, frame);
            // Note-offs first. A key released before its note starts never
            // plays.
            for voice in (0..MAX_VOICES).filter(|&v| edges.falls[v]) {
                if self.waiting[voice].take().is_none() {
                    self.writer.allocator().note_off(NoteId(voice as u64));
                }
            }
            // The starts due now, in the order they were queued.
            let mut due = [0usize; MAX_VOICES];
            let mut count = 0;
            for (voice, waiting) in self.waiting.iter().enumerate() {
                if waiting.is_some_and(|(at, _)| at <= self.now) {
                    due[count] = voice;
                    count += 1;
                }
            }
            due[..count].sort_unstable_by_key(|&v| self.waiting[v]);
            for &voice in &due[..count] {
                self.waiting[voice] = None;
                let note = self.reader.note(voice);
                self.writer.allocator().note_on(note);
            }
            // This frame's chord.
            let mut chord = [0usize; MAX_VOICES];
            let mut len = 0;
            for voice in (0..inputs).filter(|&v| edges.rises[v]) {
                chord[len] = voice;
                len += 1;
            }
            if len > 0 {
                let direction = direction.map_or(frame, self.direction, Direction::from_value);
                let time = time.at_or(frame, self.time);
                // The parameter's own clamp: NaN reads as the default, and a
                // time below the floor of the time mapping as 0.
                let time = STRUM.params[Self::TIME].clamp(time);
                self.order(&mut chord, len, direction);
                for (place, &voice) in chord[..len].iter().enumerate() {
                    let delay = (f64::from(time) * place as f64 * f64::from(self.sample_rate)).round() as u64;
                    if delay == 0 {
                        let note = self.reader.note(voice);
                        self.writer.allocator().note_on(note);
                    } else {
                        self.queued += 1;
                        self.waiting[voice] = Some((self.now + delay, self.queued));
                    }
                }
            }
            // Held keys whose notes sound follow their input.
            for voice in (0..inputs).filter(|&v| self.reader.is_high(v) && self.waiting[v].is_none()) {
                let note = self.reader.note(voice);
                self.writer.allocator().update_note(note);
            }
            self.writer.write(io, Self::NOTE_OUTPUTS, frame);
            self.now = self.now.saturating_add(1);
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::TIME => self.time = value,
            Self::DIRECTION => self.direction = Direction::from_value(value),
            Self::SEED => {
                self.seed = seed_from(value);
                self.restart(self.seed);
            }
            Self::MODE => self.mode = Self::mode_from(value),
            _ => {}
        }
    }

    fn reset(&mut self) {
        self.reader.reset();
        self.writer.reset();
        self.reset_in = EdgeDetector::new();
        self.waiting = [None; MAX_VOICES];
        self.queued = 0;
        self.now = 0;
        self.restart(self.active);
    }

    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        loom_core::copy_state(self, other)
    }
}
