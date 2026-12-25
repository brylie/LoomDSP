//! `core.route.mute` (MT-ROUTE-03): silences a signal on a button, or on a
//! gate while one is connected, with a sine-shaped fade. Spec: `docs/design/routing.md`, Mute.

use super::ramp;
use kudelma_core::signal::GateReader;
use kudelma_core::{
    Channels, DisplayFormat, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleConfig, ModuleDescriptor,
    ModuleRole, Panel, ParamOptions, ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext, SignalType, Widget,
    display_index, input_index, output_index, param_index,
};

/// `core.route.mute` (MT-ROUTE-03): silences a signal while its button is on,
/// or, while a cable is in its gate, while the gate is high.
pub static MUTE: ModuleDescriptor = ModuleDescriptor {
    id: "core.route.mute",
    version: 1,
    name: "Mute",
    category: "Route",
    family: kudelma_core::Family::LevelAndRouting,
    description: "Silences a signal while its button is on, with a fade out and a fade in so it never clicks. While a cable is in the gate, the gate decides instead.",
    inputs: &[
        PortSpec {
            name: "in",
            label: "In",
            signal: SignalType::Audio,
            description: "The signal to pass or silence.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "gate",
            label: "Mute gate",
            signal: SignalType::Gate,
            description: "While a cable is in it, the gate decides over the button: high mutes, low plays. Pulled, the button decides again.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Audio,
        description: "The signal, or silence while muted, faded between the two.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        ParamSpec {
            name: "mute",
            label: "Mute",
            description: "Silences the signal. While a cable is in the gate, the gate decides instead.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Off", "On"]),
        // 0 means an instant change, so the time mapping keeps it on the knob,
        // and its logarithmic travel makes short times easy to set
        // (modulation.md, Parameter mapping).
        ParamSpec {
            name: "fade_out",
            label: "Fade out",
            description: "The time a mute takes to fade the signal out to silence. At 0 it is instant, which clicks on audio.",
            min: 0.0,
            max: 30.0,
            default: 0.005,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .time(),
        ParamSpec {
            name: "fade_in",
            label: "Fade in",
            description: "The time the signal takes to fade back in when the mute ends. At 0 it is instant, which clicks on audio.",
            min: 0.0,
            max: 30.0,
            default: 0.005,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .time(),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Mute::new(config))),
    panel: Panel::new(11, 3, &[
            Widget::toggle(0, 0, "mute").lettered("Mute").wide(5).high(3).driven_by("gate", "muted"),
            Widget::knob(5, 0, "fade_out"),
            Widget::knob(8, 0, "fade_in"),
        ]),
    displays: &[DisplaySpec {
        name: "muted",
        label: "Muted",
        description: "On while the signal is muted, by the button or by the gate.",
        kind: DisplayKind::Level,
        range: DisplayRange {
            min: 0.0,
            max: 1.0,
            unit: "",
            format: DisplayFormat::Number { decimals: 0 },
        },
        text: None,
    }],
    data: &[],
    roles: &[],
};

/// The gain for a fade's `progress` from 0 to 1: `sin(progress × π/2)`, a
/// quarter sine. It leaves silence with a slope, so a fade in is heard at
/// once, and meets full gain with no slope, so the end of a fade has no
/// corner. It is the fade-in weight of the sine and cosine fade pair, used
/// here alone (M. Fink, M. Holters, and U. Zölzer, "Signal-Matched
/// Power-Complementary Cross-Fading and Dry-Wet Mixing", DAFx-16, 2016).
/// 0 and 1 map to exactly 0 and 1.
#[inline]
pub(super) fn sine_law(progress: f32) -> f32 {
    if progress <= 0.0 {
        0.0
    } else if progress >= 1.0 {
        1.0
    } else {
        (progress * core::f32::consts::FRAC_PI_2).sin()
    }
}

/// State for `core.route.mute`: the fade's progress, which ramps between 1
/// and 0, and gives the gain through the sine law.
#[derive(Clone)]
pub(super) struct Mute {
    mute: bool,
    fade_out: f32,
    fade_in: f32,
    /// 1 while the signal plays, 0 while it is muted, and between during a
    /// fade. It moves in a straight line; the gain is `sin(progress × π/2)`.
    progress: f32,
    gate: GateReader,
    /// Whether the last frame muted, for the `muted` display.
    muted: bool,
    /// False until the first call, which sets the gain at once, so a Mute
    /// that starts muted, by its button or by a gate high from the start, is
    /// silent from its first frame (live patching, rule 7).
    started: bool,
    sample_rate: f32,
}

impl Mute {
    pub(super) const MUTE: usize = param_index!(MUTE, "mute");
    pub(super) const FADE_OUT: usize = param_index!(MUTE, "fade_out");
    pub(super) const FADE_IN: usize = param_index!(MUTE, "fade_in");
    const MUTED: usize = display_index!(MUTE, "muted");
    const IN: usize = input_index!(MUTE, "in");
    const GATE: usize = input_index!(MUTE, "gate");
    const OUT: usize = output_index!(MUTE, "out");

    /// A module with every parameter at its default, playing.
    pub(super) fn new(config: &ModuleConfig) -> Self {
        Self {
            mute: false,
            fade_out: 0.005,
            fade_in: 0.005,
            progress: 1.0,
            gate: GateReader::new(),
            muted: false,
            started: false,
            sample_rate: config.sample_rate,
        }
    }
}

const _: () = assert!(Mute::IN == 0 && Mute::GATE == 1 && Mute::OUT == 0);

impl Module for Mute {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let mute_param = io.param(Self::MUTE);
        let (fade_out_param, fade_in_param) = (io.param(Self::FADE_OUT), io.param(Self::FADE_IN));
        // A gate jack on a switch decides over the switch while a cable is in
        // it, and the switch decides when it is pulled (ADR-0043, a switched
        // input; naming rule 16, as Transport's Run). A voice past a narrower
        // gate cable reads the default, so it counts as pulled.
        let connected = !io.uses_default(Self::GATE);
        if !connected {
            // On the next connection the gate decides from its first frame.
            self.gate.reset();
        }
        let ([input, gate], [out]) = io.split::<2, 1>();
        for i in 0..out.len() {
            let muted = if connected {
                self.gate.read(gate[i])
            } else {
                mute_param.map_or(i, self.mute, |v| v >= 0.5)
            };
            self.muted = muted;
            let target = if muted { 0.0 } else { 1.0 };
            if !self.started {
                self.started = true;
                self.progress = target;
            }
            // The progress moves at one full fade per fade time, so a fade
            // that turns back part way takes the time for the distance left.
            let seconds = if muted {
                fade_out_param.at_or(i, self.fade_out)
            } else {
                fade_in_param.at_or(i, self.fade_in)
            };
            ramp::toward(
                &mut self.progress,
                target,
                ramp::most_per_frame(seconds, self.sample_rate),
            );
            let gain = sine_law(self.progress);
            // At gain 0 the output is exactly 0, so an infinite input does not
            // leak as NaN.
            out[i] = if gain > 0.0 { input[i] * gain } else { 0.0 };
        }
    }

    /// What decides now: the gate while a cable is in it, and the button
    /// otherwise.
    fn displays(&self, values: &mut [f32]) {
        values[Self::MUTED] = f32::from(u8::from(self.muted));
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::MUTE => self.mute = value >= 0.5,
            Self::FADE_OUT => self.fade_out = value,
            Self::FADE_IN => self.fade_in = value,
            _ => {}
        }
    }

    /// Back to the start: the first frame after sets the gain at once, from
    /// the gate if one is connected and the button otherwise.
    fn reset(&mut self) {
        self.gate.reset();
        self.started = false;
    }
}
