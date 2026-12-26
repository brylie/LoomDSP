//! `core.math.constant`: a fixed value, a plain number or a level in
//! decibels (MT-LEVEL-01, ADR-0109). Spec: `docs/design/p1-modules.md`,
//! Constant family.

use super::{CONSTANT_COLUMNS, DEFAULT_RANGE, WIDE_RANGES};
use kudelma_core::{
    Channels, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel, ParamOptions, ParamSpec, PortDefault, PortIo,
    PortSpec, ProcessContext, SignalType, Widget, param_index,
};
use kudelma_dsp::blend::{Law, MemberFade};
use kudelma_rt::Smoothed;

/// How long a change of unit fades, in seconds.
const UNIT_FADE: f32 = 0.005;

/// The place of Number in the Unit list.
const NUMBER: u32 = 0;

/// The place of Decibels in the Unit list.
const DECIBELS: u32 = 1;

/// `core.math.constant`: a fixed value in the unit chosen.
pub static CONSTANT: ModuleDescriptor = ModuleDescriptor {
    id: "core.math.constant",
    version: 1,
    name: "Constant",
    category: "Math",
    family: kudelma_core::Family::LogicAndMath,
    description: "Outputs a fixed value: a number, or a level in decibels (dB). Useful for gains, pitch offsets, gates, and testing.",
    inputs: &[],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Modulation,
        description: "The number set by Value, or the level as a factor: 0 dB is 1.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        ParamSpec {
            name: "unit",
            label: "Unit",
            description: "What the output is set in: a plain number, or a level in decibels.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Number", "Decibels"]),
        ParamSpec {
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
        .ranges(WIDE_RANGES, DEFAULT_RANGE)
        .shown_when("unit", &[NUMBER]),
        ParamSpec {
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
        .smooth(0.005)
        .shown_when("unit", &[DECIBELS]),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Constant::new(config))),
    // One plain value beside the output: drag it, click to type, and its
    // modulation shows as a bar (ADR-0094). Unit is set once, when the
    // Constant is placed, so it stands in the inspector only.
    panel: Panel::new(
        CONSTANT_COLUMNS,
        3,
        &[
            Widget::number(0, 0, "value").wide(CONSTANT_COLUMNS),
            Widget::number(0, 0, "level").wide(CONSTANT_COLUMNS),
        ],
    )
    .beside_ports(),
    displays: &[],
    data: &[],
    roles: &[],
};

/// State for `core.math.constant`.
#[derive(Clone)]
struct Constant {
    value: Smoothed,
    /// The level in dB. Smoothed in dB, so a turn sounds even.
    level: Smoothed,
    /// The unit set, a place in the Unit list.
    unit: usize,
    /// The fade between the results of the two units.
    fade: MemberFade,
}

/// A `unit` value as a place in the list. NaN gives Number.
#[inline]
fn unit_number(value: f32) -> usize {
    usize::from(value.round() >= DECIBELS as f32)
}

impl Constant {
    const UNIT: usize = param_index!(CONSTANT, "unit");
    const VALUE: usize = param_index!(CONSTANT, "value");
    const LEVEL: usize = param_index!(CONSTANT, "level");

    /// A Constant at its defaults.
    fn new(config: &ModuleConfig) -> Self {
        let rate = config.sample_rate;
        let smoothed = |index: usize| {
            let spec = &CONSTANT.params[index];
            Smoothed::new(spec.default, rate, spec.options.smooth_seconds)
        };
        let unit = unit_number(CONSTANT.params[Self::UNIT].default);
        Self {
            value: smoothed(Self::VALUE),
            level: smoothed(Self::LEVEL),
            unit,
            fade: MemberFade::new((UNIT_FADE * rate).round() as u32, unit),
        }
    }
}

impl Module for Constant {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (unit_p, value_p, level_p) = (io.param(Self::UNIT), io.param(Self::VALUE), io.param(Self::LEVEL));
        let ([], [out]) = io.split::<0, 1>();
        for (i, out) in out.iter_mut().enumerate() {
            // Both glide in either unit, so a hidden one is where it would
            // be when its unit comes back.
            let value = value_p.at_or(i, self.value.tick());
            let level = level_p.at_or(i, self.level.tick());
            let result = |unit: usize| {
                if unit == DECIBELS as usize {
                    kudelma_dsp::decibels::db_to_gain(level)
                } else {
                    value
                }
            };
            let blend = self
                .fade
                .tick_with(unit_p.map_or(i, self.unit, unit_number), Law::Linear);
            *out = if blend.from == blend.to {
                result(blend.to)
            } else {
                blend.gain_from * result(blend.from) + blend.gain_to * result(blend.to)
            };
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::UNIT => self.unit = unit_number(value),
            Self::VALUE => self.value.set_target(value),
            Self::LEVEL => self.level.set_target(value),
            _ => {}
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        match index {
            Self::VALUE => self.value.gliding(),
            Self::LEVEL => self.level.gliding(),
            _ => None,
        }
    }

    fn reset(&mut self) {
        let (value, level) = (self.value.target(), self.level.target());
        self.value.reset(value);
        self.level.reset(level);
        self.fade.reset(self.unit);
    }
}

#[cfg(test)]
mod tests;
