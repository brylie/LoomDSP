//! Math building blocks (FR-LIB-05).
//!
//! Unconnected inputs fall back to a sensible default (0 for add, 1 for
//! multiply and divide), so a module is useful with only one cable.

use kudelma_core::signal::hold_finite;
use kudelma_core::{
    Channels, DisplayFormat, DisplayKind, DisplayRange, DisplaySpec, FaceDraw, FaceKind, FaceSpec, Handle, LineForm,
    Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel, ParamOptions, ParamRange, ParamSpec, PortDefault,
    PortIo, PortSpec, ProcessContext, Ruler, RulerUnit, SignalType, TraceDraw, TraceLine, Widget, param_index,
};

/// The grid columns a number line face takes: the tile's own minimum, so
/// it grows no tile past it (module-faces.md, A face on a tile).
pub(crate) const LINE_COLUMNS: u8 = 11;
/// The grid rows of a number line with one axis.
pub(crate) const LINE_ROWS: u8 = 3;
/// Width of the one plain value on Constant, Level Constant, and Pitch
/// Constant, in grid units: room for the widest, "-60.0 dB" and "-46.50 st".
pub(crate) const CONSTANT_COLUMNS: u8 = 6;
/// A number line face's spec: no mode and no read, by default.
pub(crate) const fn line_face(handles: &'static [Handle], form: LineForm) -> FaceSpec {
    FaceSpec {
        kind: FaceKind::NumberLine,
        handles,
        reads: &[],
        mode: None,
        draws: FaceDraw::NumberLine { form },
    }
}
use kudelma_rt::Smoothed;

mod function;

pub use function::FUNCTION;

/// The control ranges of a value that can reach 10: Constant's `value`,
/// Clamp's `low` and `high`, Remap's four ends, and Random's two ends
/// (`docs/design/control-ranges.md`). Scale's list is this one with
/// -0.01 to 0.01 in front ([`crate::level::SCALE_RANGES`]). From the
/// smallest up, so a value saved with no range, outside the default, loads
/// on the first listed range that holds it. A player picks one per module
/// in the inspector. It limits the knob, not the signal on a cable.
pub const WIDE_RANGES: &[ParamRange] = &[
    ParamRange::new(-0.1, 0.1),
    ParamRange::new(-1.0, 1.0),
    ParamRange::new(0.0, 1.0),
    ParamRange::new(-5.0, 5.0),
    ParamRange::new(0.0, 5.0),
    ParamRange::new(-10.0, 10.0),
    ParamRange::new(0.0, 10.0),
];

/// The range a new Constant, Depth and Offset, Clamp, Remap, or Random starts with:
/// safe, and fits pitch and audio (control-ranges.md, Open points).
pub const DEFAULT_RANGE: ParamRange = ParamRange::new(-1.0, 1.0);

/// `core.math.add`: `a + b`, with no parameter (ADR-0072).
pub static ADD: ModuleDescriptor = ModuleDescriptor {
    id: "core.math.add",
    version: 1,
    name: "Add",
    category: "Math",
    family: kudelma_core::Family::LogicAndMath,
    description: "Adds two signals. To add a fixed amount, use Depth and Offset's offset or a Constant.",
    inputs: &[
        PortSpec {
            name: "a",
            label: "A",
            signal: SignalType::Modulation,
            description: "The first signal to add.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "b",
            label: "B",
            signal: SignalType::Modulation,
            description: "The second signal to add.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
    ],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Modulation,
        description: "A plus B.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[],
    role: ModuleRole::Dsp(|_| Box::new(Add)),
    panel: Panel::new(11, 3, &[Widget::face(0, 0, 11, 3, &ADD_FACE)]),
    displays: &[],
    data: &[],
    roles: &[],
};

/// Add's face: walking from 0 along A, then B. It has no parameter, so no
/// handle (module-faces.md, the number line).
static ADD_FACE: FaceSpec = line_face(
    &[],
    LineForm::Walk {
        a: "a",
        b: "b",
        negate_b: false,
        output: "out",
    },
);

/// Stateless: each output sample depends only on the inputs at that sample.
struct Add;

impl Module for Add {
    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let ([a, b], [out]) = io.split::<2, 1>();
        for ((out, &a), &b) in out.iter_mut().zip(a).zip(b) {
            *out = if a.is_finite() && b.is_finite() {
                hold_finite(a + b)
            } else {
                a + b
            };
        }
    }
}

/// `core.math.multiply`: `a * b`, with no parameter (ADR-0072). An unconnected
/// `b` counts as 1.
pub static MUL: ModuleDescriptor = ModuleDescriptor {
    id: "core.math.multiply",
    version: 1,
    name: "Multiply",
    category: "Math",
    family: kudelma_core::Family::LogicAndMath,
    description: "Multiplies two signals, for ring modulation or to shape one signal by another. For loudness use Amplifier; to scale by a fixed amount use Depth and Offset, or set an assignment's depth.",
    inputs: &[
        PortSpec {
            name: "a",
            label: "A",
            signal: SignalType::Audio,
            description: "The first signal.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "b",
            label: "B",
            signal: SignalType::Modulation,
            description: "The second signal. Reads 1 while no cable is connected, so A passes unchanged.",
            default: PortDefault::Value(1.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
    ],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Audio,
        description: "A times B.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[],
    role: ModuleRole::Dsp(|_| Box::new(Mul)),
    // The time trace fills the tile: it has no parameters, and the face
    // shows B shaping A, which its ports cannot (module-faces.md, The time
    // trace).
    panel: Panel::new(11, 5, &[Widget::face(0, 0, 11, 5, &MUL_FACE)]),
    displays: &[],
    data: &[],
    roles: &[],
};

/// Multiply's time trace: A faint, B dashed on the same scale, and their
/// product bright, each an envelope band at audio rate, so the shape B
/// cuts into A shows over time (module-faces.md, The time trace).
static MUL_FACE: FaceSpec = FaceSpec {
    kind: FaceKind::TimeTrace,
    handles: &[],
    reads: &[],
    mode: None,
    draws: FaceDraw::TimeTrace(TraceDraw {
        lines: &[
            TraceLine::input("a"),
            TraceLine::threshold("b"),
            TraceLine::output("out"),
        ],
        range: None,
        marks: kudelma_core::no_marks,
    }),
};

/// Stateless: each output sample depends only on the inputs at that sample.
struct Mul;

impl Module for Mul {
    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let ([a, b], [out]) = io.split::<2, 1>();
        for ((out, &a), &b) in out.iter_mut().zip(a).zip(b) {
            *out = if a.is_finite() && b.is_finite() {
                hold_finite(a * b)
            } else {
                a * b
            };
        }
    }
}

/// `core.math.subtract`: `a - b`.
pub static SUB: ModuleDescriptor = ModuleDescriptor {
    id: "core.math.subtract",
    version: 1,
    name: "Subtract",
    category: "Math",
    family: kudelma_core::Family::LogicAndMath,
    description: "Subtracts signal B from signal A.",
    inputs: &[
        PortSpec {
            name: "a",
            label: "A",
            signal: SignalType::Modulation,
            description: "The signal to subtract from.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "b",
            label: "B",
            signal: SignalType::Modulation,
            description: "The signal to subtract.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
    ],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Modulation,
        description: "A minus B.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[],
    role: ModuleRole::Dsp(|_| Box::new(Sub)),
    panel: Panel::new(11, 3, &[Widget::face(0, 0, 11, 3, &SUB_FACE)]),
    displays: &[],
    data: &[],
    roles: &[],
};

/// Subtract's face: A, then B walked back, to the output. It has no
/// parameter, so no handle.
static SUB_FACE: FaceSpec = line_face(
    &[],
    LineForm::Walk {
        a: "a",
        b: "b",
        negate_b: true,
        output: "out",
    },
);

/// Stateless: each output sample depends only on the inputs at that sample.
struct Sub;

impl Module for Sub {
    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let ([a, b], [out]) = io.split::<2, 1>();
        for ((out, &a), &b) in out.iter_mut().zip(a).zip(b) {
            *out = if a.is_finite() && b.is_finite() {
                hold_finite(a - b)
            } else {
                a - b
            };
        }
    }
}

/// Divisors with a magnitude at or below this give 0, not infinity.
const DIVISOR_FLOOR: f32 = 1e-9;

/// `core.math.divide`: `a / b`. An unconnected `b` counts as 1, and a `b` near
/// zero gives 0, because cables are never clipped (ADR-0007) and infinity
/// would reach every module downstream.
pub static DIV: ModuleDescriptor = ModuleDescriptor {
    id: "core.math.divide",
    version: 1,
    name: "Divide",
    category: "Math",
    family: kudelma_core::Family::LogicAndMath,
    description: "Divides signal A by signal B. Outputs 0 while B is near zero.",
    inputs: &[
        PortSpec {
            name: "a",
            label: "A",
            signal: SignalType::Modulation,
            description: "The signal to divide.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "b",
            label: "B",
            signal: SignalType::Modulation,
            description: "The divisor. Reads 1 while no cable is connected.",
            default: PortDefault::Value(1.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
    ],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Modulation,
        description: "A divided by B, or 0 while B is within 1e-9 of zero.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[],
    role: ModuleRole::Dsp(|_| Box::<Div>::default()),
    panel: Panel::new(11, 4, &[Widget::face(0, 0, 11, 4, &DIV_FACE)]),
    displays: &[
        DisplaySpec {
            name: "guards",
            label: "Guards",
            description: "How many times B came within 1e-9 of zero, so the output was 0 (left side on a stereo cable).",
            kind: DisplayKind::Level,
            range: COUNT_RANGE,
            text: None,
        },
        DisplaySpec {
            name: "clips",
            label: "Clips",
            description: "How many times a result was too large and was held at the largest value (left side on a stereo cable).",
            kind: DisplayKind::Level,
            range: COUNT_RANGE,
            text: None,
        },
    ],
    data: &[],
    roles: &[],
};

/// Divide's face: A, B, and the output on one axis, a line at zero, and
/// its two counts (module-faces.md, Divide near zero).
static DIV_FACE: FaceSpec = FaceSpec {
    reads: &["guards", "clips"],
    ..line_face(
        &[],
        LineForm::Quotient {
            a: "a",
            b: "b",
            output: "out",
        },
    )
};

/// The most a count of Divide's reaches: an `f32` display value holds every
/// whole number up to it exactly (module-faces.md, How the counts are kept).
pub const COUNT_CAP: u32 = 9_999_999;

/// A count's display range: from 0 to the cap, as a whole number.
const COUNT_RANGE: DisplayRange = DisplayRange {
    min: 0.0,
    max: COUNT_CAP as f32,
    unit: "",
    format: kudelma_core::DisplayFormat::Number { decimals: 0 },
};

/// Divide's state: its two counts, and whether the last sample was inside
/// the guard or clipping, so each event counts once (module-faces.md,
/// Divide near zero). A NaN or infinity on an input never stays in it.
#[derive(Clone, Default)]
struct Div {
    /// Times B came within the guard.
    guards: u32,
    /// Times a result started to clip.
    clips: u32,
    /// True when B was within the guard on the last sample.
    guarding: bool,
    /// True when the last sample's result was held at the largest value.
    clipping: bool,
}

impl Div {
    /// The index of `guards` among the display values.
    const GUARDS: usize = 0;
    /// The index of `clips` among the display values.
    const CLIPS: usize = 1;
}

impl Module for Div {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let ([a, b], [out]) = io.split::<2, 1>();
        for ((out, &a), &b) in out.iter_mut().zip(a).zip(b) {
            let guarding = b.abs() <= DIVISOR_FLOOR;
            let mut clipping = false;
            *out = if guarding {
                0.0
            } else if a.is_finite() {
                // A huge value over a small one overflows. Give the largest
                // finite value, not infinity. Nothing smaller changes.
                let quotient = a / b;
                // Too large to store: a NaN B is no clip (#947 fixes, item
                // 13).
                clipping = quotient.is_infinite();
                hold_finite(quotient)
            } else {
                a / b
            };
            // An event counts once, when it starts.
            if guarding && !self.guarding {
                self.guards = (self.guards + 1).min(COUNT_CAP);
            }
            if clipping && !self.clipping {
                self.clips = (self.clips + 1).min(COUNT_CAP);
            }
            (self.guarding, self.clipping) = (guarding, clipping);
        }
    }

    fn displays(&self, values: &mut [f32]) {
        values[Self::GUARDS] = self.guards as f32;
        values[Self::CLIPS] = self.clips as f32;
    }

    /// Clears the counts, as a new engine starts them.
    fn reset(&mut self) {
        *self = Self::default();
    }
}

/// `core.math.constant`: a fixed value, set by a parameter.
pub static CONSTANT: ModuleDescriptor = ModuleDescriptor {
    id: "core.math.constant",
    version: 1,
    name: "Constant",
    category: "Math",
    family: kudelma_core::Family::LogicAndMath,
    description: "Outputs a constant value. Useful for pitch offsets, gates, and testing.",
    inputs: &[],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Modulation,
        description: "The value set by the parameter.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[ParamSpec {
        name: "value",
        label: "Value",
        description: "The number the output holds.",
        min: -10.0,
        max: 10.0,
        default: 0.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .signed()
    .smooth(0.005)
    .ranges(WIDE_RANGES, DEFAULT_RANGE)],
    role: ModuleRole::Dsp(|config: &ModuleConfig| {
        Box::new(Constant {
            value: Smoothed::new(
                0.0,
                config.sample_rate,
                CONSTANT.params[Constant::VALUE].options.smooth_seconds,
            ),
        })
    }),
    // One plain value beside the output: drag it, click to type, and its
    // modulation shows as a bar (ADR-0094).
    panel: Panel::new(
        CONSTANT_COLUMNS,
        3,
        &[Widget::number(0, 0, "value").wide(CONSTANT_COLUMNS)],
    )
    .beside_ports(),
    displays: &[],
    data: &[],
    roles: &[],
};

#[derive(Clone)]
struct Constant {
    value: Smoothed,
}

impl Constant {
    const VALUE: usize = param_index!(CONSTANT, "value");
}

impl Module for Constant {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let param = io.param(Self::VALUE);
        let ([], [out]) = io.split::<0, 1>();
        for (i, out) in out.iter_mut().enumerate() {
            *out = param.at_or(i, self.value.tick());
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if index == Self::VALUE {
            self.value.set_target(value);
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        if index == Self::VALUE {
            self.value.gliding()
        } else {
            None
        }
    }

    fn reset(&mut self) {
        let target = self.value.target();
        self.value.reset(target);
    }
}

/// Lowest level in decibels. A level of 0 gives this, never minus infinity.
const CONVERT_FLOOR_DB: f32 = -120.0;
/// Highest decibel value converted, so a huge input cannot make infinity.
const CONVERT_CEIL_DB: f32 = 120.0;
/// Lowest frequency converted to a pitch, in Hz. Inputs at or below 0 Hz use it.
const CONVERT_FLOOR_HZ: f32 = 0.001;
/// Highest frequency converted to a pitch, in Hz.
const CONVERT_CEIL_HZ: f32 = 1.0e9;
/// Highest pitch converted to Hz, so a huge input cannot make infinity.
const CONVERT_CEIL_PITCH: f32 = 1.0;

/// `core.math.convert` (MT-MATH-03): converts one unit to another.
pub static CONVERT: ModuleDescriptor = ModuleDescriptor {
    id: "core.math.convert",
    version: 1,
    name: "Convert",
    category: "Math",
    family: kudelma_core::Family::LogicAndMath,
    description: "Converts between decibels and level, and between pitch and frequency in Hz.",
    inputs: &[PortSpec {
        name: "in",
        label: "In",
        signal: SignalType::Modulation,
        description: "The value to convert.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Modulation,
        description: "The converted value.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[ParamSpec {
        name: "mode",
        label: "Mode",
        description: "Which conversion to do: dB to level, level to dB, pitch to Hz, or Hz to pitch.",
        min: 0.0,
        max: 3.0,
        default: 0.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()
    .choices(&["dB to level", "Level to dB", "Pitch to Hz", "Hz to pitch"])],
    role: ModuleRole::Dsp(|_| Box::new(Convert { mode: 0 })),
    // The list under its face.
    panel: Panel::new(
        11,
        6,
        &[
            Widget::face(0, 0, 11, 3, &CONVERT_FACE),
            Widget::select(2, 3, "mode").wide(7),
        ],
    ),
    displays: &[],
    data: &[],
    roles: &[],
};

/// Convert's face: the input on a ruler in its mode's unit above, the
/// output on that ruler's image below (module-faces.md, G26).
static CONVERT_FACE: FaceSpec = FaceSpec {
    mode: Some("mode"),
    ..line_face(
        &[],
        LineForm::Convert {
            input: "in",
            output: "out",
            rulers: convert_rulers,
            map: |params, x| convert(convert_mode(params), x),
        },
    )
};

/// Pitch -0.5 to 0.5, the pitch port's own range, as Hz about middle C.
const PITCH_RULER_HZ: [f32; 2] = [8.175_799, 8_372.018];

/// Convert's mode from its parameters.
fn convert_mode(params: &[f32]) -> u8 {
    params
        .get(Convert::MODE)
        .map_or(0, |mode| mode.round().clamp(0.0, 3.0) as u8)
}

/// Each mode's input ruler, and the unit of the output ruler that is its
/// image: behaviour constants of the face, since the ports' ranges say
/// nothing of the units (navigator, #947 plan, question 2). The level
/// ruler runs 0 to 1, and so the dB ruler -60 to 0 dB (question 13).
fn convert_rulers(params: &[f32]) -> (Ruler, RulerUnit) {
    let (range, unit, out) = match convert_mode(params) {
        0 => ([-60.0, 0.0], RulerUnit::Decibels, RulerUnit::Value),
        1 => ([0.001, 1.0], RulerUnit::Value, RulerUnit::Decibels),
        2 => ([-0.5, 0.5], RulerUnit::Pitch, RulerUnit::Hertz),
        _ => (PITCH_RULER_HZ, RulerUnit::Hertz, RulerUnit::Pitch),
    };
    (Ruler { range, unit }, out)
}

/// Converts one value in `mode`. Never gives infinity or NaN for a finite
/// input. A NaN input stays NaN. The module and its face share it, so the
/// face's output ruler is the module's own conversion.
fn convert(mode: u8, x: f32) -> f32 {
    match mode {
        0 => kudelma_dsp::decibels::db_to_gain(x.clamp(CONVERT_FLOOR_DB, CONVERT_CEIL_DB)),
        1 => kudelma_dsp::decibels::gain_to_db(x.abs()).clamp(CONVERT_FLOOR_DB, CONVERT_CEIL_DB),
        // Not `min`: it would turn NaN into a number.
        2 => kudelma_core::signal::pitch::to_hz(if x > CONVERT_CEIL_PITCH { CONVERT_CEIL_PITCH } else { x }),
        _ => kudelma_core::signal::pitch::from_hz(x.clamp(CONVERT_FLOOR_HZ, CONVERT_CEIL_HZ)),
    }
}

struct Convert {
    mode: u8,
}

impl Convert {
    const MODE: usize = param_index!(CONVERT, "mode");

    /// Converts one value in the current mode.
    fn convert(&self, x: f32) -> f32 {
        convert(self.mode, x)
    }
}

impl Module for Convert {
    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let ([input], [out]) = io.split::<1, 1>();
        for (out, &x) in out.iter_mut().zip(input) {
            *out = self.convert(x);
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if index == Self::MODE {
            self.mode = value.round().clamp(0.0, 3.0) as u8;
        }
    }
}

/// `core.pitch.constant` (MT-LEVEL-01): a fixed pitch, set in semitones.
pub static PITCH_CONSTANT: ModuleDescriptor = ModuleDescriptor {
    id: "core.pitch.constant",
    version: 1,
    name: "Pitch Constant",
    category: "Pitch",
    family: kudelma_core::Family::NotesAndPitch,
    description: "Outputs a fixed pitch, set in semitones from middle C.",
    inputs: &[],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Pitch,
        description: "The pitch, at 0.1 per octave.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[ParamSpec {
        name: "semitones",
        label: "Semitones",
        description: "How far from middle C the pitch is. 12 is one octave up.",
        min: -48.0,
        max: 48.0,
        default: 0.0,
        unit: "st",
        options: ParamOptions::DEFAULT,
    }
    .signed()
    .arc_from_minimum()
    .smooth(0.005)],
    role: ModuleRole::Dsp(|config| {
        Box::new(PitchConstant {
            semitones: Smoothed::new(
                0.0,
                config.sample_rate,
                PITCH_CONSTANT.params[PitchConstant::SEMITONES].options.smooth_seconds,
            ),
            out: 0.0,
        })
    }),
    // Its value, and beside it the note that value gives. The two fill the
    // tile's width, so they stand under the output, not beside it.
    panel: Panel::new(
        CONSTANT_COLUMNS * 2,
        3,
        &[
            Widget::number(0, 0, "semitones").wide(CONSTANT_COLUMNS),
            Widget::readout(CONSTANT_COLUMNS, 0, CONSTANT_COLUMNS, "note"),
        ],
    ),
    displays: &[DisplaySpec {
        name: "note",
        label: "Note",
        description: "The pitch at the output, as a note name and how far it is from that note.",
        kind: DisplayKind::Level,
        range: DisplayRange {
            min: -0.4,
            max: 0.4,
            unit: "",
            format: DisplayFormat::Note,
        },
        text: None,
    }],
    data: &[],
    roles: &[],
};

#[derive(Clone)]
struct PitchConstant {
    semitones: Smoothed,
    /// The last pitch it gave.
    out: f32,
}

impl PitchConstant {
    const SEMITONES: usize = param_index!(PITCH_CONSTANT, "semitones");
    const NOTE_DISPLAY: usize = kudelma_core::display_index!(PITCH_CONSTANT, "note");
}

impl Module for PitchConstant {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let param = io.param(Self::SEMITONES);
        let ([], [out]) = io.split::<0, 1>();
        for (i, out) in out.iter_mut().enumerate() {
            let semitones = param.at_or(i, self.semitones.tick());
            // 0.1 per octave, so 12 semitones are 0.1.
            *out = semitones / 120.0;
            self.out = *out;
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if index == Self::SEMITONES {
            self.semitones.set_target(value);
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        if index == Self::SEMITONES {
            self.semitones.gliding()
        } else {
            None
        }
    }

    fn displays(&self, values: &mut [f32]) {
        values[Self::NOTE_DISPLAY] = self.out;
    }

    fn reset(&mut self) {
        let target = self.semitones.target();
        self.semitones.reset(target);
    }
}

/// The modules of this set, in the order the registry lists them
/// ([`crate::MODULE_SETS`]). A new module of the set goes here, and
/// nowhere else in the crate's lists. One per line, so two new modules
/// merge (CONTRIBUTING.md, Lists Git can merge).
#[rustfmt::skip]
pub(crate) static MODULES: &[&kudelma_core::ModuleDescriptor] = &[
    &ADD,
    &MUL,
    &SUB,
    &DIV,
    &CONSTANT,
    &PITCH_CONSTANT,
    &CONVERT,
    &FUNCTION,
];

#[cfg(test)]
mod convert_tests;

#[cfg(test)]
mod arithmetic_tests;

#[cfg(test)]
mod pitch_constant_tests;
