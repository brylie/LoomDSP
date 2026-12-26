//! `core.acoustic.shaker` (MT-ACOUS-08): instruments of many small
//! hits, which a moving hand plays. Spec: `docs/design/shaker.md`. The
//! algorithm is [`kudelma_dsp::shaken`]; this module adds ports, parameters, and
//! guards.

use kudelma_core::signal::EdgeDetector;
use kudelma_core::{
    BodyShape, BodyWords, Channels, DisplayFormat, DisplayKind, DisplayRange, DisplaySpec, FaceDraw, FaceKind,
    FaceSpec, Handle, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel, ParamOptions, ParamSpec, PortDefault,
    PortIo, PortRange, PortSpec, ProcessContext, SignalType, Widget, param_index,
};
use kudelma_dsp::shaken::{Instrument, Play, Settings, Shaken};

use super::{GLIDE, Knobs, bounded, strength};
use crate::osc::stream_channel;
use crate::rand::{Streams, seed_from, seed_param};

/// The fewest and the most beads that the face draws.
const BEADS: [f32; 2] = [8.0, 40.0];

/// How large the face draws the shell at the smallest Size, as a share of the
/// largest. It grows evenly with Size, not to scale, so the smallest still
/// holds every bead (shaker.md, Face).
const SMALLEST: f32 = 0.55;

/// The shell's size for the module's parameters, as a share of the largest:
/// from [`SMALLEST`] at the lowest Size to 1 at the highest.
fn scale(params: &[f32]) -> f32 {
    let spec = &SHAKER.params[Shaker::SIZE];
    let share = ((params[Shaker::SIZE] - spec.min) / (spec.max - spec.min)).clamp(0.0, 1.0);
    SMALLEST + (1.0 - SMALLEST) * share
}

/// The choice of Instrument in `value`.
#[inline]
fn instrument_of(value: f32) -> Instrument {
    Instrument::ALL[(value.round() as usize).min(Instrument::ALL.len() - 1)]
}

/// What the face draws for the module's parameters.
fn shape(params: &[f32]) -> BodyShape {
    let [few, many] = BEADS;
    let beads = few + (many - few) * params[Shaker::BEADS];
    BodyShape::Shell {
        beads: beads.round() as u8,
        size: (scale(params) * 100.0).round() as u8,
    }
}

/// The shell in the hand with its beads (shaker.md, Face).
static FACE: FaceSpec = FaceSpec {
    kind: FaceKind::Body,
    handles: &[Handle::along("size")],
    reads: &["energy", "lasts", "hand"],
    mode: Some("instrument"),
    draws: FaceDraw::Body {
        shape,
        place: scale,
        glow: None,
        swing: "energy",
        rings: "lasts",
        rattle: None,
        moves: Some("hand"),
        hardness: None,
        words: |_| BodyWords::Time("Settles"),
        tones: None,
    },
};

/// `core.acoustic.shaker` (MT-ACOUS-08): one instrument and its player
/// for each voice.
pub static SHAKER: ModuleDescriptor = ModuleDescriptor {
    id: "core.acoustic.shaker",
    version: 1,
    name: "Shaker",
    category: "Acoustic",
    family: kudelma_core::Family::Sources,
    description: "Many small hits, calculated as you play: maracas, shaker, and sleigh bells. A moving hand \
                  plays them.",
    inputs: &[
        PortSpec {
            name: "motion",
            label: "Motion",
            signal: SignalType::Modulation,
            description: "Where the hand is, from -1 to 1. Turning it sharply throws the beads. An LFO here \
                          plays with no gate.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "gate",
            label: "Gate",
            signal: SignalType::Gate,
            description: "A rising edge is one stroke, and the end of the gate is the lighter one back.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "velocity",
            label: "Velocity",
            signal: SignalType::Modulation,
            description: "How hard the stroke of the gate is, from 0 to 1, read when it starts. A harder one is \
                          brighter.",
            default: PortDefault::Value(1.0),
            range: PortRange::Span(0.0, 1.0),
            channels: Channels::Downmix,
        },
    ],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Audio,
        description: "The sound, one channel for each voice.",
        default: PortDefault::Value(0.0),
        range: PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        ParamSpec {
            name: "instrument",
            label: "Instrument",
            description: "Which one plays. A new one plays at once.",
            min: 0.0,
            max: 3.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Maracas", "Shaker", "Tambourine", "Sleigh bells"])
        .held_back(&[2]),
        ParamSpec {
            name: "beads",
            label: "Beads",
            description: "How many seeds, grains, or bells. 50% is the instrument's usual number.",
            min: 0.0,
            max: 1.0,
            default: 0.5,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .smooth(GLIDE)
        .percent(),
        ParamSpec {
            name: "settling",
            label: "Settling",
            description: "How long they go on after a stroke: 1 is as long as the real one, and 2 is twice as long.",
            min: 0.3,
            max: 4.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .smooth(GLIDE)
        .logarithmic(),
        ParamSpec {
            name: "size",
            label: "Size",
            description: "How big it is: 1 is the size of the real one. A bigger one is lower.",
            min: 0.6,
            max: 1.6,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .smooth(GLIDE)
        .logarithmic(),
        ParamSpec {
            name: "ring",
            label: "Ring",
            description: "How long each hit rings: 1 is as long as on the real one, and 2 is twice as long.",
            min: 0.3,
            max: 3.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .smooth(GLIDE)
        .logarithmic(),
        ParamSpec {
            name: "hardness",
            label: "Hardness",
            description: "How hard the beads are: more is brighter. 50% is the instrument's usual one.",
            min: 0.0,
            max: 1.0,
            default: 0.5,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .smooth(GLIDE)
        .percent(),
        seed_param("Picks the hits. The same seed gives the same hits."),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Shaker::new(config))),
    panel: Panel::new(
        16,
        12,
        &[
            Widget::face(0, 0, 16, 6, &FACE),
            Widget::select(0, 6, "instrument").wide(7),
            Widget::number(11, 6, "seed"),
            Widget::knob(0, 9, "size"),
            Widget::knob(3, 9, "beads"),
            Widget::knob(6, 9, "settling"),
            Widget::knob(9, 9, "ring"),
            Widget::knob(13, 9, "hardness"),
        ],
    ),
    displays: &[
        DisplaySpec {
            name: "energy",
            label: "Energy",
            description: "How hard it plays now, from 0 at rest to 1: how far the beads fly.",
            kind: DisplayKind::Level,
            range: DisplayRange::UNIT,
            text: None,
        },
        DisplaySpec {
            name: "lasts",
            label: "Lasts",
            description: "How long the beads take to settle by 60 dB.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: 0.0,
                max: 10.0,
                unit: "s",
                format: DisplayFormat::Number { decimals: 2 },
            },
            text: None,
        },
        DisplaySpec {
            name: "hand",
            label: "Hand",
            description: "Where the hand is, from 0 at the left to 1 at the right.",
            kind: DisplayKind::Level,
            range: DisplayRange::UNIT,
            text: None,
        },
    ],
    data: &[],
    roles: &[],
};

/// Shaker's streams: one lane, the hits.
pub(crate) const SHAKEN_STREAMS: Streams = Streams::of(&SHAKER, 1);

/// The hits' seed word for `seed` on the copy at `channel`. The algorithm takes no
/// 0.
fn word(seed: u32, channel: usize) -> u32 {
    SHAKEN_STREAMS.word(seed, channel, 0).max(1)
}

/// How many controls glide.
const KNOBS: usize = 5;

/// The controls that glide, in the order of their parameters.
const GLIDING: [usize; KNOBS] = [
    Shaker::BEADS,
    Shaker::SETTLING,
    Shaker::SIZE,
    Shaker::RING,
    Shaker::HARDNESS,
];

/// State for `core.acoustic.shaker`.
#[derive(Clone)]
struct Shaker {
    shaken: Shaken,
    gate: EdgeDetector,
    instrument: f32,
    /// One for each of [`GLIDING`].
    knobs: Knobs<KNOBS>,
    /// The knob's seed, the seed in use, and the copy it was taken for.
    seed: u32,
    active: u32,
    channel: usize,
    /// The last place of the hand that was a number.
    hand: f32,
    /// How long the beads settle, in seconds, for the face:
    /// worked out once a block.
    lasts: f32,
}

impl Shaker {
    const INSTRUMENT: usize = param_index!(SHAKER, "instrument");
    const BEADS: usize = param_index!(SHAKER, "beads");
    const SETTLING: usize = param_index!(SHAKER, "settling");
    const SIZE: usize = param_index!(SHAKER, "size");
    const RING: usize = param_index!(SHAKER, "ring");
    const HARDNESS: usize = param_index!(SHAKER, "hardness");
    const SEED: usize = param_index!(SHAKER, "seed");

    /// An instrument at rest, with every parameter at its default.
    fn new(config: &ModuleConfig) -> Self {
        let default = |i: usize| SHAKER.params[i].default;
        let seed = default(Self::SEED) as u32;
        Self {
            shaken: Shaken::new(config.sample_rate, word(seed, 0)),
            gate: EdgeDetector::new(),
            instrument: default(Self::INSTRUMENT),
            knobs: Knobs::new(SHAKER.params, GLIDING, config.sample_rate),
            seed,
            active: seed,
            channel: 0,
            hand: 0.0,
            lasts: 0.0,
        }
    }

    /// Draws the hits again from `seed`. What rings goes on.
    fn reseed(&mut self, seed: u32) {
        self.active = seed;
        self.shaken.reseed(word(seed, self.channel));
    }
}

impl Module for Shaker {
    /// Takes the running state of another instance (ADR-0022). A copy for
    /// another voice or side draws its own hits when it runs.
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        let Some(other) = other.as_any().downcast_ref::<Self>() else {
            return false;
        };
        self.clone_from(other);
        true
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        if self.channel != stream_channel(ctx) {
            self.channel = stream_channel(ctx);
            self.reseed(self.active);
        }
        let choice = io.param(Self::INSTRUMENT);
        let params = GLIDING.map(|index| io.param(index));
        let seed = io.param(Self::SEED);
        let ([motion, gate, velocity], [out]) = io.split::<3, 1>();
        for i in 0..out.len() {
            let own = self.knobs.tick();
            let knobs: [f32; KNOBS] = core::array::from_fn(|k| {
                let spec = &SHAKER.params[GLIDING[k]];
                bounded(spec, params[k].at_or(i, own[k]))
            });
            let [beads, settling, size, ring, hardness] = knobs;
            let next = seed.map_or(i, self.seed, seed_from);
            if next != self.active {
                self.reseed(next);
            }
            if motion[i].is_finite() {
                self.hand = motion[i].clamp(-1.0, 1.0);
            }
            let spec = &SHAKER.params[Self::INSTRUMENT];
            let instrument = instrument_of(bounded(spec, choice.at_or(i, self.instrument)));
            let settings = Settings {
                instrument,
                beads: instrument.beads_at(beads),
                settling,
                size,
                ring,
                hardness,
            };
            let strike = self.gate.rising(gate[i]).then(|| strength(velocity[i]));
            let play = Play {
                hand: self.hand,
                gate: self.gate.is_high(),
                strike,
            };
            out[i] = self.shaken.tick(&settings, play);
            self.lasts = instrument.settles_for(settling);
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        let value = bounded(&SHAKER.params[index], value);
        if self.knobs.set(index, value) {
            return;
        }
        if index == Self::SEED {
            self.seed = seed_from(value);
            self.reseed(self.seed);
        } else if index == Self::INSTRUMENT {
            self.instrument = value;
        }
    }

    /// The knobs report their glide.
    fn param_glide(&self, index: usize) -> Option<f32> {
        self.knobs.gliding(index)
    }

    /// How hard it plays, how long that lasts, and where the hand is.
    fn displays(&self, values: &mut [f32]) {
        if let [energy, lasts, hand] = values {
            *energy = self.shaken.swing().min(1.0);
            *lasts = self.lasts;
            *hand = self.shaken.place();
        }
    }

    /// At rest, with every control at its target, and the hits from their start
    /// (live patching spec, rule 7).
    fn reset(&mut self) {
        self.shaken.reset(word(self.active, self.channel));
        self.gate.reset();
        self.hand = 0.0;
        self.knobs.settle();
    }
}

#[cfg(test)]
mod tests;
