//! Coupled Phases (MT-PHASE-10): four phases at their own rates that pull
//! one another into step each time one of them wraps
//! (docs/design/living-systems.md). The algorithm is
//! `kudelma_dsp::systems::pulse_coupled`, after Mirollo and Strogatz (1990).

use crate::rand::{Streams, seed_from, seed_param};
use kudelma_core::signal::{EdgeDetector, trigger};
use kudelma_core::{
    BlockFlag, Channels, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleConfig, ModuleDescriptor, ModuleRole,
    Panel, ParamOptions, ParamSpec, PortDefault, PortIo, PortRange, PortSpec, ProcessContext, SignalType, Widget,
    param_index,
};
use kudelma_dsp::systems::pulse_coupled::PulseCoupled;

/// How many phases there are.
const PHASES: usize = 4;

/// The largest `f32` below 1, so an output phase never reads 1.
const BELOW_ONE: f32 = 1.0 - f32::EPSILON / 2.0;

/// One phase output, with a description that names which phase it is.
const fn phase_output(name: &'static str, label: &'static str, description: &'static str) -> PortSpec {
    PortSpec {
        name,
        label,
        signal: SignalType::Phase,
        description,
        default: PortDefault::Value(0.0),
        range: PortRange::Signal,
        channels: Channels::PerChannel,
    }
}

/// One fire output.
const fn fire_output(name: &'static str, label: &'static str) -> PortSpec {
    PortSpec {
        name,
        label,
        signal: SignalType::Gate,
        description: "Fires each time this phase wraps, on its own or pulled over the top by another.",
        default: PortDefault::Value(0.0),
        range: PortRange::Signal,
        channels: Channels::PerChannel,
    }
}

/// One light that flashes when a phase fires.
const fn fire_light(name: &'static str, label: &'static str) -> DisplaySpec {
    DisplaySpec {
        name,
        label,
        description: "Flashes each time this phase fires.",
        kind: DisplayKind::Trigger,
        range: DisplayRange::UNIT,
        text: None,
    }
}

/// `core.phase.coupled` (MT-PHASE-10).
pub static COUPLED: ModuleDescriptor = ModuleDescriptor {
    id: "core.phase.coupled",
    version: 1,
    name: "Coupled Phases",
    category: "Phase",
    family: kudelma_core::Family::TimeAndRhythm,
    description: "Four phases at their own rates that pull one another forward each time one wraps. With no pull \
                  they drift apart; with more, they fall into step.",
    inputs: &[PortSpec {
        name: "reset",
        label: "Reset",
        signal: SignalType::Gate,
        description: "A rising edge puts every phase back at its start, which the seed picks.",
        default: PortDefault::Value(0.0),
        range: PortRange::Signal,
        channels: Channels::Downmix,
    }],
    outputs: &[
        phase_output(
            "phase1",
            "Phase 1",
            "The first of the four phases, from 0 to 1. Each firing of another phase pulls it forward.",
        ),
        phase_output(
            "phase2",
            "Phase 2",
            "The second of the four phases, from 0 to 1. Each firing of another phase pulls it forward.",
        ),
        phase_output(
            "phase3",
            "Phase 3",
            "The third of the four phases, from 0 to 1. Each firing of another phase pulls it forward.",
        ),
        phase_output(
            "phase4",
            "Phase 4",
            "The fourth of the four phases, from 0 to 1. Each firing of another phase pulls it forward.",
        ),
        fire_output("fire1", "Fire 1"),
        fire_output("fire2", "Fire 2"),
        fire_output("fire3", "Fire 3"),
        fire_output("fire4", "Fire 4"),
    ],
    params: &[
        ParamSpec {
            name: "rate",
            label: "Rate",
            description: "The middle rate of the four phases, in cycles per second.",
            min: 0.01,
            max: 20.0,
            default: 1.0,
            unit: "Hz",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic(),
        ParamSpec {
            name: "spread",
            label: "Spread",
            description: "How far apart the four rates are. At 0% all four run at Rate. At 20% they run from 10% \
                          below to 10% above it. The seed picks where each one falls.",
            min: 0.0,
            max: 1.0,
            default: 0.2,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent(),
        ParamSpec {
            name: "pull",
            label: "Pull",
            description: "How hard each firing pulls the other phases forward. A phase late in its cycle moves \
                          most, so enough pull brings them into step.",
            min: 0.0,
            max: 0.5,
            default: 0.1,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent(),
        seed_param("Picks each phase's rate offset and start. The same seed gives the same pattern."),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Coupled::new(config))),
    // Each Fire output has its own lamp beside its jack: each is its own
    // output, not one set (module-faces.md, A lamp beside one jack).
    panel: Panel::new(
        9,
        3,
        &[
            Widget::knob(0, 0, "rate"),
            Widget::knob(3, 0, "spread"),
            Widget::knob(6, 0, "pull"),
            Widget::light(0, 0, "fired1").beside("fire1"),
            Widget::light(0, 0, "fired2").beside("fire2"),
            Widget::light(0, 0, "fired3").beside("fire3"),
            Widget::light(0, 0, "fired4").beside("fire4"),
        ],
    )
    .beside_ports(),
    displays: &[
        fire_light("fired1", "Fired 1"),
        fire_light("fired2", "Fired 2"),
        fire_light("fired3", "Fired 3"),
        fire_light("fired4", "Fired 4"),
    ],
    data: &[],
    roles: &[],
};

/// Coupled Phases' streams: phase `i`'s rate offset and start come from
/// lane `i`.
pub(crate) const COUPLED_STREAMS: Streams = Streams::of(&COUPLED, PHASES as u32);

/// State for `core.phase.coupled`.
#[derive(Clone)]
struct Coupled {
    phases: PulseCoupled<PHASES>,
    /// Each phase's rate offset, from -1/2 to 1/2.
    offsets: [f64; PHASES],
    /// Each phase's start.
    starts: [f64; PHASES],
    reset: EdgeDetector,
    rate: f32,
    spread: f32,
    pull: f32,
    sample_rate: f32,
    /// The knob's seed.
    seed: u32,
    /// The seed the offsets and starts last came from.
    active: u32,
    /// The voice and side they are for.
    channel: usize,
    /// Whether each phase fired since its light last read it.
    fired: [BlockFlag; PHASES],
}

impl Coupled {
    const RATE: usize = param_index!(COUPLED, "rate");
    const SPREAD: usize = param_index!(COUPLED, "spread");
    const PULL: usize = param_index!(COUPLED, "pull");
    const SEED: usize = param_index!(COUPLED, "seed");

    /// Four phases at their seeded starts, with every parameter at its
    /// default.
    fn new(config: &ModuleConfig) -> Self {
        let mut coupled = Self {
            phases: PulseCoupled::new([0.0; PHASES]),
            offsets: [0.0; PHASES],
            starts: [0.0; PHASES],
            reset: EdgeDetector::new(),
            rate: COUPLED.params[Self::RATE].default,
            spread: COUPLED.params[Self::SPREAD].default,
            pull: COUPLED.params[Self::PULL].default,
            sample_rate: config.sample_rate,
            seed: 1,
            active: 1,
            channel: 0,
            fired: Default::default(),
        };
        coupled.draw(1);
        coupled.phases.set_phases(coupled.starts);
        coupled
    }

    /// Draws each phase's offset and start from `seed`, for this voice and
    /// side. The phases stay where they are until a reset.
    fn draw(&mut self, seed: u32) {
        self.active = seed;
        for i in 0..PHASES {
            let mut rng = COUPLED_STREAMS.rng(seed, self.channel, i as u32);
            self.offsets[i] = f64::from(rng.draw()) - 0.5;
            self.starts[i] = f64::from(rng.draw());
        }
    }
}

impl Module for Coupled {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let channel = (ctx.voice() - 1) * 2 + ctx.channel();
        if self.channel != channel {
            self.channel = channel;
            self.draw(self.active);
            self.phases.set_phases(self.starts);
        }
        let (rate, spread, pull) = (io.param(Self::RATE), io.param(Self::SPREAD), io.param(Self::PULL));
        let seed = io.param(Self::SEED);
        let ([reset], [p1, p2, p3, p4, f1, f2, f3, f4]) = io.split::<1, 8>();
        let phases = [p1, p2, p3, p4];
        let fires = [f1, f2, f3, f4];
        let frame = 1.0 / f64::from(self.sample_rate);
        for i in 0..reset.len() {
            let next = seed.map_or(i, self.seed, seed_from);
            if next != self.active {
                self.draw(next);
            }
            if self.reset.rising(reset[i]) {
                self.phases.set_phases(self.starts);
            }
            let rate = f64::from(rate.at_or(i, self.rate).clamp(0.01, 20.0)) * frame;
            let spread = f64::from(spread.at_or(i, self.spread).clamp(0.0, 1.0));
            let pull = f64::from(pull.at_or(i, self.pull).clamp(0.0, 0.5));
            let steps = core::array::from_fn(|n| rate * (1.0 + spread * self.offsets[n]));
            let fired = self.phases.tick(&steps, pull);
            let now = self.phases.phases();
            for n in 0..PHASES {
                phases[n][i] = (now[n] as f32).min(BELOW_ONE);
                fires[n][i] = trigger(fired[n]);
                self.fired[n].record(fired[n]);
            }
        }
    }

    fn displays(&self, values: &mut [f32]) {
        for (value, fired) in values.iter_mut().zip(&self.fired) {
            *value = fired.take();
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::RATE => self.rate = value,
            Self::SPREAD => self.spread = value,
            Self::PULL => self.pull = value,
            Self::SEED => {
                self.seed = seed_from(value);
                self.draw(self.seed);
            }
            _ => {}
        }
    }

    /// Every phase at its seeded start (live patching spec, rule 7).
    fn reset(&mut self) {
        self.reset.reset();
        self.phases.set_phases(self.starts);
        self.fired.iter().for_each(BlockFlag::clear);
    }
}

#[cfg(test)]
mod tests;
