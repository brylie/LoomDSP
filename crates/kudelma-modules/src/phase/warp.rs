//! Phase Warp and Phase Mirror (MT-PHASE-05): bend a phase inside its cycle
//! (docs/design/p2-modules.md, Phase warp and Phase mirror).

use super::cycle::{CycleStart, FIRED, fired_light, trigger_port};
use kudelma_core::{
    Channels, DisplayFormat, DisplayKind, DisplayRange, DisplaySpec, FaceDraw, FaceKind, FaceSpec, Handle, Module,
    ModuleConfig, ModuleDescriptor, ModuleRole, Panel, ParamOptions, ParamSpec, PortDefault, PortIo, PortSpec,
    ProcessContext, SignalType, WaveCycle, WaveformDraw, Widget, input_index, param_index,
};
use kudelma_dsp::phase::{warp, wrap};
use kudelma_rt::Smoothed;

/// A phase input that follows the bar with no cable.
const fn phase_input(description: &'static str) -> PortSpec {
    PortSpec {
        name: "phase",
        label: "Phase",
        signal: SignalType::Phase,
        description,
        default: PortDefault::BarPhase,
        range: kudelma_core::PortRange::Signal,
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
        range: kudelma_core::PortRange::Signal,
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

/// `core.phase.warp` (MT-PHASE-05, bend, S-curve, and skew): moves time inside
/// the cycle, and keeps its length.
pub static WARP: ModuleDescriptor = ModuleDescriptor {
    id: "core.phase.warp",
    version: 1,
    name: "Phase Warp",
    category: "Phase",
    family: kudelma_core::Family::TimeAndRhythm,
    description: "Speeds a phase up and slows it down inside its cycle. The cycles still line up.",
    inputs: &[phase_input("The phase to bend. With no cable, it follows the bar.")],
    outputs: &[phase_output("The bent phase, from 0 to 1."), trigger_port("Fires at the start of each cycle.")],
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
.signed()
        .smooth(0.005),
    ],
    role: ModuleRole::Dsp(|config| Box::new(PhaseWarp::new(config))),
    panel: Panel::new(15, 9, &[
            Widget::shape(0, 0, 15, "phase", "Curve", |params, x, _| warp_preview(params, x)),
            Widget::select(0, 6, "shape"),
            Widget::knob(6, 6, "amount"),
            Widget::readout(9, 6, 3, "quarter"),
            Widget::readout(12, 6, 3, "three_quarters"),
            fired_light(),
        ]),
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
        FIRED,
    ],
    data: &[],
    roles: &[],
};

/// The curve of the knobs, for the read-only tile preview.
fn warp_preview(params: &[f32], x: f32) -> f32 {
    let shape = params.get(PhaseWarp::SHAPE).copied().unwrap_or_default();
    let amount = params.get(PhaseWarp::AMOUNT).copied().unwrap_or_default();
    // The right end of the picture is the end of the cycle, not its start.
    Shape::from_value(shape).apply(x.min(kudelma_dsp::phase::LAST), amount)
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

/// State for `core.phase.warp`: the glide of its amount, and the shape and the
/// amount of the last frame for the readouts, and the trigger.
#[derive(Clone)]
struct PhaseWarp {
    shape: Shape,
    amount: Smoothed,
    shown: (Shape, f32),
    start: CycleStart,
}

impl PhaseWarp {
    const PHASE_IN: usize = input_index!(WARP, "phase");
    const SHAPE: usize = param_index!(WARP, "shape");
    const AMOUNT: usize = param_index!(WARP, "amount");

    /// At the default settings.
    fn new(config: &ModuleConfig) -> Self {
        Self {
            shape: Shape::Bend,
            amount: Smoothed::new(WARP.params[Self::AMOUNT].default, config.sample_rate, 0.005),
            shown: (Shape::Bend, WARP.params[Self::AMOUNT].default),
            start: CycleStart::default(),
        }
    }
}

impl Module for PhaseWarp {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        self.start.begin(ctx, io.uses_default(Self::PHASE_IN));
        let (shape, amount) = (io.param(Self::SHAPE), io.param(Self::AMOUNT));
        let ([phase], [out, trigger_out]) = io.split::<1, 2>();
        for (i, (out, trigger_out)) in out.iter_mut().zip(trigger_out).enumerate() {
            let shape = shape.map_or(i, self.shape, Shape::from_value);
            // Tick even when modulated, so removing the assignment continues
            // the glide from here.
            let amount = amount.at_or(i, self.amount.tick());
            *out = shape.apply(phase[i], amount);
            *trigger_out = self.start.tick(phase[i], *out, |before| shape.apply(before, amount));
            self.shown = (shape, amount);
        }
    }

    fn displays(&self, values: &mut [f32]) {
        let (shape, amount) = self.shown;
        values[0] = shape.apply(0.25, amount);
        values[1] = shape.apply(0.75, amount);
        values[2] = self.start.shown();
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
        self.start.reset();
    }
}

/// `core.phase.mirror` (MT-PHASE-05, mirror): runs a phase up and back.
pub static MIRROR: ModuleDescriptor = ModuleDescriptor {
    id: "core.phase.mirror",
    version: 1,
    name: "Phase Mirror",
    category: "Phase",
    family: kudelma_core::Family::TimeAndRhythm,
    description: "Runs a phase to its end and back within one cycle. Turn sets where it turns back, and at 0% it only runs backward.",
    inputs: &[phase_input("The phase to mirror. With no cable, it follows the bar.")],
    outputs: &[
        phase_output("The phase, up from 0 to almost 1 and back down."),
        trigger_port("Fires at the start of each cycle of the input, where the way out begins."),
    ],
    params: &[ParamSpec {
        name: "turn",
        label: "Turn",
        description: "Where in the cycle the phase turns back. At 100% it only runs forward, and at 0% it only runs backward.",
        min: 0.0,
        max: 1.0,
        default: 0.5,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .percent()
    .smooth(0.005)],
    role: ModuleRole::Dsp(|config| Box::new(PhaseMirror::new(config))),
    panel: Panel::new(11, 8, &[Widget::face(0, 0, 11, 5, &MIRROR_FACE), Widget::knob(4, 5, "turn"), fired_light()]),
    displays: &[
        DisplaySpec {
            name: "phase_now",
            label: "Phase now",
            description: "Where the phase that comes in is in its cycle now, from 0 to 1: the dot on the face.",
            kind: DisplayKind::Level,
            range: DisplayRange::UNIT,
            text: None,
        },
        DisplaySpec {
            name: "output_now",
            label: "Output now",
            description: "The phase that goes out now, from 0 to 1.",
            kind: DisplayKind::Level,
            range: DisplayRange::UNIT,
            text: None,
        },
        FIRED,
    ],
    data: &[],
    roles: &[],
};

/// Phase Mirror's face: the phase that goes out over the one that comes in,
/// Turn's handle on its peak, and a dot at the phase now (module-faces.md,
/// The Waveform face).
static MIRROR_FACE: FaceSpec = FaceSpec {
    kind: FaceKind::Waveform,
    handles: &[Handle::along("turn")],
    reads: &["phase_now", "output_now"],
    mode: None,
    draws: FaceDraw::Waveform(WaveformDraw {
        wave: WaveCycle::Params(|params, _, x| warp::turn(x, turn_at(params))),
        handle: |params, _| [turn_at(params), 1.0],
        start: |_| 0.0,
        range: [0.0, 1.0],
        phase: Some("phase_now"),
        out: Some("output_now"),
        notes: None,
        row: |_| false,
        words: None,
        words_left: false,
        under: None,
        tick: None,
        note: None,
        place: None,
        said: &["turn"],
        capture: None,
        stack: None,
    }),
};

/// Turn at `params`, or its default.
fn turn_at(params: &[f32]) -> f32 {
    let index = PhaseMirror::TURN;
    params.get(index).copied().unwrap_or(MIRROR.params[index].default)
}

/// State for `core.phase.mirror`: the knob's glide, and the trigger.
#[derive(Clone)]
struct PhaseMirror {
    turn: Smoothed,
    start: CycleStart,
    /// The last finite input and its output, for the face.
    now: [f32; 2],
}

impl PhaseMirror {
    const PHASE_IN: usize = input_index!(MIRROR, "phase");
    const TURN: usize = param_index!(MIRROR, "turn");

    /// At the default setting.
    fn new(config: &ModuleConfig) -> Self {
        let turn = &MIRROR.params[Self::TURN];
        Self {
            turn: Smoothed::new(turn.default, config.sample_rate, turn.options.smooth_seconds),
            start: CycleStart::default(),
            now: [0.0; 2],
        }
    }
}

impl Module for PhaseMirror {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        self.start.begin(ctx, io.uses_default(Self::PHASE_IN));
        let turn = io.param(Self::TURN);
        let ([phase], [out, trigger_out]) = io.split::<1, 2>();
        for (i, (out, trigger_out)) in out.iter_mut().zip(trigger_out).enumerate() {
            // Tick even when modulated, so removing the assignment continues
            // the glide from here.
            let turn = turn.at_or(i, self.turn.tick());
            *out = warp::turn(phase[i], turn);
            // The output comes back to where it began, so it never wraps.
            // The input's wrap is where the way out starts, at any Turn.
            *trigger_out = self.start.tick(phase[i], wrap(phase[i]), wrap);
        }
        // The last finite phase of the block, so the face shows the same
        // whatever the block's size.
        if let Some((&phase, &out)) = phase.iter().zip(&*out).rfind(|(phase, _)| phase.is_finite()) {
            self.now = [wrap(phase), out];
        }
    }

    fn displays(&self, values: &mut [f32]) {
        values[..2].copy_from_slice(&self.now);
        values[2] = self.start.shown();
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if index == Self::TURN {
            self.turn.set_target(value);
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        if index == Self::TURN { self.turn.gliding() } else { None }
    }

    fn reset(&mut self) {
        self.turn.reset(self.turn.target());
        self.start.reset();
        self.now = [0.0; 2];
    }
}

#[cfg(test)]
mod tests;
