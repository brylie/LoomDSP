//! `core.acoustic.resonant-body`: the Resonant Body (MT-SRC-06), a bank of modes that
//! rings like a string, a bar, a plate, a membrane, or a tube. Spec:
//! `docs/design/sound-sources.md`, Modal resonator. The algorithm is
//! [`kudelma_dsp::modal`]; this module adds ports, parameters, and guards.

use kudelma_core::signal::{EdgeDetector, pitch};
use kudelma_core::{
    Channels, DisplayFormat, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleConfig, ModuleDescriptor,
    ModuleRole, Panel, ParamOptions, ParamSpec, PortDefault, PortIo, PortRange, PortSpec, ProcessContext, SignalType,
    StemsState, Widget, param_index,
};
use kudelma_dsp::modal::{Bank, Body, MOST_MODES, Settings};

use crate::filter::guard_ringing;
use crate::own_phase::{OCTAVE_PARAM, TUNE_PARAM};
use crate::refresh::Refresh;
use face::RESONANT_BODY_FACE;

/// Its face.
mod face;

/// The shortest and longest decay, in seconds.
const SHORTEST: f32 = 0.01;
const LONGEST: f32 = 30.0;

/// The struck position nearest the edge: at 0 a string would be silent.
const NEAREST_EDGE: f32 = 0.02;

/// A tone below this, 60 dB under the loudest of a strike, no longer moves
/// the picture, whose floor is above it.
const STILL: f32 = 0.001;

/// `core.acoustic.resonant-body` (MT-SRC-06): a bank of modes that rings like a body.
pub static MODAL: ModuleDescriptor = ModuleDescriptor {
    id: "core.acoustic.resonant-body",
    version: 1,
    name: "Resonant Body",
    category: "Acoustic",
    family: kudelma_core::Family::Sources,
    description: "A modal resonator: a bank of tuned modes that rings like a string, a bar, a plate, a drum skin, or a tube when it is \
                  struck or fed a sound.",
    inputs: &[
        PortSpec {
            name: "in",
            label: "In",
            signal: SignalType::Audio,
            description: "A sound that excites the modes.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "strike",
            label: "Strike",
            signal: SignalType::Gate,
            description: "A rising edge strikes the body, so it rings with nothing else patched.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "pitch",
            label: "Pitch",
            signal: SignalType::Pitch,
            description: "The first mode's pitch. 0 is middle C, and +0.1 is one octave up.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Audio,
        description: "The modes' sum. A strike peaks near 1.",
        default: PortDefault::Value(0.0),
        range: PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        ParamSpec {
            name: "body",
            label: "Body",
            description: "What the modes ring like: their frequency ratios, and how loud each rings where it is \
                          struck.",
            min: 0.0,
            max: 4.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["String", "Bar", "Plate", "Membrane", "Tube"]),
        ParamSpec {
            name: "modes",
            label: "Modes",
            description: "How many modes ring. Modes above 0.45 of the sample rate are silent.",
            min: 1.0,
            max: MOST_MODES as f32,
            default: 16.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer(),
        TUNE_PARAM,
        OCTAVE_PARAM,
        ParamSpec {
            name: "decay",
            label: "Decay",
            description: "How long the first mode takes to fall 60 dB.",
            min: SHORTEST,
            max: LONGEST,
            default: 1.5,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic(),
        ParamSpec {
            name: "damping",
            label: "Damping",
            description: "How much faster the higher modes die. At 0 they all fall alike.",
            min: 0.0,
            max: 1.0,
            default: 0.5,
            unit: "",
            options: ParamOptions::DEFAULT,
        },
        ParamSpec {
            name: "position",
            label: "Position",
            description: "Where the body is struck, from near its edge to its middle. It sets how loud each \
                          mode rings.",
            min: NEAREST_EDGE,
            max: 0.5,
            default: 0.2,
            unit: "",
            options: ParamOptions::DEFAULT,
        },
    ],
    role: ModuleRole::Dsp(|config| Box::new(Modal::new(config))),
    panel: Panel::new(
        16,
        11,
        &[
            Widget::face(0, 0, 16, 5, &RESONANT_BODY_FACE),
            Widget::select(0, 5, "body").wide(7),
            Widget::number(12, 5, "modes").wide(4),
            Widget::knob(0, 8, "tune"),
            Widget::number(3, 8, "octave").wide(4),
            Widget::knob(7, 8, "position"),
            Widget::knob(10, 8, "damping"),
            Widget::knob(13, 8, "decay"),
        ],
    ),
    // The face asks for frames only while a tone rings or the pitch moves,
    // so a silent body costs no redraw.
    displays: &[
        DisplaySpec {
            name: face::PITCH,
            label: "Pitch now",
            description: "The pitch at the Pitch input, 0 at middle C.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: -0.5,
                max: 0.5,
                unit: "",
                format: DisplayFormat::Number { decimals: 4 },
            },
            text: None,
        },
        DisplaySpec {
            name: face::MOVING,
            label: "Picture moves",
            description: "1 while a mode rings in the picture, else 0.",
            kind: DisplayKind::Level,
            range: DisplayRange::UNIT,
            text: None,
        },
    ],
    data: &[],
    roles: &[],
};

/// State for `core.acoustic.resonant-body`.
#[derive(Clone)]
struct Modal {
    bank: Bank,
    strike: EdgeDetector,
    body: f32,
    modes: f32,
    tune: f32,
    octave: f32,
    decay: f32,
    damping: f32,
    position: f32,
    /// The last pitch that was a finite number.
    pitch: f32,
    sample_rate: f32,
    /// The pitch the last published picture stands at.
    shown_pitch: f32,
    /// When the picture of the ringing modes is published again.
    refresh: Refresh,
}

impl Modal {
    const BODY: usize = param_index!(MODAL, "body");
    const MODES: usize = param_index!(MODAL, "modes");
    const TUNE: usize = param_index!(MODAL, "tune");
    const OCTAVE: usize = param_index!(MODAL, "octave");
    const DECAY: usize = param_index!(MODAL, "decay");
    const DAMPING: usize = param_index!(MODAL, "damping");
    const POSITION: usize = param_index!(MODAL, "position");

    /// A silent bank, with every parameter at its default.
    fn new(config: &ModuleConfig) -> Self {
        let default = |i: usize| MODAL.params[i].default;
        Self {
            bank: Bank::new(),
            strike: EdgeDetector::new(),
            body: default(Self::BODY),
            modes: default(Self::MODES),
            tune: default(Self::TUNE),
            octave: default(Self::OCTAVE),
            decay: default(Self::DECAY),
            damping: default(Self::DAMPING),
            position: default(Self::POSITION),
            pitch: 0.0,
            sample_rate: config.sample_rate,
            shown_pitch: 0.0,
            refresh: Refresh::new(config.sample_rate),
        }
    }

    /// Every parameter's index, in the order [`Self::settings`] takes them.
    const INDICES: [usize; 7] = [
        Self::BODY,
        Self::MODES,
        Self::TUNE,
        Self::OCTAVE,
        Self::DECAY,
        Self::DAMPING,
        Self::POSITION,
    ];

    /// What the bank rings like with these parameter values, in the order of
    /// [`Self::INDICES`], at `pitch`. The sound and the face both take it
    /// from here.
    #[inline]
    fn settings([body, modes, tune, octave, decay, damping, position]: [f32; 7], pitch: f32) -> Settings {
        let shifted = f64::from(pitch) + f64::from(tune) / 120.0 + f64::from(octave.round()) / 10.0;
        Settings {
            body: Body::ALL[(body.round() as usize).min(Body::ALL.len() - 1)],
            modes: modes.round() as usize,
            hz: f64::from(pitch::to_hz(shifted as f32)),
            decay: f64::from(decay),
            damping: f64::from(damping),
            position: f64::from(position),
        }
    }

    /// True while the picture moves: a mode rings above [`STILL`], or the
    /// pitch is not the one last published.
    fn moves(bank: &Bank, pitch: f32, shown_pitch: &mut f32) -> bool {
        let mut levels = [0.0; MOST_MODES];
        bank.levels(&mut levels);
        let tuned = *shown_pitch != pitch;
        *shown_pitch = pitch;
        tuned || levels.iter().any(|&level| level > STILL)
    }

    /// `value` held in parameter `index`'s range, or `last` when it is not a
    /// finite number (sound-sources.md, Modal resonator, rule 8).
    fn bounded(index: usize, value: f32, last: f32) -> f32 {
        let spec = &MODAL.params[index];
        if value.is_finite() {
            value.clamp(spec.min, spec.max)
        } else {
            last
        }
    }
}

impl Module for Modal {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let params = Self::INDICES.map(|index| io.param(index));
        let ([input, strike, pitch_in], [out]) = io.split::<3, 1>();
        let rate = f64::from(self.sample_rate);
        for i in 0..out.len() {
            let lasts = [
                self.body,
                self.modes,
                self.tune,
                self.octave,
                self.decay,
                self.damping,
                self.position,
            ];
            let values =
                core::array::from_fn(|k| Self::bounded(Self::INDICES[k], params[k].at_or(i, lasts[k]), lasts[k]));
            if pitch_in[i].is_finite() {
                self.pitch = pitch_in[i];
            }
            self.bank.set(Self::settings(values, self.pitch), rate);
            let struck = self.strike.rising(strike[i]);
            out[i] = self.bank.tick(f64::from(guard_ringing(input[i])), struck) as f32;
            let (bank, pitch, shown_pitch) = (&self.bank, self.pitch, &mut self.shown_pitch);
            self.refresh.tick(|| Self::moves(bank, pitch, shown_pitch));
        }
    }

    fn displays(&self, values: &mut [f32]) {
        let now = [self.pitch, f32::from(u8::from(self.refresh.moving()))];
        for (value, now) in values.iter_mut().zip(now) {
            *value = now;
        }
    }

    /// Changes 60 times a second while a mode rings or the pitch moves.
    fn readout_version(&self) -> u32 {
        self.refresh.version()
    }

    /// The pitch and each mode's level now (module-faces.md, The response
    /// curve's stems form).
    fn readout(&self, words: &mut [u32]) {
        let mut state = StemsState {
            pitch: self.pitch,
            ..StemsState::default()
        };
        self.bank.levels(&mut state.levels);
        state.write(words);
    }

    fn set_param(&mut self, index: usize, value: f32) {
        let slot = match index {
            Self::BODY => &mut self.body,
            Self::MODES => &mut self.modes,
            Self::TUNE => &mut self.tune,
            Self::OCTAVE => &mut self.octave,
            Self::DECAY => &mut self.decay,
            Self::DAMPING => &mut self.damping,
            Self::POSITION => &mut self.position,
            _ => return,
        };
        *slot = Self::bounded(index, value, *slot);
    }

    /// Silent, with every mode at rest (live patching spec, rule 7).
    fn reset(&mut self) {
        self.bank.clear();
        self.strike.reset();
        self.refresh.touch();
    }
}

#[cfg(test)]
mod tests;
