//! Repeater (MT-GATE-03): repeats a gate while it is high, or fires a burst
//! of triggers from one edge (docs/design/logic-and-gate-tools.md, Repeater).

use super::interval::GateInterval;
use crate::clock::{NOTE_LENGTHS, rate_index, rate_seconds};
use kudelma_core::signal::{EdgeDetector, GateReader, trigger};
use kudelma_core::{
    BlockFlag, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel,
    ParamOptions, ParamSpec, PortIo, ProcessContext, Widget, param_index,
};

/// The index of the default note length, 1/16, in [`NOTE_LENGTHS`].
const SIXTEENTH: f32 = 18.0;

/// The shortest spacing, in samples: one frame high and one low.
const MIN_SPACING: f64 = 2.0;

/// How far past a frame a due time may lie and still fire on it, as a share
/// of the time since the edge. A time knob is an `f32`, so 12.5 ms reads as
/// 0.012500000186 s, and at 48 kHz the first gap would land on frame 601
/// and not 600. The error grows with each repeat, so the tolerance does too.
const DUE_TOLERANCE_SHARE: f64 = 1e-6;

/// The tolerance at the edge, in samples.
const DUE_TOLERANCE_FLOOR: f64 = 1e-6;

/// The largest tolerance, in samples. Uncapped, the share reaches a whole
/// frame a million frames after the edge, about 21 s at 48 kHz, and from
/// there a repeat due on a whole frame fires a frame early, one more frame
/// each million. Half a frame keeps each repeat on its nearest frame.
const DUE_TOLERANCE_CEILING: f64 = 0.5;

/// `core.gate.repeater`: repeats while the input is high, or a burst of a
/// set count from each rising edge.
pub static REPEATER: ModuleDescriptor = ModuleDescriptor {
    id: "core.gate.repeater",
    version: 1,
    name: "Repeater",
    category: "Gate",
    family: kudelma_core::Family::TimeAndRhythm,
    description: "Repeats a gate while it is high, or splits one gate into a quick run, a ratchet. The first repeat fires on the gate itself.",
    inputs: &[
        super::gate_input(
            "gate",
            "Gate",
            "Each rising edge starts the repeats again. In While high mode they stop when it falls.",
        ),
        super::gate_input(
            "reset",
            "Reset",
            "A rising edge stops the repeats and ends the gate. End does not fire.",
        ),
    ],
    outputs: &[
        super::gate_output("trigger", "Trigger", "Fires on each repeat."),
        super::gate_output("gate", "Gate", "High for Width of each spacing, from each repeat."),
        super::gate_output(
            "end",
            "End",
            "Fires with the last repeat of a burst, or when the input falls after a repeat in While high mode.",
        ),
    ],
    params: &[
        ParamSpec {
            name: "mode",
            label: "Mode",
            description: "While high: repeats while the input is high. Burst: Count repeats from each rising edge, whatever the input does after it.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["While high", "Burst"]),
        ParamSpec {
            name: "time_mode",
            label: "Time mode",
            description: "Seconds: Time sets the spacing. Notes: Note length does, at the tempo. Fit: Count repeats fill the time from one gate to the next, measured from the last two gates. The first gate uses Time.",
            min: 0.0,
            max: 2.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Seconds", "Notes", "Fit"]),
        ParamSpec {
            name: "time",
            label: "Time",
            description: "The time from one repeat to the next. It is read at each repeat, so a turn changes the next gap.",
            min: 0.001,
            max: 2.0,
            default: 0.125,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic()
        .shown_when("time_mode", &[0]),
        ParamSpec {
            name: "note",
            label: "Note length",
            description: "The time from one repeat to the next, as a note length at the tempo of each repeat.",
            min: 0.0,
            max: (NOTE_LENGTHS.len() - 1) as f32,
            default: SIXTEENTH,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(NOTE_LENGTHS)
        .shown_when("time_mode", &[1]),
        ParamSpec {
            name: "count",
            label: "Count",
            description: "How many repeats a burst fires, the first on the edge. In Fit, how many repeats share the time between gates, in both modes.",
            min: 1.0,
            max: 64.0,
            default: 4.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .shown_when("mode", &[1])
        .or_when("time_mode", &[2]),
        ParamSpec {
            name: "width",
            label: "Width",
            description: "How much of each spacing the gate output is high. It is always high for at least one frame and low for at least one before the next repeat, except that a new rising edge while it is high keeps it high.",
            min: 0.0,
            max: 1.0,
            default: 0.5,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent(),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Repeater::new(config))),
    panel: Panel::new(14, 6, &[
            Widget::two_way(0, 0, "mode").wide(7),
            Widget::select(7, 0, "time_mode").wide(7),

            // At most one of the pair shows, by its mode (ADR-0030), so both
            // carry the same short caption.
            Widget::knob(1, 3, "time"),
            Widget::knob(1, 3, "note").captioned("Time"),
            Widget::number(5, 3, "count").wide(3),
            Widget::knob(9, 3, "width"),
            Widget::light(0, 0, "fired").beside("trigger"),
        ]),
    displays: &[DisplaySpec {
        name: "fired",
        label: "Fired",
        description: "Flashes on each repeat.",
        kind: DisplayKind::Trigger,
        range: DisplayRange::UNIT,
        text: None,
    }],
    data: &[],
    roles: &[],
};

/// What sets the spacing: the choices of `time_mode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TimeMode {
    Seconds,
    Notes,
    Fit,
}

impl TimeMode {
    /// The choice at a value of the `time_mode` parameter.
    fn from_value(value: f32) -> Self {
        match value {
            v if v >= 1.5 => Self::Fit,
            v if v >= 0.5 => Self::Notes,
            _ => Self::Seconds,
        }
    }
}

/// The repeats started by one rising edge.
#[derive(Clone, Copy, Debug)]
struct Run {
    /// True for a burst, false for While high. Fixed at the edge.
    burst: bool,
    /// The frame of the rising edge that started the run.
    edge: f64,
    /// When the next repeat is due, in exact samples since the module
    /// started. It fires on the first frame at or after it, within
    /// [`Run::tolerance`].
    due: f64,
    /// The time between gates that the run's edge measured, in samples, for
    /// Fit. `None` when no second gate had come yet.
    interval: Option<u64>,
    /// Repeats fired so far.
    fired: u32,
    /// False once a burst has fired its last repeat: the gate may still be
    /// high, but no repeat is due.
    repeating: bool,
}

impl Run {
    /// How far before the due time a frame may lie and still fire it, in
    /// samples: [`DUE_TOLERANCE_SHARE`] of the time since the edge, from
    /// [`DUE_TOLERANCE_FLOOR`] up to [`DUE_TOLERANCE_CEILING`].
    fn tolerance(&self) -> f64 {
        (DUE_TOLERANCE_SHARE * (self.due - self.edge) + DUE_TOLERANCE_FLOOR).min(DUE_TOLERANCE_CEILING)
    }

    /// Whether the next repeat is due on frame `now`.
    fn is_due(&self, now: u64) -> bool {
        self.repeating && now as f64 + self.tolerance() >= self.due
    }
}

/// State for `core.gate.repeater`. Times count samples from the start, so
/// the output is the same at any block size.
#[derive(Clone)]
struct Repeater {
    sample_rate: f64,
    burst: bool,
    time_mode: TimeMode,
    time: f32,
    note: f32,
    count: f32,
    width: f32,
    /// Samples since the module started.
    now: u64,
    /// Reads the gate input with the gate thresholds (ADR-0068).
    gate: GateReader,
    reset_in: EdgeDetector,
    /// The time between gates. It measures in every mode, so a switch to Fit
    /// finds it ready.
    interval: GateInterval,
    run: Option<Run>,
    /// The first frame the gate output is low again.
    gate_end: u64,
    /// Whether a repeat fired since the light last read it.
    lit: BlockFlag,
}

/// The parameter values on one frame.
struct Settings {
    burst: bool,
    time_mode: TimeMode,
    time: f32,
    note: f32,
    count: f32,
    width: f32,
}

impl Repeater {
    const MODE: usize = param_index!(REPEATER, "mode");
    const TIME_MODE: usize = param_index!(REPEATER, "time_mode");
    const TIME: usize = param_index!(REPEATER, "time");
    const NOTE: usize = param_index!(REPEATER, "note");
    const COUNT: usize = param_index!(REPEATER, "count");
    const WIDTH: usize = param_index!(REPEATER, "width");

    /// At the default settings, with no repeats.
    fn new(config: &ModuleConfig) -> Self {
        let params = REPEATER.params;
        Self {
            sample_rate: f64::from(config.sample_rate),
            burst: false,
            time_mode: TimeMode::Seconds,
            time: params[Self::TIME].default,
            note: params[Self::NOTE].default,
            count: params[Self::COUNT].default,
            width: params[Self::WIDTH].default,
            now: 0,
            gate: GateReader::new(),
            reset_in: EdgeDetector::new(),
            interval: GateInterval::default(),
            run: None,
            gate_end: 0,
            lit: BlockFlag::default(),
        }
    }

    /// The spacing now, in exact samples, at least [`MIN_SPACING`]. Notes
    /// use the tempo and not how fast the position moves, so they keep
    /// working while the transport is stopped. Fit shares `interval`, the
    /// time between gates, and uses Time until there is one.
    fn spacing(&self, ctx: &ProcessContext<'_>, settings: &Settings, interval: Option<u64>) -> f64 {
        let samples = match (settings.time_mode, interval) {
            (TimeMode::Fit, Some(interval)) => interval as f64 / f64::from(Self::count(settings.count)),
            (TimeMode::Notes, _) => {
                let transport = ctx.transport();
                rate_seconds(
                    rate_index(settings.note),
                    transport.tempo(),
                    transport.quarters_per_bar(),
                ) * self.sample_rate
            }
            (TimeMode::Seconds | TimeMode::Fit, _) => f64::from(settings.time) * self.sample_rate,
        };
        // NaN fails the comparison and takes the floor too.
        if samples >= MIN_SPACING { samples } else { MIN_SPACING }
    }

    /// The count as a whole number from 1.
    fn count(value: f32) -> u32 {
        // A cast from a float holds at the ends, and NaN gives 0.
        (value.round() as u32).max(1)
    }

    /// Fires a repeat on this frame: the trigger, and the gate for `width`
    /// of the spacing, ending at least one frame before the next repeat.
    fn fire(&mut self, run: &mut Run, spacing: f64, width: f32) {
        run.fired = run.fired.saturating_add(1);
        run.due += spacing;
        let next_frame = (run.due - run.tolerance()).ceil() as u64;
        // Frames until the next repeat: at least 2, as the spacing is.
        let room = next_frame.saturating_sub(self.now).max(2);
        let wanted = (f64::from(width.clamp(0.0, 1.0)) * spacing).round() as u64;
        self.gate_end = self.now + wanted.clamp(1, room - 1);
    }

    /// One frame: the reset, the input's edges, then any repeat that is due.
    /// Returns the trigger and the end.
    fn step(&mut self, ctx: &ProcessContext<'_>, settings: &Settings, input: f32, reset: f32) -> (bool, bool) {
        if self.reset_in.rising(reset) {
            self.run = None;
            self.gate_end = self.now;
        }
        let was_high = self.gate.is_high();
        let high = self.gate.read(input);
        let mut end = false;
        if !high
            && was_high
            && let Some(run) = self.run.filter(|run| !run.burst)
        {
            end = run.fired > 0;
            self.run = None;
            self.gate_end = self.now;
        }
        if high && !was_high {
            self.run = Some(Run {
                burst: settings.burst,
                edge: self.now as f64,
                due: self.now as f64,
                interval: self.interval.rose(self.now),
                fired: 0,
                repeating: true,
            });
        }
        let mut fired = false;
        if let Some(mut run) = self.run {
            if run.is_due(self.now) {
                // The count is read at each due repeat. Lowered below the
                // repeats already fired, it ends the burst here with no
                // repeat.
                let count = Self::count(settings.count);
                if !(run.burst && run.fired >= count) {
                    let spacing = self.spacing(ctx, settings, run.interval);
                    self.fire(&mut run, spacing, settings.width);
                    fired = true;
                }
                if run.burst && run.fired >= count {
                    run.repeating = false;
                    end = true;
                }
            }
            // A finished burst is dropped once its gate is low.
            self.run = (run.repeating || self.now + 1 < self.gate_end).then_some(run);
        }
        (fired, end)
    }
}

impl Module for Repeater {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (mode, time_mode) = (io.param(Self::MODE), io.param(Self::TIME_MODE));
        let (time, note) = (io.param(Self::TIME), io.param(Self::NOTE));
        let (count, width) = (io.param(Self::COUNT), io.param(Self::WIDTH));
        let ([gate_in, reset], [trigger_out, gate_out, end_out]) = io.split::<2, 3>();
        for i in 0..gate_in.len() {
            let settings = Settings {
                burst: mode.map_or(i, self.burst, |v| v >= 0.5),
                time_mode: time_mode.map_or(i, self.time_mode, TimeMode::from_value),
                time: time.at_or(i, self.time),
                note: note.at_or(i, self.note),
                count: count.at_or(i, self.count),
                width: width.at_or(i, self.width),
            };
            let (fired, end) = self.step(ctx, &settings, gate_in[i], reset[i]);
            self.lit.record(fired);
            trigger_out[i] = trigger(fired);
            gate_out[i] = trigger(self.now < self.gate_end);
            end_out[i] = trigger(end);
            self.now += 1;
        }
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.lit.take();
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::MODE => self.burst = value >= 0.5,
            Self::TIME_MODE => self.time_mode = TimeMode::from_value(value),
            Self::TIME => self.time = value,
            Self::NOTE => self.note = value,
            Self::COUNT => self.count = value,
            Self::WIDTH => self.width = value,
            _ => {}
        }
    }

    fn reset(&mut self) {
        self.now = 0;
        self.gate.reset();
        self.reset_in.reset();
        self.interval.clear();
        self.run = None;
        self.gate_end = 0;
        self.lit.clear();
    }
}

#[cfg(test)]
mod tests;
