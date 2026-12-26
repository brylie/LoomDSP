//! Rhythm patterns as gates and triggers (FR-LIB-08). Spec:
//! `docs/design/p2-modules.md`. Background: `docs/learn/euclidean-rhythms.md`.

use kudelma_core::signal::{EdgeDetector, trigger};
use kudelma_core::{
    Channels, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleDescriptor, ModuleRole, Panel, ParamOptions,
    ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext, SignalType, Widget, input_index, param_index,
};
use kudelma_dsp::euclid::Pattern;

/// A gate input of Euclidean rhythm.
pub(crate) const fn gate_input(name: &'static str, label: &'static str, description: &'static str) -> PortSpec {
    PortSpec {
        name,
        label,
        signal: SignalType::Gate,
        description,
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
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
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }
}

pub(crate) mod automaton;
mod hit_length;
mod interval;
pub(crate) mod markov;
mod repeater;
mod shaper;
pub(crate) mod step_follower;

use hit_length::HitLength;
use step_follower::{StepFollower, StepFrame, StepSource};

pub use automaton::AUTOMATON;
pub use markov::MARKOV;
pub use repeater::REPEATER;
pub use shaper::SHAPER;

/// `core.gate.euclidean` (MT-GATE-02): spreads a number of hits as evenly as
/// possible over a number of steps, with rotation.
pub static EUCLID: ModuleDescriptor = ModuleDescriptor {
    id: "core.gate.euclidean",
    version: 1,
    name: "Euclidean Rhythm",
    category: "Gate",
    family: kudelma_core::Family::TimeAndRhythm,
    description: "Spreads a number of hits as evenly as possible over a number of steps, driven by a phase or a clock. A cable in the phase input drives it in either mode.",
    inputs: &[
        PortSpec {
            name: "phase",
            label: "Phase",
            signal: SignalType::Phase,
            description: "One cycle plays the whole pattern. A cable here drives it in either mode. With no cable, Phase mode follows the bar and waits while the transport is stopped.",
            default: PortDefault::BarPhase,
            range: kudelma_core::PortRange::Signal,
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
            "A rising edge makes the next clock play the first step, in Clock mode while the phase input has no cable. With no cable in Reset, the transport's return to bar 1 resets it.",
        )
        .with_default(PortDefault::TransportReset),
    ],
    outputs: &[
        gate_output("trigger", "Trigger", "Fires once on entering each hit."),
        gate_output(
            "gate",
            "Gate",
            "Rises on each hit and falls after the length, or when the step ends.",
        ),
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
        ParamSpec {
            name: "length",
            label: "Length",
            description: "How much of each hit step the gate is high, read as the hit starts. At 100% hits next to each other join into one gate; lower it, or use Trigger, to start each hit again.",
            min: 0.01,
            max: 1.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent(),
    ],
    role: ModuleRole::Dsp(|_| Box::new(Euclid::new())),
    panel: Panel::new(13, 19, &[
            Widget::face(0, 0, 13, 10, &EUCLID_FACE),
            Widget::two_way(0, 10, "source"),
            Widget::number(7, 10, "steps").wide(6),
            Widget::number(0, 13, "hits").wide(6),
            Widget::number(7, 13, "rotation").wide(6),
            Widget::knob(5, 16, "length"),
        ]),
    displays: &[DisplaySpec {
        name: "step",
        label: "Step",
        description: "The step it is on, counted from 1; 0 before the first.",
        kind: DisplayKind::Level,
        range: DisplayRange {
            min: 0.0,
            max: 32.0,
            unit: "",
            format: kudelma_core::DisplayFormat::Number { decimals: 0 },
        },
        text: None,
    }],
    data: &[],
    roles: &[],
};

/// Euclidean Rhythm's face: one ring of steps, hits filled, rests hollow,
/// and the step it is on, by its mode (G21; module-faces.md, Which phase
/// ring is which).
static EUCLID_FACE: kudelma_core::FaceSpec = kudelma_core::FaceSpec {
    reads: &["step"],
    mode: Some("source"),
    ..crate::phase::ring_face(
        &[kudelma_core::Handle::along("rotation")],
        kudelma_core::RingForm::Euclid {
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

/// State for `core.gate.euclidean`.
#[derive(Clone)]
struct Euclid {
    source: bool,
    steps: u32,
    hits: u32,
    rotation: u32,
    /// The gate's share of a step, 0.01 to 1.
    length: f32,
    /// How long the hit playing now holds its gate, and the clock
    /// measurement (shared with Growing Pattern).
    hit: HitLength,
    /// The steps, from the phase or the clock (shared with Clock Quantise).
    follower: StepFollower,
    /// The gate's level, held for the whole step.
    gate: bool,
    clock: EdgeDetector,
    reset: EdgeDetector,
}

impl Euclid {
    const SOURCE: usize = param_index!(EUCLID, "source");
    const STEPS: usize = param_index!(EUCLID, "steps");
    const HITS: usize = param_index!(EUCLID, "hits");
    const ROTATION: usize = param_index!(EUCLID, "rotation");
    const LENGTH: usize = param_index!(EUCLID, "length");
    const PHASE_IN: usize = input_index!(EUCLID, "phase");

    /// A module with every parameter at its default, before its first step.
    fn new() -> Self {
        Self {
            source: false,
            steps: 16,
            hits: 4,
            rotation: 0,
            length: 1.0,
            hit: HitLength::new(),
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
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let transport = ctx.transport();
        let source = io.param(Self::SOURCE);
        let steps = io.param(Self::STEPS);
        let hits = io.param(Self::HITS);
        let rotation = io.param(Self::ROTATION);
        let length = io.param(Self::LENGTH);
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
            self.hit.clock(clock_rose);
            let step_source = if clocked {
                StepSource::Clock {
                    clock: clock_rose,
                    reset: reset_rose,
                }
            } else {
                StepSource::Phase { follows_bar: !cabled }
            };
            let StepFrame::Running {
                enter, silent, cleared, ..
            } = self.follower.frame(phase[i], steps, step_source, transport, i)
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
                if self.gate {
                    let length = length.map_or(i, self.length, |v| v).clamp(0.01, 1.0);
                    self.hit.start(clocked, phase[i], steps, length);
                }
            } else if self.gate && self.hit.falls(phase[i]) {
                self.gate = false;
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
            Self::LENGTH => self.length = value,
            _ => {}
        }
    }

    /// Back to before the first step.
    fn reset(&mut self) {
        self.follower.reset();
        self.gate = false;
        self.hit.reset();
        self.clock.reset();
        self.reset.reset();
    }
}

/// The modules of this set, in the order the registry lists them
/// ([`crate::MODULE_SETS`]). A new module of the set goes here, and
/// nowhere else in the crate's lists. One per line, so two new modules
/// merge (CONTRIBUTING.md, Lists Git can merge).
#[rustfmt::skip]
pub(crate) static MODULES: &[&kudelma_core::ModuleDescriptor] = &[
    &EUCLID,
    &SHAPER,
    &REPEATER,
    &AUTOMATON,
    &MARKOV,
];

#[cfg(test)]
mod tests;
