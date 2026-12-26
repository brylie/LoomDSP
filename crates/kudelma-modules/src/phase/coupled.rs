//! Coupled Phases (MT-PHASE-10): four phases at their own rates that pull
//! one another into step each time one of them wraps
//! (docs/design/living-systems.md). The algorithm is
//! `kudelma_dsp::systems::pulse_coupled`, after Mirollo and Strogatz (1990).

use super::ring_face;
use crate::rand::{Streams, seed_from, seed_param};
use kudelma_core::signal::{EdgeDetector, trigger};
use kudelma_core::{
    BlockFlag, Channels, DisplayKind, DisplayRange, DisplaySpec, FaceSpec, Module, ModuleConfig, ModuleDescriptor,
    ModuleRole, Panel, ParamOptions, ParamSpec, PortDefault, PortIo, PortRange, PortSpec, ProcessContext, RingForm,
    SignalType, Widget, param_index,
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
        description: "A rising edge puts every phase back at its start, which the seed picks. With no cable, the transport's return to bar 1 resets it.",
        default: PortDefault::TransportReset,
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
        11,
        12,
        &[
            Widget::face(0, 0, 11, 9, &COUPLED_FACE),
            Widget::knob(1, 9, "rate"),
            Widget::knob(4, 9, "spread"),
            Widget::knob(7, 9, "pull"),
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
        DisplaySpec {
            name: "together",
            label: "Together",
            description: "How many of the phases last fired together, within 0.1 ms: 4 is all of them, 1 is all apart, and 0 is before the first.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: 0.0,
                max: PHASES as f32,
                unit: "",
                format: kudelma_core::DisplayFormat::Number { decimals: 0 },
            },
            text: None,
        },
    ],
    data: &[],
    roles: &[],
};

/// Coupled Phases' face: a dot for each phase on one ring (module-faces.md,
/// Which phase ring is which).
static COUPLED_FACE: FaceSpec = FaceSpec {
    reads: &["fired1", "fired2", "fired3", "fired4", "together"],
    ..ring_face(
        &[],
        RingForm::Runners {
            outputs: ["phase1", "phase2", "phase3", "phase4"],
            fired: ["fired1", "fired2", "fired3", "fired4"],
            together: "together",
        },
    )
};

const _: () = assert!(PHASES == kudelma_core::RUNNERS);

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
    /// The frame it is on, counted from 1, and [`WINDOW`] in frames.
    frame: u64,
    window: u64,
    /// The frame each phase last started a cycle on; 0 before its first.
    last: [u64; PHASES],
    /// The frame on which the window of the newest group closes, while it is
    /// open.
    closes: Option<u64>,
    /// How many last started together, counted when the window closed, so it
    /// never shows part of a group and holds until the next one.
    together: usize,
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
            frame: 0,
            window: (WINDOW * config.sample_rate).round() as u64,
            last: [0; PHASES],
            closes: None,
            together: 0,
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

/// How long after the first of a group another phase may start and count as
/// in step with it, in seconds. Phases that have only just locked can slip a
/// sample apart for a cycle, and still sound as one. It is no wider than that
/// needs, since phases that run free pass one another, and a wide window
/// would call each pass "together": at 20 Hz, 2 ms either way is 8% of a cycle.
const WINDOW: f32 = 0.0001;

/// The size of the largest group that last started within `window` frames of
/// its first, from the frame each phase last started at, or 0 before the
/// first.
///
/// The phases run at their own rates, so a group that fires together still
/// slides apart between firings. That is why this looks at the firings and
/// not at how near the phases are.
fn together(last: &[u64; PHASES], window: u64) -> usize {
    let started = || last.iter().copied().filter(|&at| at > 0);
    let size = |first: u64| started().filter(|&at| at >= first && at - first <= window).count();
    started().map(size).max().unwrap_or(0)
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
            self.frame += 1;
            if fired.contains(&true) && self.closes.is_none() {
                self.closes = Some(self.frame + self.window);
            }
            let now = self.phases.phases();
            for n in 0..PHASES {
                phases[n][i] = (now[n] as f32).min(BELOW_ONE);
                fires[n][i] = trigger(fired[n]);
                self.fired[n].record(fired[n]);
                if fired[n] {
                    self.last[n] = self.frame;
                }
            }
            if self.closes == Some(self.frame) {
                self.closes = None;
                self.together = together(&self.last, self.window);
            }
        }
    }

    fn displays(&self, values: &mut [f32]) {
        for (value, fired) in values.iter_mut().zip(&self.fired) {
            *value = fired.take();
        }
        values[PHASES] = self.together as f32;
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
        self.frame = 0;
        self.last = [0; PHASES];
        self.closes = None;
        self.together = 0;
    }
}

#[cfg(test)]
mod tests;
