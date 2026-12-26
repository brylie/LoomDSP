//! Fractal Noise (MT-MOD-10): smooth random curves in layers, each twice as
//! fast and half as tall as the last (docs/design/living-systems.md). The
//! algorithm is `kudelma_dsp::gradient_noise::Fbm`.

use super::{Streams, seed_from, seed_param};
use kudelma_core::signal::EdgeDetector;
use kudelma_core::{
    Channels, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel, ParamOptions, ParamSpec, PortDefault, PortIo,
    PortRange, PortSpec, ProcessContext, SignalType, Widget, param_index,
};
use kudelma_dsp::gradient_noise::{Fbm, MOST_LAYERS};

/// `core.mod.fractal-noise` (MT-MOD-10).
pub static FRACTAL_NOISE: ModuleDescriptor = ModuleDescriptor {
    id: "core.mod.fractal-noise",
    version: 1,
    name: "Fractal Noise",
    category: "Modulation source",
    family: kudelma_core::Family::Modulation,
    description: "Smooth random curves in layers, each twice as fast and half as tall as the last. One layer drifts; \
                  several make a jagged ridge.",
    inputs: &[PortSpec {
        name: "reset",
        label: "Reset",
        signal: SignalType::Gate,
        description: "A rising edge goes back to the start of the curve, so it plays the same way again. With no cable, the transport's return to bar 1 resets it.",
        default: PortDefault::TransportReset,
        range: PortRange::Signal,
        channels: Channels::Downmix,
    }],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Modulation,
        description: "The curve, from -1 to 1. It passes 0 at the start and at each new random slope of the first \
                      layer.",
        default: PortDefault::Value(0.0),
        range: PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        ParamSpec {
            name: "rate",
            label: "Rate",
            description: "How many new random slopes the first layer takes per second. Each layer after it takes \
                          twice as many.",
            min: 0.01,
            max: 50.0,
            default: 0.5,
            unit: "Hz",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic(),
        ParamSpec {
            name: "layers",
            label: "Layers",
            description: "How many layers are added. One is a slow drift; more add faster, smaller wiggles on top.",
            min: 1.0,
            max: MOST_LAYERS as f32,
            default: 4.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer(),
        seed_param("Picks the curve. The same seed gives the same curve."),
    ],
    role: ModuleRole::Dsp(|config| Box::new(FractalNoise::new(config))),
    panel: Panel::new(
        6,
        3,
        &[Widget::knob(0, 0, "rate"), Widget::number(3, 0, "layers").wide(3)],
    ),
    displays: &[],
    data: &[],
    roles: &[],
};

/// Fractal Noise's streams: one lane, the seed word of its slopes.
pub(crate) const FRACTAL_NOISE_STREAMS: Streams = Streams::of(&FRACTAL_NOISE, 1);

/// State for `core.mod.fractal-noise`.
#[derive(Clone)]
struct FractalNoise {
    noise: Fbm,
    reset: EdgeDetector,
    rate: f32,
    layers: u32,
    sample_rate: f32,
    /// The knob's seed.
    seed: u32,
    /// The seed the slopes last came from, modulated or not.
    active: u32,
    /// The voice and side the slopes are for.
    channel: usize,
}

impl FractalNoise {
    const RATE: usize = param_index!(FRACTAL_NOISE, "rate");
    const LAYERS: usize = param_index!(FRACTAL_NOISE, "layers");
    const SEED: usize = param_index!(FRACTAL_NOISE, "seed");

    /// The curve's start, with every parameter at its default.
    fn new(config: &ModuleConfig) -> Self {
        Self {
            noise: Fbm::new(FRACTAL_NOISE_STREAMS.word(1, 0, 0)),
            reset: EdgeDetector::new(),
            rate: FRACTAL_NOISE.params[Self::RATE].default,
            layers: FRACTAL_NOISE.params[Self::LAYERS].default as u32,
            sample_rate: config.sample_rate,
            seed: 1,
            active: 1,
            channel: 0,
        }
    }

    /// Takes the slopes of `seed` for this voice and side.
    fn reseed(&mut self, seed: u32) {
        self.active = seed;
        self.noise.set_seed(FRACTAL_NOISE_STREAMS.word(seed, self.channel, 0));
    }
}

impl Module for FractalNoise {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let channel = (ctx.voice() - 1) * 2 + ctx.channel();
        if self.channel != channel {
            self.channel = channel;
            self.reseed(self.active);
        }
        let (rate, layers, seed) = (io.param(Self::RATE), io.param(Self::LAYERS), io.param(Self::SEED));
        let ([reset], [out]) = io.split::<1, 1>();
        let frame = 1.0 / f64::from(self.sample_rate);
        for i in 0..reset.len() {
            let next = seed.map_or(i, self.seed, seed_from);
            if next != self.active {
                self.reseed(next);
            }
            if self.reset.rising(reset[i]) {
                self.noise.reset();
            }
            let rate = f64::from(rate.at_or(i, self.rate).clamp(0.01, 50.0));
            let layers = layers.map_or(i, self.layers, |v| v.round().clamp(1.0, MOST_LAYERS as f32) as u32);
            out[i] = self.noise.tick(rate * frame, layers) as f32;
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::RATE => self.rate = value,
            Self::LAYERS => self.layers = value.round().clamp(1.0, MOST_LAYERS as f32) as u32,
            Self::SEED => {
                self.seed = seed_from(value);
                self.reseed(self.seed);
            }
            _ => {}
        }
    }

    /// Back to the start of the curve (live patching spec, rule 7).
    fn reset(&mut self) {
        self.reset.reset();
        self.noise.reset();
    }
}

#[cfg(test)]
mod tests;
