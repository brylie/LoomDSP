//! `core.acoustic.resonant-body`: the Resonant Body (MT-SRC-06), a bank of modes that
//! rings like a string, a bar, a plate, a membrane, or a tube. Spec:
//! `docs/design/sound-sources.md`, Modal resonator. The algorithm is
//! [`kudelma_dsp::modal`]; this module adds ports, parameters, and guards.

use kudelma_core::signal::{EdgeDetector, pitch};
use kudelma_core::{
    Channels, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel, ParamOptions, ParamSpec, PortDefault, PortIo,
    PortRange, PortSpec, ProcessContext, SignalType, Widget, param_index,
};
use kudelma_dsp::modal::{Bank, Body, MOST_MODES, Settings};

use crate::filter::guard_ringing;
use crate::own_phase::{OCTAVE_PARAM, TUNE_PARAM};

/// The shortest and longest decay, in seconds.
const SHORTEST: f32 = 0.01;
const LONGEST: f32 = 30.0;

/// The struck position nearest the edge: at 0 a string would be silent.
const NEAREST_EDGE: f32 = 0.02;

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
        6,
        &[
            Widget::select(0, 0, "body").wide(7),
            Widget::number(12, 0, "modes").wide(4),
            Widget::knob(0, 3, "tune"),
            Widget::number(3, 3, "octave").wide(4),
            Widget::knob(7, 3, "position"),
            Widget::knob(10, 3, "damping"),
            Widget::knob(13, 3, "decay"),
        ],
    ),
    displays: &[],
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
        }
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
        const INDICES: [usize; 7] = [
            Modal::BODY,
            Modal::MODES,
            Modal::TUNE,
            Modal::OCTAVE,
            Modal::DECAY,
            Modal::DAMPING,
            Modal::POSITION,
        ];
        let params = INDICES.map(|index| io.param(index));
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
            let [body, modes, tune, octave, decay, damping, position] =
                core::array::from_fn(|k| Self::bounded(INDICES[k], params[k].at_or(i, lasts[k]), lasts[k]));
            if pitch_in[i].is_finite() {
                self.pitch = pitch_in[i];
            }
            let shifted = f64::from(self.pitch) + f64::from(tune) / 120.0 + f64::from(octave.round()) / 10.0;
            let hz = f64::from(pitch::to_hz(shifted as f32));
            self.bank.set(
                Settings {
                    body: Body::ALL[(body.round() as usize).min(Body::ALL.len() - 1)],
                    modes: modes.round() as usize,
                    hz,
                    decay: f64::from(decay),
                    damping: f64::from(damping),
                    position: f64::from(position),
                },
                rate,
            );
            let struck = self.strike.rising(strike[i]);
            out[i] = self.bank.tick(f64::from(guard_ringing(input[i])), struck) as f32;
        }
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
    }
}

#[cfg(test)]
mod tests;
