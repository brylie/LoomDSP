//! Function (MT-MATH-02): one chosen function of A, and of B where it takes
//! two values (docs/design/logic-and-gate-tools.md, Function).

use kudelma_core::signal::hold_finite;
use kudelma_core::{
    Channels, Module, ModuleDescriptor, ModuleRole, Panel, ParamOptions, ParamSpec, PortDefault, PortIo, PortSpec,
    ProcessContext, SignalType, Widget, param_index,
};

/// The choice names, in the order of the `function` parameter's values.
const NAMES: &[&str] = &[
    "Power",
    "Root",
    "Exponential",
    "Logarithm",
    "Round",
    "Round down",
    "Round up",
    "Absolute",
    "Sign",
    "Minimum",
    "Maximum",
    "Mean",
    "Sine",
    "Cosine",
];

/// A B this close to 0 is read as 0: Root then gives 0, and the roundings
/// pass A, so no division by a tiny step makes a huge number.
const NEAR_ZERO: f64 = 1e-9;

/// The smallest A Logarithm reads, so ln never gives minus infinity.
const LOG_FLOOR: f64 = 1e-9;

/// `core.math.function`: one function of A and B, picked from a list.
pub static FUNCTION: ModuleDescriptor = ModuleDescriptor {
    id: "core.math.function",
    version: 1,
    name: "Function",
    category: "Math",
    family: kudelma_core::Family::LogicAndMath,
    description: "Applies one chosen function to A, and to B where it takes two values: power, root, exponential, logarithm, rounding, absolute value, sign, minimum, maximum, mean, sine, or cosine.",
    inputs: &[
        PortSpec {
            name: "a",
            label: "A",
            signal: SignalType::Modulation,
            description: "The value the function applies to. Sine and Cosine read it in cycles, as a phase.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "b",
            label: "B",
            signal: SignalType::Modulation,
            description: "The second value: the power, the root, the rounding step, or the other value. Not used by Exponential, Logarithm, Absolute, Sign, Sine, or Cosine.",
            default: PortDefault::Value(1.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
    ],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Modulation,
        description: "The function's value. It never reaches infinity.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[ParamSpec {
        name: "function",
        label: "Function",
        description: "Which function to apply. Power and Root keep A's sign. The roundings use B as their step.",
        min: 0.0,
        max: (NAMES.len() - 1) as f32,
        default: 0.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()
    .choices(NAMES)],
    role: ModuleRole::Dsp(|_| Box::new(Function { choice: Choice::Power })),
    panel: Panel::new(7, 3, &[Widget::select(0, 0, "function").wide(7)]),
    displays: &[],
    data: &[],
    roles: &[],
};

/// The functions, in the order of [`NAMES`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Choice {
    Power,
    Root,
    Exponential,
    Logarithm,
    Round,
    RoundDown,
    RoundUp,
    Absolute,
    Sign,
    Minimum,
    Maximum,
    Mean,
    Sine,
    Cosine,
}

impl Choice {
    /// Every choice, in the order of the parameter's values.
    pub(crate) const ALL: [Self; 14] = [
        Self::Power,
        Self::Root,
        Self::Exponential,
        Self::Logarithm,
        Self::Round,
        Self::RoundDown,
        Self::RoundUp,
        Self::Absolute,
        Self::Sign,
        Self::Minimum,
        Self::Maximum,
        Self::Mean,
        Self::Sine,
        Self::Cosine,
    ];

    /// The choice at a value of the `function` parameter. NaN gives Power.
    pub(crate) fn from_value(value: f32) -> Self {
        let index = (value.round().max(0.0) as usize).min(Self::ALL.len() - 1);
        Self::ALL[index]
    }

    /// True when the function reads B.
    #[cfg(test)]
    pub(crate) fn uses_b(self) -> bool {
        !matches!(
            self,
            Self::Exponential | Self::Logarithm | Self::Absolute | Self::Sign | Self::Sine | Self::Cosine
        )
    }

    /// The function at A and B, in `f64`. Not yet held finite.
    fn raw(self, a: f64, b: f64) -> f64 {
        match self {
            Self::Power => signed_power(a, b),
            Self::Root if b.abs() < NEAR_ZERO => 0.0,
            Self::Root => signed_power(a, b.recip()),
            Self::Exponential => a.exp(),
            // Not `max`: it would turn NaN into a number.
            Self::Logarithm => (if a < LOG_FLOOR { LOG_FLOOR } else { a }).ln(),
            Self::Round => step(a, b, f64::round),
            Self::RoundDown => step(a, b, f64::floor),
            Self::RoundUp => step(a, b, f64::ceil),
            Self::Absolute => a.abs(),
            Self::Sign => sign(a),
            Self::Minimum => a.min(b),
            Self::Maximum => a.max(b),
            Self::Mean => 0.5 * (a + b),
            Self::Sine => (std::f64::consts::TAU * a).sin(),
            Self::Cosine => (std::f64::consts::TAU * a).cos(),
        }
    }

    /// The function at A and B, rounded to `f32` and held finite (ADR-0037).
    /// A NaN input gives what IEEE gives.
    pub(crate) fn apply(self, a: f32, b: f32) -> f32 {
        let value = self.raw(f64::from(a), f64::from(b)) as f32;
        hold_finite(value)
    }
}

/// The sign of A: −1, 0, or 1, with 0 for both zeros. `f64::signum` gives
/// ±1 at ±0. NaN gives NaN.
fn sign(a: f64) -> f64 {
    if a == 0.0 { 0.0 } else { a.signum() }
}

/// sign(A) × |A|^exponent, so a bipolar A keeps its sign. A within
/// [`NEAR_ZERO`] of 0 with a negative exponent gives 0, the same guard as
/// Divide, so a signal crossing 0 never jumps to the largest number.
fn signed_power(a: f64, exponent: f64) -> f64 {
    if a.abs() < NEAR_ZERO && exponent < 0.0 {
        return 0.0;
    }
    sign(a) * a.abs().powf(exponent)
}

/// A rounded to a multiple of B's size by `round`; A itself when B is near 0.
fn step(a: f64, b: f64, round: fn(f64) -> f64) -> f64 {
    let size = b.abs();
    if size < NEAR_ZERO { a } else { round(a / size) * size }
}

/// Stateless: each output sample depends only on the inputs at that sample
/// and the chosen function.
struct Function {
    choice: Choice,
}

impl Function {
    const FUNCTION: usize = param_index!(FUNCTION, "function");
}

impl Module for Function {
    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let function = io.param(Self::FUNCTION);
        let ([a, b], [out]) = io.split::<2, 1>();
        for (i, ((out, &a), &b)) in out.iter_mut().zip(a).zip(b).enumerate() {
            *out = function.map_or(i, self.choice, Choice::from_value).apply(a, b);
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if index == Self::FUNCTION {
            self.choice = Choice::from_value(value);
        }
    }
}

#[cfg(test)]
mod tests;
