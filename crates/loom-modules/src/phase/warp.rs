//! Phase Warp and Phase Mirror (MT-PHASE-05): bend a phase inside its cycle
//! (docs/design/p2-modules.md, Phase warp and Phase mirror).

use super::{LINE_COLUMNS, RING_TWO_ROWS, ring_face};
use loom_core::{
    Channels, DisplayFormat, DisplayKind, DisplayRange, DisplaySpec, FaceSpec, Module, ModuleConfig, ModuleDescriptor,
    ModuleRole, Panel, ParamOptions, ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext, RingForm, SignalType,
    Widget,
};
use loom_dsp::phase::warp;
use loom_rt::Smoothed;

/// A phase input that follows the bar with no cable.
const fn phase_input(description: &'static str) -> PortSpec {
    PortSpec {
        name: "phase",
        label: "Phase",
        signal: SignalType::Phase,
        description,
        default: PortDefault::BarPhase,
        range: loom_core::PortRange::Signal,
        channels: Channels::Downmix,
    }
}

/// A phase output.
const fn phase_output(description: &'static str) -> PortSpec {
    PortSpec {
        name: "phase",
        label: "Phase",
        signal: SignalType::Phase,
        description,
        default: PortDefault::Value(0.0),
        range: loom_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }
}

/// A readout of where the curve is, as text beside the picture of it.
const fn point(name: &'static str, label: &'static str, description: &'static str) -> DisplaySpec {
    DisplaySpec {
        name,
        label,
        description,
        kind: DisplayKind::Level,
        range: DisplayRange {
            min: 0.0,
            max: 1.0,
            unit: "",
            format: DisplayFormat::Number { decimals: 2 },
        },
        text: None,
    }
}

/// `loom.phase.warp` (MT-PHASE-05, bend, S-curve, and skew): moves time inside
/// the cycle, and keeps its length.
pub static WARP: ModuleDescriptor = ModuleDescriptor {
    id: "loom.phase.warp",
    version: 1,
    name: "Phase Warp",
    category: "Phase",
    family: loom_core::Family::TimeAndRhythm,
    description: "Speeds a phase up and slows it down inside its cycle. The cycles still line up.",
    inputs: &[phase_input("The phase to bend. With no cable, it follows the bar.")],
    outputs: &[phase_output("The bent phase, from 0 to 1.")],
    params: &[
        ParamSpec {
            name: "shape",
            label: "Shape",
            description: "Bend: one end is faster. S-curve: the middle or the ends are. Skew: the halves differ in length.",
            min: 0.0,
            max: 2.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Bend", "S-curve", "Skew"]),
        ParamSpec {
            name: "amount",
            label: "Amount",
            description: "Above 0, Bend and S-curve start slow, and Skew makes the first half longer. 0 changes nothing.",
            min: -1.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .smooth(0.005),
    ],
    role: ModuleRole::Dsp(|config| Box::new(PhaseWarp::new(config))),
    panel: Panel::new(
        12,
        11,
        &[
            Widget::shape(0, 0, 12, "phase", "Curve", |params, x, _| warp_preview(params, x)),
            Widget::select(3, 6, "shape"),
            Widget::knob(0, 8, "amount"),
            Widget::readout(4, 8, 3, "quarter"),
            Widget::readout(8, 8, 3, "three_quarters"),
        ],
    ),
    displays: &[
        point(
            "quarter",
            "At 0.25",
            "The output where the input is a quarter through its cycle.",
        ),
        point(
            "three_quarters",
            "At 0.75",
            "The output where the input is three quarters through its cycle.",
        ),
    ],
    data: &[],
    roles: &[],
};

/// The curve of the knobs, for the read-only tile preview.
fn warp_preview(params: &[f32], x: f32) -> f32 {
    let shape = params.get(PhaseWarp::SHAPE).copied().unwrap_or_default();
    let amount = params.get(PhaseWarp::AMOUNT).copied().unwrap_or_default();
    // The right end of the picture is the end of the cycle, not its start.
    Shape::from_value(shape).apply(x.min(loom_dsp::phase::LAST), amount)
}

/// Which way the phase bends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    /// One end of the cycle is faster than the other.
    Bend,
    /// The middle and the ends differ in speed.
    SCurve,
    /// Two straight lines.
    Skew,
}

impl Shape {
    /// The choice at a value of the `shape` parameter.
    fn from_value(value: f32) -> Self {
        // NaN is under both, as 0 is.
        if value >= 1.5 {
            Self::Skew
        } else if value >= 0.5 {
            Self::SCurve
        } else {
            Self::Bend
        }
    }

    /// Where a place in the cycle goes.
    fn apply(self, phase: f32, amount: f32) -> f32 {
        match self {
            Self::Bend => warp::bend(phase, amount),
            Self::SCurve => warp::s_curve(phase, amount),
            Self::Skew => warp::skew(phase, amount),
        }
    }
}

/// State for `loom.phase.warp`: the glide of its amount, and the shape and the
/// amount of the last frame for the readouts.
#[derive(Clone)]
struct PhaseWarp {
    shape: Shape,
    amount: Smoothed,
    shown: (Shape, f32),
}

impl PhaseWarp {
    const SHAPE: usize = WARP.param_index("shape").unwrap();
    const AMOUNT: usize = WARP.param_index("amount").unwrap();

    /// At the default settings.
    fn new(config: &ModuleConfig) -> Self {
        Self {
            shape: Shape::Bend,
            amount: Smoothed::new(WARP.params[Self::AMOUNT].default, 0.005, config.sample_rate),
            shown: (Shape::Bend, WARP.params[Self::AMOUNT].default),
        }
    }
}

impl Module for PhaseWarp {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        loom_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (shape, amount) = (io.param(Self::SHAPE), io.param(Self::AMOUNT));
        let ([phase], [out]) = io.split::<1, 1>();
        for (i, out) in out.iter_mut().enumerate() {
            let shape = shape.map_or(i, self.shape, Shape::from_value);
            // Tick even when modulated, so removing the assignment continues
            // the glide from here.
            let amount = amount.at_or(i, self.amount.tick());
            *out = shape.apply(phase[i], amount);
            self.shown = (shape, amount);
        }
    }

    fn displays(&self, values: &mut [f32]) {
        let (shape, amount) = self.shown;
        values[0] = shape.apply(0.25, amount);
        values[1] = shape.apply(0.75, amount);
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::SHAPE => self.shape = Shape::from_value(value),
            Self::AMOUNT => self.amount.set_target(value),
            _ => {}
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        if index == Self::AMOUNT {
            self.amount.gliding()
        } else {
            None
        }
    }

    fn reset(&mut self) {
        self.amount.reset(self.amount.target());
        self.shown = (self.shape, self.amount.target());
    }
}

/// `loom.phase.mirror` (MT-PHASE-05, mirror): runs a phase up and back.
pub static MIRROR: ModuleDescriptor = ModuleDescriptor {
    id: "loom.phase.mirror",
    version: 1,
    name: "Phase Mirror",
    category: "Phase",
    family: loom_core::Family::TimeAndRhythm,
    description: "Runs a phase forward in the first half of its cycle and backward in the second, at twice the speed.",
    inputs: &[phase_input("The phase to mirror. With no cable, it follows the bar.")],
    outputs: &[phase_output("The phase, up from 0 to almost 1 and back down.")],
    params: &[],
    role: ModuleRole::Dsp(|_| Box::new(PhaseMirror)),
    panel: Panel::new(
        LINE_COLUMNS,
        RING_TWO_ROWS,
        &[Widget::face(0, 0, LINE_COLUMNS, RING_TWO_ROWS, &MIRROR_FACE)],
    ),
    displays: &[],
    data: &[],
    roles: &[],
};

/// Phase Mirror's face: the phase input outside, the output inside.
static MIRROR_FACE: FaceSpec = ring_face(
    &[],
    RingForm::Two {
        input: "phase",
        output: "phase",
    },
);

/// `loom.phase.mirror` has no state.
struct PhaseMirror;

impl Module for PhaseMirror {
    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let ([phase], [out]) = io.split::<1, 1>();
        for (out, &phase) in out.iter_mut().zip(phase) {
            *out = warp::mirror(phase);
        }
    }
}

#[cfg(test)]
mod tests;
