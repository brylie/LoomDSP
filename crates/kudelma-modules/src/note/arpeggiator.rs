//! Arpeggiator (MT-NOTE-01): plays the held notes one at a time, in a
//! pattern, at a rate (`docs/design/note-effects.md`, Arpeggiator).
//!
//! It is a note source (Rules for sources), built from the shared halves in
//! `crate::note::stream` and Chord's step reader (`crate::steps`). Each frame
//! runs in this order: `reset`; the keys' note-offs and note-ons, which
//! change the held set, and the end of the note that plays when the last key
//! is released or the transport stops under the bar phase; the end of the
//! note that plays, when its gate length has passed; then the step, which
//! starts the next note and ends the one before.

use crate::note::stream::{NotePorts, NoteReader, NoteValues, NoteWriter};
use crate::rand::{Streams, seed_from, seed_param};
use crate::steps::{Enter, Input, LaneEntry, Position, Source, StepReader};
use crate::voice::{LEGATO, NOTE_INPUTS, VOICE_OUTPUTS, allocator_mode, assign_port, mode_param, voices_param};
use kudelma_core::{
    Channels, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel,
    ParamOptions, ParamSpec, PortDefault, PortIo, PortRange, PortSpec, ProcessContext, SignalType, Widget, input_index,
    output_index, param_index,
};
use kudelma_dsp::random::Rng;
use kudelma_dsp::voice::{MAX_VOICES, Note, NoteId};
use kudelma_theory::snap::CENTS_PER_PITCH;

/// The most notes the sequence holds: every input voice in four octaves.
const SEQUENCE: usize = MAX_VOICES * 4;

/// A `Downmix` input of the Arpeggiator, as Chord's.
const fn input(
    name: &'static str,
    label: &'static str,
    description: &'static str,
    signal: SignalType,
    default: PortDefault,
) -> PortSpec {
    PortSpec {
        name,
        label,
        description,
        signal,
        default,
        range: PortRange::Signal,
        channels: Channels::Downmix,
    }
}

/// A whole-number parameter of the Arpeggiator.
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

/// `core.note.arpeggiator` (MT-NOTE-01): plays the held notes one at a time.
pub static ARPEGGIATOR: ModuleDescriptor = ModuleDescriptor {
    id: "core.note.arpeggiator",
    version: 1,
    name: "Arpeggiator",
    category: "Note",
    family: kudelma_core::Family::NotesAndPitch,
    description: "Plays the held notes one at a time, in a pattern, at a rate.",
    inputs: &[
        NOTE_INPUTS[0],
        NOTE_INPUTS[1],
        NOTE_INPUTS[2],
        input(
            "phase",
            "Phase",
            "One cycle plays Division steps, and with no cable Phase mode follows the bar.",
            SignalType::Phase,
            PortDefault::BarPhase,
        ),
        input(
            "clock",
            "Clock",
            "Each rising edge plays the next note, in Clock mode while the phase input has no cable.",
            SignalType::Gate,
            PortDefault::Value(0.0),
        ),
        input(
            "reset",
            "Reset",
            "A rising edge goes back to the first note of the pattern and starts the random choices again. With no cable, the transport's return to bar 1 resets it.",
            SignalType::Gate,
            PortDefault::TransportReset,
        ),
        NOTE_INPUTS[5],
    ],
    outputs: &[
        VOICE_OUTPUTS[0],
        VOICE_OUTPUTS[1],
        VOICE_OUTPUTS[2],
        assign_port(
            "pressure",
            "Pressure",
            "Always 0. The arpeggiator does not send pressure.",
            SignalType::Modulation,
            0.0,
            PortRange::Span(0.0, 1.0),
        ),
        assign_port(
            "timbre",
            "Timbre",
            "Always 0. The arpeggiator does not send timbre.",
            SignalType::Modulation,
            0.0,
            PortRange::Span(0.0, 1.0),
        ),
    ],
    params: &[
        whole(
            "read",
            "Source",
            "Where the step comes from: the phase, or each clock, with a phase cable overriding both.",
            0.0,
            1.0,
            0.0,
        )
        .choices(&["Phase", "Clock"])
        .unplugged("phase", &["", "steps on each clock"], &["clock"]),
        whole(
            "division",
            "Division",
            "Steps per phase cycle, used in Phase mode or with a phase cable.",
            1.0,
            64.0,
            16.0,
        ),
        whole("pattern", "Pattern", "The order the held notes play in.", 0.0, 4.0, 0.0).choices(&[
            "Up",
            "Down",
            "Up and down",
            "As played",
            "Random",
        ]),
        whole(
            "octaves",
            "Octaves",
            "How many octaves the pattern climbs before it turns.",
            1.0,
            4.0,
            1.0,
        ),
        ParamSpec {
            name: "gate_length",
            label: "Gate length",
            description: "How much of each step a note lasts.",
            min: 0.05,
            max: 1.0,
            default: 0.5,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent(),
        seed_param("Picks the random notes. The same seed plays the same way each time.").shown_when("pattern", &[4]),
        voices_param(1.0),
        mode_param(LEGATO),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Arpeggiator::new(config))),
    panel: Panel::new(
        18,
        9,
        &[
            Widget::select(0, 0, "pattern").wide(7),
            Widget::number(7, 0, "octaves").wide(4),
            Widget::select(12, 0, "mode"),
            Widget::select(0, 3, "read").wide(7),
            Widget::number(7, 3, "division").wide(4),
            Widget::number(12, 3, "voices").wide(6),
            Widget::number(3, 6, "seed"),
            Widget::knob(11, 6, "gate_length"),
            Widget::light(0, 0, "gate").beside("gate"),
        ],
    ),
    displays: &[DisplaySpec {
        name: "gate",
        label: "Gate",
        description: "Lit while a note plays.",
        // A fast rate with a narrow gate can start and end a note inside
        // one block, so the gate kind latches it.
        kind: DisplayKind::Gate,
        range: DisplayRange::UNIT,
        text: None,
    }],
    data: &[],
    roles: &[],
};

/// The Arpeggiator's streams: one lane, its Random pattern.
pub(crate) const ARPEGGIATOR_STREAMS: Streams = Streams::of(&ARPEGGIATOR, 1);

/// The order of the sequence, from the `pattern` choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pattern {
    Up,
    Down,
    UpAndDown,
    AsPlayed,
    Random,
}

impl Pattern {
    /// The pattern a stored value picks. NaN gives Up.
    fn from_value(value: f32) -> Self {
        match value.round() as i32 {
            1 => Self::Down,
            2 => Self::UpAndDown,
            3 => Self::AsPlayed,
            4 => Self::Random,
            _ => Self::Up,
        }
    }
}

/// A key that is down: its pitch and velocity at its rise, and when it rose.
#[derive(Clone, Copy, Debug)]
struct Key {
    pitch: f32,
    velocity: f32,
    order: u64,
}

/// The note that plays, and when it ends. The gate length and the division
/// are read on its step and kept for it (rule 3).
#[derive(Clone, Copy, Debug)]
struct Playing {
    id: NoteId,
    /// When it ends, or `None` when it lasts to the next step.
    end: Option<End>,
}

/// When the note that plays ends.
#[derive(Clone, Copy, Debug)]
enum End {
    /// Clock mode: the end frame.
    Frame(u64),
    /// Phase mode: when the part of its step already passed plus the steps
    /// of phase moved since `from`, either way, reaches `length`. A note that
    /// starts on a step's edge has passed none; one entered inside a step, on
    /// the first frame or after a reset, has passed `frac` of it if the phase
    /// runs forward, or 1 − `frac` if it runs back.
    Phase {
        from: f64,
        entered: bool,
        frac: f64,
        division: u32,
        length: f32,
    },
}

/// The Arpeggiator's state, all fixed-size (hard rule 1).
#[derive(Clone)]
struct Arpeggiator {
    reader: NoteReader,
    writer: NoteWriter,
    steps: StepReader,
    lane: LaneEntry,
    rng: Rng,
    seed: u32,
    active: u32,
    /// The stored read, division, pattern, octaves, gate length, and mode.
    read: Source,
    division: u32,
    pattern: Pattern,
    octaves: usize,
    gate_length: f32,
    mode: usize,
    /// The keys that are down, by input voice.
    keys: [Option<Key>; MAX_VOICES],
    /// Counts key rises, for As played.
    order: u64,
    /// The place in the sequence: moves one on each step that plays.
    count: u64,
    playing: Option<Playing>,
    /// The frames since the module started.
    now: u64,
    /// The frame of the last clock step, and the frames between the last two.
    last_clock: Option<u64>,
    interval: Option<u64>,
    /// True until the first step after the start or a reset, which enters
    /// the lane inside a step.
    entering: bool,
    /// Whether the transport played on the last call.
    was_playing: bool,
    /// The id of the next note: it only moves on, so a `reset` never gives
    /// a new note the id of one that still plays.
    next_id: u64,
}

impl Arpeggiator {
    const PITCH_IN: usize = input_index!(ARPEGGIATOR, "pitch");
    const GATE_IN: usize = input_index!(ARPEGGIATOR, "gate");
    const VELOCITY_IN: usize = input_index!(ARPEGGIATOR, "velocity");
    const PHASE_IN: usize = input_index!(ARPEGGIATOR, "phase");
    const CLOCK_IN: usize = input_index!(ARPEGGIATOR, "clock");
    const RESET_IN: usize = input_index!(ARPEGGIATOR, "reset");
    const LEVEL_IN: usize = input_index!(ARPEGGIATOR, "level");
    const PITCH_OUT: usize = output_index!(ARPEGGIATOR, "pitch");
    const GATE_OUT: usize = output_index!(ARPEGGIATOR, "gate");
    const VELOCITY_OUT: usize = output_index!(ARPEGGIATOR, "velocity");
    const PRESSURE_OUT: usize = output_index!(ARPEGGIATOR, "pressure");
    const TIMBRE_OUT: usize = output_index!(ARPEGGIATOR, "timbre");
    const READ: usize = param_index!(ARPEGGIATOR, "read");
    const DIVISION: usize = param_index!(ARPEGGIATOR, "division");
    const PATTERN: usize = param_index!(ARPEGGIATOR, "pattern");
    const OCTAVES: usize = param_index!(ARPEGGIATOR, "octaves");
    const GATE_LENGTH: usize = param_index!(ARPEGGIATOR, "gate_length");
    const SEED: usize = param_index!(ARPEGGIATOR, "seed");
    const MODE: usize = param_index!(ARPEGGIATOR, "mode");
    /// The note inputs. The module has no pressure or timbre input, so those
    /// two read the velocity input: the reader's values for them go unused,
    /// and the input count is the widest of pitch, gate, and velocity.
    const NOTE_INPUTS: NotePorts = NotePorts {
        pitch: Self::PITCH_IN,
        gate: Self::GATE_IN,
        velocity: Self::VELOCITY_IN,
        pressure: Self::VELOCITY_IN,
        timbre: Self::VELOCITY_IN,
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
        pressure: 0.0,
        timbre: 0.0,
    };

    /// An input's fixed-value default.
    #[expect(
        clippy::panic,
        reason = "every caller is a constant, so a default that is not a fixed value stops the build"
    )]
    const fn port_default(port: usize) -> f32 {
        match ARPEGGIATOR.inputs[port].default {
            PortDefault::Value(value) => value,
            _ => panic!("the Arpeggiator's note inputs have fixed-value defaults"),
        }
    }

    /// The default of parameter `index`.
    fn default_of(index: usize) -> f32 {
        ARPEGGIATOR.params[index].default
    }

    /// A new Arpeggiator with every parameter at its default and no key down.
    fn new(_config: &ModuleConfig) -> Self {
        let seed = Self::default_of(Self::SEED) as u32;
        Self {
            reader: NoteReader::new(Self::DEFAULTS),
            writer: NoteWriter::default(),
            steps: StepReader::new(),
            lane: LaneEntry::new(Enter::OnCount),
            rng: ARPEGGIATOR_STREAMS.rng(seed, 0, 0),
            seed,
            active: seed,
            read: Source::from_value(Self::default_of(Self::READ)),
            division: Self::default_of(Self::DIVISION) as u32,
            pattern: Pattern::from_value(Self::default_of(Self::PATTERN)),
            octaves: Self::default_of(Self::OCTAVES) as usize,
            gate_length: Self::default_of(Self::GATE_LENGTH),
            mode: Self::default_of(Self::MODE) as usize,
            keys: [None; MAX_VOICES],
            order: 0,
            count: 0,
            playing: None,
            now: 0,
            last_clock: None,
            interval: None,
            entering: true,
            was_playing: false,
            next_id: 0,
        }
    }

    /// A whole-number parameter's value, rounded into its range. NaN gives
    /// its default.
    fn whole_of(index: usize, value: f32) -> i32 {
        let spec = &ARPEGGIATOR.params[index];
        let value = if value.is_nan() { spec.default } else { value };
        value.round().clamp(spec.min, spec.max) as i32
    }

    /// The source a `read` value picks: Phase or Clock only.
    fn read_from(value: f32) -> Source {
        Source::from_value(Self::whole_of(Self::READ, value) as f32)
    }

    /// Ends the note that plays, if one does.
    fn end_playing(&mut self) {
        if let Some(playing) = self.playing.take() {
            self.writer.allocator().note_off(playing.id);
        }
    }

    /// Starts the Random stream from `seed`.
    fn restart(&mut self, seed: u32) {
        self.active = seed;
        self.rng = ARPEGGIATOR_STREAMS.rng(seed, 0, 0);
    }

    /// The note at the place `count` of the sequence for `pattern` over
    /// `octaves` periods of `period` (a pitch), or `None` with no key down.
    fn next_note(&mut self, pattern: Pattern, octaves: usize, period: f32) -> Option<(f32, f32)> {
        let mut held = [Key {
            pitch: 0.0,
            velocity: 0.0,
            order: 0,
        }; MAX_VOICES];
        let mut n = 0;
        for key in self.keys.iter().flatten() {
            held[n] = *key;
            n += 1;
        }
        if n == 0 {
            return None;
        }
        let held = &mut held[..n];
        // By pitch, equal pitches in key order, for the sorted patterns; by
        // key order for As played. The key order is unique, so an unstable
        // sort is exact and needs no buffer.
        if pattern == Pattern::AsPlayed {
            held.sort_unstable_by_key(|key| key.order);
        } else {
            held.sort_unstable_by(|a, b| a.pitch.total_cmp(&b.pitch).then(a.order.cmp(&b.order)));
        }
        let length = n * octaves.clamp(1, 4);
        let place = match pattern {
            Pattern::Up | Pattern::AsPlayed => (self.count % length as u64) as usize,
            Pattern::Down => length - 1 - (self.count % length as u64) as usize,
            Pattern::UpAndDown if length == 1 => 0,
            Pattern::UpAndDown => {
                let cycle = 2 * length - 2;
                let at = (self.count % cycle as u64) as usize;
                if at < length { at } else { cycle - at }
            }
            Pattern::Random => ((self.rng.draw() * length as f32) as usize).min(length - 1),
        };
        debug_assert!(length <= SEQUENCE);
        let key = held[place % n];
        Some((key.pitch + (place / n) as f32 * period, key.velocity))
    }
}

impl Module for Arpeggiator {
    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let capacity = io.output_width(Self::PITCH_OUT).voices.clamp(1, MAX_VOICES);
        let period = (ctx.tuning().period_cents() / CENTS_PER_PITCH) as f32;
        let transport = *ctx.transport();
        let cabled = !io.uses_default(Self::PHASE_IN);
        let stopped = self.was_playing && !transport.playing();
        self.was_playing = transport.playing();
        self.reader.begin(io, Self::NOTE_INPUTS);
        let inputs = self.reader.inputs();
        let [read, division, pattern, octaves, gate_length, seed, mode] = [
            Self::READ,
            Self::DIVISION,
            Self::PATTERN,
            Self::OCTAVES,
            Self::GATE_LENGTH,
            Self::SEED,
            Self::MODE,
        ]
        .map(|index| io.param(index));
        for frame in 0..io.frames() {
            let now = self.now;
            let next = seed.map_or(frame, self.seed, seed_from);
            if next != self.active {
                self.restart(next);
            }
            let mode = mode.map_or(frame, self.mode, |value| Self::whole_of(Self::MODE, value) as usize);
            self.writer
                .begin_frame(io, Self::LEVEL_IN, capacity, allocator_mode(mode), 1, frame);
            let step_frame = self.steps.frame(Input {
                source: read.map_or(frame, self.read, Self::read_from),
                cabled,
                phase: io.input(Self::PHASE_IN)[frame],
                bars: transport.position_at(frame) / transport.quarters_per_bar(),
                jumped: frame == 0 && transport.jumped(),
                clock: io.input(Self::CLOCK_IN)[frame],
                reset: io.input(Self::RESET_IN)[frame],
                select: 0.0,
            });
            if step_frame.reset {
                self.count = 0;
                self.restart(self.active);
                self.last_clock = None;
                self.interval = None;
                self.entering = true;
            }
            // The keys.
            let edges = self.reader.read(io, Self::NOTE_INPUTS, frame);
            for voice in (0..MAX_VOICES).filter(|&v| edges.falls[v]) {
                self.keys[voice] = None;
            }
            for voice in (0..inputs).filter(|&v| edges.rises[v]) {
                let note = self.reader.note(voice);
                self.order += 1;
                self.keys[voice] = Some(Key {
                    pitch: note.pitch,
                    velocity: note.velocity,
                    order: self.order,
                });
            }
            // With no key down, or the transport stopped while nothing is on
            // `phase`, the note that plays ends.
            if self.keys.iter().all(Option::is_none) || frame == 0 && stopped && !cabled {
                self.end_playing();
            }
            // The note that plays ends when its gate length has passed.
            let length = gate_length.at_or(frame, self.gate_length);
            let length = if length.is_finite() {
                length.clamp(0.05, 1.0)
            } else {
                Self::default_of(Self::GATE_LENGTH)
            };
            let division = division.map_or(frame, self.division, |value| {
                Self::whole_of(Self::DIVISION, value) as u32
            });
            if let Some(Playing { end: Some(end), .. }) = self.playing {
                let over = match (end, step_frame.position) {
                    (End::Frame(end), _) => now >= end,
                    (
                        End::Phase {
                            from,
                            entered,
                            frac,
                            division,
                            length,
                        },
                        Position::Cycles { at, .. },
                    ) if at != from => {
                        let start = match (entered, at > from) {
                            (false, _) => 0.0,
                            (true, true) => frac,
                            (true, false) => 1.0 - frac,
                        };
                        let length = f64::from(length);
                        start <= length && start + (at - from).abs() * f64::from(division) >= length
                    }
                    // The phase that times the note is gone: `read` turned to
                    // Clock or Select.
                    (End::Phase { .. }, Position::Clock(_) | Position::Select(_)) => true,
                    _ => false,
                };
                if over {
                    self.end_playing();
                }
            }
            // The step: the note that plays ends, and the next one starts.
            // With nothing on `phase`, no step plays while the transport is
            // stopped, but every clock still measures the interval.
            let held_back = !cabled && !transport.playing();
            let stepped = self.lane.frame(&step_frame, 1, division).is_some();
            if stepped && let Position::Clock(_) = step_frame.position {
                self.interval = self.last_clock.map(|last| now - last);
                self.last_clock = Some(now);
            }
            if stepped && !held_back {
                let entering = std::mem::replace(&mut self.entering, false);
                // The next note starts before the one that plays ends, so in
                // Legato on one voice a note that lasts to its step ties.
                let before = self.playing.take();
                let pattern = pattern.map_or(frame, self.pattern, Pattern::from_value);
                let octaves = octaves.map_or(frame, self.octaves, |value| {
                    Self::whole_of(Self::OCTAVES, value) as usize
                });
                if let Some((pitch, velocity)) = self.next_note(pattern, octaves, period) {
                    let id = NoteId(self.next_id);
                    self.next_id = self.next_id.wrapping_add(1);
                    self.count += 1;
                    self.writer.allocator().note_on(Note {
                        id,
                        pitch,
                        velocity,
                        pressure: 0.0,
                        timbre: 0.0,
                    });
                    let end = match step_frame.position {
                        _ if length >= 1.0 => None,
                        Position::Cycles { at, origin } => Some(End::Phase {
                            from: at,
                            entered: entering,
                            frac: ((at - origin) * f64::from(division)).rem_euclid(1.0),
                            division,
                            length,
                        }),
                        _ => self.interval.map(|interval| {
                            End::Frame(now + ((interval as f64 * f64::from(length)).round() as u64).max(1))
                        }),
                    };
                    self.playing = Some(Playing { id, end });
                }
                if let Some(before) = before {
                    self.writer.allocator().note_off(before.id);
                }
            }
            self.writer.write(io, Self::NOTE_OUTPUTS, frame);
            self.now = self.now.saturating_add(1);
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::READ => self.read = Self::read_from(value),
            Self::DIVISION => self.division = Self::whole_of(index, value) as u32,
            Self::PATTERN => self.pattern = Pattern::from_value(value),
            Self::OCTAVES => self.octaves = Self::whole_of(index, value) as usize,
            Self::GATE_LENGTH => self.gate_length = value,
            Self::SEED => {
                self.seed = seed_from(value);
                self.restart(self.seed);
            }
            Self::MODE => self.mode = Self::whole_of(index, value) as usize,
            _ => {}
        }
    }

    fn reset(&mut self) {
        let fresh = Self {
            reader: NoteReader::new(Self::DEFAULTS),
            writer: NoteWriter::default(),
            ..self.clone()
        };
        *self = Self {
            steps: StepReader::new(),
            lane: LaneEntry::new(Enter::OnCount),
            keys: [None; MAX_VOICES],
            order: 0,
            count: 0,
            playing: None,
            now: 0,
            last_clock: None,
            interval: None,
            entering: true,
            was_playing: false,
            next_id: 0,
            ..fresh
        };
        self.restart(self.active);
    }

    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.writer.take_lit();
    }
}
