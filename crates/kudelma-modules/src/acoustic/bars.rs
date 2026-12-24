//! `core.acoustic.bars-and-bells` (MT-ACOUS-01): struck bars, bells, bowls,
//! and tines. Spec: `docs/design/bars-and-bells.md`. The algorithm is
//! [`kudelma_dsp::solids`]; this module adds ports, parameters, and guards.

use kudelma_core::signal::{EdgeDetector, pitch};
use kudelma_core::{
    BodyShape, BodyWords, Channels, DisplayFormat, DisplayKind, DisplayRange, DisplaySpec, FaceDraw, FaceKind,
    FaceSpec, Handle, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel, ParamOptions, ParamSpec, PortDefault,
    PortIo, PortRange, PortSpec, ProcessContext, SignalType, Widget, param_index,
};
use kudelma_dsp::solids::{Instrument, Settings, Solid};

use super::{GLIDE, Knobs, LONGEST, STILL, bounded, note, strength};

/// The choices of Instrument that are bars, free at both ends.
const BARS: &[u32] = &[0, 1, 2, 3];
/// The choices of Instrument with a tube under each bar.
const TUBES: &[u32] = &[0, 1, 2];
/// The choices of Instrument whose modes are pairs that beat.
const PAIRS: &[u32] = &[4, 5];

/// The choice of Instrument in `value`.
#[inline]
fn instrument_of(value: f32) -> Instrument {
    Instrument::ALL[(value.round() as usize).min(Instrument::ALL.len() - 1)]
}

/// What the face draws for the module's parameters.
fn body(params: &[f32]) -> BodyShape {
    match instrument_of(params[Bars::INSTRUMENT]) {
        Instrument::TubularBells => BodyShape::Tube,
        Instrument::SingingBowl => BodyShape::Bowl,
        Instrument::Kalimba => BodyShape::Tine,
        Instrument::Marimba
        | Instrument::Xylophone
        | Instrument::Vibraphone
        | Instrument::Glockenspiel
        | Instrument::Celesta => BodyShape::Bar,
    }
}

/// What rings, how far it swings, and where it is struck (bars-and-bells.md,
/// Face).
static FACE: FaceSpec = FaceSpec {
    kind: FaceKind::Body,
    handles: &[Handle::along("position")],
    reads: &["swing", "rings"],
    mode: Some("instrument"),
    draws: FaceDraw::Body {
        shape: body,
        // The two halves of a bar sound the same.
        place: |params| 0.5 * params[Bars::POSITION],
        glow: None,
        swing: "swing",
        rings: "rings",
        rattle: None,
        moves: None,
        words: |_| BodyWords::Time("Rings"),
    },
};

/// `core.acoustic.bars-and-bells` (MT-ACOUS-01): struck bars, bells, bowls,
/// and tines, one solid for each voice.
pub static BARS_AND_BELLS: ModuleDescriptor = ModuleDescriptor {
    id: "core.acoustic.bars-and-bells",
    version: 1,
    name: "Bars and Bells",
    category: "Acoustic",
    family: kudelma_core::Family::Sources,
    description: "Struck bars, bells, bowls, and tines, calculated as you play: marimba, vibraphone, tubular bells, \
                  kalimba, and more.",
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
            max: 7.0,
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
            "Tubular bells",
            "Singing bowl",
            "Kalimba",
            "Celesta",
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
            description: "Where the next strike lands on a bar: 0% is its end, and 100% its middle. Only instruments with bars have it.",
            min: 0.0,
            max: 1.0,
            default: 0.84,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent()
        .shown_when("instrument", BARS),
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
            name: "beats",
            label: "Beats",
            description: "How fast the two modes of each pair beat, for the lowest pair. Higher pairs beat faster.",
            min: 0.0,
            max: 4.0,
            default: 1.0,
            unit: "Hz",
            options: ParamOptions::DEFAULT,
        }
        .smooth(GLIDE)
        .shown_when("instrument", PAIRS),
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
    ],
    role: ModuleRole::Dsp(|config| Box::new(Bars::new(config))),
    panel: Panel::new(17, 12, &[
            Widget::face(0, 0, 17, 6, &FACE),
            Widget::select(0, 6, "instrument").wide(7),
            Widget::toggle(14, 6, "let_ring"),
            Widget::knob(0, 9, "hardness"),
            Widget::knob(4, 9, "position"),
            Widget::knob(4, 9, "beats"),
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

/// State for `core.acoustic.bars-and-bells`.
#[derive(Clone)]
struct Bars {
    solid: Solid,
    gate: EdgeDetector,
    /// The controls that wait for a strike, and Let ring.
    instrument: f32,
    hardness: f32,
    position: f32,
    let_ring: f32,
    /// The controls that act at once.
    knobs: Knobs<4>,
    /// The note of the last strike, in hertz.
    hz: f32,
    /// How long that note rings, in seconds, for the face: worked out once a
    /// block.
    rings: f32,
}

impl Bars {
    const INSTRUMENT: usize = param_index!(BARS_AND_BELLS, "instrument");
    const HARDNESS: usize = param_index!(BARS_AND_BELLS, "hardness");
    const POSITION: usize = param_index!(BARS_AND_BELLS, "position");
    const RING: usize = param_index!(BARS_AND_BELLS, "ring");
    const DAMP: usize = param_index!(BARS_AND_BELLS, "damp");
    const RESONATOR: usize = param_index!(BARS_AND_BELLS, "resonator");
    const BEATS: usize = param_index!(BARS_AND_BELLS, "beats");
    const LET_RING: usize = param_index!(BARS_AND_BELLS, "let_ring");

    /// The controls that act at once.
    const GLIDING: [usize; 4] = [Self::RING, Self::DAMP, Self::RESONATOR, Self::BEATS];

    /// A solid at rest, with every parameter at its default.
    fn new(config: &ModuleConfig) -> Self {
        let default = |i: usize| BARS_AND_BELLS.params[i].default;
        Self {
            solid: Solid::new(config.sample_rate),
            gate: EdgeDetector::new(),
            instrument: default(Self::INSTRUMENT),
            hardness: default(Self::HARDNESS),
            position: default(Self::POSITION),
            let_ring: default(Self::LET_RING),
            knobs: Knobs::new(BARS_AND_BELLS.params, Self::GLIDING, config.sample_rate),
            hz: pitch::to_hz(0.0),
            rings: 0.0,
        }
    }
}

impl Module for Bars {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        const INDICES: [usize; 8] = [
            Bars::INSTRUMENT,
            Bars::HARDNESS,
            Bars::POSITION,
            Bars::RING,
            Bars::DAMP,
            Bars::RESONATOR,
            Bars::BEATS,
            Bars::LET_RING,
        ];
        let params = INDICES.map(|index| io.param(index));
        let ([pitch_in, gate, velocity], [out]) = io.split::<3, 1>();
        let mut last = None;
        for i in 0..out.len() {
            let [own_ring, own_damp, own_resonator, own_beats] = self.knobs.tick();
            let own = [
                self.instrument,
                self.hardness,
                self.position,
                own_ring,
                own_damp,
                own_resonator,
                own_beats,
                self.let_ring,
            ];
            let [instrument, hardness, place, ring, damp, resonator, beats, let_ring] =
                core::array::from_fn(|k| bounded(&BARS_AND_BELLS.params[INDICES[k]], params[k].at_or(i, own[k])));
            let strike = self.gate.rising(gate[i]).then(|| {
                self.hz = note(pitch_in[i], self.hz);
                strength(velocity[i])
            });
            let settings = Settings {
                instrument: instrument_of(instrument),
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
            instrument_of(self.instrument)
        } else {
            self.solid.instrument()
        };
        if let Some(settings) = last {
            self.rings = Settings { instrument, ..settings }.rings().min(LONGEST);
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        let value = bounded(&BARS_AND_BELLS.params[index], value);
        match index {
            Self::INSTRUMENT => self.instrument = value,
            Self::HARDNESS => self.hardness = value,
            Self::POSITION => self.position = value,
            Self::LET_RING => self.let_ring = value,
            _ => {
                self.knobs.set(index, value);
            }
        }
    }

    /// Ring, Damp, Resonator, and Beats report their glide.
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
