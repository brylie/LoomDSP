//! Gate Shaper (MT-GATE-01): gives a gate another length, delays it, and fires
//! at its start and its end (docs/design/p2-modules.md, Gate shaper).

mod waiting;

use crate::clock::{NOTE_LENGTHS, rate_index, rate_seconds};
use loom_core::signal::{EdgeDetector, GateReader, trigger};
use loom_core::{
    DisplayKind, DisplayRange, DisplaySpec, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel, ParamOptions,
    ParamSpec, PortIo, ProcessContext, TransportInfo, TriggerFlag, Widget,
};
use std::num::NonZeroU32;
use waiting::{Gate, Waiting};

/// `loom.gate.shaper`: a gate of another length, later, with triggers at its
/// start and end.
pub static SHAPER: ModuleDescriptor = ModuleDescriptor {
    id: "loom.gate.shaper",
    version: 2,
    name: "Gate Shaper",
    category: "Gate",
    family: loom_core::Family::TimeAndRhythm,
    description: "Gives each gate a set length, delays it, or both. It also fires when the gate starts and when it ends.",
    inputs: &[
        super::gate_input("gate", "Gate", "Each rising edge starts a gate, after the delay."),
        super::gate_input(
            "reset",
            "Reset",
            "A rising edge ends the gate and drops every gate that waits. The end does not fire.",
        ),
    ],
    outputs: &[
        super::gate_output("gate", "Gate", "The shaped gate."),
        super::gate_output("start", "Start", "Fires when a gate starts."),
        super::gate_output("end", "End", "Fires when a gate ends, on the frame after its last."),
    ],
    params: &[
        ParamSpec {
            name: "length_mode",
            label: "Length mode",
            description: "Seconds and Notes: every gate lasts as long as you set. From input: each lasts as long as the input's.",
            min: 0.0,
            max: 2.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Seconds", "Notes", "From input"]),
        ParamSpec {
            name: "delay_mode",
            label: "Delay mode",
            description: "Seconds: Delay says how much later each gate starts. Notes: Note delay does, at the tempo. Off: each gate starts at once.",
            min: 0.0,
            max: 2.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Seconds", "Notes", "Off"]),
        ParamSpec {
            name: "retrigger",
            label: "Retrigger",
            description: "Restart: its time starts again and the gate stays high. Ignore: the new gate is dropped.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Restart", "Ignore"]),
        ParamSpec {
            name: "length",
            label: "Length",
            description: "How long each gate lasts.",
            min: 0.001,
            max: 10.0,
            default: 0.01,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic()
        .shown_when("length_mode", &[0]),
        ParamSpec {
            name: "delay",
            label: "Delay",
            description: "How much later each gate starts.",
            min: 0.0,
            max: 2.0,
            default: 0.0,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .time()
        .shown_when("delay_mode", &[0]),
        ParamSpec {
            name: "note",
            label: "Note length",
            description: "How long each gate lasts, as a note length at the tempo when the input rises.",
            min: 0.0,
            max: (NOTE_LENGTHS.len() - 1) as f32,
            default: 18.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(NOTE_LENGTHS)
        .shown_when("length_mode", &[1]),
        ParamSpec {
            name: "delay_note",
            label: "Note delay",
            description: "How much later each gate starts, as a note length at the tempo when the input rises.",
            min: 0.0,
            max: (NOTE_LENGTHS.len() - 1) as f32,
            default: 18.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(NOTE_LENGTHS)
        .shown_when("delay_mode", &[1]),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Shaper::new(config))),
    panel: Panel::new(
        14,
        9,
        &[
            Widget::select(2, 0, "length_mode"),
            Widget::light(9, 0, "gate"),
            // One unit below the light, so its caption is clear of "Retrigger".
            Widget::select(1, 3, "delay_mode"),
            Widget::select(7, 3, "retrigger"),
            // At most one knob of each pair shows, by its mode (ADR-0030), so
            // the tile can call both of the pair by the same short name.
            Widget::knob(1, 6, "length"),
            Widget::knob(4, 6, "note").captioned("Length"),
            Widget::knob(7, 6, "delay"),
            Widget::knob(10, 6, "delay_note").captioned("Delay"),
        ],
    ),
    displays: &[DisplaySpec {
        name: "gate",
        label: "Gate",
        description: "Lit while the shaped gate is high, and for a moment after.",
        // Latched, as a trigger is: a short gate can start and end inside one
        // block, where the latest value would never show it.
        kind: DisplayKind::Trigger,
        range: DisplayRange::UNIT,
        text: None,
    }],
    data: &[],
    roles: &[],
};

/// The gate that plays now.
#[derive(Clone, Copy)]
struct Playing {
    start: u64,
    /// The first frame after it. `None` while its length is not known yet.
    end: Option<u64>,
}

/// What sets a gate's length: the choices of `length_mode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LengthMode {
    Seconds,
    Notes,
    FromInput,
}

/// How the delay before each gate is set (`delay_mode`).
#[derive(Clone, Copy, PartialEq)]
enum DelayMode {
    Seconds,
    Notes,
    Off,
}

impl DelayMode {
    /// The choice at a value of the `delay_mode` parameter.
    fn from_value(value: f32) -> Self {
        match value {
            v if v >= 1.5 => Self::Off,
            v if v >= 0.5 => Self::Notes,
            _ => Self::Seconds,
        }
    }
}

impl LengthMode {
    /// The choice at a value of the `length_mode` parameter.
    fn from_value(value: f32) -> Self {
        match value {
            v if v >= 1.5 => Self::FromInput,
            v if v >= 0.5 => Self::Notes,
            _ => Self::Seconds,
        }
    }
}

/// The time settings on the frame of an input's rise.
struct Times {
    length_mode: LengthMode,
    length: f32,
    length_note: f32,
    delay_mode: DelayMode,
    delay: f32,
    delay_note: f32,
}

/// State for `loom.gate.shaper`. Times are counts of samples, so the output is
/// the same at any block size.
#[derive(Clone)]
struct Shaper {
    sample_rate: f64,
    length_mode: LengthMode,
    delay_mode: DelayMode,
    ignore: bool,
    length: f32,
    delay: f32,
    /// A rate of the Clock.
    length_note: f32,
    /// A note length of the Clock.
    delay_note: f32,
    /// Samples since the module started.
    now: u64,
    /// Reads the gate input with the gate thresholds (ADR-0068).
    gate: GateReader,
    reset_in: EdgeDetector,
    /// The frame of the last rise whose gate still waits for its fall.
    open: Option<u64>,
    playing: Option<Playing>,
    waiting: Waiting,
    /// Whether the gate was high since the light last read it.
    lit: TriggerFlag,
}

impl Shaper {
    const LENGTH_MODE: usize = SHAPER.param_index("length_mode").unwrap();
    const DELAY_MODE: usize = SHAPER.param_index("delay_mode").unwrap();
    const RETRIGGER: usize = SHAPER.param_index("retrigger").unwrap();
    const LENGTH: usize = SHAPER.param_index("length").unwrap();
    const DELAY: usize = SHAPER.param_index("delay").unwrap();
    const LENGTH_NOTE: usize = SHAPER.param_index("note").unwrap();
    const DELAY_NOTE: usize = SHAPER.param_index("delay_note").unwrap();

    /// At the default settings, with no gate.
    fn new(config: &ModuleConfig) -> Self {
        Self {
            sample_rate: f64::from(config.sample_rate),
            length_mode: LengthMode::Seconds,
            delay_mode: DelayMode::Seconds,
            ignore: false,
            length_note: SHAPER.params[Self::LENGTH_NOTE].default,
            delay_note: SHAPER.params[Self::DELAY_NOTE].default,
            length: SHAPER.params[Self::LENGTH].default,
            delay: SHAPER.params[Self::DELAY].default,
            now: 0,
            gate: GateReader::new(),
            reset_in: EdgeDetector::new(),
            open: None,
            playing: None,
            waiting: Waiting::new(),
            lit: TriggerFlag::default(),
        }
    }

    /// A time in seconds as whole samples.
    fn samples(&self, seconds: f64) -> u32 {
        // A cast from a float to an integer holds at the ends, and NaN gives 0.
        (seconds * self.sample_rate).round() as u32
    }

    /// A note length in seconds, at the tempo now. The tempo and not how fast
    /// the position moves: that is 0 while the transport is stopped, and a gate
    /// must still have a length then.
    fn note_seconds(transport: &TransportInfo, rate: usize) -> f64 {
        rate_seconds(rate, transport.tempo(), transport.quarters_per_bar())
    }

    /// The length of a gate whose input rises now, in samples. `None` when the
    /// input's fall sets it.
    fn length(&self, transport: &TransportInfo, now: &Times) -> Option<NonZeroU32> {
        let seconds = match now.length_mode {
            LengthMode::Seconds => f64::from(now.length),
            LengthMode::Notes => Self::note_seconds(transport, rate_index(now.length_note)),
            LengthMode::FromInput => return None,
        };
        Some(NonZeroU32::new(self.samples(seconds)).unwrap_or(NonZeroU32::MIN))
    }

    /// The delay of a gate whose input rises now, in samples.
    fn delay(&self, transport: &TransportInfo, now: &Times) -> u32 {
        let seconds = match now.delay_mode {
            DelayMode::Seconds => f64::from(now.delay),
            DelayMode::Notes => Self::note_seconds(transport, rate_index(now.delay_note)),
            DelayMode::Off => 0.0,
        };
        self.samples(seconds)
    }

    /// The gate of the last rise ends: it lasts as long as the input was high.
    /// Nothing happens when that gate is gone, dropped or replaced.
    fn close(&mut self) {
        let Some(rise) = self.open.take() else { return };
        let length = (self.now - rise).max(1);
        match &mut self.playing {
            Some(Playing { start, end: end @ None }) => *end = Some(*start + length),
            // A gate still waits only while less than its delay has passed, so
            // its length is far below the limit of 32 bits.
            _ => self.waiting.close(
                u32::try_from(length)
                    .ok()
                    .and_then(NonZeroU32::new)
                    .unwrap_or(NonZeroU32::MAX),
            ),
        }
    }

    /// Plays `gate`, whose start is due. True when it starts.
    fn begin(&mut self, gate: Gate, ignore: bool) -> bool {
        if ignore && self.playing.is_some() {
            return false;
        }
        self.playing = Some(Playing {
            start: gate.start,
            end: gate.length.map(|length| gate.start + u64::from(length.get())),
        });
        true
    }
}

impl Module for Shaper {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        loom_core::copy_state(self, other)
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (length_mode, delay_mode) = (io.param(Self::LENGTH_MODE), io.param(Self::DELAY_MODE));
        let retrigger = io.param(Self::RETRIGGER);
        let (length, delay) = (io.param(Self::LENGTH), io.param(Self::DELAY));
        let (length_note, delay_note) = (io.param(Self::LENGTH_NOTE), io.param(Self::DELAY_NOTE));
        let ([gate_in, reset], [gate_out, start_out, end_out]) = io.split::<2, 3>();
        for i in 0..gate_in.len() {
            if self.reset_in.rising(reset[i]) {
                self.playing = None;
                self.open = None;
                self.waiting.clear();
            }
            let was_high = self.gate.is_high();
            let high = self.gate.read(gate_in[i]);
            let (rose, fell) = (high && !was_high, !high && was_high);
            // The fall first: a gate with no delay ends on this frame.
            if fell {
                self.close();
            }
            let ended = self
                .playing
                .and_then(|gate| gate.end)
                .is_some_and(|end| end <= self.now);
            if ended {
                self.playing = None;
            }
            let ignore = retrigger.map_or(i, self.ignore, |v| v >= 0.5);
            let mut started = false;
            while let Some(gate) = self.waiting.due(self.now) {
                started |= self.begin(gate, ignore);
            }
            if rose {
                // The gate keeps the settings of its rise, so a knob changes
                // the next gate and not this one.
                let times = Times {
                    length_mode: length_mode.map_or(i, self.length_mode, LengthMode::from_value),
                    length: length.at_or(i, self.length),
                    length_note: length_note.at_or(i, self.length_note),
                    delay_mode: delay_mode.map_or(i, self.delay_mode, DelayMode::from_value),
                    delay: delay.at_or(i, self.delay),
                    delay_note: delay_note.at_or(i, self.delay_note),
                };
                let delay = self.delay(ctx.transport(), &times);
                let gate = Gate {
                    start: self.now + u64::from(delay),
                    length: self.length(ctx.transport(), &times),
                };
                self.open = gate.length.is_none().then_some(self.now);
                if delay == 0 {
                    started |= self.begin(gate, ignore);
                } else {
                    self.waiting.add(gate);
                }
            }
            let on = self.playing.is_some();
            self.lit.record(on);
            gate_out[i] = trigger(on);
            start_out[i] = trigger(started);
            end_out[i] = trigger(ended);
            self.now += 1;
        }
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.lit.take();
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::LENGTH_MODE => self.length_mode = LengthMode::from_value(value),
            Self::DELAY_MODE => self.delay_mode = DelayMode::from_value(value),
            Self::RETRIGGER => self.ignore = value >= 0.5,
            Self::LENGTH => self.length = value,
            Self::DELAY => self.delay = value,
            Self::LENGTH_NOTE => self.length_note = value,
            Self::DELAY_NOTE => self.delay_note = value,
            _ => {}
        }
    }

    fn reset(&mut self) {
        self.now = 0;
        self.gate.reset();
        self.reset_in.reset();
        self.open = None;
        self.playing = None;
        self.waiting.clear();
        self.lit.clear();
    }
}

#[cfg(test)]
mod tests;
