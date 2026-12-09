//! Quantise to Clock (MT-CLOCK-04): holds an event until the next grid
//! point, so a launch lands on the beat or the bar (`docs/design/clock.md`,
//! Quantise to Clock details).

use crate::gate::step_follower::{StepFollower, StepFrame, StepSource};
use crate::gate::{gate_input, gate_output};
use loom_core::signal::{EdgeDetector, trigger};
use loom_core::{
    Channels, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleDescriptor, ModuleRole, Panel, ParamOptions,
    ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext, SignalType, TriggerFlag, Widget,
};

/// The most grid points in one cycle of the phase.
const STEPS_MAX: f32 = 64.0;

/// `loom.clock.quantise`: holds an event until the next grid point.
pub static QUANTISE: ModuleDescriptor = ModuleDescriptor {
    id: "loom.clock.quantise",
    version: 1,
    name: "Quantise to Clock",
    category: "Clock",
    family: loom_core::Family::TimeAndRhythm,
    description: "Holds a trigger or a gate until the next grid point, so a launch lands on time. In Phase mode with no phase cable, the grid is the bar line, or each part of the bar set by Steps.",
    inputs: &[
        gate_input(
            "trigger",
            "Trigger",
            "The event to hold. A rising edge waits for the next grid point, and a gate ends on one too.",
        ),
        PortSpec {
            name: "phase",
            label: "Phase",
            signal: SignalType::Phase,
            description: "The grid: a grid point each time the phase enters one of its steps. A cable here sets the grid in either mode. With no cable, Phase mode follows the bar and waits while the transport is stopped.",
            default: PortDefault::BarPhase,
            range: loom_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
        gate_input(
            "clock",
            "Clock",
            "Each rising edge is a grid point, in Clock mode while the phase input has no cable.",
        ),
        gate_input(
            "reset",
            "Reset",
            "A rising edge drops a held event and ends the output gate, with no trigger.",
        ),
    ],
    outputs: &[
        gate_output("trigger", "Trigger", "Fires on the grid point that lets an event through."),
        gate_output(
            "gate",
            "Gate",
            "The input gate with both its edges moved to grid points. A short trigger gives one grid step.",
        ),
    ],
    params: &[
        ParamSpec {
            name: "source",
            label: "Source",
            description: "Phase: the grid comes from the phase. Clock: each clock is a grid point. A cable in Phase always wins: it sets the grid in both modes.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Phase", "Clock"])
        .unplugged("phase", &["", "a grid point on each clock"], &["clock"]),
        ParamSpec {
            name: "steps",
            label: "Steps",
            description: "How many grid points each cycle of the phase has: 1 is each bar line with no cable, 4 each beat of a bar of 4/4.",
            min: 1.0,
            max: STEPS_MAX,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer(),
    ],
    role: ModuleRole::Dsp(|_| Box::new(Quantise::new())),
    panel: Panel::new(
        12,
        5,
        &[
            Widget::select(0, 0, "source"),
            Widget::number(6, 0, "steps").wide(6),
            Widget::light(3, 2, "waiting"),
            Widget::light(6, 2, "fired"),
        ],
    ),
    displays: &[
        DisplaySpec {
            name: "waiting",
            label: "Waiting",
            description: "Lit while an event waits for the next grid point.",
            kind: DisplayKind::Level,
            range: DisplayRange::UNIT,
            text: None,
        },
        DisplaySpec {
            name: "fired",
            label: "Fired",
            description: "Flashes when an event goes through.",
            kind: DisplayKind::Trigger,
            range: DisplayRange::UNIT,
            text: None,
        },
    ],
    data: &[],
    roles: &[],
};

/// A whole-number parameter's value as a number of steps.
fn steps(value: f32) -> u32 {
    value.round().clamp(1.0, STEPS_MAX) as u32
}

/// State for `loom.clock.quantise`.
#[derive(Clone)]
struct Quantise {
    source: bool,
    steps: u32,
    /// The grid, shared with Euclidean Rhythm.
    follower: StepFollower,
    /// The input rose since the last grid point.
    waiting: bool,
    /// The output gate, held between grid points.
    gate: bool,
    input: EdgeDetector,
    clock: EdgeDetector,
    reset: EdgeDetector,
    fired: TriggerFlag,
}

impl Quantise {
    const SOURCE: usize = QUANTISE.param_index("source").unwrap();
    const STEPS: usize = QUANTISE.param_index("steps").unwrap();
    const PHASE_IN: usize = QUANTISE.input_index("phase").unwrap();

    /// A module with every parameter at its default, holding nothing.
    fn new() -> Self {
        Self {
            source: false,
            steps: 1,
            follower: StepFollower::new(),
            waiting: false,
            gate: false,
            input: EdgeDetector::new(),
            clock: EdgeDetector::new(),
            reset: EdgeDetector::new(),
            fired: TriggerFlag::default(),
        }
    }
}

impl Module for Quantise {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        loom_core::copy_state(self, other)
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let transport = ctx.transport();
        let source = io.param(Self::SOURCE);
        let steps_mod = io.param(Self::STEPS);
        // A cable in `phase` sets the grid in either mode (ADR-0066).
        let cabled = !io.uses_default(Self::PHASE_IN);
        let ([input, phase, clock, reset], [trigger_out, gate_out]) = io.split::<4, 2>();
        for i in 0..phase.len() {
            let clocked = !cabled && source.map_or(i, self.source, |v| v >= 0.5);
            let steps = steps_mod.map_or(i, self.steps, steps);
            // Every detector sees every frame, so a change of source is no
            // event.
            let clock_rose = self.clock.rising(clock[i]);
            let reset_rose = self.reset.rising(reset[i]);
            let input_rose = self.input.rising(input[i]);
            let step_source = if clocked {
                StepSource::Clock {
                    clock: clock_rose,
                    reset: false,
                }
            } else {
                StepSource::Phase { follows_bar: !cabled }
            };
            // A stopped transport and a silent entry are no grid point.
            let grid = matches!(
                self.follower.frame(phase[i], steps, step_source, transport, i),
                StepFrame::Running {
                    enter: Some(_),
                    silent: false,
                    ..
                }
            );

            // On one frame: the reset, then the input's edge, then the grid.
            if reset_rose {
                self.waiting = false;
                self.gate = false;
            }
            if input_rose {
                self.waiting = true;
            }
            let mut fired = false;
            if grid {
                // The input sampled at the grid point; a rise since the last
                // one counts, so a short trigger is never lost. Each rise
                // that waited fires, even while the gate stays high, so two
                // launches in two grid steps give two triggers.
                let gate = self.input.is_high() || self.waiting;
                fired = self.waiting || (gate && !self.gate);
                self.gate = gate;
                self.waiting = false;
            }
            self.fired.record(fired);
            trigger_out[i] = trigger(fired);
            gate_out[i] = trigger(self.gate);
        }
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = if self.waiting { 1.0 } else { 0.0 };
        values[1] = self.fired.take();
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::SOURCE => self.source = value >= 0.5,
            Self::STEPS => self.steps = steps(value),
            _ => {}
        }
    }

    /// Holds nothing, and waits for the first grid point.
    fn reset(&mut self) {
        self.follower.reset();
        self.waiting = false;
        self.gate = false;
        self.input.reset();
        self.clock.reset();
        self.reset.reset();
    }
}

#[cfg(test)]
mod tests;
