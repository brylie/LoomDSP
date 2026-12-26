//! `core.acoustic.bars` and `core.acoustic.bells` (MT-ACOUS-01): struck bars
//! and tines, and bells and bowls. Spec: `docs/design/bars-and-bells.md`. The
//! algorithm is [`kudelma_dsp::solids`]; these modules add ports,
//! parameters, and guards. Both play the same code, so an instrument sounds
//! the same on its own module as it did when one module held all eight.

use kudelma_core::signal::{EdgeDetector, pitch};
use kudelma_core::{
    BodyShape, BodyTone, BodyTones, BodyWords, Channels, DisplayFormat, DisplayKind, DisplayRange, DisplaySpec,
    FaceDraw, FaceKind, FaceSpec, Handle, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel, ParamOptions,
    ParamSpec, PortDefault, PortIo, PortRange, PortSpec, ProcessContext, SignalType, Widget, param_index,
};
use kudelma_dsp::solids::{Instrument, Settings, Solid};

use super::{GLIDE, Knobs, LONGEST, OCTAVE, STILL, bounded, note, octave_at, shifted, strength};

/// The instruments of Bars, in the order of its list: bars and tines.
const BAR_INSTRUMENTS: &[Instrument] = &[
    Instrument::Marimba,
    Instrument::Xylophone,
    Instrument::Vibraphone,
    Instrument::Glockenspiel,
    Instrument::Celesta,
    Instrument::Kalimba,
];
/// The instruments of Bells, in the order of its list: those whose modes are
/// pairs that beat.
const BELL_INSTRUMENTS: &[Instrument] = &[Instrument::TubularBells, Instrument::SingingBowl];

/// The choices of Bars that are bars free at both ends, struck where the
/// player chooses.
const FREE: &[u32] = &[0, 1, 2, 3];
/// The choices of Bars with a tube under each bar.
const TUBES: &[u32] = &[0, 1, 2];

/// The choice of `instruments` in `value`.
#[inline]
fn choice(instruments: &[Instrument], value: f32) -> Instrument {
    instruments[(value.round() as usize).min(instruments.len() - 1)]
}

/// What the face of Bars draws for its parameters.
fn bar_body(params: &[f32]) -> BodyShape {
    match choice(BAR_INSTRUMENTS, params[Struck::<false>::INSTRUMENT]) {
        Instrument::Kalimba => BodyShape::Tine,
        _ => BodyShape::Bar,
    }
}

/// What the face of Bells draws for its parameters.
fn bell_body(params: &[f32]) -> BodyShape {
    match choice(BELL_INSTRUMENTS, params[Struck::<true>::INSTRUMENT]) {
        Instrument::SingingBowl => BodyShape::Bowl,
        _ => BodyShape::Tube,
    }
}

/// What rings, how far it swings, and where it is struck (bars-and-bells.md,
/// Face).
static BAR_FACE: FaceSpec = FaceSpec {
    kind: FaceKind::Body,
    handles: &[Handle::along("position")],
    reads: &["swing", "rings"],
    mode: Some("instrument"),
    draws: FaceDraw::Body {
        shape: bar_body,
        // The two halves of a bar sound the same.
        place: |params| 0.5 * params[Struck::<false>::POSITION],
        glow: None,
        swing: "swing",
        rings: "rings",
        rattle: None,
        moves: None,
        hardness: None,
        words: |_| BodyWords::Time("Rings"),
        tones: None,
    },
};

/// A bell's tones, from the tables and the beat its sound is made from. Its
/// ratios do not change with the note, so any note gives them.
fn bell_tones(params: &[f32]) -> Vec<BodyTone> {
    let instrument = choice(BELL_INSTRUMENTS, params[Struck::<true>::INSTRUMENT]);
    let beats = params[Struck::<true>::THIRD].max(0.0);
    instrument
        .tones(440.0, beats)
        .map(|tone| BodyTone {
            ratio: tone.ratio,
            level: tone.level,
            beat: tone.beat,
            upper: tone.upper,
        })
        .collect()
}

/// What rings, its tones, and how fast they beat. A bell is struck in one
/// place, so its one handle is Beats, on the line of its beat
/// (bars-and-bells.md, Face; module-faces.md, The bells form).
static BELL_FACE: FaceSpec = FaceSpec {
    kind: FaceKind::Body,
    handles: &[Handle::along("beats")],
    reads: &["swing", "rings"],
    mode: Some("instrument"),
    draws: FaceDraw::Body {
        shape: bell_body,
        place: |_| 0.0,
        glow: None,
        swing: "swing",
        rings: "rings",
        rattle: None,
        moves: None,
        hardness: None,
        words: |_| BodyWords::Time("Rings"),
        tones: Some(BodyTones {
            tones: bell_tones,
            beats: "beats",
            hardness: "hardness",
        }),
    },
};

/// `core.acoustic.bars` (MT-ACOUS-01): struck bars and plucked tines, one
/// solid for each voice.
pub static BARS: ModuleDescriptor = ModuleDescriptor {
    id: "core.acoustic.bars",
    version: 1,
    name: "Bars",
    category: "Acoustic",
    family: kudelma_core::Family::Sources,
    description: "Struck bars and plucked tines, calculated as you play: marimba, xylophone, vibraphone, \
                  glockenspiel, celesta, and kalimba.",
    inputs: &[
        PortSpec {
            name: "pitch",
            label: "Pitch",
            signal: SignalType::Pitch,
            description: "The note, read when it is struck. 0 is middle C, and +0.1 is one octave up.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "gate",
            label: "Gate",
            signal: SignalType::Gate,
            description: "A rising edge strikes. With Let ring off, the note stops when the gate ends.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "velocity",
            label: "Velocity",
            signal: SignalType::Modulation,
            description: "How fast the mallet lands, from 0 to 1, read when it strikes. Faster is louder and brighter.",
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
            description: "What rings. A new one plays from the next strike, and moves no other control.",
            min: 0.0,
            max: 5.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&[
            "Marimba",
            "Xylophone",
            "Vibraphone",
            "Glockenspiel",
            "Celesta",
            "Kalimba",
        ]),
        ParamSpec {
            name: "hardness",
            label: "Hardness",
            description: "The mallet of the next strike, from soft yarn to hard plastic, or from the flesh of the \
                          thumb to the nail. 50% is the instrument's usual one.",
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
            description: "Where the next strike lands on a bar: 0% is its end, and 100% its middle. Only the bars free at both ends have it.",
            min: 0.0,
            max: 1.0,
            default: 0.84,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent()
        .shown_when("instrument", FREE),
        ParamSpec {
            name: "ring",
            label: "Ring",
            description: "How long it rings: 1 is as the real instrument does, and 2 is twice as long.",
            min: 0.2,
            max: 3.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .smooth(GLIDE)
        .logarithmic(),
        ParamSpec {
            name: "damp",
            label: "Damp",
            description: "A mallet or a hand left on it. At 100% only a dead stroke is left.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .smooth(GLIDE)
        .percent(),
        ParamSpec {
            name: "resonator",
            label: "Resonator",
            description: "How far the tube under the bar is open. An LFO here is a vibraphone's motor.",
            min: 0.0,
            max: 1.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .smooth(GLIDE)
        .percent()
        .shown_when("instrument", TUBES),
        ParamSpec {
            name: "let_ring",
            label: "Let ring",
            description: "On: a note rings out. Off: it stops when the gate ends.",
            min: 0.0,
            max: 1.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Off", "On"]),
        OCTAVE,
    ],
    role: ModuleRole::Dsp(|config| Box::new(Struck::<false>::new(config))),
    panel: Panel::new(17, 12, &[
            Widget::face(0, 0, 17, 6, &BAR_FACE),
            Widget::select(0, 6, "instrument").wide(7),
            Widget::toggle(14, 6, "let_ring"),
            Widget::knob(0, 9, "hardness"),
            Widget::knob(4, 9, "position"),
            Widget::knob(7, 9, "ring"),
            Widget::knob(10, 9, "damp"),
            Widget::knob(13, 9, "resonator"),
        ]),
    displays: &[
        DisplaySpec {
            name: "swing",
            label: "Swing",
            description: "How far it swings now, from 0 at rest to 1 for a hard strike.",
            kind: DisplayKind::Level,
            range: DisplayRange::UNIT,
            text: None,
        },
        DisplaySpec {
            name: "rings",
            label: "Rings",
            description: "How long this note takes to fall 60 dB, with Ring, Damp, and the tube counted in.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: 0.0,
                max: LONGEST,
                unit: "s",
                format: DisplayFormat::Number { decimals: 1 },
            },
            text: None,
        },
    ],
    data: &[],
    roles: &[],
};

/// `core.acoustic.bells` (MT-ACOUS-01): a tubular bell and a singing bowl,
/// whose modes are pairs that beat, one solid for each voice.
pub static BELLS: ModuleDescriptor = ModuleDescriptor {
    id: "core.acoustic.bells",
    version: 1,
    name: "Bells",
    category: "Acoustic",
    family: kudelma_core::Family::Sources,
    description: "A tubular bell and a singing bowl, calculated as you play. Their modes come in pairs that beat.",
    inputs: &[
        PortSpec {
            name: "pitch",
            label: "Pitch",
            signal: SignalType::Pitch,
            description: "The note, read when it is struck. 0 is middle C, and +0.1 is one octave up.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "gate",
            label: "Gate",
            signal: SignalType::Gate,
            description: "A rising edge strikes. With Let ring off, the note stops when the gate ends.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "velocity",
            label: "Velocity",
            signal: SignalType::Modulation,
            description: "How fast the mallet lands, from 0 to 1, read when it strikes. Faster is louder and brighter.",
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
            description: "What rings. A new one plays from the next strike, and moves no other control.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Tubular bells", "Singing bowl"]),
        ParamSpec {
            name: "hardness",
            label: "Hardness",
            description: "The mallet of the next strike, from soft to hard. 50% is the instrument's usual one.",
            min: 0.0,
            max: 1.0,
            default: 0.5,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent(),
        ParamSpec {
            name: "ring",
            label: "Ring",
            description: "How long it rings: 1 is as the real instrument does, and 2 is twice as long.",
            min: 0.2,
            max: 3.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .smooth(GLIDE)
        .logarithmic(),
        ParamSpec {
            name: "damp",
            label: "Damp",
            description: "A mallet or a hand left on it. At 100% only a dead stroke is left.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .smooth(GLIDE)
        .percent(),
        ParamSpec {
            name: "beats",
            label: "Beats",
            description: "How fast the pairs beat: the singing bowl's lowest pair beats this many times a second, and the tubular bell's, which sits higher, about 1.4 times as fast, with higher pairs faster still.",
            min: 0.0,
            max: 4.0,
            default: 1.0,
            unit: "Hz",
            options: ParamOptions::DEFAULT,
        }
        .smooth(GLIDE),
        ParamSpec {
            name: "let_ring",
            label: "Let ring",
            description: "On: a note rings out. Off: it stops when the gate ends.",
            min: 0.0,
            max: 1.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Off", "On"]),
        OCTAVE,
    ],
    role: ModuleRole::Dsp(|config| Box::new(Struck::<true>::new(config))),
    panel: Panel::new(
        17,
        12,
        &[
            Widget::face(0, 0, 17, 6, &BELL_FACE),
            Widget::two_way(0, 6, "instrument").wide(8),
            Widget::toggle(14, 6, "let_ring"),
            Widget::knob(2, 9, "hardness"),
            Widget::knob(6, 9, "beats"),
            Widget::knob(9, 9, "ring"),
            Widget::knob(12, 9, "damp"),
        ],
    ),
    displays: &[
        DisplaySpec {
            name: "swing",
            label: "Swing",
            description: "How far it swings now, from 0 at rest to 1 for a hard strike.",
            kind: DisplayKind::Level,
            range: DisplayRange::UNIT,
            text: None,
        },
        DisplaySpec {
            name: "rings",
            label: "Rings",
            description: "How long this note takes to fall 60 dB, with Ring, Damp, and the tube counted in.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: 0.0,
                max: LONGEST,
                unit: "s",
                format: DisplayFormat::Number { decimals: 1 },
            },
            text: None,
        },
    ],
    data: &[],
    roles: &[],
};

/// State for `core.acoustic.bars` when `BELL` is false, and for
/// `core.acoustic.bells` when it is true. They are two types, so a schedule
/// swap never hands a bar's state to a bell.
#[derive(Clone)]
struct Struck<const BELL: bool> {
    solid: Solid,
    gate: EdgeDetector,
    /// The controls that wait for a strike, and Let ring.
    instrument: f32,
    hardness: f32,
    position: f32,
    let_ring: f32,
    /// Octave, in whole octaves, read at the strike as Pitch is.
    octave: f32,
    /// The controls that act at once: Ring, Damp, and Resonator on Bars, or
    /// Beats on Bells.
    knobs: Knobs<3>,
    /// The note of the last strike, in hertz.
    hz: f32,
    /// How long that note rings, in seconds, for the face: worked out once a
    /// block.
    rings: f32,
}

/// The Position a bell is played with, which it never hears: the usual one.
const NO_PLACE: f32 = 0.84;
/// The Resonator a bell is played with: open, as if it had no tube.
const NO_TUBE: f32 = 1.0;
/// The Beats a bar is played with, which it never hears: the usual one.
const NO_BEATS: f32 = 1.0;

impl<const BELL: bool> Struck<BELL> {
    /// Its descriptor.
    const DESCRIPTOR: &'static ModuleDescriptor = if BELL { &self::BELLS } else { &self::BARS };
    /// Its instruments, in the order of its list.
    const INSTRUMENTS: &'static [Instrument] = if BELL { BELL_INSTRUMENTS } else { BAR_INSTRUMENTS };

    const INSTRUMENT: usize = if BELL {
        param_index!(BELLS, "instrument")
    } else {
        param_index!(BARS, "instrument")
    };
    const HARDNESS: usize = if BELL {
        param_index!(BELLS, "hardness")
    } else {
        param_index!(BARS, "hardness")
    };
    const RING: usize = if BELL {
        param_index!(BELLS, "ring")
    } else {
        param_index!(BARS, "ring")
    };
    const DAMP: usize = if BELL {
        param_index!(BELLS, "damp")
    } else {
        param_index!(BARS, "damp")
    };
    const LET_RING: usize = if BELL {
        param_index!(BELLS, "let_ring")
    } else {
        param_index!(BARS, "let_ring")
    };
    const OCTAVE: usize = if BELL {
        param_index!(BELLS, "octave")
    } else {
        param_index!(BARS, "octave")
    };
    /// Position, on Bars alone. On Bells it names no parameter.
    const POSITION: usize = if BELL {
        usize::MAX
    } else {
        param_index!(BARS, "position")
    };
    /// The third control that acts at once: Beats on Bells, Resonator on Bars.
    const THIRD: usize = if BELL {
        param_index!(BELLS, "beats")
    } else {
        param_index!(BARS, "resonator")
    };

    /// The controls that act at once.
    const GLIDING: [usize; 3] = [Self::RING, Self::DAMP, Self::THIRD];

    /// A solid at rest, with every parameter at its default.
    fn new(config: &ModuleConfig) -> Self {
        let params = Self::DESCRIPTOR.params;
        let default = |i: usize| params[i].default;
        Self {
            solid: Solid::new(config.sample_rate),
            gate: EdgeDetector::new(),
            instrument: default(Self::INSTRUMENT),
            hardness: default(Self::HARDNESS),
            position: if BELL { NO_PLACE } else { default(Self::POSITION) },
            let_ring: default(Self::LET_RING),
            octave: default(Self::OCTAVE),
            knobs: Knobs::new(params, Self::GLIDING, config.sample_rate),
            hz: pitch::to_hz(0.0),
            rings: 0.0,
        }
    }
}

impl<const BELL: bool> Module for Struck<BELL> {
    /// Takes the running state of another instance of the same module
    /// (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let params = Self::DESCRIPTOR.params;
        // The parameters that wait for the strike, then Let ring. Position is
        // read on Bars alone.
        let instrument_in = io.param(Self::INSTRUMENT);
        let hardness_in = io.param(Self::HARDNESS);
        let position_in = (!BELL).then(|| io.param(Self::POSITION));
        let let_ring_in = io.param(Self::LET_RING);
        let octave_in = io.param(Self::OCTAVE);
        let gliding_in = Self::GLIDING.map(|index| io.param(index));
        let ([pitch_in, gate, velocity], [out]) = io.split::<3, 1>();
        let mut last = None;
        for i in 0..out.len() {
            let own_gliding = self.knobs.tick();
            let read =
                |index: usize, value: &kudelma_core::Param<'_>, own: f32| bounded(&params[index], value.at_or(i, own));
            let instrument = read(Self::INSTRUMENT, &instrument_in, self.instrument);
            let hardness = read(Self::HARDNESS, &hardness_in, self.hardness);
            let place = position_in
                .as_ref()
                .map_or(NO_PLACE, |value| read(Self::POSITION, value, self.position));
            let let_ring = read(Self::LET_RING, &let_ring_in, self.let_ring);
            let [ring, damp, third] = core::array::from_fn(|k| read(Self::GLIDING[k], &gliding_in[k], own_gliding[k]));
            let (resonator, beats) = if BELL { (NO_TUBE, third) } else { (third, NO_BEATS) };
            let strike = self.gate.rising(gate[i]).then(|| {
                // Octave, as Pitch, is read at the strike.
                let octave = octave_at(&octave_in, i, self.octave);
                self.hz = note(shifted(pitch_in[i], octave), self.hz);
                strength(velocity[i])
            });
            let settings = Settings {
                instrument: choice(Self::INSTRUMENTS, instrument),
                hz: self.hz,
                hardness,
                place,
                ring,
                damp,
                resonator,
                beats,
            };
            let free = let_ring >= 0.5 || self.gate.is_high();
            out[i] = self.solid.tick(&settings, strike, free);
            last = Some(settings);
        }
        // At rest the face tells of the instrument that the next strike plays.
        let instrument = if self.solid.swing() < STILL {
            choice(Self::INSTRUMENTS, self.instrument)
        } else {
            self.solid.instrument()
        };
        if let Some(settings) = last {
            self.rings = Settings { instrument, ..settings }.rings().min(LONGEST);
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        let Some(spec) = Self::DESCRIPTOR.params.get(index) else {
            return;
        };
        let value = bounded(spec, value);
        match index {
            _ if index == Self::INSTRUMENT => self.instrument = value,
            _ if index == Self::HARDNESS => self.hardness = value,
            _ if index == Self::POSITION => self.position = value,
            _ if index == Self::LET_RING => self.let_ring = value,
            _ if index == Self::OCTAVE => self.octave = value.round(),
            _ => {
                self.knobs.set(index, value);
            }
        }
    }

    /// Ring, Damp, and Resonator or Beats report their glide.
    fn param_glide(&self, index: usize) -> Option<f32> {
        self.knobs.gliding(index)
    }

    /// How far it swings, and how long it rings.
    fn displays(&self, values: &mut [f32]) {
        if let [swing, rings] = values {
            *swing = (2.0 * self.solid.swing()).min(1.0);
            *rings = self.rings;
        }
    }

    /// At rest, with every control at its target (live patching spec, rule 7).
    fn reset(&mut self) {
        self.solid.reset();
        self.gate.reset();
        self.hz = pitch::to_hz(0.0);
        self.rings = 0.0;
        self.knobs.settle();
    }
}

#[cfg(test)]
mod tests;
