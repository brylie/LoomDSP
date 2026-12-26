//! `core.acoustic.plucked-string` (MT-ACOUS-02): a plucked string and the body
//! it is tied to. Spec: `docs/design/plucked-string.md`. The algorithm is
//! [`kudelma_dsp::plucks`]; this module adds ports, parameters, and guards.

use kudelma_core::signal::{EdgeDetector, pitch};
use kudelma_core::{
    BodyShape, BodyWords, Channels, DisplayFormat, DisplayKind, DisplayRange, DisplaySpec, FaceDraw, FaceKind,
    FaceSpec, Handle, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel, ParamOptions, ParamSpec, PortDefault,
    PortIo, PortRange, PortSpec, ProcessContext, SignalType, Widget, param_index,
};
use kudelma_dsp::plucks::{Instrument, Plucked, Settings, Technique};

use super::{GLIDE, Knobs, LONGEST, OCTAVE, STILL, bounded, note, octave_at, shifted, strength};

/// The choice of Instrument in `value`.
#[inline]
fn instrument_of(value: f32) -> Instrument {
    Instrument::ALL[(value.round() as usize).min(Instrument::ALL.len() - 1)]
}

/// The choice of Technique in `value`.
#[inline]
fn technique_of(value: f32) -> Technique {
    Technique::ALL[(value.round() as usize).min(Technique::ALL.len() - 1)]
}

/// Where the string is plucked, as a share of it from the bridge, for the
/// module's parameters.
fn place(params: &[f32]) -> f32 {
    instrument_of(params[Strings::INSTRUMENT]).place_at(params[Strings::POSITION])
}

/// The string, how wide it swings, where it is plucked, and the body behind it
/// (plucked-string.md, Face).
static FACE: FaceSpec = FaceSpec {
    kind: FaceKind::Body,
    handles: &[Handle::along("position")],
    reads: &["swing", "rings"],
    mode: Some("instrument"),
    draws: FaceDraw::Body {
        shape: |_| BodyShape::String,
        place,
        glow: Some("body"),
        swing: "swing",
        rings: "rings",
        rattle: None,
        moves: None,
        hardness: Some("hardness"),
        words: |_| BodyWords::Time("Rings"),
        tones: None,
    },
};

/// `core.acoustic.plucked-string` (MT-ACOUS-02): a plucked string with a body,
/// one for each voice.
pub static PLUCKED_STRING: ModuleDescriptor = ModuleDescriptor {
    id: "core.acoustic.plucked-string",
    version: 1,
    name: "Plucked String",
    category: "Acoustic",
    family: kudelma_core::Family::Sources,
    description: "A plucked string and the body it is tied to, calculated as you play: guitars, harp, lute, koto, and \
                  kora.",
    inputs: &[
        PortSpec {
            name: "pitch",
            label: "Pitch",
            signal: SignalType::Pitch,
            description: "The note, followed while the string rings, so it bends. 0 is middle C, and +0.1 is one \
                          octave up.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "gate",
            label: "Gate",
            signal: SignalType::Gate,
            description: "A rising edge plucks. With Let ring off, the string stops when the gate ends.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "velocity",
            label: "Velocity",
            signal: SignalType::Modulation,
            description: "How far the string is pulled, from 0 to 1, read when it is plucked. Farther is louder and \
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
            description: "Which string and body play. A new one plays from the next pluck, and moves no other control.",
            min: 0.0,
            max: 5.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Nylon guitar", "Steel guitar", "Harp", "Lute", "Koto", "Kora"]),
        ParamSpec {
            name: "technique",
            label: "Technique",
            description: "How the next pluck plays. Harmonic touches the middle of the string, and sounds an octave \
                          up. Snap lets go at the string's fastest.",
            min: 0.0,
            max: 2.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Normal", "Harmonic", "Snap"]),
        ParamSpec {
            name: "hardness",
            label: "Hardness",
            description: "What plucks next, from the flesh of a finger to a hard pick. 50% is the instrument's usual \
                          one.",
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
            description: "Where the next pluck is: 0% at the bridge, and 100% in the middle of the string. 50% is the \
                          instrument's usual place.",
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
            min: 0.1,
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
            description: "The hand on the strings. More of it takes the high partials first.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .smooth(GLIDE)
        .percent(),
        ParamSpec {
            name: "body",
            label: "Body",
            description: "From the string alone to the body alone, for the next pluck.",
            min: 0.0,
            max: 1.0,
            default: 0.75,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent(),
        ParamSpec {
            name: "let_ring",
            label: "Let ring",
            description: "On: a note rings out. Off: the string stops when the gate ends.",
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
    role: ModuleRole::Dsp(|config| Box::new(Strings::new(config))),
    panel: Panel::new(
        16,
        12,
        &[
            Widget::face(0, 0, 16, 6, &FACE),
            Widget::select(0, 6, "instrument").wide(7),
            Widget::select(7, 6, "technique"),
            Widget::toggle(13, 6, "let_ring"),
            Widget::knob(0, 9, "hardness"),
            Widget::knob(4, 9, "position"),
            Widget::knob(7, 9, "ring"),
            Widget::knob(10, 9, "damp"),
            Widget::knob(13, 9, "body"),
        ],
    ),
    displays: &[
        DisplaySpec {
            name: "swing",
            label: "Swing",
            description: "How wide the string swings now, from 0 at rest to 1 for a hard pluck.",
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
    ],
    data: &[],
    roles: &[],
};

/// State for `core.acoustic.plucked-string`.
struct Strings {
    string: Plucked,
    gate: EdgeDetector,
    /// The controls that wait for a pluck, and Let ring.
    instrument: f32,
    technique: f32,
    hardness: f32,
    position: f32,
    body: f32,
    let_ring: f32,
    /// Octave, in whole octaves.
    octave: f32,
    /// The controls that act at once.
    knobs: Knobs<2>,
    /// The last pitch read, with Octave added, and its note in hertz.
    pitch: f32,
    hz: f32,
    /// How long that note rings, in seconds, for the face: worked out once a
    /// block.
    rings: f32,
}

impl Strings {
    const INSTRUMENT: usize = param_index!(PLUCKED_STRING, "instrument");
    const TECHNIQUE: usize = param_index!(PLUCKED_STRING, "technique");
    const HARDNESS: usize = param_index!(PLUCKED_STRING, "hardness");
    const POSITION: usize = param_index!(PLUCKED_STRING, "position");
    const RING: usize = param_index!(PLUCKED_STRING, "ring");
    const DAMP: usize = param_index!(PLUCKED_STRING, "damp");
    const BODY: usize = param_index!(PLUCKED_STRING, "body");
    const LET_RING: usize = param_index!(PLUCKED_STRING, "let_ring");
    const OCTAVE: usize = param_index!(PLUCKED_STRING, "octave");

    /// A string at rest, with every parameter at its default.
    fn new(config: &ModuleConfig) -> Self {
        let default = |i: usize| PLUCKED_STRING.params[i].default;
        Self {
            string: Plucked::new(config.sample_rate),
            gate: EdgeDetector::new(),
            instrument: default(Self::INSTRUMENT),
            technique: default(Self::TECHNIQUE),
            hardness: default(Self::HARDNESS),
            position: default(Self::POSITION),
            body: default(Self::BODY),
            let_ring: default(Self::LET_RING),
            octave: default(Self::OCTAVE),
            knobs: Knobs::new(PLUCKED_STRING.params, [Self::RING, Self::DAMP], config.sample_rate),
            pitch: 0.0,
            hz: pitch::to_hz(0.0),
            rings: 0.0,
        }
    }
}

impl Module for Strings {
    /// Takes the running state of another instance, with the waves on its
    /// strings (ADR-0022). They are copied into this one's, so nothing is
    /// allocated.
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        let Some(other) = other.as_any().downcast_ref::<Self>() else {
            return false;
        };
        if !self.string.copy_from(&other.string) {
            return false;
        }
        self.gate = other.gate;
        self.instrument = other.instrument;
        self.technique = other.technique;
        self.hardness = other.hardness;
        self.position = other.position;
        self.body = other.body;
        self.let_ring = other.let_ring;
        self.octave = other.octave;
        self.knobs = other.knobs;
        self.pitch = other.pitch;
        self.hz = other.hz;
        self.rings = other.rings;
        true
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        const INDICES: [usize; 8] = [
            Strings::INSTRUMENT,
            Strings::TECHNIQUE,
            Strings::HARDNESS,
            Strings::POSITION,
            Strings::RING,
            Strings::DAMP,
            Strings::BODY,
            Strings::LET_RING,
        ];
        let params = INDICES.map(|index| io.param(index));
        let octave_in = io.param(Strings::OCTAVE);
        let ([pitch_in, gate, velocity], [out]) = io.split::<3, 1>();
        let mut last = None;
        for i in 0..out.len() {
            let [own_ring, own_damp] = self.knobs.tick();
            let own = [
                self.instrument,
                self.technique,
                self.hardness,
                self.position,
                own_ring,
                own_damp,
                self.body,
                self.let_ring,
            ];
            let [instrument, technique, hardness, position, ring, damp, body, let_ring] =
                core::array::from_fn(|k| bounded(&PLUCKED_STRING.params[INDICES[k]], params[k].at_or(i, own[k])));
            // A pitch that holds still is worked out once.
            let played = shifted(pitch_in[i], octave_at(&octave_in, i, self.octave));
            if played != self.pitch {
                self.pitch = played;
                self.hz = note(self.pitch, self.hz);
            }
            let pluck = self.gate.rising(gate[i]).then(|| strength(velocity[i]));
            let instrument = instrument_of(instrument);
            let settings = Settings {
                instrument,
                hz: self.hz,
                technique: technique_of(technique),
                hardness: instrument.hardness_at(hardness),
                place: instrument.place_at(position),
                ring,
                damp,
                body,
            };
            let free = let_ring >= 0.5 || self.gate.is_high();
            out[i] = self.string.tick(&settings, pluck, free);
            last = Some(settings);
        }
        // At rest the face tells of the instrument that the next pluck plays.
        let instrument = if self.string.swing() < STILL {
            instrument_of(self.instrument)
        } else {
            self.string.instrument()
        };
        if let Some(settings) = last {
            self.rings = Settings { instrument, ..settings }.rings().min(LONGEST);
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        let value = bounded(&PLUCKED_STRING.params[index], value);
        match index {
            Self::INSTRUMENT => self.instrument = value,
            Self::TECHNIQUE => self.technique = value,
            Self::HARDNESS => self.hardness = value,
            Self::POSITION => self.position = value,
            Self::BODY => self.body = value,
            Self::LET_RING => self.let_ring = value,
            Self::OCTAVE => self.octave = value.round(),
            _ => {
                self.knobs.set(index, value);
            }
        }
    }

    /// Ring and Damp report their glide.
    fn param_glide(&self, index: usize) -> Option<f32> {
        self.knobs.gliding(index)
    }

    /// How wide it swings, and how long it rings.
    fn displays(&self, values: &mut [f32]) {
        if let [swing, rings] = values {
            *swing = self.string.swing().min(1.0);
            *rings = self.rings;
        }
    }

    /// At rest, with every control at its target (live patching spec, rule 7).
    fn reset(&mut self) {
        self.string.reset();
        self.gate.reset();
        self.pitch = 0.0;
        self.hz = pitch::to_hz(0.0);
        self.rings = 0.0;
        self.knobs.settle();
    }
}

#[cfg(test)]
mod tests;
