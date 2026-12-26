//! `core.acoustic.bowed-string` (MT-ACOUS-03): a string, its bow, and its body.
//! Spec: `docs/design/bowed-string.md`. The algorithm is [`kudelma_dsp::bowed`]; this
//! module adds ports, parameters, and guards.

use kudelma_core::signal::trigger;
use kudelma_core::{
    Channels, FaceDraw, FaceKind, FaceSpec, Handle, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel,
    ParamOptions, ParamSpec, PortDefault, PortIo, PortRange, PortSpec, ProcessContext, SignalType, Widget, param_index,
};
use kudelma_dsp::bowed::Bowed;

use super::bowing::{self, CONTROLS, DISPLAYS, INPUTS, OUT, PLAYER, Player, starts};
use super::{OCTAVE, bounded};
use crate::osc::stream_channel;
use crate::rand::{Streams, seed_from, seed_param};

/// The string, and the bow across it (bowed-string.md, Face).
static FACE: FaceSpec = FaceSpec {
    kind: FaceKind::Body,
    handles: &[Handle::along("position")],
    reads: &["swing", "lasts", "bow_used"],
    mode: Some("instrument"),
    draws: FaceDraw::Body {
        shape: |params| bowing::shape(params, 1),
        place: |params| params[bowing::POSITION],
        glow: None,
        swing: "swing",
        rings: "lasts",
        rattle: None,
        moves: Some("bow_used"),
        hardness: None,
        words: bowing::words,
        tones: None,
    },
};

/// How far the hand swings the pitch either way at first, in cents: inside the
/// 10 to 17.5 cents that string players use (J. Meyer, *Acustica* 76, 1992), and
/// the same as a String Section's, so one can take the other's place.
const NATURAL_VIBRATO: f32 = 12.0;

/// The controls: the player's, the seed of the hair's noise, and the hand's
/// vibrato.
const PARAMS: [ParamSpec; CONTROLS + 3] = {
    let [a, b, c, d, e, f, g, h, i] = PLAYER;
    let seed = seed_param(
        "Picks the noise of the hair and how the hand drifts. The same seed gives the same noise. A new one starts with the next note, or the arm's next stroke.",
    );
    // Every instrument is held back, and so the module is. String Section
    // offers them all.
    let a = a.held_back(&[0, 1, 2, 3, 4, 5]);
    let vibrato = ParamSpec {
        name: "vibrato",
        label: "Vibrato",
        description: "How far the hand rocks the pitch up and down, about six times a second. It starts a moment \
                      after each note and drifts as a player's does. At 0 the hand is still. Harmonics have none. A \
                      patched pitch moves the note as well.",
        min: 0.0,
        max: 50.0,
        default: NATURAL_VIBRATO,
        unit: "cents",
        options: ParamOptions::DEFAULT,
    };
    [a, b, c, d, e, f, g, h, i, seed, vibrato, OCTAVE]
};

/// `core.acoustic.bowed-string` (MT-ACOUS-03): one player for each voice.
pub static BOWED_STRING: ModuleDescriptor = ModuleDescriptor {
    id: "core.acoustic.bowed-string",
    version: 1,
    name: "Bowed String",
    category: "Acoustic",
    family: kudelma_core::Family::Sources,
    description: "A bowed string and the body it is tied to, calculated as you play: violin, viola, cello, double \
                  bass, viola da gamba, and erhu. A moving arm plays it.",
    inputs: &INPUTS,
    outputs: &[
        OUT,
        PortSpec {
            name: "bow",
            label: "Bow",
            signal: SignalType::Modulation,
            description: "Where on the bow the string is, from 0 at its start to 1 at its end. It goes up with one \
                          stroke and down with the next. An Endless bow goes up, or down when Speed is below 0 or the arm \
                          moves back, and goes on from the other end.",
            default: PortDefault::Value(0.0),
            range: PortRange::Span(0.0, 1.0),
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "turn",
            label: "Turn",
            signal: SignalType::Gate,
            description: "A trigger each time the bow begins to go the other way.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::PerChannel,
        },
    ],
    params: &PARAMS,
    role: ModuleRole::Dsp(|config| Box::new(BowedString::new(config))),
    panel: Panel::new(
        26,
        12,
        &[
            Widget::face(0, 0, 26, 6, &FACE),
            Widget::select(0, 6, "instrument").wide(9),
            Widget::select(9, 6, "technique").wide(9),
            Widget::two_way(18, 6, "bow_length").wide(8),
            Widget::knob(0, 9, "speed"),
            Widget::knob(3, 9, "weight"),
            Widget::knob(6, 9, "position"),
            Widget::knob(9, 9, "hair"),
            Widget::knob(12, 9, "body"),
            Widget::knob(15, 9, "mute"),
            Widget::knob(18, 9, "vibrato"),
            Widget::number(21, 9, "seed").wide(5),
        ],
    ),
    displays: &DISPLAYS,
    data: &[],
    roles: &[],
};

/// Bowed String's streams: one lane, the noise of the hair.
pub(crate) const BOWED_STREAMS: Streams = Streams::of(&BOWED_STRING, 1);

/// The noise's seed word for `seed` on the copy at `channel`. The algorithm takes no
/// 0.
fn word(seed: u32, channel: usize) -> u32 {
    BOWED_STREAMS.word(seed, channel, 0).max(1)
}

/// State for `core.acoustic.bowed-string`.
struct BowedString {
    string: Bowed,
    player: Player,
    /// The knob's seed, the seed in use, and the copy it was taken for.
    seed: u32,
    active: u32,
    channel: usize,
    /// How far the hand swings, in cents, as last set.
    vibrato: f32,
}

impl BowedString {
    const SEED: usize = param_index!(BOWED_STRING, "seed");
    const VIBRATO: usize = param_index!(BOWED_STRING, "vibrato");
    const OCTAVE: usize = param_index!(BOWED_STRING, "octave");

    /// A string at rest, with every parameter at its default.
    fn new(config: &ModuleConfig) -> Self {
        let seed = BOWED_STRING.params[Self::SEED].default as u32;
        Self {
            string: Bowed::new(config.sample_rate, word(seed, 0)),
            player: Player::new(config.sample_rate),
            seed,
            active: seed,
            channel: 0,
            vibrato: NATURAL_VIBRATO,
        }
    }

    /// Draws the noise again from `seed`, at the start of a note. What rings goes on.
    fn reseed(&mut self, seed: u32) {
        self.active = seed;
        self.string.reseed(word(seed, self.channel));
    }
}

impl Module for BowedString {
    /// Takes the running state of another instance, with the waves on its string
    /// (ADR-0022). They are copied into this one's, so nothing is allocated.
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        let Some(other) = other.as_any().downcast_ref::<Self>() else {
            return false;
        };
        if !self.string.copy_from(&other.string) {
            return false;
        }
        self.player = other.player;
        self.seed = other.seed;
        self.active = other.active;
        self.channel = other.channel;
        self.vibrato = other.vibrato;
        true
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        if self.channel != stream_channel(ctx) {
            self.channel = stream_channel(ctx);
            self.reseed(self.active);
        }
        let params = core::array::from_fn(|index| io.param(index));
        let seed = io.param(Self::SEED);
        let vibrato = io.param(Self::VIBRATO);
        let octave = io.param(Self::OCTAVE);
        let (inputs, [out, bow, turn]) = io.split::<{ INPUTS.len() }, 3>();
        for i in 0..out.len() {
            let next = seed.map_or(i, self.seed, seed_from);
            let (mut settings, play) = self.player.tick(i, &params, &octave, &inputs);
            settings.vibrato = bounded(&PARAMS[Self::VIBRATO], vibrato.at_or(i, self.vibrato));
            if next != self.active && starts(&play, &self.string) {
                self.reseed(next);
            }
            out[i] = self.string.tick(&settings, play);
            bow[i] = self.string.used();
            turn[i] = trigger(self.string.turned());
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        let value = bounded(&BOWED_STRING.params[index], value);
        if index == Self::SEED {
            self.seed = seed_from(value);
        } else if index == Self::VIBRATO {
            self.vibrato = value;
        } else if index == Self::OCTAVE {
            self.player.set_octave(value);
        } else {
            self.player.set(index, value);
        }
    }

    /// The knobs report their glide.
    fn param_glide(&self, index: usize) -> Option<f32> {
        self.player.glide(index)
    }

    /// How wide it swings, how long a bow lasts, and how much of it is used.
    fn displays(&self, values: &mut [f32]) {
        self.player.displays(self.string.swing(), self.string.used(), values);
    }

    /// At rest, with every control at its target, and the noise from its start (live
    /// patching spec, rule 7).
    fn reset(&mut self) {
        self.active = self.seed;
        self.string.reset(word(self.active, self.channel));
        self.player.reset();
    }
}

#[cfg(test)]
mod tests;
