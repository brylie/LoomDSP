//! `core.osc.additive`: the Additive oscillator (MT-SRC-03), a tone built
//! from many sine partials. Spec: `docs/design/sound-sources.md`, Additive
//! oscillator. The algorithm is [`kudelma_dsp::additive`]; this module adds the
//! shared own phase, the parameters, the seed, and guards.

use kudelma_core::{
    Channels, DataDefault, DataKind, DataSlotSpec, FillsRole, LaneKind, Module, ModuleConfig, ModuleDescriptor,
    ModuleRole, Panel, ParamOptions, ParamSpec, PatternSpec, PortDefault, PortIo, PortRange, PortSpec, ProcessContext,
    SignalType, data_index, display_index, param_index, roles,
};
use kudelma_dsp::additive::{Bank, MOST_PARTIALS, Partials, Settings};

use super::stream_channel;
use crate::own_phase::{
    self, HardSync, OWN_OCTAVE, OWN_TUNE, OwnPhasePorts, PHASE_PORT, PITCH_PORT, PM_PORT, PitchedPhase, SYNC_PORT,
};

mod face;

/// The drawing a new Additive starts with: `1/k` for partial `k`, a saw's.
static SAW_LEVELS: [f32; MOST_PARTIALS] = {
    let mut levels = [0.0; MOST_PARTIALS];
    let mut k = 0;
    while k < MOST_PARTIALS {
        levels[k] = 1.0 / (k + 1) as f32;
        k += 1;
    }
    levels
};

/// `core.osc.additive` (MT-SRC-03): a tone built from sine partials.
pub static ADDITIVE: ModuleDescriptor = ModuleDescriptor {
    id: "core.osc.additive",
    version: 2,
    name: "Additive",
    category: "Oscillator",
    family: kudelma_core::Family::Sources,
    description: "A tone made of up to 64 sine partials. Draw how loud each one is, and shape them all with Slope, \
                  Balance, Stretch, and Drift.",
    inputs: &[PITCH_PORT, PHASE_PORT, PM_PORT, SYNC_PORT],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Audio,
        description: "The tone. A saw drawing is as loud as the Oscillator's Saw. With Drift up, or with many high bars, it peaks well \
                      above 1, so turn it down after the module.",
        default: PortDefault::Value(0.0),
        range: PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        OWN_TUNE,
        OWN_OCTAVE,
        ParamSpec {
            name: "partials",
            label: "Partials",
            description: "How many partials play. Those that would pass the top of the band fade out.",
            min: 1.0,
            max: MOST_PARTIALS as f32,
            default: MOST_PARTIALS as f32,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer(),
        ParamSpec {
            name: "slope",
            label: "Slope",
            description: "Tilts the drawing. Up is brighter, down is darker: 1 is 6 dB for each octave. An envelope \
                          here opens and closes the tone, as on a filter.",
            min: -2.0,
            max: 2.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .signed(),
        ParamSpec {
            name: "balance",
            label: "Balance",
            description: "Down to -1 turns the even partials off, for a hollow, square-like tone. Up to 1 turns \
                          the odd ones off, the fundamental too, for a tone an octave up.",
            min: -1.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .signed(),
        ParamSpec {
            name: "stretch",
            label: "Stretch",
            description: "Spreads the partials above the harmonics, as in a stiff string. A little sounds like a \
                          piano; a lot sounds like a bell.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        },
        ParamSpec {
            name: "drift",
            label: "Drift",
            description: "Lets each partial wander slowly on its own, as a real instrument's do. At 0 the wave \
                          repeats exactly, and every note has the same one.",
            min: 0.0,
            max: 1.0,
            default: 0.3,
            unit: "",
            options: ParamOptions::DEFAULT,
        },
        ParamSpec {
            name: "seed",
            label: "Seed",
            description: "Picks how the partials drift. The same seed drifts the same way.",
            min: 1.0,
            max: 65_535.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer(),
    ],
    role: ModuleRole::Dsp(|config: &ModuleConfig| Box::new(Additive::new(config))),
    panel: Panel::new(24, 16, &face::WIDGETS),
    displays: &[face::APART],
    data: &[DataSlotSpec {
        name: "levels",
        label: "Partial levels",
        description: "How loud each partial is. A new Additive holds a saw's.",
        kind: DataKind::Pattern(PatternSpec {
            lanes: &[LaneKind::Values],
            steps: MOST_PARTIALS,
            attributes: false,
        }),
        saved: true,
        default: DataDefault::Values(&[&SAW_LEVELS]),
        shown_when: None,
    }],
    roles: &[FillsRole::of(&roles::SOURCE)],
};

/// The seed for `value`: rounded and held to 1 to 65535, the Seed knob's
/// range. A value that is not a number keeps `last`.
fn seed_from(value: f32, last: u32) -> u32 {
    if value.is_finite() {
        value.round().clamp(1.0, 65_535.0) as u32
    } else {
        last
    }
}

/// Additive's streams: one lane, the drift's seed word.
pub(crate) const STREAMS: crate::rand::Streams = crate::rand::Streams::of(&ADDITIVE, 1);

/// State for `core.osc.additive`.
#[derive(Clone)]
struct Additive {
    bank: Bank,
    phase: PitchedPhase,
    sync: HardSync,
    /// The phase cable's last value, for its step to the next; `None` while
    /// the own phase plays, and after a reset.
    cable: Option<f32>,
    /// The last `phase_mod`, for its step to the next; `None` after a reset.
    moved_by: Option<f32>,
    partials: f32,
    slope: f32,
    balance: f32,
    stretch: f32,
    drift: f32,
    /// The knob's seed. Only `set_param` writes it.
    seed: u32,
    /// The seed the drift last started from: the modulated seed while an
    /// assignment is active, otherwise the knob's.
    active: u32,
    /// The stream this copy runs: its voice and side.
    channel: usize,
}

impl Additive {
    const PORTS: OwnPhasePorts = OwnPhasePorts::of(&ADDITIVE);
    const PARTIALS: usize = param_index!(ADDITIVE, "partials");
    const SLOPE: usize = param_index!(ADDITIVE, "slope");
    const BALANCE: usize = param_index!(ADDITIVE, "balance");
    const STRETCH: usize = param_index!(ADDITIVE, "stretch");
    const DRIFT: usize = param_index!(ADDITIVE, "drift");
    const SEED: usize = param_index!(ADDITIVE, "seed");
    const LEVELS: usize = data_index!(ADDITIVE, "levels");

    /// The default tone, on the first stream.
    fn new(config: &ModuleConfig) -> Self {
        let default = |i: usize| ADDITIVE.params[i].default;
        let seed = default(Self::SEED) as u32;
        Self {
            bank: Bank::new(f64::from(config.sample_rate), STREAMS.word(seed, 0, 0)),
            phase: PitchedPhase::new(config.sample_rate),
            sync: HardSync::new(),
            cable: None,
            moved_by: None,
            partials: default(Self::PARTIALS),
            slope: default(Self::SLOPE),
            balance: default(Self::BALANCE),
            stretch: default(Self::STRETCH),
            drift: default(Self::DRIFT),
            seed,
            active: seed,
            channel: 0,
        }
    }

    /// `value` held in parameter `index`'s range, or `last` when it is not a
    /// finite number (sound-sources.md, rule 4).
    fn bounded(index: usize, value: f32, last: f32) -> f32 {
        let spec = &ADDITIVE.params[index];
        if value.is_finite() {
            value.clamp(spec.min, spec.max)
        } else {
            last
        }
    }

    /// Starts the drift again from `seed` on this copy's stream.
    fn restart(&mut self, seed: u32) {
        self.bank.restart(STREAMS.word(seed, self.channel, 0));
    }
}

/// The shorter way from `last` to `now`, in cycles, from −1/2 to 1/2.
#[inline]
fn step_between(last: f32, now: f32) -> f64 {
    let d = f64::from(now) - f64::from(last);
    d - d.round()
}

impl Module for Additive {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        if self.channel != stream_channel(ctx) {
            self.channel = stream_channel(ctx);
            self.restart(self.active);
        }
        const INDICES: [usize; 5] = [
            Additive::PARTIALS,
            Additive::SLOPE,
            Additive::BALANCE,
            Additive::STRETCH,
            Additive::DRIFT,
        ];
        let drawn = io.pattern(Self::LEVELS);
        self.bank.draw(|k| f64::from(drawn.step(0, k).value));
        let params = INDICES.map(|index| io.param(index));
        let seed = io.param(Self::SEED);
        let (phase_in, out) = own_phase::split(io, Self::PORTS);
        let lasts = [self.partials, self.slope, self.balance, self.stretch, self.drift];
        // The settings for frame `i`: a modulated knob counts for this frame
        // only, and the bank works out levels and ratios only on a change.
        let settings = |i: usize| {
            let [partials, slope, balance, stretch, drift] =
                core::array::from_fn(|k| Self::bounded(INDICES[k], params[k].at_or(i, lasts[k]), lasts[k]));
            Settings {
                partials: partials.round() as usize,
                slope: f64::from(slope),
                balance: f64::from(balance),
                stretch: f64::from(stretch),
                drift: f64::from(drift),
            }
        };
        // The own phase's speed, from a copy, as `run` holds the phase.
        let speed = self.phase.clone();
        let (base, channel) = (self.seed, self.channel);
        let (bank, active, cable) = (&mut self.bank, &mut self.active, &mut self.cable);
        let moved_by = &mut self.moved_by;
        // The partials for frame `i`, moved on by one frame.
        let partials = |i: usize| {
            let next = seed.map_or(i, base, |v| seed_from(v, base));
            if next != *active {
                *active = next;
                bank.restart(STREAMS.word(next, channel, 0));
            }
            bank.set(settings(i));
            // The offsets move by the fundamental's own step, or by the
            // cable's. Phase mod moves the read only, as it moves a
            // harmonic, so a `sync` cable that never wraps plays the same
            // bits as none (oscillators.md, rule 19). The partials fade by
            // the speed of the read, with phase mod in it (rule 2).
            let now = phase_in.cable_at(i);
            let last = core::mem::replace(cable, now);
            let step = match now {
                Some(now) => last.map_or(0.0, |last| step_between(last, now)),
                None => phase_in.own_step(i, &speed),
            };
            let shift = phase_in.moved_by(i);
            let shifted = moved_by.replace(shift).map_or(0.0, |last| step_between(last, shift));
            bank.advance_read_at(step, step + shifted);
            *bank.partials()
        };
        let plain = |wave: &Partials, p| wave.at(f64::from(p)) as f32;
        if phase_in.syncing() || self.sync.fading() {
            return self.sync.run(&phase_in, &mut self.phase, out, partials, plain);
        }
        let mut partials = partials;
        for (i, out) in out.iter_mut().enumerate() {
            *out = plain(&partials(i), phase_in.at(i, &mut self.phase));
        }
        self.sync.rest();
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if Self::PORTS.set_param(&mut self.phase, index, value) {
            return;
        }
        if index == Self::SEED {
            // `process` starts the drift again only when the seed it runs
            // with changes, so a write that leaves that seed as it was,
            // modulated or not, keeps the drift and the offsets (rule 3).
            self.seed = seed_from(value, self.seed);
            return;
        }
        let slot = match index {
            Self::PARTIALS => &mut self.partials,
            Self::SLOPE => &mut self.slope,
            Self::BALANCE => &mut self.balance,
            Self::STRETCH => &mut self.stretch,
            Self::DRIFT => &mut self.drift,
            _ => return,
        };
        *slot = Self::bounded(index, value, *slot);
    }

    /// Whether the partials are out of line, for the face's words (rule 16).
    fn displays(&self, values: &mut [f32]) {
        values[display_index!(ADDITIVE, "apart")] = f32::from(u8::from(self.bank.is_apart()));
    }

    /// The phase at 0 and the partials in line, at their levels with no
    /// glide, the drift from its seed again (live patching spec, rule 7).
    fn reset(&mut self) {
        self.phase.reset();
        self.sync.reset();
        self.cable = None;
        self.moved_by = None;
        self.restart(self.active);
        self.bank.settle();
    }
}

#[cfg(test)]
mod tests;
