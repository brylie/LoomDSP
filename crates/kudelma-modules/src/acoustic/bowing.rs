//! What Bowed String and String Section share: the player's ports, controls, and
//! how they are read (bowed-string.md, Ports and Controls).

use kudelma_core::signal::{EdgeDetector, pitch};
use kudelma_core::{
    BodyShape, BodyWords, Channels, DisplayFormat, DisplayKind, DisplayRange, DisplaySpec, Param, ParamOptions,
    ParamSpec, PortDefault, PortRange, PortSpec, SignalType, param_index,
};
use kudelma_dsp::bowed::{Bowed, Instrument, Play, Settings, Technique};

use super::{BOWED_STRING, GLIDE, Knobs, LONGEST, bounded, note, octave_at, shifted, strength};

/// The player's inputs, in this order on both modules.
pub(super) const INPUTS: [PortSpec; 4] = [
    PortSpec {
        name: "pitch",
        label: "Pitch",
        signal: SignalType::Pitch,
        description: "The note, followed at once, for slides and vibrato. 0 is middle C, and +0.1 is one octave up.",
        default: PortDefault::Value(0.0),
        range: PortRange::Signal,
        channels: Channels::Downmix,
    },
    PortSpec {
        name: "gate",
        label: "Gate",
        signal: SignalType::Gate,
        description: "The bow is on the string and moves while the gate is high. A rising edge starts a note.",
        default: PortDefault::Value(0.0),
        range: PortRange::Signal,
        channels: Channels::Downmix,
    },
    PortSpec {
        name: "velocity",
        label: "Velocity",
        signal: SignalType::Modulation,
        description: "How much of Speed the bow has, from 0 to 1, followed while the note is held. For \
                      Pizzicato, how far the string is pulled, read when the note starts.",
        default: PortDefault::Value(1.0),
        range: PortRange::Span(0.0, 1.0),
        channels: Channels::Downmix,
    },
    PortSpec {
        name: "arm",
        label: "Arm",
        signal: SignalType::Modulation,
        description: "Where the arm is, from -1 to 1, which is the length of the bow. Moving it draws the bow, with \
                      no gate needed. An LFO here plays.",
        default: PortDefault::Value(0.0),
        range: PortRange::Signal,
        channels: Channels::Downmix,
    },
];

/// The sound, the first output of both modules.
pub(super) const OUT: PortSpec = PortSpec {
    name: "out",
    label: "Out",
    signal: SignalType::Audio,
    description: "The sound, one channel for each voice.",
    default: PortDefault::Value(0.0),
    range: PortRange::Signal,
    channels: Channels::PerChannel,
};

/// How many controls the player has: the first ones of both modules.
pub(super) const CONTROLS: usize = 9;

/// Where each control is in [`PLAYER`], and so in the parameters of both modules,
/// which start with the player's.
pub(super) const INSTRUMENT: usize = param_index!(BOWED_STRING, "instrument");
pub(super) const TECHNIQUE: usize = param_index!(BOWED_STRING, "technique");
pub(super) const SPEED: usize = param_index!(BOWED_STRING, "speed");
pub(super) const WEIGHT: usize = param_index!(BOWED_STRING, "weight");
pub(super) const POSITION: usize = param_index!(BOWED_STRING, "position");
pub(super) const BOW_LENGTH: usize = param_index!(BOWED_STRING, "bow_length");
pub(super) const BODY: usize = param_index!(BOWED_STRING, "body");
pub(super) const MUTE: usize = param_index!(BOWED_STRING, "mute");
pub(super) const HAIR: usize = param_index!(BOWED_STRING, "hair");

/// A share of a whole, from 0 to 1, shown in percent, which glides.
pub(super) const fn share(
    name: &'static str,
    label: &'static str,
    description: &'static str,
    default: f32,
) -> ParamSpec {
    ParamSpec {
        name,
        label,
        description,
        min: 0.0,
        max: 1.0,
        default,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .percent()
    .smooth(GLIDE)
}

/// The player's controls, in this order at the start of both modules.
pub(super) const PLAYER: [ParamSpec; CONTROLS] = [
    ParamSpec {
        name: "instrument",
        label: "Instrument",
        description: "Which one plays: its body, the length of its bow, and how long its string rings. A new one \
                      plays at once, and moves no other control.",
        min: 0.0,
        max: 5.0,
        default: 1.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()
    .choices(&["Violin", "Viola", "Cello", "Double bass", "Viola da gamba", "Erhu"]),
    ParamSpec {
        name: "technique",
        label: "Technique",
        description: "What the bow or the hand does with the next note. Détaché is a new stroke for each, and Legato \
                      one long one. Martelé is a short, hard one, Staccato is short and stopped, and Spiccato \
                      bounces. Tremolo trembles. Harmonic is an octave up, and High harmonic two, thin and soft. \
                      Pizzicato is plucked.",
        min: 0.0,
        max: 8.0,
        default: 0.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()
    .choices(&[
        "Détaché",
        "Legato",
        "Martelé",
        "Staccato",
        "Spiccato",
        "Tremolo",
        "Harmonic",
        "High harmonic",
        "Pizzicato",
    ]),
    ParamSpec {
        name: "speed",
        label: "Speed",
        description: "How fast the bow moves. Below 0 it moves the other way, and at 0 it is still and silent. Not \
                      used when plucked.",
        min: -0.6,
        max: 0.6,
        default: 0.2,
        unit: "m/s",
        options: ParamOptions::DEFAULT,
    }
    .signed()
    .smooth(GLIDE),
    ParamSpec {
        name: "weight",
        label: "Weight",
        description: "How hard the bow presses, as a share of what the string bears. Above 60% the note goes flat, \
                      and past 100% it growls. Not used when plucked.",
        min: 0.08,
        max: 1.5,
        default: 0.4,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .smooth(GLIDE)
    .percent(),
    ParamSpec {
        name: "position",
        label: "Position",
        description: "Where the bow is, as a share of the string from the bridge. Nearer the bridge is brighter.",
        min: 0.04,
        max: 0.25,
        default: 0.1,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .smooth(GLIDE)
    .percent(),
    ParamSpec {
        name: "bow_length",
        label: "Bow length",
        description: "Turns: the bow goes the other way when it reaches its end. Endless: it has no end. \
                      Not used when plucked.",
        min: 0.0,
        max: 1.0,
        default: 1.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()
    .choices(&["Endless", "Turns"]),
    share("body", "Body", "From the string alone to the body alone.", 0.8),
    share(
        "mute",
        "Mute",
        "A weight on the bridge, which makes the sound darker and softer.",
        0.0,
    ),
    share(
        "hair",
        "Hair",
        "How rough the hair of the bow is, which is its noise. Not used when plucked.",
        0.4,
    ),
];

/// What the face and the reader are told of both modules.
pub(super) const DISPLAYS: [DisplaySpec; 3] = [
    DisplaySpec {
        name: "swing",
        label: "Swing",
        description: "How wide the string swings now, from 0 at rest to 1.",
        kind: DisplayKind::Level,
        range: DisplayRange::UNIT,
        text: None,
    },
    DisplaySpec {
        name: "lasts",
        label: "Lasts",
        description: "How long one bow lasts at this Speed, or how long a plucked string rings.",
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
        name: "bow_used",
        label: "Bow used",
        description: "How much of the bow is used, from 0 to 1.",
        kind: DisplayKind::Level,
        range: DisplayRange::UNIT,
        text: None,
    },
];

/// The weight past which the string growls.
const GROWLS: f32 = 1.0;

/// The choice of Instrument in `value`.
#[inline]
pub(super) fn instrument_of(value: f32) -> Instrument {
    Instrument::ALL[(value.round() as usize).min(Instrument::ALL.len() - 1)]
}

/// The choice of Technique in `value`.
#[inline]
pub(super) fn technique_of(value: f32) -> Technique {
    Technique::ALL[(value.round() as usize).min(Technique::ALL.len() - 1)]
}

/// Whether the hand plucks, with no bow.
fn is_plucked(params: &[f32]) -> bool {
    technique_of(params[TECHNIQUE]) == Technique::Pizzicato
}

/// What the face draws for a player's parameters, with `bows` bows on the string.
pub(super) fn shape(params: &[f32], bows: u8) -> BodyShape {
    BodyShape::Bowed {
        bows: if is_plucked(params) { 0 } else { bows },
        weight: (params[WEIGHT] * 100.0).round() as u8,
        turns: params[BOW_LENGTH] >= 0.5,
    }
}

/// The words of the face's corner for a player's parameters: what a player most
/// needs to know now.
pub(super) fn words(params: &[f32]) -> BodyWords {
    if is_plucked(params) {
        BodyWords::Time("Rings")
    } else if params[SPEED] == 0.0 {
        BodyWords::Says("Still")
    } else if params[WEIGHT] > GROWLS {
        BodyWords::Says("Growls")
    } else if params[BOW_LENGTH] < 0.5 {
        BodyWords::Says("Endless")
    } else {
        BodyWords::Time("Bow")
    }
}

/// The player's controls as one table, to read a control's range from.
static SPECS: [ParamSpec; CONTROLS] = PLAYER;

/// How many controls glide.
const KNOBS: usize = 6;

/// The controls that glide, in the order of their parameters.
const GLIDING: [usize; KNOBS] = [SPEED, WEIGHT, POSITION, BODY, MUTE, HAIR];

/// The player: the controls, and what was last read of the inputs.
#[derive(Clone, Copy)]
pub(super) struct Player {
    gate: EdgeDetector,
    instrument: f32,
    technique: f32,
    bow_length: f32,
    /// One for each of [`GLIDING`].
    knobs: Knobs<KNOBS>,
    /// Octave, in whole octaves, which its module sets.
    octave: f32,
    /// The last pitch read, with Octave added, and its note in hertz.
    pitch: f32,
    hz: f32,
    /// The last place of the arm that was a number.
    arm: f32,
    /// How long one bow lasts or a pluck rings, in seconds, for the face.
    lasts: f32,
}

impl Player {
    /// A player at rest, with every control at its default.
    pub(super) fn new(sample_rate: f32) -> Self {
        let default = |i: usize| SPECS[i].default;
        Self {
            gate: EdgeDetector::new(),
            instrument: default(INSTRUMENT),
            technique: default(TECHNIQUE),
            bow_length: default(BOW_LENGTH),
            knobs: Knobs::new(&SPECS, GLIDING, sample_rate),
            octave: 0.0,
            pitch: 0.0,
            hz: pitch::to_hz(0.0),
            arm: 0.0,
            lasts: 0.0,
        }
    }

    /// What the instrument is told in frame `i`, from the modulated `params`, its
    /// module's `octave`, and the `inputs`, which are in the order of [`PLAYER`]
    /// and [`INPUTS`].
    #[inline]
    pub(super) fn tick(
        &mut self,
        i: usize,
        params: &[Param<'_>; CONTROLS],
        octave: &Param<'_>,
        inputs: &[&[f32]; INPUTS.len()],
    ) -> (Settings, Play) {
        let read = |index: usize, own: f32| bounded(&SPECS[index], params[index].at_or(i, own));
        let own = self.knobs.tick();
        let [speed, weight, place, body, mute, hair] = core::array::from_fn(|k| read(GLIDING[k], own[k]));
        let [pitch_in, gate, velocity, arm] = inputs;
        // A pitch that holds still is worked out once.
        let played = shifted(pitch_in[i], octave_at(octave, i, self.octave));
        if played != self.pitch {
            self.pitch = played;
            self.hz = note(self.pitch, self.hz);
        }
        if arm[i].is_finite() {
            self.arm = arm[i].clamp(-1.0, 1.0);
        }
        let hard = strength(velocity[i]);
        let strike = self.gate.rising(gate[i]).then_some(hard);
        let settings = Settings {
            instrument: instrument_of(read(INSTRUMENT, self.instrument)),
            technique: technique_of(read(TECHNIQUE, self.technique)),
            speed: speed * hard,
            weight,
            place,
            turns: read(BOW_LENGTH, self.bow_length) >= 0.5,
            body,
            mute,
            hair,
            // Only a solo player's hand rocks. Its module sets it.
            vibrato: 0.0,
        };
        self.lasts = if settings.technique == Technique::Pizzicato {
            settings.instrument.rings_for()
        } else {
            settings.instrument.bow_for(speed).min(LONGEST)
        };
        let play = Play {
            hz: self.hz,
            gate: self.gate.is_high(),
            strike,
            arm: self.arm,
        };
        (settings, play)
    }

    /// Takes `value` for control `index`.
    pub(super) fn set(&mut self, index: usize, value: f32) {
        if self.knobs.set(index, value) {
            return;
        }
        match index {
            INSTRUMENT => self.instrument = value,
            TECHNIQUE => self.technique = value,
            BOW_LENGTH => self.bow_length = value,
            _ => {}
        }
    }

    /// Takes `octaves` for Octave, which each module that plays a player has
    /// at its own place.
    pub(super) fn set_octave(&mut self, octaves: f32) {
        self.octave = octaves.round();
    }

    /// Where control `index` is on its way, if it glides.
    pub(super) fn glide(&self, index: usize) -> Option<f32> {
        self.knobs.gliding(index)
    }

    /// Gives the values of [`DISPLAYS`], for a string that swings `swing` with `used`
    /// of its bow used.
    pub(super) fn displays(&self, swing: f32, used: f32, values: &mut [f32]) {
        if let [shown, lasts, bow] = values {
            *shown = swing.min(1.0);
            *lasts = self.lasts;
            *bow = used;
        }
    }

    /// At rest, with every control at its target.
    pub(super) fn reset(&mut self) {
        self.gate.reset();
        self.arm = 0.0;
        self.pitch = 0.0;
        self.hz = pitch::to_hz(0.0);
        self.lasts = 0.0;
        self.knobs.settle();
    }
}

/// Whether a new Seed begins now: with a new note, or with a stroke that the arm alone
/// starts on `string`. A Seed that moves all the time then costs something once in a
/// note, and not at every sample.
#[inline]
pub(super) fn starts(play: &Play, string: &Bowed) -> bool {
    play.strike.is_some() || string.starts()
}
