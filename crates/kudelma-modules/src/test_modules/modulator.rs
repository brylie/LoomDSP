//! `test.modulator`: a module that fills the Modulator role, for slot tests
//! that need a second Modulator part beside the LFO (sub-patches.md, Slots).

use super::*;
use crate::math;
use kudelma_core::{output_index, param_index};

/// Fills the Modulator role: a level, plus a ramp at a rate.
pub static MODULATOR: ModuleDescriptor = ModuleDescriptor {
    id: "test.modulator",
    version: 1,
    name: "Test modulator",
    category: "Test",
    family: kudelma_core::Family::Modulation,
    description: "Writes its level plus a ramp from 0 to 1 at its rate, so at rate 0 it writes a constant.",
    inputs: &[],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        description: "The level plus the ramp.",
        signal: SignalType::Modulation,
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        ParamSpec {
            name: "rate",
            label: "Rate",
            description: "How many times a second the ramp rises, from 0 to 20.",
            min: 0.0,
            max: 20.0,
            default: 0.0,
            unit: "Hz",
            options: ParamOptions::DEFAULT,
        },
        ParamSpec {
            name: "level",
            label: "Level",
            description: "The value the ramp starts from.",
            min: -10.0,
            max: 10.0,
            default: 0.5,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .ranges(math::WIDE_RANGES, math::DEFAULT_RANGE)
        .signed(),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Modulator::new(config.sample_rate))),
    panel: Panel::new(6, 4, &[Widget::knob(0, 0, "rate"), Widget::knob(3, 0, "level")]),
    displays: &[],
    data: &[],
    roles: &[FillsRole::of(&roles::MODULATOR)],
};

/// State for [`MODULATOR`].
#[derive(Debug, Clone)]
struct Modulator {
    sample_rate: f32,
    rate: f32,
    level: f32,
    /// The ramp, from 0 to 1.
    phase: f32,
}

impl Modulator {
    const RATE: usize = param_index!(MODULATOR, "rate");
    const LEVEL: usize = param_index!(MODULATOR, "level");
    const OUT: usize = output_index!(MODULATOR, "out");

    /// A modulator at its defaults.
    fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            rate: 0.0,
            level: 0.5,
            phase: 0.0,
        }
    }
}

impl Module for Modulator {
    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let step = self.rate / self.sample_rate;
        for value in io.output(Self::OUT) {
            *value = self.level + self.phase;
            self.phase = (self.phase + step).fract();
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::RATE => self.rate = value,
            Self::LEVEL => self.level = value,
            _ => {}
        }
    }

    fn reset(&mut self) {
        self.phase = 0.0;
    }

    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }
}
