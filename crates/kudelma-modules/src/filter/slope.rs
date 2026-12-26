//! `core.filter.slope`: the Slope Filter (MT-FILTER-04), a Butterworth
//! low-pass, high-pass, or all-pass from 6 to 48 dB per octave. Spec:
//! `docs/design/filters.md`, Slope Filter, rules 11 to 14.

use super::key_track::{KEY_TRACK, KEY_TRACK_AMOUNT, KeyTrack, PITCH_IN};
use super::{FILTER_RANGE_DB, cutoff_display, tuned_hz};
use crate::fade::Fading;
use kudelma_core::signal::pitch;
use kudelma_core::{
    Channels, FaceDraw, FaceKind, FaceSpec, FillsRole, Handle, Module, ModuleConfig, ModuleDescriptor, ModuleRole,
    Panel, PanelRead, ParamOptions, ParamSpec, PortDefault, PortIo, PortRange, PortSpec, ProcessContext, ResponseAxis,
    SignalType, Widget, param_index, roles,
};
use kudelma_dsp::filter::butterworth::{Butterworth, Coefficients, Dampings, Response, magnitude_db, section_dampings};
use kudelma_rt::Smoothed;

/// The responses, in choice order.
const RESPONSES: &[&str] = &["Low-pass", "High-pass", "All-pass"];

/// The choice of the all-pass.
const ALL_PASS: usize = 2;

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

/// `core.filter.slope`.
pub static SLOPE: ModuleDescriptor = ModuleDescriptor {
    id: "core.filter.slope",
    version: 1,
    name: "Slope Filter",
    category: "Filter",
    family: kudelma_core::Family::FiltersAndEffects,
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
        PITCH_IN,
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
        KEY_TRACK,
        KEY_TRACK_AMOUNT,
    ],
    role: ModuleRole::Dsp(|config| Box::new(Slope::new(config))),
    panel: Panel::new(13, 12, &[
            Widget::face(0, 0, 13, 6, &FACE),
            Widget::select(0, 6, "response").wide(7),
            Widget::select(7, 6, "slope"),
            Widget::knob(3, 9, "cutoff"),
            Widget::toggle(7, 9, "key_track"),
        ])
    .spoken(spoken_line),
    displays: &[cutoff_display(24_000.0)],
    data: &[],
    roles: &[FillsRole::of(&roles::FILTER)],
};

/// The Slope Filter's face: its response at the chosen slope, with a handle
/// for the cutoff (rule 14).
static FACE: FaceSpec = FaceSpec {
    kind: FaceKind::ResponseCurve,
    handles: &[Handle::along("cutoff")],
    reads: &["cutoff"],
    mode: Some("slope"),
    draws: FaceDraw::ResponseCurve {
        responses: &["out"],
        magnitude,
        axis: ResponseAxis::Level(FILTER_RANGE_DB),
        every_response: false,
        peaks: None,
        turns: None,
        whole: None,
        follows_scale: false,
        stand: None,
        line: Some(spoken_line),
    },
};

/// The Slope Filter's magnitude for the face, in dB, at the knob's cutoff as
/// the module tunes it.
fn magnitude(params: &[f32], _response: usize, at_hz: f32, sample_rate: f32) -> f32 {
    let (Some(&response), Some(&slope), Some(&cutoff)) = (
        params.get(Slope::RESPONSE),
        params.get(Slope::SLOPE),
        params.get(Slope::CUTOFF),
    ) else {
        return f32::NAN;
    };
    let cutoff_hz = tuned_hz(pitch::from_hz(cutoff), sample_rate);
    magnitude_db(response_of(response), order_of(slope), cutoff_hz, at_hz, sample_rate)
}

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
    // An all-pass has no slope to name: it turns the phase by 90 degrees at
    // the cutoff for each step of its order.
    if response == RESPONSES[ALL_PASS] {
        let degrees = 90 * u32::from(order);
        return format!(
            "Slope Filter, all-pass. Level unchanged, phase turned {degrees} degrees at the cutoff. Cutoff {cutoff}."
        );
    }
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

/// State for `core.filter.slope`: one channel.
#[derive(Clone)]
struct Slope {
    sample_rate: f32,
    fade: Fading<Side>,
    /// The cutoff in pitch units, smoothed over 10 ms.
    cutoff: Smoothed,
    /// The cutoff the last sample used, in Hz: the `cutoff` display value.
    used_cutoff: f32,
    key_track: KeyTrack,
    response: f32,
    slope: f32,
}

impl Slope {
    const RESPONSE: usize = param_index!(SLOPE, "response");
    const SLOPE: usize = param_index!(SLOPE, "slope");
    const CUTOFF: usize = param_index!(SLOPE, "cutoff");
    const KEY_TRACK: usize = param_index!(SLOPE, "key_track");
    const KEY_TRACK_AMOUNT: usize = param_index!(SLOPE, "key_track_amount");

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
            used_cutoff: params[Self::CUTOFF].default,
            key_track: KeyTrack::new(rate),
            response,
            slope,
        }
    }
}

impl Module for Slope {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (response_p, slope_p, cutoff_p) = (io.param(Self::RESPONSE), io.param(Self::SLOPE), io.param(Self::CUTOFF));
        let (track_p, amount_p) = (io.param(Self::KEY_TRACK), io.param(Self::KEY_TRACK_AMOUNT));
        // `split` binds by position: `in`, `cutoff`, `pitch`, then `out`.
        let ([input, cutoff_in, note], [out]) = io.split::<3, 1>();
        for i in 0..input.len() {
            let x = kudelma_dsp::guard(input[i]);
            let cutoff = cutoff_p.map_or(i, self.cutoff.tick(), pitch::from_hz);
            let tracked = self.key_track.tick(i, track_p, amount_p, note[i]);
            let cutoff_hz = tuned_hz(cutoff + cutoff_in[i] + tracked, self.sample_rate);
            self.used_cutoff = cutoff_hz;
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
            Self::KEY_TRACK => self.key_track.set_on(value),
            Self::KEY_TRACK_AMOUNT => self.key_track.set_amount(value),
            _ => {}
        }
    }

    /// The cutoff the last sample used (module-faces.md, The band).
    fn displays(&self, values: &mut [f32]) {
        values[0] = self.used_cutoff;
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        match index {
            Self::CUTOFF => self.cutoff.gliding().map(pitch::to_hz),
            Self::KEY_TRACK_AMOUNT => self.key_track.gliding_amount(),
            _ => None,
        }
    }

    /// Clears the chain and snaps the cutoff to its target (live patching
    /// spec, rule 7).
    fn reset(&mut self) {
        self.fade
            .reset(Side::new(response_of(self.response), order_of(self.slope)));
        self.key_track.reset();
        let cutoff = self.cutoff.target();
        self.cutoff.reset(cutoff);
        self.used_cutoff = tuned_hz(cutoff, self.sample_rate);
    }
}

#[cfg(test)]
mod tests;
