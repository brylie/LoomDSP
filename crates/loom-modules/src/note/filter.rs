//! Note Filter (MT-NOTE-07): passes the notes inside a pitch and velocity
//! range on one gate, and the rest on another (`docs/design/note-effects.md`,
//! Note filter).
//!
//! It runs once per voice: its inputs are `Downmix`, so a note bundle makes
//! the engine copy it (polyphony, rule 4). Each copy decides its note on the
//! gate's rise and keeps that decision until the fall (note effects, rule 3).

use loom_core::signal::GateReader;
use loom_core::{
    Channels, Module, ModuleDescriptor, ModuleRole, Panel, ParamOptions, ParamSpec, PortDefault, PortIo, PortRange,
    PortSpec, ProcessContext, SignalType, Widget,
};

/// A `Downmix` input of Note Filter.
const fn input(
    name: &'static str,
    label: &'static str,
    description: &'static str,
    signal: SignalType,
    default: f32,
    range: PortRange,
) -> PortSpec {
    PortSpec {
        name,
        label,
        description,
        signal,
        default: PortDefault::Value(default),
        range,
        channels: Channels::Downmix,
    }
}

/// A gate output of Note Filter.
const fn gate_output(name: &'static str, label: &'static str, description: &'static str) -> PortSpec {
    PortSpec {
        name,
        label,
        description,
        signal: SignalType::Gate,
        default: PortDefault::Value(0.0),
        range: PortRange::Signal,
        channels: Channels::PerChannel,
    }
}

/// One end of the note range, in semitones from middle C: MIDI notes 0 to 127.
const fn note_end(name: &'static str, label: &'static str, description: &'static str, default: f32) -> ParamSpec {
    ParamSpec {
        name,
        label,
        description,
        min: -60.0,
        max: 67.0,
        default,
        unit: "st",
        options: ParamOptions::DEFAULT,
    }
}

/// One end of the velocity range, a share of 0 to 1.
const fn velocity_end(name: &'static str, label: &'static str, description: &'static str, default: f32) -> ParamSpec {
    ParamSpec {
        name,
        label,
        description,
        min: 0.0,
        max: 1.0,
        default,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .percent()
}

/// `loom.note.filter` (MT-NOTE-07): passes the notes inside a pitch and
/// velocity range on one gate, and the rest on another.
pub static FILTER: ModuleDescriptor = ModuleDescriptor {
    id: "loom.note.filter",
    version: 1,
    name: "Note Filter",
    category: "Note",
    family: loom_core::Family::NotesAndPitch,
    description: "Passes notes inside a pitch and velocity range on one gate, and the rest on another.",
    inputs: &[
        input(
            "pitch",
            "Pitch",
            "The pitch of each note, tested when its gate rises. 0 is middle C.",
            SignalType::Pitch,
            0.0,
            PortRange::Signal,
        ),
        input(
            "gate",
            "Gate",
            "Each rise is a note, sent to one output until the gate falls.",
            SignalType::Gate,
            0.0,
            PortRange::Signal,
        ),
        input(
            "velocity",
            "Velocity",
            "The velocity of each note, tested when its gate rises.",
            SignalType::Modulation,
            1.0,
            PortRange::Span(0.0, 1.0),
        ),
    ],
    outputs: &[
        gate_output("gate", "Gate", "High for each note inside both ranges."),
        gate_output("rest", "Rest", "High for each note outside a range."),
    ],
    params: &[
        note_end(
            "lowest_note",
            "Lowest note",
            "The lowest note that passes, in semitones from middle C.",
            -60.0,
        ),
        note_end(
            "highest_note",
            "Highest note",
            "The highest note that passes, in semitones from middle C.",
            67.0,
        ),
        velocity_end(
            "lowest_velocity",
            "Lowest velocity",
            "The softest velocity that passes.",
            0.0,
        ),
        velocity_end(
            "highest_velocity",
            "Highest velocity",
            "The loudest velocity that passes.",
            1.0,
        ),
    ],
    role: ModuleRole::Dsp(|_| Box::new(NoteFilter::new())),
    panel: Panel::new(
        6,
        4,
        &[
            Widget::range(0, 0, "lowest_note", "highest_note", "Notes"),
            Widget::range(0, 2, "lowest_velocity", "highest_velocity", "Velocity"),
        ],
    ),
    displays: &[],
    data: &[],
    roles: &[],
};

/// How far outside a note end, in semitones, a pitch still counts as on
/// it. An `f32` pitch rounds by up to about 4e-4 cent within five octaves
/// of middle C; 1e-4 semitone (0.01 cent) is far above that and far below
/// any musical interval.
const SEMITONE_SLACK: f32 = 1e-4;

/// Where the note that sounds was sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Route {
    /// No note sounds.
    None,
    /// The note is inside both ranges.
    In,
    /// The note is outside a range.
    Rest,
}

/// One voice of Note Filter.
#[derive(Clone)]
struct NoteFilter {
    gate: GateReader,
    route: Route,
    /// The latest finite pitch and velocity (note effects, rule 6).
    pitch: f32,
    velocity: f32,
    /// The stored ends: lowest note, highest note, lowest and highest velocity.
    ends: [f32; 4],
}

impl NoteFilter {
    const PITCH_IN: usize = FILTER.input_index("pitch").unwrap();
    const GATE_IN: usize = FILTER.input_index("gate").unwrap();
    const VELOCITY_IN: usize = FILTER.input_index("velocity").unwrap();
    const GATE_OUT: usize = FILTER.output_index("gate").unwrap();
    const REST_OUT: usize = FILTER.output_index("rest").unwrap();
    const LOWEST_NOTE: usize = FILTER.param_index("lowest_note").unwrap();
    const HIGHEST_NOTE: usize = FILTER.param_index("highest_note").unwrap();
    const LOWEST_VELOCITY: usize = FILTER.param_index("lowest_velocity").unwrap();
    const HIGHEST_VELOCITY: usize = FILTER.param_index("highest_velocity").unwrap();
    /// The four ends, in the order of `ends`.
    const ENDS: [usize; 4] = [
        Self::LOWEST_NOTE,
        Self::HIGHEST_NOTE,
        Self::LOWEST_VELOCITY,
        Self::HIGHEST_VELOCITY,
    ];

    /// A voice with no note and every end at its default.
    fn new() -> Self {
        Self {
            gate: GateReader::new(),
            route: Route::None,
            pitch: Self::port_default(Self::PITCH_IN),
            velocity: Self::port_default(Self::VELOCITY_IN),
            ends: Self::ENDS.map(|index| FILTER.params[index].default),
        }
    }

    /// An input's fixed-value default.
    const fn port_default(port: usize) -> f32 {
        match FILTER.inputs[port].default {
            PortDefault::Value(value) => value,
            _ => panic!("Note Filter's inputs have fixed-value defaults"),
        }
    }

    /// True when `value` lies between `a` and `b`, both included, whichever
    /// is lower (panel widgets, Range: a crossed range reads the lower value
    /// as the low end), give or take `slack`.
    fn between(value: f32, a: f32, b: f32, slack: f32) -> bool {
        a.min(b) - slack <= value && value <= a.max(b) + slack
    }
}

impl Module for NoteFilter {
    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let params = Self::ENDS.map(|index| io.param(index));
        for frame in 0..io.frames() {
            let pitch = io.input(Self::PITCH_IN)[frame];
            if pitch.is_finite() {
                self.pitch = pitch;
            }
            let velocity = io.input(Self::VELOCITY_IN)[frame];
            if velocity.is_finite() {
                self.velocity = velocity;
            }
            let was_high = self.gate.is_high();
            let high = self.gate.read(io.input(Self::GATE_IN)[frame]);
            if high && !was_high {
                let [low_note, high_note, low_velocity, high_velocity] =
                    std::array::from_fn(|i| params[i].at_or(frame, self.ends[i]));
                // 0.1 per octave, so a semitone is 1/120.
                let semitones = self.pitch * 120.0;
                // A note's f32 pitch can land a hair under its semitone
                // (63 reads 62.999996), so a note end has a little slack.
                self.route = if Self::between(semitones, low_note, high_note, SEMITONE_SLACK)
                    && Self::between(self.velocity, low_velocity, high_velocity, 0.0)
                {
                    Route::In
                } else {
                    Route::Rest
                };
            } else if !high {
                self.route = Route::None;
            }
            io.output(Self::GATE_OUT)[frame] = if self.route == Route::In { 1.0 } else { 0.0 };
            io.output(Self::REST_OUT)[frame] = if self.route == Route::Rest { 1.0 } else { 0.0 };
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if let Some(slot) = Self::ENDS.iter().position(|&end| end == index) {
            self.ends[slot] = value;
        }
    }

    fn reset(&mut self) {
        self.gate = GateReader::new();
        self.route = Route::None;
        self.pitch = Self::port_default(Self::PITCH_IN);
        self.velocity = Self::port_default(Self::VELOCITY_IN);
    }

    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        loom_core::copy_state(self, other)
    }
}
