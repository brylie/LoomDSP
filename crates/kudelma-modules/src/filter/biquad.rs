//! `core.filter.biquad`: the Biquad (MT-FILTER-11), a two-pole, two-zero
//! filter set by its five coefficients. Spec: `docs/design/filters.md`,
//! Biquad, rules 46 to 50. The algorithm is [`kudelma_dsp::filter::biquad`].

use kudelma_core::{
    Channels, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel,
    PanelRead, ParamOptions, ParamSpec, PortDefault, PortIo, PortRange, PortSpec, ProcessContext, SignalType, Widget,
    param_index,
};
use kudelma_dsp::filter::biquad::{Biquad as Filter, Coefficients};
use kudelma_rt::Smoothed;

/// How long the knobs glide (rule 49).
const GLIDE_SECONDS: f32 = 0.01;

/// A coefficient's input jack, which adds to it.
const fn coefficient_input(name: &'static str, label: &'static str, description: &'static str) -> PortSpec {
    PortSpec {
        name,
        label,
        signal: SignalType::Modulation,
        description,
        default: PortDefault::Value(0.0),
        range: PortRange::Signal,
        channels: Channels::Downmix,
    }
}

/// A coefficient's knob: a plain number.
const fn coefficient(
    name: &'static str,
    label: &'static str,
    description: &'static str,
    limit: f32,
    default: f32,
) -> ParamSpec {
    ParamSpec {
        name,
        label,
        description,
        min: -limit,
        max: limit,
        default,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .typed(4)
    .signed()
    .smooth(GLIDE_SECONDS)
}

/// `core.filter.biquad`.
pub static BIQUAD: ModuleDescriptor = ModuleDescriptor {
    id: "core.filter.biquad",
    version: 1,
    name: "Biquad",
    category: "Filter",
    family: kudelma_core::Family::FiltersAndEffects,
    description: "A general two-pole, two-zero filter set by its five coefficients, for filters you design yourself or read from a book.",
    inputs: &[
        PortSpec {
            name: "in",
            label: "In",
            signal: SignalType::Audio,
            description: "The audio to filter.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::PerChannel,
        },
        coefficient_input(
            "forward0",
            "Forward 0",
            "Adds to Forward 0 (b0). Not smoothed, so it can move at audio rate.",
        ),
        coefficient_input(
            "forward1",
            "Forward 1",
            "Adds to Forward 1 (b1). Not smoothed, so it can move at audio rate.",
        ),
        coefficient_input(
            "forward2",
            "Forward 2",
            "Adds to Forward 2 (b2). Not smoothed, so it can move at audio rate.",
        ),
        coefficient_input(
            "back1",
            "Back 1",
            "Adds to Back 1 (a1). Not smoothed, so it can move at audio rate.",
        ),
        coefficient_input(
            "back2",
            "Back 2",
            "Adds to Back 2 (a2). Not smoothed, so it can move at audio rate.",
        ),
    ],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Audio,
        description: "The filtered audio.",
        default: PortDefault::Value(0.0),
        range: PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        coefficient(
            "forward0",
            "Forward 0",
            "b0 in the formula: how much of the input passes now.",
            4.0,
            1.0,
        ),
        coefficient(
            "forward1",
            "Forward 1",
            "b1 in the formula: how much of the input one sample ago.",
            4.0,
            0.0,
        ),
        coefficient(
            "forward2",
            "Forward 2",
            "b2 in the formula: how much of the input two samples ago.",
            4.0,
            0.0,
        ),
        coefficient(
            "back1",
            "Back 1",
            "a1 in the formula, subtracted: how much of the output one sample ago.",
            2.0,
            0.0,
        ),
        coefficient(
            "back2",
            "Back 2",
            "a2 in the formula, subtracted: how much of the output two samples ago.",
            1.0,
            0.0,
        ),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Biquad::new(config))),
    panel: Panel::new(
        15,
        6,
        &[
            Widget::number(0, 0, "forward0"),
            Widget::number(5, 0, "forward1"),
            Widget::number(10, 0, "forward2"),
            Widget::number(5, 3, "back1"),
            Widget::number(10, 3, "back2"),
        ],
    )
    .spoken(spoken_line),
    displays: &[DisplaySpec {
        name: "held",
        label: "Held stable",
        description: "1 while the poles are held inside the unit circle (rule 47).",
        kind: DisplayKind::Level,
        range: DisplayRange::UNIT,
        text: None,
    }],
    data: &[],
    roles: &[],
};

/// "Biquad, low-pass shape, poles at radius 0.95." (rule 50), with "Held
/// stable." added while the clamp is active.
fn spoken_line(read: &PanelRead<'_>) -> String {
    let coefficients = knob_coefficients(read.params);
    let shape = coefficients.shape().words();
    let radius = coefficients.pole_radius();
    let held = if read.displays.first().is_some_and(|&held| held >= 0.5) || coefficients.is_held() {
        " Held stable."
    } else {
        ""
    };
    format!("Biquad, {shape} shape, poles at radius {radius:.2}.{held}")
}

/// The coefficients the knobs alone set.
fn knob_coefficients(params: &[f32]) -> Coefficients {
    let p = |index: usize| params.get(index).copied().unwrap_or(BIQUAD.params[index].default);
    Coefficients::new(
        [p(Biquad::FORWARD0), p(Biquad::FORWARD1), p(Biquad::FORWARD2)],
        [p(Biquad::BACK1), p(Biquad::BACK2)],
    )
}

/// A knob plus its jack, held to the knob's range, so the gain stays
/// bounded (rule 47).
#[inline]
fn within(index: usize, value: f32) -> f32 {
    let spec = &BIQUAD.params[index];
    if value.is_nan() {
        spec.default
    } else {
        value.clamp(spec.min, spec.max)
    }
}

/// State for `core.filter.biquad`: one channel.
#[derive(Clone)]
struct Biquad {
    filter: Filter,
    /// The knobs, gliding (rule 49).
    knobs: [Smoothed; 5],
    /// Whether the clamp acted in the last block.
    held: bool,
}

impl Biquad {
    const FORWARD0: usize = param_index!(BIQUAD, "forward0");
    const FORWARD1: usize = param_index!(BIQUAD, "forward1");
    const FORWARD2: usize = param_index!(BIQUAD, "forward2");
    const BACK1: usize = param_index!(BIQUAD, "back1");
    const BACK2: usize = param_index!(BIQUAD, "back2");

    /// The parameters in the order of `knobs`.
    const ORDER: [usize; 5] = [Self::FORWARD0, Self::FORWARD1, Self::FORWARD2, Self::BACK1, Self::BACK2];

    fn new(config: &ModuleConfig) -> Self {
        let rate = config.sample_rate;
        Self {
            filter: Filter::new(),
            knobs: Self::ORDER.map(|index| Smoothed::new(BIQUAD.params[index].default, rate, GLIDE_SECONDS)),
            held: false,
        }
    }
}

impl Module for Biquad {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        let Some(other) = other.as_any().downcast_ref::<Self>() else {
            return false;
        };
        *self = other.clone();
        true
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let params = Self::ORDER.map(|index| io.param(index));
        // `split` binds by position: `in`, the five coefficients in the
        // order of `ORDER`, then `out`.
        let ([input, forward0, forward1, forward2, back1, back2], [out]) = io.split::<6, 1>();
        let jacks = [forward0, forward1, forward2, back1, back2];
        let mut held = false;
        for i in 0..input.len() {
            let x = kudelma_dsp::guard(input[i]);
            let mut values = [0.0; 5];
            for (k, value) in values.iter_mut().enumerate() {
                let knob = params[k].at_or(i, self.knobs[k].tick());
                *value = within(Self::ORDER[k], knob + jacks[k][i]);
            }
            let coefficients = Coefficients::new([values[0], values[1], values[2]], [values[3], values[4]]);
            held |= coefficients.is_held();
            out[i] = self.filter.tick(x, coefficients);
        }
        self.held = held;
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if let Some(k) = Self::ORDER.iter().position(|&i| i == index) {
            self.knobs[k].set_target(value);
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        let k = Self::ORDER.iter().position(|&i| i == index)?;
        self.knobs[k].gliding()
    }

    /// Clears the filter and snaps the knobs to their targets.
    fn reset(&mut self) {
        self.filter.reset();
        for knob in &mut self.knobs {
            knob.reset(knob.target());
        }
        self.held = false;
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = if self.held { 1.0 } else { 0.0 };
    }
}

#[cfg(test)]
mod tests;
