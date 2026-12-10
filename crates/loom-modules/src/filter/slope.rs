//! `loom.filter.slope`: the Slope Filter (MT-FILTER-04), a Butterworth
//! low-pass, high-pass, or all-pass from 6 to 48 dB per octave. Spec:
//! `docs/design/filters.md`, Slope Filter, rules 11 to 14.

use super::tuned_hz;
use crate::fade::Fading;
use loom_core::signal::pitch;
use loom_core::{
    Channels, FillsRole, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel, PanelRead, ParamOptions, ParamSpec,
    PortDefault, PortIo, PortRange, PortSpec, ProcessContext, SignalType, Widget, roles,
};
use loom_dsp::filter::butterworth::{Butterworth, Coefficients, Dampings, Response, section_dampings};
use loom_rt::Smoothed;

/// The responses, in choice order.
const RESPONSES: &[&str] = &["Low-pass", "High-pass", "All-pass"];

/// The slopes, in choice order; each is 6 dB per order.
const SLOPES: &[&str] = &[
    "6 dB/oct",
    "12 dB/oct",
    "18 dB/oct",
    "24 dB/oct",
    "36 dB/oct",
    "48 dB/oct",
];

/// The order of each slope choice.
const ORDERS: [u8; 6] = [1, 2, 3, 4, 6, 8];

/// How long a change of response or slope fades, and how long the cutoff
/// glides (rules 7 and 8).
const GLIDE_SECONDS: f32 = 0.01;

/// `loom.filter.slope`.
pub static SLOPE: ModuleDescriptor = ModuleDescriptor {
    id: "loom.filter.slope",
    version: 1,
    name: "Slope Filter",
    category: "Filter",
    family: loom_core::Family::FiltersAndEffects,
    description: "A low-pass, high-pass, or all-pass filter with a steepness from 6 to 48 dB per octave and no resonance peak. The cutoff input adds pitch: each +0.1 raises the cutoff one octave.",
    inputs: &[
        PortSpec {
            name: "in",
            label: "In",
            signal: SignalType::Audio,
            description: "The audio to filter.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "cutoff",
            label: "Cutoff",
            signal: SignalType::Pitch,
            description: "Moves the cutoff as pitch: each +0.1 raises it one octave.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Audio,
        description: "The filtered audio.",
        default: PortDefault::Value(0.0),
        range: PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        ParamSpec {
            name: "response",
            label: "Response",
            description: "What the filter passes: below the cutoff, above it, or everything with the phase turned.",
            min: 0.0,
            max: 2.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(RESPONSES),
        ParamSpec {
            name: "slope",
            label: "Slope",
            description: "How steeply the filter cuts past the cutoff. At 6 dB per octave the level about halves for each octave beyond it; at 24 dB it falls to about a sixteenth.",
            min: 0.0,
            max: 5.0,
            default: 3.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(SLOPES),
        ParamSpec {
            name: "cutoff",
            label: "Cutoff",
            description: "The frequency where the output is 3 dB down, or where the all-pass is half way round.",
            min: 20.0,
            max: 20_000.0,
            default: 1_000.0,
            unit: "Hz",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic()
        .smooth(GLIDE_SECONDS),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Slope::new(config))),
    panel: Panel::new(
        12,
        5,
        &[
            Widget::select(0, 0, "response"),
            Widget::select(6, 0, "slope"),
            Widget::knob(4, 2, "cutoff"),
        ],
    )
    .spoken(spoken_line),
    displays: &[],
    data: &[],
    roles: &[FillsRole::of(&roles::FILTER)],
};

/// The response for a `response` value.
#[inline]
fn response_of(value: f32) -> Response {
    match value.round() as i32 {
        1 => Response::High,
        2 => Response::All,
        _ => Response::Low,
    }
}

/// The order for a `slope` value.
#[inline]
fn order_of(value: f32) -> u8 {
    ORDERS[(value.round().max(0.0) as usize).min(ORDERS.len() - 1)]
}

/// "Slope Filter, low-pass, 24 dB per octave. Cutoff 1000 Hz." (rule 14).
fn spoken_line(read: &PanelRead<'_>) -> String {
    let params = read.params;
    let response = RESPONSES[(params[Slope::RESPONSE].round().max(0.0) as usize).min(RESPONSES.len() - 1)];
    let order = order_of(params[Slope::SLOPE]);
    let cutoff = SLOPE.params[Slope::CUTOFF].value_text(params[Slope::CUTOFF]);
    format!(
        "Slope Filter, {}, {} dB per octave. Cutoff {cutoff}.",
        response.to_lowercase(),
        6 * u32::from(order)
    )
}

/// One setting's chain: what it is set to, and its state.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Side {
    response: Response,
    order: u8,
    /// The sections' dampings for `order`, worked out once here, not every
    /// sample.
    dampings: Dampings,
    chain: Butterworth,
}

impl Side {
    /// A chain at rest (rule 7: the incoming filter starts from rest).
    fn new(response: Response, order: u8) -> Self {
        Self {
            response,
            order,
            dampings: section_dampings(order),
            chain: Butterworth::new(),
        }
    }

    /// One sample through this side's chain at the integrator's cutoff.
    #[inline]
    fn tick(&mut self, x: f32, cutoff_hz: f32, sample_rate: f32) -> f32 {
        let coefficients =
            Coefficients::with_dampings(self.response, self.order, self.dampings, cutoff_hz, sample_rate);
        self.chain.tick(x, coefficients)
    }
}

/// State for `loom.filter.slope`: one channel.
#[derive(Clone)]
struct Slope {
    sample_rate: f32,
    fade: Fading<Side>,
    /// The cutoff in pitch units, smoothed over 10 ms.
    cutoff: Smoothed,
    response: f32,
    slope: f32,
}

impl Slope {
    const RESPONSE: usize = SLOPE.param_index("response").unwrap();
    const SLOPE: usize = SLOPE.param_index("slope").unwrap();
    const CUTOFF: usize = SLOPE.param_index("cutoff").unwrap();

    fn new(config: &ModuleConfig) -> Self {
        let params = SLOPE.params;
        let rate = config.sample_rate;
        let (response, slope) = (params[Self::RESPONSE].default, params[Self::SLOPE].default);
        Self {
            sample_rate: rate,
            fade: Fading::new(
                Side::new(response_of(response), order_of(slope)),
                (GLIDE_SECONDS * rate).round() as u32,
            ),
            cutoff: Smoothed::new(
                pitch::from_hz(params[Self::CUTOFF].default),
                rate,
                params[Self::CUTOFF].options.smooth_seconds,
            ),
            response,
            slope,
        }
    }
}

impl Module for Slope {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        loom_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (response_p, slope_p, cutoff_p) = (io.param(Self::RESPONSE), io.param(Self::SLOPE), io.param(Self::CUTOFF));
        // `split` binds by position: `in`, `cutoff`, then `out`.
        let ([input, cutoff_in], [out]) = io.split::<2, 1>();
        for i in 0..input.len() {
            let x = loom_dsp::guard(input[i]);
            let cutoff = cutoff_p.map_or(i, self.cutoff.tick(), pitch::from_hz);
            let cutoff_hz = tuned_hz(cutoff + cutoff_in[i], self.sample_rate);
            let response = response_of(response_p.at_or(i, self.response));
            let order = order_of(slope_p.at_or(i, self.slope));
            let target = self.fade.target(
                |side| side.response == response && side.order == order,
                |_| Side::new(response, order),
            );
            let blend = self.fade.tick(target);
            let rate = self.sample_rate;
            let mut y = blend.gain_to * self.fade.side_mut(blend.to).tick(x, cutoff_hz, rate);
            if blend.from != blend.to {
                y += blend.gain_from * self.fade.side_mut(blend.from).tick(x, cutoff_hz, rate);
            }
            out[i] = y;
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::RESPONSE => self.response = value,
            Self::SLOPE => self.slope = value,
            Self::CUTOFF => self.cutoff.set_target(pitch::from_hz(value)),
            _ => {}
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        if index == Self::CUTOFF {
            self.cutoff.gliding().map(pitch::to_hz)
        } else {
            None
        }
    }

    /// Clears the chain and snaps the cutoff to its target (live patching
    /// spec, rule 7).
    fn reset(&mut self) {
        self.fade
            .reset(Side::new(response_of(self.response), order_of(self.slope)));
        let cutoff = self.cutoff.target();
        self.cutoff.reset(cutoff);
    }
}

#[cfg(test)]
mod tests;
