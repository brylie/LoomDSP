//! `core.acoustic.drum` (MT-ACOUS-07): a round skin that is struck. Spec:
//! `docs/design/drum.md`. The algorithm is [`kudelma_dsp::skins`]; this module adds
//! ports, parameters, and guards.

use kudelma_core::signal::EdgeDetector;
use kudelma_core::{
    BodyShape, BodyWords, Channels, DisplayFormat, DisplayKind, DisplayRange, DisplaySpec, FaceDraw, FaceKind,
    FaceSpec, Handle, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel, ParamOptions, ParamSpec, PortDefault,
    PortIo, PortRange, PortSpec, ProcessContext, SignalType, Widget, input_index, param_index,
};
use kudelma_dsp::skins::{Instrument, Settings, Skin};

use super::hand::{Hand, Stroke};
use super::{GLIDE, Knobs, OCTAVE, STILL, bounded, hz_shifted, note, octave_at, shifted, strength};
use crate::osc::stream_channel;
use crate::rand::{Streams, seed_from, seed_param};

/// The longest ring that the face tells, in seconds: the lowest timpani's can be
/// longer.
const LONGEST: f32 = 120.0;

/// The bass drum's place in the list.
#[cfg(test)]
const BASS: u32 = 2;

/// The snare drum's place in the list, whose wires have controls.
const SNARE: u32 = 3;

/// How much strokes vary unless set: a player's hand (drum.md, rule 11).
const VARIATION: f32 = 0.5;

/// The choice of Instrument in `value`.
#[inline]
fn instrument_of(value: f32) -> Instrument {
    Instrument::ALL[(value.round() as usize).min(Instrument::ALL.len() - 1)]
}

/// Where the skin is struck, as a share of it from its left rim, for the module's
/// parameters. The middle of the skin is at a half.
fn place(params: &[f32]) -> f32 {
    0.5 * instrument_of(params[Drum::INSTRUMENT]).place_at(params[Drum::POSITION])
}

/// The skin, how far it swings, where it is struck, and the wires below it
/// (drum.md, Face).
static FACE: FaceSpec = FaceSpec {
    kind: FaceKind::Body,
    handles: &[Handle::along("position")],
    reads: &["swing", "rings", "rattle"],
    mode: Some("instrument"),
    draws: FaceDraw::Body {
        shape: |params| BodyShape::Skin {
            wires: instrument_of(params[Drum::INSTRUMENT]).has_snares(),
        },
        place,
        glow: None,
        swing: "swing",
        rings: "rings",
        rattle: Some("rattle"),
        moves: None,
        hardness: Some("hardness"),
        words: |_| BodyWords::Time("Rings"),
        tones: None,
    },
};

/// `core.acoustic.drum` (MT-ACOUS-07): a struck skin, one for each voice.
pub static DRUM: ModuleDescriptor = ModuleDescriptor {
    id: "core.acoustic.drum",
    version: 1,
    name: "Drum",
    category: "Acoustic",
    family: kudelma_core::Family::Sources,
    description: "A struck skin, calculated as you play: tom, bass drum, snare drum, and the kick drum of a drum \
                  kit.",
    inputs: &[
        PortSpec {
            name: "pitch",
            label: "Pitch",
            signal: SignalType::Pitch,
            description: "The note the skin settles on, followed while it rings. 0 is middle C, and +0.1 is one octave up. With no cable, the drum plays its own usual note.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "gate",
            label: "Gate",
            signal: SignalType::Gate,
            description: "A rising edge strikes. The end of the gate does nothing.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "velocity",
            label: "Velocity",
            signal: SignalType::Modulation,
            description: "How hard the stroke is, from 0 to 1, read when it lands. Harder is louder and brighter, and \
                          falls farther in pitch.",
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
            description: "Which drum plays. A new one plays from the next stroke, and moves no other control.",
            min: 0.0,
            max: 6.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Timpani", "Tom", "Bass drum", "Snare drum", "Frame drum", "Hand drum", "Kick drum"])
        .held_back(&[0, 4, 5]),
        ParamSpec {
            name: "hardness",
            label: "Hardness",
            description: "What strikes next, from felt to wood, or on the kick drum from a felt to a plastic beater. 50% is the drum's usual one.",
            min: 0.0,
            max: 1.0,
            default: 0.5,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent(),
        ParamSpec {
            name: "position",
            label: "Position",
            description: "Where the next stroke lands: 0% at the rim, and 100% in the middle of the skin. 50% is the drum's usual place. On the snare drum, the stick catches the hoop near 0%: a rimshot.",
            min: 0.0,
            max: 1.0,
            default: 0.5,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent(),
        ParamSpec {
            name: "pitch_drop",
            label: "Pitch drop",
            description: "How far a hard stroke falls to its note: 0 is not at all, 1 is as far as the real drum, and 2 is twice as far.",
            min: 0.0,
            max: 3.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }.smooth(GLIDE),
        ParamSpec {
            name: "ring",
            label: "Ring",
            description: "How long the main tone rings. At 2 it lasts twice as long. Try 3 for a long concert bass drum.",
            min: 0.2,
            max: 3.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }.smooth(GLIDE)
        .logarithmic(),
        ParamSpec {
            name: "damp",
            label: "Damp",
            description: "A hand on the skin. Halfway up muffles a bass drum. Fully up stops the ring.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }.smooth(GLIDE)
        .percent(),
        ParamSpec {
            name: "snares",
            label: "Snares",
            description: "How loud the wires under the skin are.",
            min: 0.0,
            max: 1.0,
            default: 0.6,
            unit: "",
            options: ParamOptions::DEFAULT,
        }.smooth(GLIDE)
        .percent()
        .shown_when("instrument", &[SNARE]),
        ParamSpec {
            name: "snare_tension",
            label: "Snare tension",
            description: "How tight the wires are. Tighter ones need a harder stroke, and stop sooner.",
            min: 0.0,
            max: 1.0,
            default: 0.4,
            unit: "",
            options: ParamOptions::DEFAULT,
        }.smooth(GLIDE)
        .percent()
        .shown_when("instrument", &[SNARE]),
        ParamSpec {
            name: "variation",
            label: "Variation",
            description: "How much one stroke differs from the next, as a player's do. 0% repeats every stroke exactly.",
            min: 0.0,
            max: 1.0,
            default: VARIATION,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent(),
        seed_param("Picks the sound of the snare wires, the upper ring of the bass drum, and how the strokes vary. The same seed repeats them."),
        OCTAVE,
    ],
    role: ModuleRole::Dsp(|config| Box::new(Drum::new(config))),
    panel: Panel::new(19, 12, &[
            Widget::face(0, 0, 19, 6, &FACE),
            Widget::select(0, 6, "instrument").wide(7),
            Widget::knob(7, 6, "snares"),
            Widget::knob(10, 6, "snare_tension").captioned("Tension"),
            Widget::number(13, 6, "seed"),
            Widget::knob(1, 9, "hardness"),
            Widget::knob(4, 9, "position"),
            Widget::knob(7, 9, "pitch_drop").captioned("Drop"),
            Widget::knob(10, 9, "ring"),
            Widget::knob(13, 9, "damp"),
            Widget::knob(16, 9, "variation"),
        ]),
    displays: &[
        DisplaySpec {
            name: "swing",
            label: "Swing",
            description: "How far the skin swings now, from 0 at rest to 1 for a hard stroke.",
            kind: DisplayKind::Level,
            range: DisplayRange::UNIT,
            text: None,
        },
        DisplaySpec {
            name: "rings",
            label: "Rings",
            description: "How long this note takes to fall 60 dB, with Ring and Damp counted in.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: 0.0,
                max: LONGEST,
                unit: "s",
                format: DisplayFormat::Number { decimals: 1 },
            },
            text: None,
        },
        DisplaySpec {
            name: "rattle",
            label: "Rattle",
            description: "How far the wires of a snare drum are thrown now, from 0 at rest to 1 for a hard stroke.",
            kind: DisplayKind::Level,
            range: DisplayRange::UNIT,
            text: None,
        },
    ],
    data: &[],
    roles: &[],
};

/// Two lanes per voice: the wires or the upper ring of the bass drum, and the
/// player's hand.
pub(crate) const DRUM_STREAMS: Streams = Streams::of(&DRUM, 2);

/// The drum's seed word on the copy at `channel`. The algorithm needs a nonzero word.
fn word(seed: u32, channel: usize) -> u32 {
    DRUM_STREAMS.word(seed, channel, 0).max(1)
}

/// The seed word of the player's hand on the copy at `channel`.
fn hand_word(seed: u32, channel: usize) -> u32 {
    DRUM_STREAMS.word(seed, channel, 1)
}

/// State for `core.acoustic.drum`.
struct Drum {
    skin: Skin,
    hand: Hand,
    gate: EdgeDetector,
    /// The controls that wait for a stroke.
    instrument: f32,
    hardness: f32,
    position: f32,
    variation: f32,
    /// Octave, in whole octaves: on the cable's note, or with none on the
    /// drum's usual note.
    octave: f32,
    /// The controls that act at once.
    knobs: Knobs<5>,
    /// The knob's seed, the seed in use, and the copy it was taken for.
    seed: u32,
    active: u32,
    channel: usize,
    /// The last pitch read, with Octave added, and its note in hertz.
    pitch: f32,
    hz: f32,
    /// How long the note rings, in seconds, for the face: worked out once a
    /// block.
    rings: f32,
}

impl Drum {
    const PITCH: usize = input_index!(DRUM, "pitch");

    const INSTRUMENT: usize = param_index!(DRUM, "instrument");
    const HARDNESS: usize = param_index!(DRUM, "hardness");
    const POSITION: usize = param_index!(DRUM, "position");
    const PITCH_DROP: usize = param_index!(DRUM, "pitch_drop");
    const RING: usize = param_index!(DRUM, "ring");
    const DAMP: usize = param_index!(DRUM, "damp");
    const SNARES: usize = param_index!(DRUM, "snares");
    const SNARE_TENSION: usize = param_index!(DRUM, "snare_tension");
    const VARIATION: usize = param_index!(DRUM, "variation");
    const SEED: usize = param_index!(DRUM, "seed");
    const OCTAVE: usize = param_index!(DRUM, "octave");

    /// The controls that act at once.
    const GLIDING: [usize; 5] = [
        Self::PITCH_DROP,
        Self::RING,
        Self::DAMP,
        Self::SNARES,
        Self::SNARE_TENSION,
    ];

    /// A drum at rest, with every parameter at its default.
    fn new(config: &ModuleConfig) -> Self {
        let default = |i: usize| DRUM.params[i].default;
        let seed = default(Self::SEED) as u32;
        Self {
            skin: Skin::new(config.sample_rate, word(seed, 0)),
            hand: Hand::new(hand_word(seed, 0)),
            gate: EdgeDetector::new(),
            instrument: default(Self::INSTRUMENT),
            hardness: default(Self::HARDNESS),
            position: default(Self::POSITION),
            variation: default(Self::VARIATION),
            octave: default(Self::OCTAVE),
            knobs: Knobs::new(DRUM.params, Self::GLIDING, config.sample_rate),
            seed,
            active: seed,
            channel: 0,
            pitch: 0.0,
            hz: note(0.0, 0.0),
            rings: 0.0,
        }
    }

    /// Starts the drum's noise again from `seed`. The skin rings on.
    fn reseed(&mut self, seed: u32) {
        self.active = seed;
        self.skin.reseed(word(seed, self.channel));
        self.hand = Hand::new(hand_word(seed, self.channel));
    }
}

impl Module for Drum {
    /// Takes the running state of another instance (ADR-0022). A copy for
    /// another voice or side starts its own noise when it runs.
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        let Some(other) = other.as_any().downcast_ref::<Self>() else {
            return false;
        };
        self.skin = other.skin;
        self.hand = other.hand;
        self.gate = other.gate;
        self.instrument = other.instrument;
        self.hardness = other.hardness;
        self.position = other.position;
        self.variation = other.variation;
        self.octave = other.octave;
        self.knobs = other.knobs;
        self.seed = other.seed;
        self.active = other.active;
        self.channel = other.channel;
        self.pitch = other.pitch;
        self.hz = other.hz;
        self.rings = other.rings;
        true
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        const INDICES: [usize; 9] = [
            Drum::VARIATION,
            Drum::INSTRUMENT,
            Drum::HARDNESS,
            Drum::POSITION,
            Drum::PITCH_DROP,
            Drum::RING,
            Drum::DAMP,
            Drum::SNARES,
            Drum::SNARE_TENSION,
        ];
        if self.channel != stream_channel(ctx) {
            self.channel = stream_channel(ctx);
            self.reseed(self.active);
        }
        let params = INDICES.map(|index| io.param(index));
        let seed = io.param(Self::SEED);
        let octave_in = io.param(Self::OCTAVE);
        // With nothing in Pitch, each drum plays its own note (drum.md, Ports).
        let own_note = io.uses_default(Self::PITCH);
        let ([pitch_in, gate, velocity], [out]) = io.split::<3, 1>();
        let mut last = None;
        let mut octave = self.octave;
        for i in 0..out.len() {
            let [own_drop, own_ring, own_damp, own_snares, own_tension] = self.knobs.tick();
            let own = [
                self.variation,
                self.instrument,
                self.hardness,
                self.position,
                own_drop,
                own_ring,
                own_damp,
                own_snares,
                own_tension,
            ];
            let [
                variation,
                instrument,
                hardness,
                position,
                drop,
                ring,
                damp,
                snares,
                tension,
            ] = core::array::from_fn(|k| bounded(&DRUM.params[INDICES[k]], params[k].at_or(i, own[k])));
            let next = seed.map_or(i, self.seed, seed_from);
            if next != self.active {
                self.reseed(next);
            }
            octave = octave_at(&octave_in, i, self.octave);
            // A pitch that holds still is worked out once.
            let played = shifted(pitch_in[i], octave);
            if played != self.pitch {
                self.pitch = played;
                self.hz = note(self.pitch, self.hz);
            }
            let (mut position, mut hardness) = (position, hardness);
            let stroke = self.gate.rising(gate[i]).then(|| {
                let aimed = Stroke {
                    velocity: strength(velocity[i]),
                    place: position,
                    hardness,
                };
                let played = self.hand.stroke(variation, aimed);
                (position, hardness) = (played.place, played.hardness);
                played.velocity
            });
            let instrument = instrument_of(instrument);
            let hz = if own_note {
                // What rings keeps its note until the next stroke.
                let plays = if stroke.is_some() {
                    instrument
                } else {
                    self.skin.instrument()
                };
                hz_shifted(plays.usual_hz(), octave)
            } else {
                self.hz
            };
            let settings = Settings {
                instrument,
                hz,
                hardness: instrument.hardness_at(hardness),
                place: instrument.place_at(position),
                drop,
                ring,
                damp,
                snares,
                tension,
            };
            out[i] = self.skin.tick(&settings, stroke);
            last = Some(settings);
        }
        // At rest the face tells of the drum that the next stroke plays.
        let instrument = if self.skin.swing() < STILL {
            instrument_of(self.instrument)
        } else {
            self.skin.instrument()
        };
        let hz = if own_note {
            hz_shifted(instrument.usual_hz(), octave)
        } else {
            self.hz
        };
        if let Some(settings) = last {
            self.rings = Settings {
                instrument,
                hz,
                ..settings
            }
            .rings()
            .min(LONGEST);
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        let value = bounded(&DRUM.params[index], value);
        match index {
            Self::INSTRUMENT => self.instrument = value,
            Self::HARDNESS => self.hardness = value,
            Self::POSITION => self.position = value,
            Self::VARIATION => self.variation = value,
            Self::OCTAVE => self.octave = value.round(),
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

    /// How far it swings, how long it rings, and how far its wires are thrown.
    fn displays(&self, values: &mut [f32]) {
        if let [swing, rings, rattle] = values {
            *swing = self.skin.swing().min(1.0);
            *rings = self.rings;
            *rattle = self.skin.rattles().min(1.0);
        }
    }

    /// At rest, with every control at its target, and the noise from its start
    /// (live patching spec, rule 7).
    fn reset(&mut self) {
        self.skin.reset(word(self.active, self.channel));
        self.hand = Hand::new(hand_word(self.active, self.channel));
        self.gate.reset();
        self.pitch = 0.0;
        self.hz = note(0.0, 0.0);
        self.rings = 0.0;
        self.knobs.settle();
    }
}

#[cfg(test)]
mod tests;
