//! Gate Shaper (MT-GATE-01): gives a gate another length, delays it, and fires
//! at its start and its end (docs/design/p2-modules.md, Gate shaper).

mod waiting;

use crate::clock::{RATE_NAMES, rate_beats, rate_index};
use loom_core::signal::{EdgeDetector, gate_is_high, trigger};
use loom_core::{
    DisplayKind, DisplayRange, DisplaySpec, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel, ParamOptions,
    ParamSpec, PortIo, ProcessContext, TransportInfo, Widget,
};
use std::num::NonZeroU32;
use waiting::{Gate, Waiting};

/// The names of the delay's note lengths: none, then the Clock's rates.
const DELAY_NAMES: [&str; RATE_NAMES.len() + 1] = {
    let mut names = ["None"; RATE_NAMES.len() + 1];
    let mut i = 0;
    while i < RATE_NAMES.len() {
        names[i + 1] = RATE_NAMES[i];
        i += 1;
    }
    names
};

/// `loom.gate.shaper`: a gate of another length, later, with triggers at its
/// start and end.
pub static SHAPER: ModuleDescriptor = ModuleDescriptor {
    id: "loom.gate.shaper",
    version: 1,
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
            name: "mode",
            label: "Gate length",
            description: "Fixed: every gate lasts the Length. From input: each gate lasts as long as the input's.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Fixed", "From input"]),
        ParamSpec {
            name: "unit",
            label: "Times in",
            description: "Seconds: Length and Delay set the times. Notes: Note length and Note delay do, at the tempo.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Seconds", "Notes"]),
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
            description: "Fixed only. How long each gate lasts.",
            min: 0.001,
            max: 10.0,
            default: 0.01,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic()
        .shown_when("unit", &[0]),
        ParamSpec {
            name: "delay",
            label: "Delay",
            description: "How much later each gate starts.",
            min: 0.0,
            max: 10.0,
            default: 0.0,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .shown_when("unit", &[0]),
        ParamSpec {
            name: "length_note",
            label: "Note length",
            description: "Fixed only. How long each gate lasts, as a note length at the tempo when the input rises.",
            min: 0.0,
            max: (RATE_NAMES.len() - 1) as f32,
            default: 18.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(RATE_NAMES)
        .shown_when("unit", &[1]),
        ParamSpec {
            name: "delay_note",
            label: "Note delay",
            description: "How much later each gate starts, as a note length at the tempo when the input rises.",
            min: 0.0,
            max: RATE_NAMES.len() as f32,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&DELAY_NAMES)
        .shown_when("unit", &[1]),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Shaper::new(config))),
    panel: Panel::new(
        12,
        9,
        &[
            Widget::segmented(0, 0, 9, "mode"),
            Widget::light(9, 0, "gate"),
            Widget::segmented(0, 2, 9, "unit"),
            Widget::segmented(0, 4, 9, "retrigger"),
            // Two of these show, by the unit (ADR-0030), so the tile can call
            // both pairs by the same short names.
            Widget::knob(0, 6, "length"),
            Widget::knob(3, 6, "delay"),
            Widget::knob(6, 6, "length_note").captioned("Length"),
            Widget::knob(9, 6, "delay_note").captioned("Delay"),
        ],
    ),
    displays: &[DisplaySpec {
        name: "gate",
        label: "Gate",
        description: "Lit while the shaped gate is high.",
        kind: DisplayKind::Level,
        range: DisplayRange::UNIT,
    }],
    roles: &[],
};

/// The gate that plays now.
#[derive(Clone, Copy)]
struct Playing {
    start: u64,
    /// The first frame after it. `None` while its length is not known yet.
    end: Option<u64>,
}

/// The time settings on the frame of an input's rise.
struct Times {
    notes: bool,
    length: f32,
    delay: f32,
    length_note: f32,
    delay_note: f32,
}

/// State for `loom.gate.shaper`. Times are counts of samples, so the output is
/// the same at any block size.
#[derive(Clone)]
struct Shaper {
    sample_rate: f64,
    from_input: bool,
    ignore: bool,
    notes: bool,
    length: f32,
    delay: f32,
    /// A rate of the Clock.
    length_note: f32,
    /// 0 for none, then the Clock's rates from 1.
    delay_note: f32,
    /// Samples since the module started.
    now: u64,
    was_high: bool,
    reset_in: EdgeDetector,
    /// The frame of the last rise whose gate still waits for its fall.
    open: Option<u64>,
    playing: Option<Playing>,
    waiting: Waiting,
}

impl Shaper {
    const MODE: usize = SHAPER.param_index("mode").unwrap();
    const RETRIGGER: usize = SHAPER.param_index("retrigger").unwrap();
    const LENGTH: usize = SHAPER.param_index("length").unwrap();
    const DELAY: usize = SHAPER.param_index("delay").unwrap();
    const UNIT: usize = SHAPER.param_index("unit").unwrap();
    const LENGTH_NOTE: usize = SHAPER.param_index("length_note").unwrap();
    const DELAY_NOTE: usize = SHAPER.param_index("delay_note").unwrap();

    /// At the default settings, with no gate.
    fn new(config: &ModuleConfig) -> Self {
        Self {
            sample_rate: f64::from(config.sample_rate),
            from_input: false,
            ignore: false,
            notes: false,
            length_note: SHAPER.params[Self::LENGTH_NOTE].default,
            delay_note: SHAPER.params[Self::DELAY_NOTE].default,
            length: SHAPER.params[Self::LENGTH].default,
            delay: SHAPER.params[Self::DELAY].default,
            now: 0,
            was_high: false,
            reset_in: EdgeDetector::new(),
            open: None,
            playing: None,
            waiting: Waiting::new(),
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
        rate_beats(rate, transport.beats_per_bar()) * 60.0 / transport.tempo()
    }

    /// The length and the delay of a gate whose input rises now, in samples.
    fn times(&self, transport: &TransportInfo, now: &Times) -> (NonZeroU32, u32) {
        let (length, delay) = if now.notes {
            let length = Self::note_seconds(transport, rate_index(now.length_note));
            // 0 is no delay, and the rates come after it.
            let delay = if now.delay_note < 0.5 {
                0.0
            } else {
                Self::note_seconds(transport, rate_index(now.delay_note - 1.0))
            };
            (length, delay)
        } else {
            (f64::from(now.length), f64::from(now.delay))
        };
        let length = NonZeroU32::new(self.samples(length)).unwrap_or(NonZeroU32::MIN);
        (length, self.samples(delay))
    }

    /// The gate of the last rise ends: it lasts as long as the input was high.
    /// Nothing happens when that gate is gone, dropped or replaced.
    fn close(&mut self) {
        let Some(rise) = self.open.take() else { return };
        let length = u32::try_from(self.now - rise).unwrap_or(u32::MAX);
        let length = NonZeroU32::new(length).unwrap_or(NonZeroU32::MIN);
        match &mut self.playing {
            Some(Playing { start, end: end @ None }) => *end = Some(*start + u64::from(length.get())),
            _ => self.waiting.close(length),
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
        let (mode, retrigger, unit) = (io.param(Self::MODE), io.param(Self::RETRIGGER), io.param(Self::UNIT));
        let (length, delay) = (io.param(Self::LENGTH), io.param(Self::DELAY));
        let (length_note, delay_note) = (io.param(Self::LENGTH_NOTE), io.param(Self::DELAY_NOTE));
        let ([gate_in, reset], [gate_out, start_out, end_out]) = io.split::<2, 3>();
        for i in 0..gate_in.len() {
            if self.reset_in.rising(reset[i]) {
                self.playing = None;
                self.open = None;
                self.waiting.clear();
            }
            let high = gate_is_high(gate_in[i]);
            let (rose, fell) = (high && !self.was_high, !high && self.was_high);
            self.was_high = high;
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
                let from_input = mode.map_or(i, self.from_input, |v| v >= 0.5);
                let times = Times {
                    notes: unit.map_or(i, self.notes, |v| v >= 0.5),
                    length: length.at_or(i, self.length),
                    delay: delay.at_or(i, self.delay),
                    length_note: length_note.at_or(i, self.length_note),
                    delay_note: delay_note.at_or(i, self.delay_note),
                };
                let (length, delay) = self.times(ctx.transport(), &times);
                let gate = Gate {
                    start: self.now + u64::from(delay),
                    length: (!from_input).then_some(length),
                };
                self.open = from_input.then_some(self.now);
                if delay == 0 {
                    started |= self.begin(gate, ignore);
                } else {
                    self.waiting.add(gate);
                }
            }
            gate_out[i] = trigger(self.playing.is_some());
            start_out[i] = trigger(started);
            end_out[i] = trigger(ended);
            self.now += 1;
        }
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = trigger(self.playing.is_some());
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::MODE => self.from_input = value >= 0.5,
            Self::RETRIGGER => self.ignore = value >= 0.5,
            Self::LENGTH => self.length = value,
            Self::DELAY => self.delay = value,
            Self::UNIT => self.notes = value >= 0.5,
            Self::LENGTH_NOTE => self.length_note = value,
            Self::DELAY_NOTE => self.delay_note = value,
            _ => {}
        }
    }

    fn reset(&mut self) {
        self.now = 0;
        self.was_high = false;
        self.reset_in.reset();
        self.open = None;
        self.playing = None;
        self.waiting.clear();
    }
}

#[cfg(test)]
mod tests;
