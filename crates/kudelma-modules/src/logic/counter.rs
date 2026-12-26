//! Counter (MT-LOGIC-04): counts triggers round and round, and gives the count
//! as a phase (docs/design/arrangement.md, Counter details).

use kudelma_core::signal::{EdgeDetector, trigger};
use kudelma_core::{
    BlockFlag, Channels, DisplayFormat, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleDescriptor, ModuleRole,
    Panel, ParamOptions, ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext, SignalType, Widget, param_index,
};
use kudelma_dsp::phase::fraction;

/// The most steps a Counter counts.
const STEPS_MAX: f32 = 64.0;

/// `core.clock.counter`: counts triggers from 0 to N - 1, then starts again.
pub static COUNTER: ModuleDescriptor = ModuleDescriptor {
    id: "core.clock.counter",
    version: 1,
    name: "Counter",
    category: "Clock",
    family: kudelma_core::Family::TimeAndRhythm,
    description: "Moves one step on each trigger and starts again after the last, and after a reset the first trigger plays step 1. The phase gives the step to Step Select, a sequencer, or any module that reads a phase.",
    inputs: &[
        PortSpec {
            name: "trigger",
            label: "Trigger",
            signal: SignalType::Gate,
            description: "Each rising edge moves one step. The first after the start or a reset plays step 1.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "reset",
            label: "Reset",
            signal: SignalType::Gate,
            description: "A rising edge goes back to step 1, and the next trigger plays it. With no cable, the transport's return to bar 1 resets it.",
            default: PortDefault::TransportReset,
            range: kudelma_core::PortRange::Signal,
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
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "wrap",
            label: "Wrap",
            signal: SignalType::Gate,
            description: "Fires when a trigger moves from the last step to the first. A reset does not fire it.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
    ],
    params: &[ParamSpec {
        name: "steps",
        label: "Steps",
        description: "How many steps it counts before it starts again.",
        min: 1.0,
        max: STEPS_MAX,
        default: 4.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()],
    role: ModuleRole::Dsp(|_| Box::new(Counter::new())),
    // The face counts the steps, so the step has no readout; the number of
    // steps and the wrap light stand under it.
    panel: Panel::new(
        12,
        7,
        &[
            Widget::face(0, 0, 12, 4, &COUNTER_FACE),
            Widget::number(4, 4, "steps").wide(4),
            Widget::light(0, 0, "wrapped").beside("wrap"),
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

/// Counter's face: its steps as a bar in rows of 16, the step now filled
/// (module-faces.md, Counting steps). Its end is the handle for the count.
const COUNTER_FACE: kudelma_core::FaceSpec = kudelma_core::FaceSpec {
    kind: kudelma_core::FaceKind::Bar,
    handles: &[kudelma_core::Handle::along("steps")],
    reads: &["step"],
    mode: None,
    draws: kudelma_core::FaceDraw::Bar(kudelma_core::BarDraw::Steps {
        step: "step",
        steps: "steps",
        fires: None,
    }),
};

/// State for `core.clock.counter`.
#[derive(Clone)]
struct Counter {
    steps: u64,
    /// Whether no trigger has come since the start or the last reset. The
    /// first trigger then plays step 1 rather than moving on (clock.md and
    /// arrangement.md: after a reset, the first trigger plays the first step).
    fresh: bool,
    /// The step, from 0. It can be past the end after `steps` is turned down: the
    /// output is then the last step, and the next trigger wraps.
    count: u64,
    trigger_in: EdgeDetector,
    reset_in: EdgeDetector,
    /// The step the last frame played, for the readout.
    step: u64,
    /// Whether it wrapped since the light last read it.
    wrapped: BlockFlag,
}

impl Counter {
    const STEPS: usize = param_index!(COUNTER, "steps");

    fn new() -> Self {
        Self {
            steps: 4,
            fresh: true,
            count: 0,
            trigger_in: EdgeDetector::new(),
            reset_in: EdgeDetector::new(),
            step: 0,
            wrapped: BlockFlag::default(),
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
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let n_mod = io.param(Self::STEPS);
        let ([trigger_in, reset], [phase, wrap]) = io.split::<2, 2>();
        for i in 0..phase.len() {
            let n = n_mod.map_or(i, self.steps, Self::count);
            // Reset first, so a trigger on the same frame counts as the first
            // trigger after it.
            if self.reset_in.rising(reset[i]) {
                self.count = 0;
                self.fresh = true;
            }
            let mut wrapped = false;
            if self.trigger_in.rising(trigger_in[i]) && !std::mem::take(&mut self.fresh) {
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
        if index == Self::STEPS {
            self.steps = Self::count(value);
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
