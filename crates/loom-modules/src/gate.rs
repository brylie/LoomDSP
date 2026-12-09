//! Rhythm patterns as gates and triggers (FR-LIB-08). Spec:
//! `docs/design/p2-modules.md`. Background: `docs/learn/euclidean-rhythms.md`.

use loom_core::signal::{EdgeDetector, trigger};
use loom_core::{
    Channels, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleDescriptor, ModuleRole, Panel, ParamOptions,
    ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext, SignalType, Widget,
};
use loom_dsp::euclid::Pattern;

/// A gate input of Euclidean rhythm.
pub(crate) const fn gate_input(name: &'static str, label: &'static str, description: &'static str) -> PortSpec {
    PortSpec {
        name,
        label,
        signal: SignalType::Gate,
        description,
        default: PortDefault::Value(0.0),
        range: loom_core::PortRange::Signal,
        channels: Channels::Downmix,
    }
}

/// A gate output of a gate module.
pub(crate) const fn gate_output(name: &'static str, label: &'static str, description: &'static str) -> PortSpec {
    PortSpec {
        name,
        label,
        signal: SignalType::Gate,
        description,
        default: PortDefault::Value(0.0),
        range: loom_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }
}

mod repeater;
mod shaper;
pub(crate) mod step_follower;

use step_follower::{StepFollower, StepFrame, StepSource};

pub use repeater::REPEATER;
pub use shaper::SHAPER;

/// `loom.gate.euclidean` (MT-GATE-02): spreads a number of hits as evenly as
/// possible over a number of steps, with rotation.
pub static EUCLID: ModuleDescriptor = ModuleDescriptor {
    id: "loom.gate.euclidean",
    version: 1,
    name: "Euclidean Rhythm",
    category: "Gate",
    family: loom_core::Family::TimeAndRhythm,
    description: "Spreads a number of hits as evenly as possible over a number of steps, driven by a phase or a clock. A cable in the phase input drives it in either mode.",
    inputs: &[
        PortSpec {
            name: "phase",
            label: "Phase",
            signal: SignalType::Phase,
            description: "One cycle plays the whole pattern. A cable here drives it in either mode. With no cable, Phase mode follows the bar and waits while the transport is stopped.",
            default: PortDefault::BarPhase,
            range: loom_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
        gate_input(
            "clock",
            "Clock",
            "Each rising edge moves one step, in Clock mode while the phase input has no cable.",
        ),
        gate_input(
            "reset",
            "Reset",
            "A rising edge makes the next clock play the first step, in Clock mode while the phase input has no cable.",
        ),
    ],
    outputs: &[
        gate_output("trigger", "Trigger", "Fires once on entering each hit."),
        gate_output("gate", "Gate", "High for the whole of each hit step."),
        gate_output("accent", "Accent", "Fires once on the pattern's first hit."),
    ],
    params: &[
        ParamSpec {
            name: "source",
            label: "Source",
            description: "Phase: the step comes from the phase. Clock: each clock moves one step, while the phase input has no cable.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Phase", "Clock"])
        .unplugged("phase", &["", "steps on each clock"], &["clock", "reset"]),
        ParamSpec {
            name: "steps",
            label: "Steps",
            description: "How many steps the pattern has.",
            min: 1.0,
            max: 32.0,
            default: 16.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer(),
        ParamSpec {
            name: "hits",
            label: "Hits",
            description: "How many of the steps are hits. Above the steps, every step is one.",
            min: 0.0,
            max: 32.0,
            default: 4.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer(),
        ParamSpec {
            name: "rotation",
            label: "Rotation",
            description: "How many steps later the pattern plays.",
            min: 0.0,
            max: 31.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer(),
    ],
    role: ModuleRole::Dsp(|_| Box::new(Euclid::new())),
    panel: Panel::new(
        12,
        4 + crate::phase::RING_STEP_ROWS,
        &[
            Widget::face(0, 0, 12, crate::phase::RING_STEP_ROWS, &EUCLID_FACE),
            Widget::select(0, crate::phase::RING_STEP_ROWS, "source"),
            Widget::number(6, crate::phase::RING_STEP_ROWS, "steps").wide(6),
            Widget::number(0, crate::phase::RING_STEP_ROWS + 2, "hits").wide(6),
            Widget::number(6, crate::phase::RING_STEP_ROWS + 2, "rotation").wide(6),
        ],
    ),
    displays: &[DisplaySpec {
        name: "step",
        label: "Step",
        description: "The step it is on, counted from 1; 0 before the first.",
        kind: DisplayKind::Level,
        range: DisplayRange {
            min: 0.0,
            max: 32.0,
            unit: "",
            format: loom_core::DisplayFormat::Number { decimals: 0 },
        },
        text: None,
    }],
    data: &[],
    roles: &[],
};

/// Euclidean Rhythm's face: one ring of steps, hits filled, rests hollow,
/// and the step it is on, by its mode (G21; module-faces.md, Which phase
/// ring is which).
static EUCLID_FACE: loom_core::FaceSpec = loom_core::FaceSpec {
    reads: &["step"],
    mode: Some("source"),
    ..crate::phase::ring_face(
        &[],
        loom_core::RingForm::Euclid {
            input: "phase",
            source: "source",
            step: "step",
            pattern: euclid_pattern,
        },
    )
};

/// The pattern the face draws, from the module's own Euclidean function:
/// its steps, and a bit for each hit.
fn euclid_pattern(params: &[f32]) -> (u32, u32) {
    let at = |index: usize| params.get(index).copied().map_or(0, count);
    let steps = at(Euclid::STEPS).clamp(1, 32);
    let pattern = Pattern::new(steps, at(Euclid::HITS), at(Euclid::ROTATION));
    let hits = (0..steps)
        .filter(|&step| pattern.is_hit(step))
        .fold(0, |bits, step| bits | 1 << step);
    (steps, hits)
}

/// A whole-number parameter's value as a count.
fn count(value: f32) -> u32 {
    value.round().max(0.0) as u32
}

/// State for `loom.gate.euclidean`.
#[derive(Clone)]
struct Euclid {
    source: bool,
    steps: u32,
    hits: u32,
    rotation: u32,
    /// The steps, from the phase or the clock (shared with Quantise to Clock).
    follower: StepFollower,
    /// The gate's level, held for the whole step.
    gate: bool,
    clock: EdgeDetector,
    reset: EdgeDetector,
}

impl Euclid {
    const SOURCE: usize = EUCLID.param_index("source").unwrap();
    const STEPS: usize = EUCLID.param_index("steps").unwrap();
    const HITS: usize = EUCLID.param_index("hits").unwrap();
    const ROTATION: usize = EUCLID.param_index("rotation").unwrap();
    const PHASE_IN: usize = EUCLID.input_index("phase").unwrap();

    /// A module with every parameter at its default, before its first step.
    fn new() -> Self {
        Self {
            source: false,
            steps: 16,
            hits: 4,
            rotation: 0,
            follower: StepFollower::new(),
            gate: false,
            clock: EdgeDetector::new(),
            reset: EdgeDetector::new(),
        }
    }
}

impl Module for Euclid {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        loom_core::copy_state(self, other)
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let transport = ctx.transport();
        let source = io.param(Self::SOURCE);
        let steps = io.param(Self::STEPS);
        let hits = io.param(Self::HITS);
        let rotation = io.param(Self::ROTATION);
        // A cable in `phase` drives the module in either mode (ADR-0066). A
        // voice past a narrower cable counts as unplugged. Plugging and
        // pulling follow the rules for changing the source.
        let cabled = !io.uses_default(Self::PHASE_IN);
        let ([phase, clock, reset], [trigger_out, gate_out, accent_out]) = io.split::<3, 3>();
        for i in 0..phase.len() {
            let clocked = !cabled && source.map_or(i, self.source, |v| v >= 0.5);
            let steps = steps.map_or(i, self.steps, count).clamp(1, 32);
            // The detectors see every frame, so a change of source is no event.
            let clock_rose = self.clock.rising(clock[i]);
            let reset_rose = self.reset.rising(reset[i]);
            let step_source = if clocked {
                StepSource::Clock {
                    clock: clock_rose,
                    reset: reset_rose,
                }
            } else {
                StepSource::Phase { follows_bar: !cabled }
            };
            let StepFrame::Running { enter, silent, cleared } =
                self.follower.frame(phase[i], steps, step_source, transport, i)
            else {
                self.gate = false;
                trigger_out[i] = 0.0;
                gate_out[i] = 0.0;
                accent_out[i] = 0.0;
                continue;
            };
            if cleared {
                self.gate = false;
            }

            let (mut fired, mut accent) = (false, false);
            if let Some(step) = enter {
                let pattern = Pattern::new(
                    steps,
                    hits.map_or(i, self.hits, count),
                    rotation.map_or(i, self.rotation, count),
                );
                // The pattern is read only here, and the gate holds the result,
                // so a knob changes the next step and not this one.
                self.gate = pattern.is_hit(step) && !silent;
                fired = self.gate;
                accent = pattern.is_first_hit(step) && !silent;
            }
            trigger_out[i] = trigger(fired);
            gate_out[i] = trigger(self.gate);
            accent_out[i] = trigger(accent);
        }
    }

    /// The step it is on, counted from 1, or 0 before the first: the face
    /// shows it in Clock mode, where no port carries it (module-faces.md,
    /// Which phase ring is which).
    fn displays(&self, values: &mut [f32]) {
        values[0] = self.follower.step().map_or(0.0, |step| (step + 1) as f32);
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::SOURCE => self.source = value >= 0.5,
            Self::STEPS => self.steps = count(value),
            Self::HITS => self.hits = count(value),
            Self::ROTATION => self.rotation = count(value),
            _ => {}
        }
    }

    /// Back to before the first step.
    fn reset(&mut self) {
        self.follower.reset();
        self.gate = false;
        self.clock.reset();
        self.reset.reset();
    }
}

#[cfg(test)]
mod tests;
