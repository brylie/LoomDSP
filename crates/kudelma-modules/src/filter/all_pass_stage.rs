//! `core.filter.all-pass-stage`: the All-Pass Stage (MT-FILTER-12), one
//! first- or second-order all-pass tuned by pitch, for phasers and phase
//! dispersion. Spec: `docs/design/filters.md`, All-Pass Stage, rules 26 to
//! 28. It is not the All-Pass (`core.filter.all-pass`), a delay with
//! feedback.

use super::{svf_damping, tuned_hz};
use crate::fade::Fading;
use kudelma_core::signal::pitch;
use kudelma_core::{
    Channels, DisplayFormat, DisplayKind, DisplayRange, DisplaySpec, FaceDraw, FaceKind, FaceSpec, Handle, Module,
    ModuleConfig, ModuleDescriptor, ModuleRole, Panel, PanelRead, ParamOptions, ParamSpec, PortDefault, PortIo,
    PortRange, PortSpec, ProcessContext, ResponseAxis, SignalType, Widget, param_index,
};
use kudelma_dsp::filter::{one_pole, svf};
use kudelma_rt::Smoothed;

/// The orders, in choice order.
const ORDERS: &[&str] = &["First", "Second"];

/// The choice that shows Resonance.
const SECOND: &[u32] = &[1];

/// How long a change of order fades, and how long the knobs glide.
const GLIDE_SECONDS: f32 = 0.01;

/// `core.filter.all-pass-stage`.
pub static ALL_PASS_STAGE: ModuleDescriptor = ModuleDescriptor {
    id: "core.filter.all-pass-stage",
    version: 1,
    name: "All-Pass Stage",
    category: "Filter",
    family: kudelma_core::Family::FiltersAndEffects,
    description: "Passes every frequency at the same level and shifts their phase around a chosen frequency, which pitch can move. Chain several and mix with the dry signal for a phaser.",
    inputs: &[
        PortSpec {
            name: "in",
            label: "In",
            signal: SignalType::Audio,
            description: "The audio to shift in phase.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "frequency",
            label: "Frequency",
            signal: SignalType::Pitch,
            description: "Moves the frequency as pitch: each +0.1 raises it one octave. An LFO here sweeps a phaser.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Audio,
        description: "The input at the same level, with its phase shifted.",
        default: PortDefault::Value(0.0),
        range: PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        ParamSpec {
            name: "order",
            label: "Order",
            description: "First turns the phase up to half a cycle, Second up to a whole cycle.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(ORDERS),
        ParamSpec {
            name: "frequency",
            label: "Frequency",
            description: "Where the phase shift is half its total: 90 degrees in First, 180 in Second.",
            min: 20.0,
            max: 20_000.0,
            default: 1_000.0,
            unit: "Hz",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic()
        .smooth(GLIDE_SECONDS),
        ParamSpec {
            name: "resonance",
            label: "Resonance",
            description: "Narrows the range of frequencies over which the phase turns.",
            min: 0.0,
            max: 1.0,
            default: 0.2,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .smooth(GLIDE_SECONDS)
        .shown_when("order", SECOND),
    ],
    role: ModuleRole::Dsp(|config| Box::new(AllPassStage::new(config))),
    panel: Panel::new(
        13,
        12,
        &[
            Widget::face(0, 0, 13, 6, &FACE),
            Widget::select(3, 6, "order").wide(7),
            Widget::knob(3, 9, "frequency"),
            Widget::knob(7, 9, "resonance"),
        ],
    )
    .spoken(spoken_line),
    displays: &[DisplaySpec {
        name: "frequency",
        label: "Frequency",
        description: "The frequency the stage uses now, after its frequency input and assignments.",
        kind: DisplayKind::Level,
        range: DisplayRange {
            min: 0.0,
            max: 24_000.0,
            unit: "Hz",
            format: DisplayFormat::Number { decimals: 0 },
        },
        text: None,
    }],
    data: &[],
    roles: &[],
};

/// The All-Pass Stage's face: its phase, with a handle for the frequency
/// (rule 28). Its level is flat, so a level curve would say nothing.
static FACE: FaceSpec = FaceSpec {
    kind: FaceKind::ResponseCurve,
    handles: &[Handle::along("frequency")],
    reads: &["frequency"],
    mode: Some("order"),
    draws: FaceDraw::ResponseCurve {
        responses: &["out"],
        magnitude: phase_cycles,
        axis: ResponseAxis::Phase,
        every_response: false,
        peaks: None,
        turns: None,
        whole: None,
        follows_scale: false,
        stand: None,
        line: Some(spoken_line),
    },
};

/// The stage's phase for the face, in cycles, 0 or below, at the knobs'
/// values as the module tunes them.
fn phase_cycles(params: &[f32], _response: usize, at_hz: f32, sample_rate: f32) -> f32 {
    let (Some(&order), Some(&frequency), Some(&resonance)) = (
        params.get(AllPassStage::ORDER),
        params.get(AllPassStage::FREQUENCY),
        params.get(AllPassStage::RESONANCE),
    ) else {
        return f32::NAN;
    };
    let hz = tuned_hz(pitch::from_hz(frequency), sample_rate);
    let radians = if is_second(order) {
        svf::all_pass_phase(hz, svf_damping(resonance), at_hz, sample_rate)
    } else {
        one_pole::all_pass_phase(hz, at_hz, sample_rate)
    };
    radians / std::f32::consts::TAU
}

/// "All-Pass Stage, first order. Frequency 1000 Hz." (rule 28). Second adds
/// the resonance.
fn spoken_line(read: &PanelRead<'_>) -> String {
    let params = read.params;
    let frequency = ALL_PASS_STAGE.params[AllPassStage::FREQUENCY].value_text(params[AllPassStage::FREQUENCY]);
    if is_second(params[AllPassStage::ORDER]) {
        let resonance = ALL_PASS_STAGE.params[AllPassStage::RESONANCE].value_text(params[AllPassStage::RESONANCE]);
        format!("All-Pass Stage, second order. Frequency {frequency}, resonance {resonance}.")
    } else {
        format!("All-Pass Stage, first order. Frequency {frequency}.")
    }
}

/// Whether an `order` value is Second.
#[inline]
fn is_second(order: f32) -> bool {
    order >= 0.5
}

/// One order's filter and its state.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Side {
    second: bool,
    first_order: one_pole::OnePole,
    second_order: svf::Svf,
}

impl Side {
    /// A stage at rest.
    fn new(second: bool) -> Self {
        Self {
            second,
            first_order: one_pole::OnePole::new(),
            second_order: svf::Svf::new(),
        }
    }

    /// One sample at `hz` with `damping` for Second. A state below
    /// `filter::FLUSH` is set to 0, so the stage rings down to exact zeros
    /// (rule 6).
    #[inline]
    fn tick(&mut self, x: f32, hz: f32, damping: f32, sample_rate: f32) -> f32 {
        if self.second {
            let c = svf::Coefficients::new(hz, damping, sample_rate);
            let y = self.second_order.tick(x, c).all_pass(c);
            self.second_order.flush();
            y
        } else {
            let y = self
                .first_order
                .tick(x, one_pole::Coefficients::new(hz, sample_rate))
                .all_pass();
            self.first_order.flush();
            y
        }
    }
}

/// State for `core.filter.all-pass-stage`: one channel.
#[derive(Clone)]
struct AllPassStage {
    sample_rate: f32,
    fade: Fading<Side>,
    /// The frequency in pitch units.
    frequency: Smoothed,
    resonance: Smoothed,
    /// The frequency the last sample used, in Hz: the `frequency` display
    /// value.
    used_frequency: f32,
    order: f32,
}

impl AllPassStage {
    const ORDER: usize = param_index!(ALL_PASS_STAGE, "order");
    const FREQUENCY: usize = param_index!(ALL_PASS_STAGE, "frequency");
    const RESONANCE: usize = param_index!(ALL_PASS_STAGE, "resonance");

    fn new(config: &ModuleConfig) -> Self {
        let params = ALL_PASS_STAGE.params;
        let rate = config.sample_rate;
        let order = params[Self::ORDER].default;
        Self {
            sample_rate: rate,
            fade: Fading::new(Side::new(is_second(order)), (GLIDE_SECONDS * rate).round() as u32),
            frequency: Smoothed::new(pitch::from_hz(params[Self::FREQUENCY].default), rate, GLIDE_SECONDS),
            resonance: Smoothed::new(params[Self::RESONANCE].default, rate, GLIDE_SECONDS),
            used_frequency: params[Self::FREQUENCY].default,
            order,
        }
    }
}

impl Module for AllPassStage {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (order_p, frequency_p, resonance_p) = (
            io.param(Self::ORDER),
            io.param(Self::FREQUENCY),
            io.param(Self::RESONANCE),
        );
        // `split` binds by position: `in`, `frequency`, then `out`.
        let ([input, frequency_in], [out]) = io.split::<2, 1>();
        for i in 0..input.len() {
            let x = kudelma_dsp::guard(input[i]);
            let frequency = frequency_p.map_or(i, self.frequency.tick(), pitch::from_hz);
            let hz = tuned_hz(frequency + frequency_in[i], self.sample_rate);
            self.used_frequency = hz;
            let resonance = resonance_p.at_or(i, self.resonance.tick());
            let resonance = if resonance.is_nan() {
                0.0
            } else {
                resonance.clamp(0.0, 1.0)
            };
            let damping = svf_damping(resonance);
            let second = is_second(order_p.at_or(i, self.order));
            let target = self.fade.target(|side| side.second == second, |_| Side::new(second));
            let blend = self.fade.tick(target);
            let rate = self.sample_rate;
            let mut y = blend.gain_to * self.fade.side_mut(blend.to).tick(x, hz, damping, rate);
            if blend.from != blend.to {
                y += blend.gain_from * self.fade.side_mut(blend.from).tick(x, hz, damping, rate);
            }
            out[i] = y;
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::ORDER => self.order = value,
            Self::FREQUENCY => self.frequency.set_target(pitch::from_hz(value)),
            Self::RESONANCE => self.resonance.set_target(value),
            _ => {}
        }
    }

    /// The frequency the last sample used (module-faces.md, The live curve).
    fn displays(&self, values: &mut [f32]) {
        values[0] = self.used_frequency;
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        match index {
            Self::FREQUENCY => self.frequency.gliding().map(pitch::to_hz),
            Self::RESONANCE => self.resonance.gliding(),
            _ => None,
        }
    }

    /// Clears the stage and snaps the knobs to their targets.
    fn reset(&mut self) {
        self.fade.reset(Side::new(is_second(self.order)));
        for smoothed in [&mut self.frequency, &mut self.resonance] {
            smoothed.reset(smoothed.target());
        }
        self.used_frequency = tuned_hz(self.frequency.target(), self.sample_rate);
    }
}

#[cfg(test)]
mod tests;
