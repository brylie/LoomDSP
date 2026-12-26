//! Phase generator: the timing source for oscillators (FR-LIB-01).
//!
//! Why a separate phase module: separating timing from wave shape lets one
//! ramp drive any shaper, and lets users bend time (sync, phase distortion,
//! step indexing) before it becomes sound.

/// A phase ring face's spec: no read and no mode, by default.
pub(crate) const fn ring_face(handles: &'static [kudelma_core::Handle], form: RingForm) -> FaceSpec {
    FaceSpec {
        kind: FaceKind::PhaseRing,
        handles,
        reads: &[],
        mode: None,
        draws: FaceDraw::PhaseRing { form },
    }
}
use crate::own_phase::shift;
use cycle::{CycleStart, FIRED, fired_light, trigger_port};
use kudelma_core::signal::EdgeDetector;
use kudelma_core::{
    Channels, DisplayKind, DisplayRange, DisplaySpec, FaceDraw, FaceKind, FaceSpec, LineForm, Module, ModuleDescriptor,
    ModuleRole, Panel, ParamOptions, ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext, RingForm, SignalType,
    Widget, input_index, param_index,
};
use kudelma_dsp::phase::wrap;
use kudelma_rt::Smoothed;

pub(crate) mod coupled;
mod cycle;
mod from_clock;
mod generator;
mod span;
mod split;
mod warp;

#[cfg(test)]
pub(crate) mod test_support;

pub use coupled::COUPLED;
pub use from_clock::FROM_CLOCK;
pub use generator::PHASE;
pub use span::SPAN;
pub use split::SPLIT;
pub use warp::{MIRROR, WARP};

/// `core.phase.wrap` (MT-PHASE-08): brings any number into the phase range.
pub static WRAP: ModuleDescriptor = ModuleDescriptor {
    id: "core.phase.wrap",
    version: 1,
    name: "Phase Wrap and Fold",
    category: "Phase",
    family: kudelma_core::Family::TimeAndRhythm,
    description: "Brings any signal into the phase range, 0 to 1. Wrap goes round the edge; fold turns back at the edges.",
    inputs: &[PortSpec {
        name: "in",
        label: "In",
        signal: SignalType::Modulation,
        description: "The signal to bring into the phase range.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    outputs: &[
        PortSpec {
            name: "out",
            label: "Out",
            signal: SignalType::Phase,
            description: "A phase from 0 to 1.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        trigger_port("Fires each time the input passes a whole number, which is where Wrap jumps and Fold turns back."),
    ],
    params: &[ParamSpec {
        name: "mode",
        label: "Mode",
        description: "Wrap goes round the edge. Fold turns back at the edges.",
        min: 0.0,
        max: 1.0,
        default: 0.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()
    .choices(&["Wrap", "Fold"])],
    role: ModuleRole::Dsp(|_| Box::new(Wrap::new())),
    panel: Panel::new(
        11,
        8,
        &[
            Widget::face(0, 0, 11, 5, &WRAP_FACE),
            Widget::two_way(3, 5, "mode").wide(5),
            fired_light(),
        ],
    ),
    displays: &[FIRED],
    data: &[],
    roles: &[],
};

/// Phase Wrap and Fold's face: a number line from -2 to 4 with the 0 to 1
/// zone shaded, its input's dot and its output phase's dot inside the zone,
/// and at both ends of the zone what the mode does there
/// (module-faces.md, G22). The axis is the designer's board's, a
/// behaviour constant (navigator, #947 plan, question 3).
static WRAP_FACE: FaceSpec = FaceSpec {
    kind: FaceKind::NumberLine,
    handles: &[],
    reads: &[],
    mode: Some("mode"),
    draws: FaceDraw::NumberLine {
        form: LineForm::Wrap {
            input: "in",
            output: "out",
            axis: [-2.0, 4.0],
        },
    },
};

/// State for `core.phase.wrap`: the setting, and what its trigger watches.
#[derive(Clone)]
struct Wrap {
    fold: bool,
    /// The whole number under the last finite input. `None` before the first.
    whole: Option<f32>,
    start: CycleStart,
}

impl Wrap {
    const MODE: usize = param_index!(WRAP, "mode");

    fn new() -> Self {
        Self {
            fold: false,
            whole: None,
            start: CycleStart::default(),
        }
    }

    /// A triangle fold into `[0, 1]`: 1 stays 1, 1.25 comes back to 0.75.
    fn fold(x: f32) -> f32 {
        let t = x - 2.0 * (x / 2.0).floor();
        let folded = if t <= 1.0 { t } else { 2.0 - t };
        folded.clamp(0.0, 1.0)
    }
}

impl Module for Wrap {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let mode_mod = io.param(Self::MODE);
        let ([input], [out, trigger_out]) = io.split::<1, 2>();
        for (i, ((out, trigger_out), &x)) in out.iter_mut().zip(trigger_out).zip(input).enumerate() {
            // A modulated mode counts for this frame only; the base stays
            // in the field.
            let fold = mode_mod.map_or(i, self.fold, |v| v >= 0.5);
            // A phase module must not pass NaN on to oscillators.
            *out = if !x.is_finite() {
                0.0
            } else if fold {
                Self::fold(x)
            } else {
                wrap(x)
            };
            // The input's own passes, so a change of mode fires nothing. The
            // first frame has passed nothing.
            let passed = x.is_finite() && self.whole.replace(x.floor()).is_some_and(|whole| whole != x.floor());
            *trigger_out = self.start.fire(passed);
        }
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.start.shown();
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if index == Self::MODE {
            self.fold = value >= 0.5;
        }
    }

    fn reset(&mut self) {
        self.whole = None;
        self.start.reset();
    }
}

/// `core.phase.ratio` (MT-PHASE-02): runs a phase faster or slower by a
/// whole-number ratio, and stays locked to it.
pub static SCALE: ModuleDescriptor = ModuleDescriptor {
    id: "core.phase.ratio",
    version: 1,
    name: "Phase Ratio",
    category: "Phase",
    family: kudelma_core::Family::TimeAndRhythm,
    description: "Scales a phase: runs it at a ratio of its speed, multiply / divide, locked to the input. With no cable it follows the bar.",
    inputs: &[
        PortSpec {
            name: "phase",
            label: "Phase",
            signal: SignalType::Phase,
            description: "The phase to scale. With no cable it follows the bar, and Divide counts bars.",
            // An unpatched Phase Ratio follows the bar, so it works as a
            // clock multiplier with no cables. A flat 0 would never wrap.
            default: PortDefault::BarPhase,
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "reset",
            label: "Reset",
            signal: SignalType::Gate,
            description: "A rising edge starts counting the input's wraps again from zero. With no cable, the transport's return to bar 1 resets it.",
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
            description: "The scaled phase, from 0 to 1.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        trigger_port("Fires at the start of each cycle of the scaled phase."),
    ],
    params: &[
        ParamSpec {
            name: "multiply",
            label: "Multiply",
            description: "How many times faster the output runs.",
            min: 1.0,
            max: 16.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer(),
        ParamSpec {
            name: "divide",
            label: "Divide",
            description: "How many times slower the output runs: it wraps once every this many input wraps.",
            min: 1.0,
            max: 16.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer(),
    ],
    role: ModuleRole::Dsp(|_| Box::new(PhaseScale::new())),
    panel: Panel::new(
        11,
        9,
        &[
            Widget::face(0, 0, 11, 6, &SCALE_FACE),
            Widget::number(1, 6, "multiply").wide(4),
            Widget::number(6, 6, "divide").wide(4),
            fired_light(),
        ],
    ),
    displays: &[
        DisplaySpec {
            name: "turn",
            label: "Turn",
            description: "Which cycle of the input it is in, counted from 1, of the cycles that pass before both phases are at 0 together again.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: 1.0,
                max: 16.0,
                unit: "",
                format: kudelma_core::DisplayFormat::Number { decimals: 0 },
            },
            text: None,
        },
        FIRED,
    ],
    data: &[],
    roles: &[],
};

/// Phase Ratio's face: the phase input round one ring, a dot where the
/// output starts again, and a handle for Multiply.
static SCALE_FACE: FaceSpec = FaceSpec {
    reads: &["turn"],
    ..ring_face(
        &[kudelma_core::Handle::along("multiply")],
        RingForm::Ratio {
            input: "phase",
            output: "phase",
            turn: "turn",
        },
    )
};

/// How many cycles of the input pass before the output of Phase Ratio at
/// `multiply` over `divide` meets it at 0 again: Divide without the factors
/// it shares with Multiply.
fn turns(multiply: i64, divide: i64) -> i64 {
    let (mut a, mut b) = (multiply.max(1), divide.max(1));
    while b != 0 {
        (a, b) = (b, a % b);
    }
    divide.max(1) / a
}

#[derive(Clone)]
struct PhaseScale {
    multiply: i64,
    divide: i64,
    /// Multiply and Divide as the last frame used them, modulated or not.
    used: (i64, i64),
    /// The previous input phase. `None` before the first frame.
    previous: Option<f32>,
    /// Wraps of the input since the first cycle or the last reset. Taken
    /// modulo `divide`, so a changed divide still lines up.
    wraps: i64,
    /// Whether the last call read the bar phase: no cable in `phase`.
    followed_bar: bool,
    reset: EdgeDetector,
    start: CycleStart,
}

impl PhaseScale {
    const PHASE_IN: usize = input_index!(SCALE, "phase");
    const MULTIPLY: usize = param_index!(SCALE, "multiply");
    const DIVIDE: usize = param_index!(SCALE, "divide");

    fn new() -> Self {
        Self {
            multiply: 1,
            divide: 1,
            used: (1, 1),
            previous: None,
            wraps: 0,
            followed_bar: false,
            reset: EdgeDetector::new(),
            start: CycleStart::default(),
        }
    }

    /// The scaled phase `p` into the input cycle number `wraps`.
    fn scaled(wraps: i64, p: f32, multiply: i64, divide: i64) -> f32 {
        // The cycle we are in, among `divide` of them, plus how far
        // through the input cycle we are. Done in f64, so a long run
        // does not lose the fraction.
        let cycle = wraps.rem_euclid(divide) as f64;
        let scaled = (cycle + f64::from(p)) * multiply as f64 / divide as f64;
        let wrapped = (scaled - scaled.floor()) as f32;
        // An f32 can round up to exactly 1.
        if wrapped >= 1.0 { 0.0 } else { wrapped }
    }
}

impl Module for PhaseScale {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (multiply_mod, divide_mod) = (io.param(Self::MULTIPLY), io.param(Self::DIVIDE));
        // With no cable, the input is the bar phase, and the count of its
        // wraps is the bar number. On the first frame, after a jump, and
        // when a cable is pulled, the count takes the transport's bar, so
        // the output lines up with the song position: 0 after a transport
        // reset, and the same as a Clock of `divide` bars when the module is
        // added mid-song (clock.md, Phase Ratio).
        // `followed_bar` is false after `new` and `reset`, so this also
        // covers the first frame.
        let follows_bar = io.uses_default(Self::PHASE_IN);
        let transport = ctx.transport();
        if follows_bar && (transport.jumped() || !self.followed_bar) {
            self.wraps = transport.bar_at(0).0;
            self.previous = None;
        }
        self.followed_bar = follows_bar;
        self.start.begin(ctx, follows_bar);
        let ([phase, reset], [out, trigger_out]) = io.split::<2, 2>();
        for (i, (out, trigger_out)) in out.iter_mut().zip(trigger_out).enumerate() {
            // A modulated value counts for this frame only. The base stays
            // in the field, so removing the assignment returns to it.
            let multiply = multiply_mod.map_or(i, self.multiply, |v| v.round().max(1.0) as i64);
            let divide = divide_mod.map_or(i, self.divide, |v| v.round().max(1.0) as i64);
            let p = if phase[i].is_finite() { phase[i] } else { 0.0 };
            // A jump of more than half a cycle is a wrap, as for every
            // trigger that marks a cycle. Going forward adds a cycle and
            // going backward takes one away. The first frame has nothing to
            // compare with. A phase that is not finite is not compared: the
            // next good one is, with the last good one.
            let mut passed = 0;
            if let Some(previous) = self.previous.filter(|_| phase[i].is_finite()) {
                let step = p - previous;
                if step < -0.5 {
                    passed = 1;
                } else if step > 0.5 {
                    passed = -1;
                }
            }
            self.wraps += passed;
            if phase[i].is_finite() {
                self.previous = Some(p);
            }
            // Reset on the same frame as a wrap: the reset comes first, so
            // this frame is the first one of the new count.
            if self.reset.rising(reset[i]) {
                self.wraps = 0;
            }
            self.used = (multiply, divide);
            *out = Self::scaled(self.wraps, p, multiply, divide);
            // The frame before is counted from this frame's count, so a
            // reset that falls on a wrap still starts a cycle.
            let wraps = self.wraps - passed;
            *trigger_out = self.start.tick(phase[i], *out, |previous| {
                Self::scaled(wraps, previous, multiply, divide)
            });
        }
    }

    fn displays(&self, values: &mut [f32]) {
        let (multiply, divide) = self.used;
        values[0] = (self.wraps.rem_euclid(turns(multiply, divide)) + 1) as f32;
        values[1] = self.start.shown();
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::MULTIPLY => self.multiply = value.round().max(1.0) as i64,
            Self::DIVIDE => self.divide = value.round().max(1.0) as i64,
            _ => {}
        }
    }

    fn reset(&mut self) {
        self.previous = None;
        self.wraps = 0;
        self.followed_bar = false;
        self.reset.reset();
        self.start.reset();
    }
}

/// `core.phase.shift` (MT-PHASE-05, offset): moves a phase along its cycle, so
/// its trigger fires at a chosen point of the input's cycle.
pub static SHIFT: ModuleDescriptor = ModuleDescriptor {
    id: "core.phase.shift",
    version: 1,
    name: "Phase Shift",
    category: "Phase",
    family: kudelma_core::Family::TimeAndRhythm,
    description: "Moves a phase along its cycle, at the same speed. Trigger then fires at a chosen point of the input's cycle.",
    inputs: &[
        PortSpec {
            name: "phase",
            label: "Phase",
            signal: SignalType::Phase,
            description: "The phase to move. With no cable, it follows the bar.",
            default: PortDefault::BarPhase,
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "offset",
            label: "Offset",
            signal: SignalType::Modulation,
            description: "Added to the Offset knob, in cycles.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[
        PortSpec {
            name: "phase",
            label: "Phase",
            signal: SignalType::Phase,
            description: "The input phase, moved by the offset and wrapped to 0 to 1.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        trigger_port(
            "Fires each time the moved phase starts its cycle, so Offset sets the point of the input's cycle where it fires.",
        ),
    ],
    params: &[ParamSpec {
        name: "offset",
        label: "Offset",
        description: "How far to move the phase, in cycles.",
        min: -1.0,
        max: 1.0,
        default: 0.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .signed()
    .smooth(0.005)],
    role: ModuleRole::Dsp(|config| {
        Box::new(PhaseShift {
            offset: Smoothed::new(
                0.0,
                config.sample_rate,
                SHIFT.params[PhaseShift::OFFSET].options.smooth_seconds,
            ),
            start: CycleStart::default(),
        })
    }),
    panel: Panel::new(
        11,
        8,
        &[
            Widget::face(0, 0, 11, 5, &SHIFT_FACE),
            Widget::knob(4, 5, "offset"),
            fired_light(),
        ],
    ),
    displays: &[FIRED],
    data: &[],
    roles: &[],
};

/// Phase Shift's face: the phase input outside, the output inside, and
/// the Offset as the orange arc between their hands, its far end the
/// handle (module-faces.md, Handles on the number line and the phase ring).
static SHIFT_FACE: FaceSpec = ring_face(
    &[kudelma_core::Handle::along("offset")],
    RingForm::Two {
        input: "phase",
        output: "phase",
    },
);

/// State for `core.phase.shift`: the knob's glide, and the trigger.
#[derive(Clone)]
struct PhaseShift {
    offset: Smoothed,
    start: CycleStart,
}

impl PhaseShift {
    const PHASE_IN: usize = input_index!(SHIFT, "phase");
    const OFFSET: usize = param_index!(SHIFT, "offset");
}

impl Module for PhaseShift {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        self.start.begin(ctx, io.uses_default(Self::PHASE_IN));
        let offset_param = io.param(Self::OFFSET);
        let ([phase, offset_in], [out, trigger_out]) = io.split::<2, 2>();
        for (i, (out, trigger_out)) in out.iter_mut().zip(trigger_out).enumerate() {
            // Tick even when modulated, so removing the assignment continues
            // the glide from here.
            let offset = offset_param.at_or(i, self.offset.tick());
            // The same sum as an oscillator's `phase_mod` input.
            *out = shift(phase[i], offset, offset_in[i]);
            *trigger_out = self
                .start
                .tick(phase[i], *out, |before| shift(before, offset, offset_in[i]));
        }
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.start.shown();
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if index == Self::OFFSET {
            self.offset.set_target(value);
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        if index == Self::OFFSET {
            self.offset.gliding()
        } else {
            None
        }
    }

    fn reset(&mut self) {
        self.offset.reset(self.offset.target());
        self.start.reset();
    }
}

/// The modules of this set, in the order the registry lists them
/// ([`crate::MODULE_SETS`]). A new module of the set goes here, and
/// nowhere else in the crate's lists. One per line, so two new modules
/// merge (CONTRIBUTING.md, Lists Git can merge).
#[rustfmt::skip]
pub(crate) static MODULES: &[&kudelma_core::ModuleDescriptor] = &[
    &PHASE,
    &WRAP,
    &SCALE,
    &SHIFT,
    &WARP,
    &MIRROR,
    &FROM_CLOCK,
    &SPLIT,
    &SPAN,
    &COUPLED,
];

#[cfg(test)]
mod wrap_tests;

#[cfg(test)]
mod scale_tests;

#[cfg(test)]
mod shift_tests;
