//! `core.acoustic.cymbal` (MT-ACOUS-13): thin plates that are struck, first
//! the hi-hat. Spec: `docs/design/cymbal.md`. The algorithm is
//! [`kudelma_dsp::cymbals`]; this module adds ports, parameters, the player's
//! hand, and guards.

use kudelma_core::signal::EdgeDetector;
use kudelma_core::{
    Channels, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel,
    ParamOptions, ParamSpec, PortDefault, PortIo, PortRange, PortSpec, ProcessContext, SignalType, Widget, input_index,
    param_index,
};
use kudelma_dsp::cymbals::{Cymbal as Plates, Instrument, Settings};

use super::hand::{Hand, Stroke};
use super::{GLIDE, Knobs, bounded, strength};
use crate::osc::stream_channel;
use crate::rand::{Streams, seed_from, seed_param};

/// The choice of Instrument in `value`.
#[inline]
fn instrument_of(value: f32) -> Instrument {
    Instrument::ALL[(value.round() as usize).min(Instrument::ALL.len() - 1)]
}

/// `core.acoustic.cymbal` (MT-ACOUS-13): struck plates, one for each voice.
pub static CYMBAL: ModuleDescriptor = ModuleDescriptor {
    id: "core.acoustic.cymbal",
    version: 1,
    name: "Cymbal",
    category: "Acoustic",
    family: kudelma_core::Family::Sources,
    description: "Thin metal plates that are struck, calculated as you play: a hi-hat that a pedal opens and closes.",
    inputs: &[
        PortSpec {
            name: "gate",
            label: "Gate",
            signal: SignalType::Gate,
            description: "A rising edge is the stick. The end of the gate does nothing.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "velocity",
            label: "Velocity",
            signal: SignalType::Modulation,
            description: "How hard the stick lands, from 0 to 1, read when it lands. Harder is louder and brighter.",
            default: PortDefault::Value(1.0),
            range: PortRange::Span(0.0, 1.0),
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "pedal",
            label: "Pedal",
            signal: SignalType::Modulation,
            description: "The foot, from 0 (up: the plates apart) to 1 (down: closed). Coming down fast claps the \
                          plates. A gate here is a foot that is down while the gate is high. With no cable, the \
                          Pedal control is the foot.",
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
            description: "Which cymbal plays. A new one plays from the next stroke.",
            min: 0.0,
            max: 0.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Hi-hat"]),
        ParamSpec {
            name: "position",
            label: "Position",
            description: "Where the next stroke lands: 0% on the top with the tip of the stick, 100% on the edge \
                          with its side.",
            min: 0.0,
            max: 1.0,
            default: 0.3,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent(),
        ParamSpec {
            name: "pedal",
            label: "Pedal",
            description: "The foot when nothing is patched into Pedal: 0% is open, 100% is closed. A cable in Pedal \
                          replaces this knob.",
            min: 0.0,
            max: 1.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .smooth(GLIDE)
        .percent(),
        ParamSpec {
            name: "ring",
            label: "Ring",
            description: "How long the open plates ring. At 2 they last twice as long.",
            min: 0.3,
            max: 3.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .smooth(GLIDE)
        .logarithmic(),
        ParamSpec {
            name: "size",
            label: "Size",
            description: "How big the cymbal is. A smaller one is higher. Acts at the next stroke.",
            min: 0.6,
            max: 1.6,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic(),
        ParamSpec {
            name: "variation",
            label: "Variation",
            description: "How much one stroke differs from the next, as a player's do. 0% repeats every stroke \
                          exactly.",
            min: 0.0,
            max: 1.0,
            default: 0.5,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent(),
        seed_param("Picks the hiss of the plates and how the strokes vary. The same seed repeats them."),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Cymbal::new(config))),
    panel: Panel::new(
        15,
        6,
        &[
            Widget::select(0, 0, "instrument").wide(5),
            Widget::number(10, 0, "seed"),
            Widget::knob(0, 3, "position"),
            Widget::knob(3, 3, "pedal"),
            Widget::knob(6, 3, "ring"),
            Widget::knob(9, 3, "size"),
            Widget::knob(12, 3, "variation"),
        ],
    ),
    displays: &[
        DisplaySpec {
            name: "swing",
            label: "Swing",
            description: "How far the plates swing now, from 0 at rest to 1 for a hard stroke.",
            kind: DisplayKind::Level,
            range: DisplayRange::UNIT,
            text: None,
        },
        DisplaySpec {
            name: "sizzle",
            label: "Sizzle",
            description: "How loud the plates hiss against each other now, from 0 to 1.",
            kind: DisplayKind::Level,
            range: DisplayRange::UNIT,
            text: None,
        },
    ],
    data: &[],
    roles: &[],
};

/// Two lanes per voice: the hiss of the plates, and the player's hand.
pub(crate) const CYMBAL_STREAMS: Streams = Streams::of(&CYMBAL, 2);

/// The lane of the hiss.
const HISS: u32 = 0;

/// The lane of the hand.
const HAND: u32 = 1;

/// The seed word of `lane` on the copy at `channel`. The algorithm needs a
/// nonzero word.
fn word(seed: u32, channel: usize, lane: u32) -> u32 {
    CYMBAL_STREAMS.word(seed, channel, lane).max(1)
}

/// State for `core.acoustic.cymbal`.
struct Cymbal {
    plates: Plates,
    hand: Hand,
    gate: EdgeDetector,
    /// The controls that wait for a stroke.
    instrument: f32,
    position: f32,
    size: f32,
    variation: f32,
    /// The controls that act at once.
    knobs: Knobs<2>,
    /// The knob's seed, the seed in use, and the copy it was taken for.
    seed: u32,
    active: u32,
    channel: usize,
}

impl Cymbal {
    const PEDAL_IN: usize = input_index!(CYMBAL, "pedal");

    const INSTRUMENT: usize = param_index!(CYMBAL, "instrument");
    const POSITION: usize = param_index!(CYMBAL, "position");
    const PEDAL: usize = param_index!(CYMBAL, "pedal");
    const RING: usize = param_index!(CYMBAL, "ring");
    const SIZE: usize = param_index!(CYMBAL, "size");
    const VARIATION: usize = param_index!(CYMBAL, "variation");
    const SEED: usize = param_index!(CYMBAL, "seed");

    /// A cymbal at rest, with every parameter at its default.
    fn new(config: &ModuleConfig) -> Self {
        let default = |i: usize| CYMBAL.params[i].default;
        let seed = default(Self::SEED) as u32;
        Self {
            plates: Plates::new(config.sample_rate, word(seed, 0, HISS)),
            hand: Hand::new(word(seed, 0, HAND)),
            gate: EdgeDetector::new(),
            instrument: default(Self::INSTRUMENT),
            position: default(Self::POSITION),
            size: default(Self::SIZE),
            variation: default(Self::VARIATION),
            knobs: Knobs::new(CYMBAL.params, [Self::PEDAL, Self::RING], config.sample_rate),
            seed,
            active: seed,
            channel: 0,
        }
    }

    /// Starts the noise and the hand again from `seed`. The plates ring on.
    fn reseed(&mut self, seed: u32) {
        self.active = seed;
        self.plates.reseed(word(seed, self.channel, HISS));
        self.hand = Hand::new(word(seed, self.channel, HAND));
    }
}

impl Module for Cymbal {
    /// Takes the running state of another instance (ADR-0022). A copy for
    /// another voice or side starts its own noise when it runs.
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        let Some(other) = other.as_any().downcast_ref::<Self>() else {
            return false;
        };
        self.plates = other.plates;
        self.hand = other.hand;
        self.gate = other.gate;
        self.instrument = other.instrument;
        self.position = other.position;
        self.size = other.size;
        self.variation = other.variation;
        self.knobs = other.knobs;
        self.seed = other.seed;
        self.active = other.active;
        self.channel = other.channel;
        true
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        const INDICES: [usize; 5] = [
            Cymbal::INSTRUMENT,
            Cymbal::POSITION,
            Cymbal::SIZE,
            Cymbal::VARIATION,
            Cymbal::RING,
        ];
        if self.channel != stream_channel(ctx) {
            self.channel = stream_channel(ctx);
            self.reseed(self.active);
        }
        let params = INDICES.map(|index| io.param(index));
        let seed = io.param(Self::SEED);
        // With no cable, the Pedal control is the foot (cymbal.md, Ports).
        let own_pedal = io.uses_default(Self::PEDAL_IN);
        let ([gate, velocity, pedal_in], [out]) = io.split::<3, 1>();
        for i in 0..out.len() {
            let [own_pedal_knob, own_ring] = self.knobs.tick();
            let own = [self.instrument, self.position, self.size, self.variation, own_ring];
            let [instrument, position, size, variation, ring] =
                core::array::from_fn(|k| bounded(&CYMBAL.params[INDICES[k]], params[k].at_or(i, own[k])));
            let next = seed.map_or(i, self.seed, seed_from);
            if next != self.active {
                self.reseed(next);
            }
            let pedal = if own_pedal {
                own_pedal_knob
            } else if pedal_in[i].is_finite() {
                pedal_in[i].clamp(0.0, 1.0)
            } else {
                1.0
            };
            let mut place = position;
            let stroke = self.gate.rising(gate[i]).then(|| {
                let aimed = Stroke {
                    velocity: strength(velocity[i]),
                    place: position,
                    hardness: 0.5,
                };
                let played = self.hand.stroke(variation, aimed);
                place = played.place;
                played.velocity
            });
            let settings = Settings {
                instrument: instrument_of(instrument),
                tune: 1.0 / size,
                place,
                pedal,
                ring,
            };
            out[i] = self.plates.tick(&settings, stroke);
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        let value = bounded(&CYMBAL.params[index], value);
        match index {
            Self::INSTRUMENT => self.instrument = value,
            Self::POSITION => self.position = value,
            Self::SIZE => self.size = value,
            Self::VARIATION => self.variation = value,
            Self::SEED => {
                self.seed = seed_from(value);
                self.reseed(self.seed);
            }
            _ => {
                self.knobs.set(index, value);
            }
        }
    }

    /// The controls that act at once report their glide.
    fn param_glide(&self, index: usize) -> Option<f32> {
        self.knobs.gliding(index)
    }

    /// How far the plates swing and how loud they sizzle.
    fn displays(&self, values: &mut [f32]) {
        if let [swing, sizzle] = values {
            *swing = self.plates.swing().min(1.0);
            *sizzle = self.plates.sizzles();
        }
    }

    /// At rest, with every control at its target, and the noise from its start
    /// (live patching spec, rule 7).
    fn reset(&mut self) {
        self.plates.reset(word(self.active, self.channel, HISS));
        self.hand = Hand::new(word(self.active, self.channel, HAND));
        self.gate.reset();
        self.knobs.settle();
    }
}

#[cfg(test)]
mod tests;
