//! Level building blocks (FR-LIB-05).
//!
//! An amplifier makes a signal quieter or louder and never flips its sign.

use crate::math;
use crate::math::{DEFAULT_RANGE, line_face};
use kudelma_core::signal::hold_finite;
use kudelma_core::{
    Channels, FaceSpec, Handle, LineForm, Module, ModuleDescriptor, ModuleRole, Panel, ParamOptions, ParamRange,
    ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext, SignalType, Widget, param_index,
};
use kudelma_rt::Smoothed;

/// How far below full level the exponential response reaches, in decibels.
const EXP_RANGE_DB: f32 = 60.0;

/// `core.level.amplifier` (MT-LEVEL-02): `in * curve(level) * gain`.
pub static AMP: ModuleDescriptor = ModuleDescriptor {
    id: "core.level.amplifier",
    version: 1,
    name: "Amplifier",
    category: "Level",
    family: kudelma_core::Family::LevelAndRouting,
    description: "Scales a signal by a control signal, with a linear or exponential response.",
    inputs: &[
        PortSpec {
            name: "in",
            label: "In",
            signal: SignalType::Audio,
            description: "The signal to scale.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "level",
            label: "Level",
            signal: SignalType::Modulation,
            description: "How loud the output is. Values below 0 count as 0. Above 1 both responses are linear: a level of 2 doubles the signal. Reads 1 while no cable is connected.",
            default: PortDefault::Value(1.0),
            range: kudelma_core::PortRange::Span(0.0, 1.0),
            channels: Channels::Downmix,
        },
    ],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Audio,
        description: "The input times the level, after the response curve, times the gain.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        ParamSpec {
            name: "gain",
            label: "Gain",
            description: "A fixed amount the output is multiplied by.",
            min: 0.0,
            max: 2.0,
            default: 1.0,
            // A fixed level trim, so it reads in decibels, as the Mixer's
            // levels do (modulation.md, Parameter mapping). The value stays
            // a linear gain, so the unit stays empty.
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .decibels()
        .smooth(0.005),
        ParamSpec {
            name: "response",
            label: "Response",
            description: "How a level from 0 to 1 maps to loudness: linear, or exponential over 60 dB. Above 1 both are linear.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Linear", "Exponential"]),
    ],
    role: ModuleRole::Dsp(|config| {
        Box::new(Amp {
            gain: Smoothed::new(1.0, config.sample_rate, AMP.params[Amp::GAIN].options.smooth_seconds),
            exponential: false,
        })
    }),
    // The list at the left end of the row of the knob it changes.
    panel: Panel::new(10, 3, &[
            Widget::select(0, 0, "response").wide(7),
            Widget::knob(7, 0, "gain"),
        ]),
    displays: &[],
    data: &[],
    roles: &[],
};

#[derive(Clone)]
struct Amp {
    gain: Smoothed,
    exponential: bool,
}

impl Amp {
    const GAIN: usize = param_index!(AMP, "gain");
    const RESPONSE: usize = param_index!(AMP, "response");

    /// The factor for a level: 0 below zero, the chosen curve up to 1, and
    /// the level itself above 1 in both responses, so the exponential curve
    /// meets the linear one at 1 and goes on as it does (audit A-04).
    fn curve(&self, level: f32) -> f32 {
        let level = level.max(0.0);
        if !self.exponential || level >= 1.0 {
            level
        } else if level == 0.0 {
            // The curve never reaches zero, so silence is set apart.
            0.0
        } else {
            // 60 dB of range: level 1 is 0 dB, level 0.5 is -30 dB.
            kudelma_dsp::decibels::db_to_gain(EXP_RANGE_DB * (level - 1.0))
        }
    }
}

impl Module for Amp {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let modulated = io.param(Self::GAIN);
        let ([input, level], [out]) = io.split::<2, 1>();
        for (i, ((out, &input), &level)) in out.iter_mut().zip(input).zip(level).enumerate() {
            let finite = input.is_finite() && level.is_finite();
            // With no cable `level` reads its default, 1, which the curve
            // keeps at 1 (unity gain).
            let level = self.curve(level);
            let gain = modulated.at_or(i, self.gain.tick());
            *out = if finite {
                hold_finite(hold_finite(input * hold_finite(level)) * gain)
            } else {
                input * level * gain
            };
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::GAIN => self.gain.set_target(value),
            Self::RESPONSE => self.exponential = value >= 0.5,
            _ => {}
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        if index == Self::GAIN { self.gain.gliding() } else { None }
    }

    fn reset(&mut self) {
        let target = self.gain.target();
        self.gain.reset(target);
    }
}

/// `core.level.constant` (MT-LEVEL-01): a fixed level, set in decibels.
pub static CONSTANT: ModuleDescriptor = ModuleDescriptor {
    id: "core.level.constant",
    version: 1,
    name: "Level Constant",
    category: "Level",
    family: kudelma_core::Family::LevelAndRouting,
    description: "Outputs a fixed level, set in decibels. 0 dB is a factor of 1.",
    inputs: &[],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Modulation,
        description: "The level as a factor: 10 to the power of dB over 20.",
        default: PortDefault::Value(1.0),
        range: kudelma_core::PortRange::Span(0.0, 1.0),
        channels: Channels::PerChannel,
    }],
    params: &[ParamSpec {
        name: "level",
        label: "Level",
        description: "The level in decibels. 0 dB is 1.0 and -6 dB is about 0.5.",
        min: -60.0,
        max: 12.0,
        default: 0.0,
        unit: "dB",
        options: ParamOptions::DEFAULT,
    }
    .signed()
    .smooth(0.005)],
    role: ModuleRole::Dsp(|config| {
        Box::new(ConstantLevel {
            db: Smoothed::new(
                0.0,
                config.sample_rate,
                CONSTANT.params[ConstantLevel::LEVEL].options.smooth_seconds,
            ),
        })
    }),
    // One plain value beside the output, as on Constant (ADR-0094).
    panel: Panel::new(
        crate::math::CONSTANT_COLUMNS,
        3,
        &[Widget::number(0, 0, "level").wide(crate::math::CONSTANT_COLUMNS)],
    )
    .beside_ports(),
    displays: &[],
    data: &[],
    roles: &[],
};

#[derive(Clone)]
struct ConstantLevel {
    /// The level in dB. Smoothed in dB, so a turn sounds even.
    db: Smoothed,
}

impl ConstantLevel {
    const LEVEL: usize = param_index!(CONSTANT, "level");
}

impl Module for ConstantLevel {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let modulated = io.param(Self::LEVEL);
        let ([], [out]) = io.split::<0, 1>();
        for (i, out) in out.iter_mut().enumerate() {
            let db = modulated.at_or(i, self.db.tick());
            *out = kudelma_dsp::decibels::db_to_gain(db);
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if index == Self::LEVEL {
            self.db.set_target(value);
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        if index == Self::LEVEL { self.db.gliding() } else { None }
    }

    fn reset(&mut self) {
        let target = self.db.target();
        self.db.reset(target);
    }
}

/// `core.level.clamp` (MT-LEVEL-05): limits a signal to a range.
pub static CLAMP: ModuleDescriptor = ModuleDescriptor {
    id: "core.level.clamp",
    version: 1,
    name: "Clamp",
    category: "Level",
    family: kudelma_core::Family::LevelAndRouting,
    description: "Limits a signal to the range between two limits. NaN becomes 0 first, so Clamp makes a signal safe.",
    inputs: &[PortSpec {
        name: "in",
        label: "In",
        signal: SignalType::Modulation,
        description: "The signal to limit.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Modulation,
        description: "The input, held between the two limits.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        ParamSpec {
            name: "low",
            label: "Low",
            description: "One limit. If it is above High, the two swap.",
            min: -10.0,
            max: 10.0,
            default: -1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .signed()
        .ranges(math::WIDE_RANGES, math::DEFAULT_RANGE)
        .smooth(0.005),
        ParamSpec {
            name: "high",
            label: "High",
            description: "The other limit. If it is below Low, the two swap.",
            min: -10.0,
            max: 10.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .signed()
        .ranges(math::WIDE_RANGES, math::DEFAULT_RANGE)
        .smooth(0.005),
    ],
    role: ModuleRole::Dsp(|config| {
        Box::new(Clamp {
            low: Smoothed::new(
                -1.0,
                config.sample_rate,
                CLAMP.params[Clamp::LOW].options.smooth_seconds,
            ),
            high: Smoothed::new(
                1.0,
                config.sample_rate,
                CLAMP.params[Clamp::HIGH].options.smooth_seconds,
            ),
        })
    }),
    panel: Panel::new(12, 3, &[Widget::range(0, 0, "low", "high", "Limits").wide(12)]),
    displays: &[],
    data: &[],
    roles: &[],
};

/// Holds `x` between two limits, and never panics.
///
/// NaN in `x` becomes 0 first. The limits may cross (a modulated limit can
/// pass the other), so the smaller one is the floor. A NaN limit is open:
/// that side does not limit at all.
/// *Why not `f32::clamp`:* it panics when a bound is NaN or the bounds are
/// crossed, and a panic on the audio thread must never happen. And `min` and
/// `max` alone would not do, because with one NaN limit both return the
/// other limit, which would pin the output to it.
fn limit(x: f32, low: f32, high: f32) -> f32 {
    let x = if x.is_nan() { 0.0 } else { x };
    let (floor, ceiling) = match (low.is_nan(), high.is_nan()) {
        (false, false) => (low.min(high), low.max(high)),
        (true, false) => (f32::NEG_INFINITY, high),
        (false, true) => (low, f32::INFINITY),
        (true, true) => (f32::NEG_INFINITY, f32::INFINITY),
    };
    x.max(floor).min(ceiling)
}

#[derive(Clone)]
struct Clamp {
    low: Smoothed,
    high: Smoothed,
}

impl Clamp {
    const LOW: usize = param_index!(CLAMP, "low");
    const HIGH: usize = param_index!(CLAMP, "high");
}

impl Module for Clamp {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (low_mod, high_mod) = (io.param(Self::LOW), io.param(Self::HIGH));
        let ([input], [out]) = io.split::<1, 1>();
        for (i, (out, &x)) in out.iter_mut().zip(input).enumerate() {
            let low = low_mod.at_or(i, self.low.tick());
            let high = high_mod.at_or(i, self.high.tick());
            *out = limit(x, low, high);
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::LOW => self.low.set_target(value),
            Self::HIGH => self.high.set_target(value),
            _ => {}
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        match index {
            Self::LOW => self.low.gliding(),
            Self::HIGH => self.high.gliding(),
            _ => None,
        }
    }

    fn reset(&mut self) {
        for smoothed in [&mut self.low, &mut self.high] {
            let target = smoothed.target();
            smoothed.reset(target);
        }
    }
}

/// The control ranges of Depth and Offset's `depth` and `offset`
/// (`docs/design/control-ranges.md`, Open points): -0.01 to 0.01, for a
/// vibrato or drift depth such as 0.002, then [`crate::math::WIDE_RANGES`]
/// (a test keeps them the same). From the smallest up, so a value saved
/// with no range, outside the default, loads on the first listed range
/// that holds it.
pub const SCALE_RANGES: &[ParamRange] = &[
    ParamRange::new(-0.01, 0.01),
    ParamRange::new(-0.1, 0.1),
    ParamRange::new(-1.0, 1.0),
    ParamRange::new(0.0, 1.0),
    ParamRange::new(-5.0, 5.0),
    ParamRange::new(0.0, 5.0),
    ParamRange::new(-10.0, 10.0),
    ParamRange::new(0.0, 10.0),
];

/// `core.level.depth-offset` (MT-LEVEL-03): `in * depth + offset`, the
/// attenuverter (ADR-0072).
pub static SCALE: ModuleDescriptor = ModuleDescriptor {
    id: "core.level.depth-offset",
    version: 1,
    name: "Depth and Offset",
    category: "Level",
    family: kudelma_core::Family::LevelAndRouting,
    description: "Scales a signal by a depth and adds an offset: an attenuverter, which can also flip the signal. To map one range onto another, use Remap.",
    inputs: &[PortSpec {
        name: "in",
        label: "In",
        signal: SignalType::Modulation,
        description: "The signal to scale.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Modulation,
        description: "The input times the depth, plus the offset.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        ParamSpec {
            name: "depth",
            label: "Depth",
            description: "What the input is multiplied by: 1 passes it, 0 silences it, a negative depth flips it. Up to 10 on a wider range.",
            min: -10.0,
            max: 10.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
.signed()
        .smooth(0.005)
        .ranges(SCALE_RANGES, DEFAULT_RANGE),
        ParamSpec {
            name: "offset",
            label: "Offset",
            description: "A fixed amount added after the depth, in the input's unit: on a pitch, 0.1 is one octave.",
            min: -10.0,
            max: 10.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
.signed()
        .smooth(0.005)
        .ranges(SCALE_RANGES, DEFAULT_RANGE),
    ],
    role: ModuleRole::Dsp(|config| {
        Box::new(Scale {
            depth: Smoothed::new(
                1.0,
                config.sample_rate,
                SCALE.params[Scale::DEPTH].options.smooth_seconds,
            ),
            offset: Smoothed::new(
                0.0,
                config.sample_rate,
                SCALE.params[Scale::OFFSET].options.smooth_seconds,
            ),
        })
    }),
    panel: Panel::new(11, 6, &[
            Widget::face(0, 0, 11, 3, &SCALE_FACE),
            Widget::knob(2, 3, "depth"),
            Widget::knob(6, 3, "offset"),
        ]),
    displays: &[],
    data: &[],
    roles: &[],
};

/// Depth and Offset's face: two rulers on one scale, the input above and the output
/// below, the offset an arrow on the output ruler, which is its handle
/// (module-faces.md, G26). Depth stays a knob.
static SCALE_FACE: FaceSpec = line_face(
    &[Handle::along("offset")],
    LineForm::Scale {
        input: "in",
        output: "out",
        scaled: |params, x| x * params.first().copied().unwrap_or(1.0),
    },
);

#[derive(Clone)]
struct Scale {
    depth: Smoothed,
    offset: Smoothed,
}

impl Scale {
    const DEPTH: usize = param_index!(SCALE, "depth");
    const OFFSET: usize = param_index!(SCALE, "offset");
}

impl Module for Scale {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (depth_mod, offset_mod) = (io.param(Self::DEPTH), io.param(Self::OFFSET));
        let ([input], [out]) = io.split::<1, 1>();
        for (i, (out, &x)) in out.iter_mut().zip(input).enumerate() {
            let depth = depth_mod.at_or(i, self.depth.tick());
            let offset = offset_mod.at_or(i, self.offset.tick());
            // A finite input that overflows holds at the largest finite
            // value (ADR-0037); a non-finite one follows IEEE rules.
            *out = if x.is_finite() {
                hold_finite(x * depth + offset)
            } else {
                x * depth + offset
            };
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::DEPTH => self.depth.set_target(value),
            Self::OFFSET => self.offset.set_target(value),
            _ => {}
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        match index {
            Self::DEPTH => self.depth.gliding(),
            Self::OFFSET => self.offset.gliding(),
            _ => None,
        }
    }

    fn reset(&mut self) {
        for smoothed in [&mut self.depth, &mut self.offset] {
            let target = smoothed.target();
            smoothed.reset(target);
        }
    }
}

/// One of Remap's four range ends: −10 to 10, offering the control ranges,
/// smoothed over 5 ms (p1-modules.md, Remap).
const fn range_end(name: &'static str, label: &'static str, description: &'static str, default: f32) -> ParamSpec {
    ParamSpec {
        name,
        label,
        description,
        min: -10.0,
        max: 10.0,
        default,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .ranges(math::WIDE_RANGES, math::DEFAULT_RANGE)
    .signed()
    .smooth(0.005)
}

/// `core.level.remap` (MT-LEVEL-03): maps one range onto another.
pub static REMAP: ModuleDescriptor = ModuleDescriptor {
    id: "core.level.remap",
    version: 1,
    name: "Remap",
    category: "Level",
    family: kudelma_core::Family::LevelAndRouting,
    description: "Maps a range of input values onto a range of output values; with the defaults it turns bipolar into unipolar.",
    inputs: &[PortSpec {
        name: "in",
        label: "In",
        signal: SignalType::Modulation,
        description: "The signal to map.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Modulation,
        description: "The input mapped onto the output range, in a straight line; it is not limited to that range.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        range_end("in_low", "In low", "The input value that gives Out low.", -1.0),
        range_end("in_high", "In high", "The input value that gives Out high.", 1.0),
        range_end(
            "out_low",
            "Out low",
            "What the output is when the input is at In low.",
            0.0,
        ),
        range_end(
            "out_high",
            "Out high",
            "What the output is when the input is at In high; put it below Out low to flip the signal.",
            1.0,
        ),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Remap::new(config.sample_rate))),
    panel: Panel::new(
        17,
        8,
        &[
            Widget::face(0, 0, 17, 5, &REMAP_FACE),
            // A 4-column cell for each knob, so "Out high" keeps clear of
            // the border, and a one-column gap between the In pair and
            // the Out pair (D3a look review, findings 1 and 6).
            Widget::number(0, 5, "in_low").wide(4),
            Widget::number(4, 5, "in_high").wide(4),
            Widget::number(9, 5, "out_low").wide(4),
            Widget::number(13, 5, "out_high").wide(4),
        ],
    ),
    displays: &[],
    data: &[],
    roles: &[],
};

/// Remap's face: a band on each of two rulers, the input's above and the
/// output's below, with a handle on each of the four ends (module-faces.md,
/// G26).
static REMAP_FACE: FaceSpec = line_face(
    &[
        Handle::along("in_low"),
        Handle::along("in_high"),
        Handle::along("out_low"),
        Handle::along("out_high"),
    ],
    LineForm::Remap {
        input: "in",
        output: "out",
    },
);

/// The map of `x` from `in_low`..`in_high` onto `out_low`..`out_high`
/// (p1-modules.md, Remap). The product comes before the division, so finite
/// values never give NaN; a finite result that overflows holds at the
/// largest finite value (ADR-0037), and a zero-width input range gives
/// `out_low`. A non-finite `x` follows IEEE rules.
pub(crate) fn remap(x: f32, in_low: f32, in_high: f32, out_low: f32, out_high: f32) -> f32 {
    let width = in_high - in_low;
    if !x.is_finite() {
        // IEEE rules: NaN stays NaN, and an infinity times a flat map is NaN.
        let slope = if width == 0.0 {
            0.0
        } else {
            (out_high - out_low) / width
        };
        return out_low + (x - in_low) * slope;
    }
    if width == 0.0 {
        return out_low;
    }
    hold_finite(out_low + ((x - in_low) * (out_high - out_low)) / width)
}

/// State for `core.level.remap`: its four smoothed range ends.
#[derive(Clone)]
struct Remap {
    in_low: Smoothed,
    in_high: Smoothed,
    out_low: Smoothed,
    out_high: Smoothed,
}

impl Remap {
    const IN_LOW: usize = param_index!(REMAP, "in_low");
    const IN_HIGH: usize = param_index!(REMAP, "in_high");
    const OUT_LOW: usize = param_index!(REMAP, "out_low");
    const OUT_HIGH: usize = param_index!(REMAP, "out_high");

    /// A Remap at its defaults.
    fn new(sample_rate: f32) -> Self {
        let end = |index: usize| {
            let spec = &REMAP.params[index];
            Smoothed::new(spec.default, sample_rate, spec.options.smooth_seconds)
        };
        Self {
            in_low: end(Self::IN_LOW),
            in_high: end(Self::IN_HIGH),
            out_low: end(Self::OUT_LOW),
            out_high: end(Self::OUT_HIGH),
        }
    }

    /// The smoothed end for parameter `index`, if it is one.
    fn end(&self, index: usize) -> Option<&Smoothed> {
        match index {
            Self::IN_LOW => Some(&self.in_low),
            Self::IN_HIGH => Some(&self.in_high),
            Self::OUT_LOW => Some(&self.out_low),
            Self::OUT_HIGH => Some(&self.out_high),
            _ => None,
        }
    }
}

impl Module for Remap {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (in_low, in_high) = (io.param(Self::IN_LOW), io.param(Self::IN_HIGH));
        let (out_low, out_high) = (io.param(Self::OUT_LOW), io.param(Self::OUT_HIGH));
        let ([input], [out]) = io.split::<1, 1>();
        for (i, (out, &x)) in out.iter_mut().zip(input).enumerate() {
            // Every smoother ticks on every frame, so an assignment that
            // ends hands back to a knob that has kept moving.
            let ends = [
                in_low.at_or(i, self.in_low.tick()),
                in_high.at_or(i, self.in_high.tick()),
                out_low.at_or(i, self.out_low.tick()),
                out_high.at_or(i, self.out_high.tick()),
            ];
            *out = remap(x, ends[0], ends[1], ends[2], ends[3]);
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::IN_LOW => self.in_low.set_target(value),
            Self::IN_HIGH => self.in_high.set_target(value),
            Self::OUT_LOW => self.out_low.set_target(value),
            Self::OUT_HIGH => self.out_high.set_target(value),
            _ => {}
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        self.end(index).and_then(Smoothed::gliding)
    }

    fn reset(&mut self) {
        for smoothed in [
            &mut self.in_low,
            &mut self.in_high,
            &mut self.out_low,
            &mut self.out_high,
        ] {
            let target = smoothed.target();
            smoothed.reset(target);
        }
    }
}

#[cfg(test)]
mod remap_tests;

/// `core.level.slew` (MT-LEVEL-04): limits how fast a signal can change.
pub static SLEW: ModuleDescriptor = ModuleDescriptor {
    id: "core.level.slew",
    version: 1,
    name: "Slew",
    category: "Level",
    family: kudelma_core::Family::LevelAndRouting,
    description: "Limits how fast a signal can rise and fall. Times are per 1.0 of change: the same speed on any signal; a larger jump takes longer.",
    inputs: &[PortSpec {
        name: "in",
        label: "In",
        signal: SignalType::Modulation,
        description: "The signal to slow down.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Modulation,
        description: "The input, moving toward it at a limited speed.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        ParamSpec {
            name: "rise",
            label: "Rise",
            description: "The time to go up by 1.0.",
            min: 0.0005,
            max: 10.0,
            default: 0.05,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic(),
        ParamSpec {
            name: "fall",
            label: "Fall",
            description: "The time to go down by 1.0.",
            min: 0.0005,
            max: 10.0,
            default: 0.05,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic(),
    ],
    role: ModuleRole::Dsp(|config| {
        Box::new(Slew {
            rise: 0.05,
            fall: 0.05,
            slew: kudelma_dsp::slew::Slew::new(config.sample_rate),
        })
    }),
    // The time trace across the tile, the two times centred under it
    // (module-faces.md, The time trace).
    panel: Panel::new(
        11,
        8,
        &[
            Widget::face(0, 0, 11, 5, &SLEW_FACE),
            Widget::symbol(1, 5, "rise", crate::symbols::SYMBOL_RISE).wide(4),
            Widget::symbol(6, 5, "fall", crate::symbols::SYMBOL_FALL).wide(4),
        ],
    ),
    displays: &[],
    data: &[],
    roles: &[],
};

/// Slew's time trace: the input faint, and the output bright, a step
/// softened into a ramp (module-faces.md, The time trace).
static SLEW_FACE: FaceSpec = FaceSpec {
    kind: kudelma_core::FaceKind::TimeTrace,
    handles: &[],
    reads: &[],
    mode: None,
    draws: kudelma_core::FaceDraw::TimeTrace(kudelma_core::TraceDraw {
        lines: &[
            kudelma_core::TraceLine::input("in"),
            kudelma_core::TraceLine::output("out"),
        ],
        range: None,
        marks: kudelma_core::no_marks,
    }),
};

/// State for `core.level.slew`: the rise and fall times, and the limiter.
///
/// The limiter keeps its output in `f64`. *Why:* a long rise makes a step of
/// about 2e-6 per sample, and an `f32` at 64 or more cannot add a step that
/// small (its spacing there is 7.6e-6), so a slewed Hz value would freeze.
#[derive(Clone)]
struct Slew {
    rise: f32,
    fall: f32,
    slew: kudelma_dsp::slew::Slew,
}

impl Slew {
    const RISE: usize = param_index!(SLEW, "rise");
    const FALL: usize = param_index!(SLEW, "fall");
}

impl Module for Slew {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (rise_mod, fall_mod) = (io.param(Self::RISE), io.param(Self::FALL));
        let ([input], [out]) = io.split::<1, 1>();
        for (i, (out, &x)) in out.iter_mut().zip(input).enumerate() {
            if x.is_finite() {
                let rise = rise_mod.at_or(i, self.rise).max(SLEW.params[Self::RISE].min);
                let fall = fall_mod.at_or(i, self.fall).max(SLEW.params[Self::FALL].min);
                self.slew.tick(x, rise, fall);
            }
            *out = self.slew.value();
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::RISE => self.rise = value,
            Self::FALL => self.fall = value,
            _ => {}
        }
    }

    fn reset(&mut self) {
        self.slew.reset();
    }
}

/// The modules of this set, in the order the registry lists them
/// ([`crate::MODULE_SETS`]). A new module of the set goes here, and
/// nowhere else in the crate's lists. One per line, so two new modules
/// merge (CONTRIBUTING.md, Lists Git can merge).
#[rustfmt::skip]
pub(crate) static MODULES: &[&kudelma_core::ModuleDescriptor] = &[
    &AMP,
    &CONSTANT,
    &CLAMP,
    &SCALE,
    &REMAP,
    &SLEW,
];

#[cfg(test)]
mod tests;

#[cfg(test)]
mod shaping_tests;

#[cfg(test)]
mod slew_tests;
