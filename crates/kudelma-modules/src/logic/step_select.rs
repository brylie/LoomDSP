//! Step Select (MT-LOGIC-05): one gate high at a time, chosen by a phase
//! (docs/design/arrangement.md, Step Select details).

use kudelma_core::signal::{GateReader, trigger};
use kudelma_core::{
    Channels, DisplayFormat, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleDescriptor, ModuleRole, Panel,
    ParamOptions, ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext, SignalType, Widget, param_index,
};
use kudelma_dsp::phase::wrap;

/// The most steps, and so the number of gate outputs.
const STEPS_MAX: usize = 8;

/// One gate output of Step Select.
const fn gate_output(name: &'static str, label: &'static str, description: &'static str) -> PortSpec {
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

/// `core.gate.step-select`: up to 8 gates, one high at a time.
pub static STEP_SELECT: ModuleDescriptor = ModuleDescriptor {
    id: "core.gate.step-select",
    version: 1,
    name: "Step Select",
    category: "Gate",
    family: kudelma_core::Family::TimeAndRhythm,
    description: "Divides a phase into equal steps, with one gate for each. Exactly one gate is high at a time, or none while it is not enabled.",
    inputs: &[
        PortSpec {
            name: "phase",
            label: "Phase",
            signal: SignalType::Phase,
            description: "Chooses the step. With no cable, it follows the bar.",
            default: PortDefault::BarPhase,
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "enable",
            label: "Enable",
            signal: SignalType::Gate,
            description: "While low, every gate is low. With no cable, it is high.",
            default: PortDefault::Value(1.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[
        gate_output("gate1", "Gate 1", "High while the phase is on step 1."),
        gate_output("gate2", "Gate 2", "High while the phase is on step 2."),
        gate_output(
            "gate3",
            "Gate 3",
            "High while the phase is on step 3. In use while Steps is 3 or more; low otherwise.",
        ),
        gate_output(
            "gate4",
            "Gate 4",
            "High while the phase is on step 4. In use while Steps is 4 or more; low otherwise.",
        ),
        gate_output(
            "gate5",
            "Gate 5",
            "High while the phase is on step 5. In use while Steps is 5 or more; low otherwise.",
        ),
        gate_output(
            "gate6",
            "Gate 6",
            "High while the phase is on step 6. In use while Steps is 6 or more; low otherwise.",
        ),
        gate_output(
            "gate7",
            "Gate 7",
            "High while the phase is on step 7. In use while Steps is 7 or more; low otherwise.",
        ),
        gate_output(
            "gate8",
            "Gate 8",
            "High while the phase is on step 8. In use while Steps is 8 or more; low otherwise.",
        ),
    ],
    params: &[ParamSpec {
        name: "steps",
        label: "Steps",
        description: "How many steps the cycle has.",
        min: 2.0,
        max: STEPS_MAX as f32,
        default: 4.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()],
    role: ModuleRole::Dsp(|_| Box::new(StepSelect::new())),
    panel: Panel::new(
        3,
        3,
        &[
            Widget::face(0, 0, 0, 0, &STEP_SELECT_FACE),
            Widget::number(0, 0, "steps").wide(3),
        ],
    )
    .beside_ports(),
    displays: &[DisplaySpec {
        name: "step",
        label: "Step",
        description: "The step that is high, counted from 1; 0 while not enabled.",
        kind: DisplayKind::Level,
        range: DisplayRange {
            min: 0.0,
            max: STEPS_MAX as f32,
            unit: "",
            format: DisplayFormat::Number { decimals: 0 },
        },
        text: None,
    }],
    data: &[],
    roles: &[],
};

/// Step Select's face: a lamp beside each gate, lit for the one that is
/// high (module-faces.md, The lamp column). Its place comes from the gates,
/// not from the panel grid, so it declares no size there.
const STEP_SELECT_FACE: kudelma_core::FaceSpec = kudelma_core::FaceSpec {
    kind: kudelma_core::FaceKind::Lamps,
    handles: &[],
    reads: &["step"],
    mode: None,
    draws: kudelma_core::FaceDraw::Lamps(kudelma_core::LampsDraw {
        outputs: true,
        first: 0,
        cells: kudelma_core::LampCells::Count("steps"),
        lit: kudelma_core::LampLit::Port("step"),
        fade: None,
        noun: "steps",
        words: kudelma_core::LampWords::Port("high"),
        off: Some("Off: Enable is low."),
        names: false,
    }),
};

/// State for `core.gate.step-select`.
#[derive(Clone)]
struct StepSelect {
    steps: usize,
    /// The step the last good phase chose, for a frame whose phase is bad.
    step: usize,
    /// The step that is high now, if one is.
    high: Option<usize>,
    /// Reads the enable input with the gate thresholds (ADR-0068).
    enable: GateReader,
}

impl StepSelect {
    const STEPS: usize = param_index!(STEP_SELECT, "steps");

    fn new() -> Self {
        Self {
            steps: 4,
            step: 0,
            high: None,
            enable: GateReader::new(),
        }
    }

    /// A whole-number parameter's value as a number of steps.
    fn count(value: f32) -> usize {
        // `max` first, so NaN gives 2. `clamp` would keep it, and there are
        // always at least two steps.
        (value.round().max(2.0) as usize).min(STEPS_MAX)
    }
}

impl Module for StepSelect {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let steps_mod = io.param(Self::STEPS);
        let ([phase, enable], mut gates) = io.split::<2, STEPS_MAX>();
        for i in 0..phase.len() {
            let steps = steps_mod.map_or(i, self.steps, Self::count);
            if phase[i].is_finite() {
                // In f64, so a phase just below a step does not round up to it.
                self.step = (f64::from(wrap(phase[i])) * steps as f64) as usize;
            }
            // A held step can be past the end when the steps have dropped.
            let step = self.step.min(steps - 1);
            self.high = self.enable.read(enable[i]).then_some(step);
            for (n, gate) in gates.iter_mut().enumerate() {
                gate[i] = trigger(self.high == Some(n));
            }
        }
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.high.map_or(0.0, |step| (step + 1) as f32);
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if index == Self::STEPS {
            self.steps = Self::count(value);
        }
    }

    fn reset(&mut self) {
        self.step = 0;
        self.high = None;
        self.enable.reset();
    }
}

#[cfg(test)]
mod tests;
