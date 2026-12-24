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
use crate::own_phase::{OCTAVE_PARAM, PitchedPhase, TUNE_PARAM, shift};
use kudelma_core::signal::{EdgeDetector, WrapDetector, trigger};
use kudelma_core::{
    BlockFlag, Channels, DisplayKind, DisplayRange, DisplaySpec, FaceDraw, FaceKind, FaceSpec, LineForm, Module,
    ModuleConfig, ModuleDescriptor, ModuleRole, Panel, ParamOptions, ParamSpec, PortDefault, PortIo, PortSpec,
    ProcessContext, RingForm, SignalType, Widget, input_index, param_index,
};
use kudelma_dsp::phase::wrap;
use kudelma_rt::Smoothed;

pub(crate) mod coupled;
mod from_clock;
mod span;
mod split;
mod warp;

pub use coupled::COUPLED;
pub use from_clock::FROM_CLOCK;
pub use span::SPAN;
pub use split::SPLIT;
pub use warp::{MIRROR, WARP};

/// `core.phase.generator`: a ramp from 0 to 1 at the frequency set by pitch.
pub static PHASE: ModuleDescriptor = ModuleDescriptor {
    id: "core.phase.generator",
    version: 1,
    name: "Phase",
    category: "Phase",
    family: kudelma_core::Family::TimeAndRhythm,
    description: "A phase generator: a ramp from 0 to 1 at a pitch, to share between oscillators or to bend.",
    inputs: &[
        PortSpec {
            name: "pitch",
            label: "Pitch",
            signal: SignalType::Pitch,
            description: "Sets the frequency. 0 is middle C, and +0.1 is one octave up.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "reset",
            label: "Reset",
            signal: SignalType::Gate,
            description: "A rising edge sets the phase back to 0.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[PortSpec {
        name: "phase",
        label: "Phase",
        signal: SignalType::Phase,
        description: "A ramp from 0 up to 1, once per cycle.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[TUNE_PARAM, OCTAVE_PARAM],
    role: ModuleRole::Dsp(|config| Box::new(Phase::new(config))),
    panel: Panel::new(
        11,
        7,
        &[
            Widget::face(0, 0, 11, 4, &PHASE_FACE),
            Widget::number(1, 4, "octave").wide(4),
            Widget::knob(6, 4, "tune"),
        ],
    ),
    displays: &[],
    data: &[],
    roles: &[],
};

/// Phase's face: one ring, the phase it makes (module-faces.md, Which
/// phase ring is which).
static PHASE_FACE: FaceSpec = ring_face(
    &[],
    RingForm::One {
        output: "phase",
        words: "Phase",
        from_transport: false,
        running: None,
    },
);

#[derive(Clone)]
struct Phase {
    phase: PitchedPhase,
    reset_in: EdgeDetector,
}

impl Phase {
    const TUNE: usize = param_index!(PHASE, "tune");
    const OCTAVE: usize = param_index!(PHASE, "octave");

    fn new(config: &ModuleConfig) -> Self {
        Self {
            phase: PitchedPhase::new(config.sample_rate),
            reset_in: EdgeDetector::new(),
        }
    }
}

impl Module for Phase {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let tune = io.param(Self::TUNE);
        let octave = io.param(Self::OCTAVE);
        let ([pitch_in, reset], [out]) = io.split::<2, 1>();
        for (i, ((out, &p), &r)) in out.iter_mut().zip(pitch_in).zip(reset).enumerate() {
            if self.reset_in.rising(r) {
                self.phase.reset();
            }
            *out = self.phase.tick(i, p, tune, octave);
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::TUNE => self.phase.set_tune(value),
            Self::OCTAVE => self.phase.set_octave(value),
            _ => {}
        }
    }

    fn reset(&mut self) {
        self.phase.reset();
        self.reset_in.reset();
    }
}

/// `core.phase.trigger`: fires a trigger each time its input phase wraps.
///
/// It turns any phase into triggers. With Phase Scale in front, it is a
/// clock multiplier that stays locked to its input. The wrap rule is
/// [`WrapDetector`]'s, shared with every end-of-cycle trigger.
pub static PHASE_TRIGGER: ModuleDescriptor = ModuleDescriptor {
    id: "core.phase.trigger",
    version: 1,
    name: "Phase Trigger",
    category: "Phase",
    family: kudelma_core::Family::TimeAndRhythm,
    description: "Fires a trigger each time the phase wraps, forward or backward.",
    inputs: &[PortSpec {
        name: "phase",
        label: "Phase",
        signal: SignalType::Phase,
        description: "The phase to watch. Each wrap fires a trigger. Unpatched, it reads the bar phase, so it fires at each bar start while the transport runs.",
        default: PortDefault::BarPhase,
        range: kudelma_core::PortRange::Signal,
        channels: Channels::Downmix,
    }],
    outputs: &[PortSpec {
        name: "trigger",
        label: "Trigger",
        signal: SignalType::Gate,
        description: "Fires once each time the phase wraps.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[],
    role: ModuleRole::Dsp(|_| {
        Box::new(PhaseTrigger {
            wrap: WrapDetector::new(),
            fired: BlockFlag::default(),
        })
    }),
    // The face's lamp shows a firing, so the panel has no light of its
    // own (navigator, #947 plan, question 12).
    panel: Panel::new(11, 4, &[Widget::face(0, 0, 11, 4, &TRIGGER_FACE)]),
    displays: &[DisplaySpec {
        name: "fired",
        label: "Fired",
        description: "Flashes each time the phase wraps.",
        kind: DisplayKind::Trigger,
        range: DisplayRange::UNIT,
        text: None,
    }],
    data: &[],
    roles: &[],
};

/// Phase Trigger's face: the phase it reads, a Gate-yellow fire mark at
/// the wrap, and a lamp that lights when it fires (G20).
static TRIGGER_FACE: FaceSpec = FaceSpec {
    reads: &["fired"],
    ..ring_face(
        &[],
        RingForm::Trigger {
            input: "phase",
            fired: "fired",
        },
    )
};

#[derive(Clone)]
struct PhaseTrigger {
    wrap: WrapDetector,
    /// Whether the output fired since the light last read it.
    fired: BlockFlag,
}

impl PhaseTrigger {
    /// The `phase` input.
    const PHASE_IN: usize = input_index!(PHASE_TRIGGER, "phase");
}

impl Module for PhaseTrigger {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        // Unpatched, the input is the bar phase (clock.md). That phase only
        // means something while the transport runs: stopped, the trigger
        // stays low and watches nothing, and a stop or a jump makes the
        // next frame a fresh start, as for the Transport's bar trigger.
        let on_the_bar = io.uses_default(Self::PHASE_IN);
        let clock = ctx.transport();
        let held_low = on_the_bar && !clock.playing();
        if held_low || (on_the_bar && clock.jumped()) {
            self.wrap.reset();
        }
        let ([phase], [out]) = io.split::<1, 1>();
        for (out, &p) in out.iter_mut().zip(phase) {
            let fired = !held_low && self.wrap.wrapped(p);
            self.fired.record(fired);
            *out = trigger(fired);
        }
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.fired.take();
    }

    fn reset(&mut self) {
        self.wrap.reset();
        self.fired.clear();
    }
}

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
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Phase,
        description: "A phase from 0 to 1.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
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
    role: ModuleRole::Dsp(|_| Box::new(Wrap { fold: false })),
    panel: Panel::new(
        11,
        6,
        &[
            Widget::face(0, 0, 11, 3, &WRAP_FACE),
            Widget::select(3, 3, "mode").wide(5),
        ],
    ),
    displays: &[],
    data: &[],
    roles: &[],
};

/// Phase Wrap and Fold's face: a number line from -2 to 4 with the 0 to 1
/// zone shaded, its input's dot and its output phase's dot inside the zone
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

struct Wrap {
    fold: bool,
}

impl Wrap {
    const MODE: usize = param_index!(WRAP, "mode");

    /// A triangle fold into `[0, 1]`: 1 stays 1, 1.25 comes back to 0.75.
    fn fold(x: f32) -> f32 {
        let t = x - 2.0 * (x / 2.0).floor();
        let folded = if t <= 1.0 { t } else { 2.0 - t };
        folded.clamp(0.0, 1.0)
    }
}

impl Module for Wrap {
    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let mode_mod = io.param(Self::MODE);
        let ([input], [out]) = io.split::<1, 1>();
        for (i, (out, &x)) in out.iter_mut().zip(input).enumerate() {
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
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if index == Self::MODE {
            self.fold = value >= 0.5;
        }
    }
}

/// `core.phase.ratio` (MT-PHASE-02): runs a phase faster or slower by a
/// whole-number ratio, and stays locked to it.
pub static SCALE: ModuleDescriptor = ModuleDescriptor {
    id: "core.phase.ratio",
    version: 1,
    name: "Phase Scale",
    category: "Phase",
    family: kudelma_core::Family::TimeAndRhythm,
    description: "Runs a phase at a ratio of its speed, multiply / divide, locked to the input. With no cable it follows the bar.",
    inputs: &[
        PortSpec {
            name: "phase",
            label: "Phase",
            signal: SignalType::Phase,
            description: "The phase to scale. With no cable it follows the bar, and Divide counts bars.",
            // An unpatched Phase Scale follows the bar, so it works as a
            // clock multiplier with no cables. A flat 0 would never wrap.
            default: PortDefault::BarPhase,
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "reset",
            label: "Reset",
            signal: SignalType::Gate,
            description: "A rising edge starts counting the input's wraps again from zero.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[PortSpec {
        name: "phase",
        label: "Phase",
        signal: SignalType::Phase,
        description: "The scaled phase, from 0 to 1.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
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
        8,
        &[
            Widget::face(0, 0, 11, 5, &SCALE_FACE),
            Widget::number(1, 5, "multiply").wide(4),
            Widget::number(6, 5, "divide").wide(4),
        ],
    ),
    displays: &[],
    data: &[],
    roles: &[],
};

/// Phase Scale's face: the phase input outside, the output inside.
static SCALE_FACE: FaceSpec = ring_face(
    &[],
    RingForm::Two {
        input: "phase",
        output: "phase",
    },
);

#[derive(Clone)]
struct PhaseScale {
    multiply: i64,
    divide: i64,
    /// The previous input phase. `None` before the first frame.
    previous: Option<f32>,
    /// Wraps of the input since the first cycle or the last reset. Taken
    /// modulo `divide`, so a changed divide still lines up.
    wraps: i64,
    /// Whether the last call read the bar phase: no cable in `phase`.
    followed_bar: bool,
    reset: EdgeDetector,
}

impl PhaseScale {
    const PHASE_IN: usize = input_index!(SCALE, "phase");
    const MULTIPLY: usize = param_index!(SCALE, "multiply");
    const DIVIDE: usize = param_index!(SCALE, "divide");

    fn new() -> Self {
        Self {
            multiply: 1,
            divide: 1,
            previous: None,
            wraps: 0,
            followed_bar: false,
            reset: EdgeDetector::new(),
        }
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
        // added mid-song (clock.md, Phase Scale).
        // `followed_bar` is false after `new` and `reset`, so this also
        // covers the first frame.
        let follows_bar = io.uses_default(Self::PHASE_IN);
        let transport = ctx.transport();
        if follows_bar && (transport.jumped() || !self.followed_bar) {
            self.wraps = transport.bar_at(0).0;
            self.previous = None;
        }
        self.followed_bar = follows_bar;
        let ([phase, reset], [out]) = io.split::<2, 1>();
        for (i, out) in out.iter_mut().enumerate() {
            // A modulated value counts for this frame only. The base stays
            // in the field, so removing the assignment returns to it.
            let multiply = multiply_mod.map_or(i, self.multiply, |v| v.round().max(1.0) as i64);
            let divide = divide_mod.map_or(i, self.divide, |v| v.round().max(1.0) as i64);
            let p = if phase[i].is_finite() { phase[i] } else { 0.0 };
            // A jump of more than half a cycle is a wrap, as in Phase
            // Trigger. Going forward adds a cycle and going backward takes
            // one away. The first frame has nothing to compare with.
            if let Some(previous) = self.previous {
                let step = p - previous;
                if step < -0.5 {
                    self.wraps += 1;
                } else if step > 0.5 {
                    self.wraps -= 1;
                }
            }
            self.previous = Some(p);
            // Reset on the same frame as a wrap: the reset comes first, so
            // this frame is the first one of the new count.
            if self.reset.rising(reset[i]) {
                self.wraps = 0;
            }
            // The cycle we are in, among `divide` of them, plus how far
            // through the input cycle we are. Done in f64, so a long run
            // does not lose the fraction.
            let cycle = self.wraps.rem_euclid(divide) as f64;
            let scaled = (cycle + f64::from(p)) * multiply as f64 / divide as f64;
            let wrapped = (scaled - scaled.floor()) as f32;
            // An f32 can round up to exactly 1.
            *out = if wrapped >= 1.0 { 0.0 } else { wrapped };
        }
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
    }
}

/// `core.phase.reset` (MT-PHASE-04): restarts a phase at zero on a trigger.
pub static RESET: ModuleDescriptor = ModuleDescriptor {
    id: "core.phase.reset",
    version: 1,
    name: "Phase Reset",
    category: "Phase",
    family: kudelma_core::Family::TimeAndRhythm,
    description: "Restarts a phase at zero on a trigger. After that, the phase moves at the input's speed.",
    inputs: &[
        PortSpec {
            name: "phase",
            label: "Phase",
            signal: SignalType::Phase,
            description: "The phase to restart. With no cable, it follows the bar.",
            // An unpatched Phase Reset restarts the bar phase from a
            // trigger, and holds when the transport stops.
            default: PortDefault::BarPhase,
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "reset",
            label: "Reset",
            signal: SignalType::Gate,
            description: "A rising edge makes the output 0 on that frame.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[PortSpec {
        name: "phase",
        label: "Phase",
        signal: SignalType::Phase,
        description: "The input phase, counted from the last reset.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[],
    role: ModuleRole::Dsp(|_| {
        Box::new(PhaseReset {
            offset: 0.0,
            edge: EdgeDetector::new(),
        })
    }),
    panel: Panel::new(11, 5, &[Widget::face(0, 0, 11, 5, &RESET_FACE)]),
    displays: &[],
    data: &[],
    roles: &[],
};

/// Phase Reset's face: the phase input outside, the output inside.
static RESET_FACE: FaceSpec = ring_face(
    &[],
    RingForm::Two {
        input: "phase",
        output: "phase",
    },
);

/// State for `core.phase.reset`: `offset` is the input's wrapped value at the
/// last reset. The module keeps a distance from the input, not a phase of its
/// own, so it can never run at another speed or drift away from the input.
#[derive(Clone)]
struct PhaseReset {
    offset: f32,
    edge: EdgeDetector,
}

impl Module for PhaseReset {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let ([phase, reset], [out]) = io.split::<2, 1>();
        for ((out, &phase), &reset) in out.iter_mut().zip(phase).zip(reset) {
            let restart = self.edge.rising(reset);
            // A phase module must not pass NaN on to oscillators, and a bad
            // value must not stay in the offset.
            if !phase.is_finite() {
                *out = 0.0;
                continue;
            }
            // Cables are not limited to 0 to 1. Wrapping first keeps both
            // values small, so a huge input can neither overflow here nor
            // leave an offset so large that later fractions are lost.
            let phase = wrap(phase);
            if restart {
                self.offset = phase;
            }
            *out = wrap(phase - self.offset);
        }
    }

    fn reset(&mut self) {
        self.offset = 0.0;
        self.edge.reset();
    }
}

/// `core.phase.shift` (MT-PHASE-05, offset): moves a phase along its cycle, so
/// a Phase Trigger after it fires at a chosen point of the cycle.
pub static SHIFT: ModuleDescriptor = ModuleDescriptor {
    id: "core.phase.shift",
    version: 1,
    name: "Phase Shift",
    category: "Phase",
    family: kudelma_core::Family::TimeAndRhythm,
    description: "Moves a phase along its cycle, at the same speed. Put it before a Phase Trigger to fire at a chosen point.",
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
    outputs: &[PortSpec {
        name: "phase",
        label: "Phase",
        signal: SignalType::Phase,
        description: "The input phase, moved by the offset and wrapped to 0 to 1.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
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
        })
    }),
    panel: Panel::new(
        11,
        8,
        &[Widget::face(0, 0, 11, 5, &SHIFT_FACE), Widget::knob(4, 5, "offset")],
    ),
    displays: &[],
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

/// State for `core.phase.shift`: only the knob's glide.
#[derive(Clone)]
struct PhaseShift {
    offset: Smoothed,
}

impl PhaseShift {
    const OFFSET: usize = param_index!(SHIFT, "offset");
}

impl Module for PhaseShift {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let offset_param = io.param(Self::OFFSET);
        let ([phase, offset_in], [out]) = io.split::<2, 1>();
        for (i, out) in out.iter_mut().enumerate() {
            // Tick even when modulated, so removing the assignment continues
            // the glide from here.
            let offset = offset_param.at_or(i, self.offset.tick());
            // The same sum as an oscillator's `phase_mod` input.
            *out = shift(phase[i], offset, offset_in[i]);
        }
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
    }
}

/// `core.phase.reverse` (MT-PHASE-05, reverse): runs a phase backward.
pub static REVERSE: ModuleDescriptor = ModuleDescriptor {
    id: "core.phase.reverse",
    version: 1,
    name: "Phase Reverse",
    category: "Phase",
    family: kudelma_core::Family::TimeAndRhythm,
    description: "Runs a phase backward, at the same speed. An input of 0 stays 0, so the cycles still line up.",
    inputs: &[PortSpec {
        name: "phase",
        label: "Phase",
        signal: SignalType::Phase,
        description: "The phase to reverse. With no cable, it follows the bar.",
        default: PortDefault::BarPhase,
        range: kudelma_core::PortRange::Signal,
        channels: Channels::Downmix,
    }],
    outputs: &[PortSpec {
        name: "phase",
        label: "Phase",
        signal: SignalType::Phase,
        description: "The input phase, running from 1 down to 0.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[],
    role: ModuleRole::Dsp(|_| Box::new(PhaseReverse)),
    panel: Panel::new(11, 5, &[Widget::face(0, 0, 11, 5, &REVERSE_FACE)]),
    displays: &[],
    data: &[],
    roles: &[],
};

/// Phase Reverse's face: the phase input outside, the output inside.
static REVERSE_FACE: FaceSpec = ring_face(
    &[],
    RingForm::Two {
        input: "phase",
        output: "phase",
    },
);

/// `core.phase.reverse` has no state.
struct PhaseReverse;

impl Module for PhaseReverse {
    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let ([phase], [out]) = io.split::<1, 1>();
        for (out, &phase) in out.iter_mut().zip(phase) {
            // An input of 0 gives 0, so Phase Trigger's first-frame rule keeps
            // working on a reversed phase.
            *out = if phase.is_finite() {
                wrap(1.0 - wrap(phase))
            } else {
                0.0
            };
        }
    }
}

/// The modules of this set, in the order the registry lists them
/// ([`crate::MODULE_SETS`]). A new module of the set goes here, and
/// nowhere else in the crate's lists. One per line, so two new modules
/// merge (CONTRIBUTING.md, Lists Git can merge).
#[rustfmt::skip]
pub(crate) static MODULES: &[&kudelma_core::ModuleDescriptor] = &[
    &PHASE,
    &PHASE_TRIGGER,
    &WRAP,
    &SCALE,
    &RESET,
    &SHIFT,
    &REVERSE,
    &WARP,
    &MIRROR,
    &FROM_CLOCK,
    &SPLIT,
    &SPAN,
    &COUPLED,
];

#[cfg(test)]
mod tests;

#[cfg(test)]
mod wrap_tests;

#[cfg(test)]
mod scale_tests;

#[cfg(test)]
mod reset_tests;

#[cfg(test)]
mod shift_tests;
