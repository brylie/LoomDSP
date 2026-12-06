//! Counter (MT-LOGIC-04): counts triggers round and round, and gives the count
//! as a phase (docs/design/arrangement.md, Counter details).

use loom_core::signal::{EdgeDetector, trigger};
use loom_core::{
    Channels, DisplayFormat, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleDescriptor, ModuleRole, Panel,
    ParamOptions, ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext, SignalType, TriggerFlag, Widget,
};
use loom_dsp::phase::fraction;

/// The most steps a Counter counts.
const STEPS_MAX: f32 = 64.0;

/// `loom.logic.counter`: counts triggers from 0 to N - 1, then starts again.
pub static COUNTER: ModuleDescriptor = ModuleDescriptor {
    id: "loom.logic.counter",
    version: 1,
    name: "Counter",
    category: "Logic",
    family: loom_core::Family::TimeAndRhythm,
    description: "Moves one step on each trigger and starts again after the last. The phase gives the step to Step Select, a sequencer, or any module that reads a phase.",
    inputs: &[
        PortSpec {
            name: "trigger",
            label: "Trigger",
            signal: SignalType::Gate,
            description: "Each rising edge moves one step.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "reset",
            label: "Reset",
            signal: SignalType::Gate,
            description: "A rising edge goes back to the first step.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[
        PortSpec {
            name: "phase",
            label: "Phase",
            signal: SignalType::Phase,
            description: "The step as a phase: 0 on the first, then up by 1 / Steps for each.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "wrap",
            label: "Wrap",
            signal: SignalType::Gate,
            description: "Fires when a trigger moves from the last step to the first. A reset does not fire it.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
    ],
    params: &[
        ParamSpec {
            name: "steps",
            label: "Steps",
            description: "How many steps it counts before it starts again.",
            min: 1.0,
            max: STEPS_MAX,
            default: 4.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer(),
        ParamSpec {
            name: "first",
            label: "First trigger",
            description: "Moves: the first trigger moves to the second step. Stays: it plays the first step.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Moves", "Stays"]),
    ],
    role: ModuleRole::Dsp(|_| Box::new(Counter::new())),
    panel: Panel::new(
        9,
        4,
        &[
            Widget::number(0, 0, "steps"),
            Widget::readout(6, 0, 3, "step"),
            Widget::select(0, 2, "first"),
            Widget::light(6, 2, "wrapped"),
        ],
    ),
    displays: &[
        DisplaySpec {
            name: "step",
            label: "Step",
            description: "The step it is on, counted from 1.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: 1.0,
                max: STEPS_MAX,
                unit: "",
                format: DisplayFormat::Number { decimals: 0 },
            },
            text: None,
        },
        DisplaySpec {
            name: "wrapped",
            label: "Wrap",
            description: "Flashes each time it starts again.",
            kind: DisplayKind::Trigger,
            range: DisplayRange::UNIT,
            text: None,
        },
    ],
    data: &[],
    roles: &[],
};

/// State for `loom.logic.counter`.
#[derive(Clone)]
struct Counter {
    steps: u64,
    /// Whether the first trigger after the start or a reset plays the first
    /// step, rather than moving to the second.
    stays: bool,
    /// Whether no trigger has come since the start or the last reset.
    fresh: bool,
    /// The step, from 0. It can be past the end after `steps` is turned down: the
    /// output is then the last step, and the next trigger wraps.
    count: u64,
    trigger_in: EdgeDetector,
    reset_in: EdgeDetector,
    /// The step the last frame played, for the readout.
    step: u64,
    /// Whether it wrapped since the light last read it.
    wrapped: TriggerFlag,
}

impl Counter {
    const STEPS: usize = COUNTER.param_index("steps").unwrap();
    const FIRST: usize = COUNTER.param_index("first").unwrap();

    fn new() -> Self {
        Self {
            steps: 4,
            stays: false,
            fresh: true,
            count: 0,
            trigger_in: EdgeDetector::new(),
            reset_in: EdgeDetector::new(),
            step: 0,
            wrapped: TriggerFlag::default(),
        }
    }

    /// A whole-number parameter's value as a number of steps.
    fn count(value: f32) -> u64 {
        // `max` first, so NaN gives 1. `clamp` would keep it, and there is
        // always at least one step.
        (value.round().max(1.0) as u64).min(STEPS_MAX as u64)
    }
}

impl Module for Counter {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        loom_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (n_mod, first_mod) = (io.param(Self::STEPS), io.param(Self::FIRST));
        let ([trigger_in, reset], [phase, wrap]) = io.split::<2, 2>();
        for i in 0..phase.len() {
            let n = n_mod.map_or(i, self.steps, Self::count);
            let stays = first_mod.map_or(i, self.stays, |v| v >= 0.5);
            // Reset first, so a trigger on the same frame counts as the first
            // trigger after it.
            if self.reset_in.rising(reset[i]) {
                self.count = 0;
                self.fresh = true;
            }
            let mut wrapped = false;
            if self.trigger_in.rising(trigger_in[i]) && !(std::mem::take(&mut self.fresh) && stays) {
                wrapped = self.count + 1 >= n;
                self.count = if wrapped { 0 } else { self.count + 1 };
            }
            self.step = self.count.min(n - 1);
            self.wrapped.record(wrapped);
            phase[i] = fraction(self.step, n);
            wrap[i] = trigger(wrapped);
        }
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = (self.step + 1) as f32;
        values[1] = self.wrapped.take();
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::STEPS => self.steps = Self::count(value),
            Self::FIRST => self.stays = value >= 0.5,
            _ => {}
        }
    }

    fn reset(&mut self) {
        self.count = 0;
        self.fresh = true;
        self.step = 0;
        self.trigger_in.reset();
        self.reset_in.reset();
        self.wrapped.clear();
    }
}

#[cfg(test)]
mod tests;
