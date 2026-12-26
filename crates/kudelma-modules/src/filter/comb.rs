//! `core.filter.comb`: the Comb Filter (MT-FILTER-05), a short tuned delay
//! that boosts (Peaks) or cuts (Notches) a harmonic series. Spec:
//! `docs/design/filters.md`, Comb Filter, rules 15 to 20. The algorithm is
//! [`kudelma_dsp::filter::comb`].

use super::{FILTER_RANGE_DB, tuned_hz};
use kudelma_core::signal::pitch;
use kudelma_core::{
    Channels, DisplayFormat, DisplayKind, DisplayRange, DisplaySpec, FaceDraw, FaceKind, FaceSpec, Handle, Module,
    ModuleConfig, ModuleDescriptor, ModuleRole, Panel, PanelRead, ParamOptions, ParamSpec, PortDefault, PortIo,
    PortRange, PortSpec, ProcessContext, ResponseAxis, SignalType, Widget, param_index,
};
use kudelma_dsp::blend::{Law, MemberFade};
use kudelma_dsp::filter::comb::{self, Comb as CombLine, Form, Settings};
use kudelma_rt::Smoothed;

/// The forms, in choice order.
const FORMS: &[&str] = &["Peaks", "Notches"];

/// The choice that shows Feedback, and the one that shows Depth.
const PEAKS: &[u32] = &[0];
const NOTCHES: &[u32] = &[1];

/// The lowest frequency the comb tunes to: its line holds one period of it
/// (rule 17).
const LOWEST_HZ: f32 = 20.0;

/// How long a change of form fades, and how long the knobs glide.
const GLIDE_SECONDS: f32 = 0.01;

/// `core.filter.comb`.
pub static COMB: ModuleDescriptor = ModuleDescriptor {
    id: "core.filter.comb",
    version: 1,
    name: "Comb Filter",
    category: "Filter",
    family: kudelma_core::Family::FiltersAndEffects,
    description: "A short tuned delay that boosts or cuts a series of harmonics; with feedback near 100% it rings like a string. The frequency input adds pitch: each +0.1 raises it one octave.",
    inputs: &[
        PortSpec {
            name: "in",
            label: "In",
            signal: SignalType::Audio,
            description: "The audio to filter. Noise or a short click makes a plucked tone.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "frequency",
            label: "Frequency",
            signal: SignalType::Pitch,
            description: "Moves the frequency as pitch: each +0.1 raises it one octave. A note's pitch here tunes the comb to the note.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "feedback",
            label: "Feedback",
            signal: SignalType::Modulation,
            description: "Adds to Feedback, as a share: +0.1 adds 10 points. Peaks only.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Audio,
        description: "The filtered audio. Its highest peak is at the input's level.",
        default: PortDefault::Value(0.0),
        range: PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        ParamSpec {
            name: "form",
            label: "Form",
            description: "Peaks boosts the harmonics of the frequency. Notches cuts between them.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(FORMS),
        ParamSpec {
            name: "frequency",
            label: "Frequency",
            description: "The fundamental of the harmonic series.",
            min: LOWEST_HZ,
            max: 5_000.0,
            // Middle C to within 0.03 cents, so a new comb is in tune with a
            // new oscillator, and its text reads "261.63 Hz".
            default: 261.63,
            unit: "Hz",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic()
        .smooth(GLIDE_SECONDS),
        ParamSpec {
            name: "feedback",
            label: "Feedback",
            description: "Peaks only. How strongly the echo is fed back. Near 100% it rings; below 0 the peaks move to the odd harmonics an octave down.",
            min: -1.0,
            max: 1.0,
            default: 0.9,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
.signed()
        .percent()
        .smooth(GLIDE_SECONDS)
        .shown_when("form", PEAKS),
        ParamSpec {
            name: "depth",
            label: "Depth",
            description: "Notches only. How deep the notches are. At 100% they reach silence.",
            min: 0.0,
            max: 1.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent()
        .smooth(GLIDE_SECONDS)
        .shown_when("form", NOTCHES),
        ParamSpec {
            name: "damping",
            label: "Damping",
            description: "Darkens the echo, so the high harmonics fade first, as on a plucked string.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent()
        .smooth(GLIDE_SECONDS),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Comb::new(config))),
    panel: Panel::new(13, 12, &[
            Widget::face(0, 0, 13, 6, &FACE),
            Widget::two_way(3, 6, "form").wide(7),
            Widget::knob(1, 9, "frequency"),
            Widget::knob(5, 9, "feedback"),
            Widget::knob(5, 9, "depth"),
            Widget::knob(9, 9, "damping"),
        ])
    .spoken(spoken_line),
    displays: &[DisplaySpec {
        name: "frequency",
        label: "Frequency",
        description: "The frequency the comb is tuned to now, after its frequency input and assignments.",
        kind: DisplayKind::Level,
        range: DisplayRange {
            min: 0.0,
            max: 24_000.0,
            unit: "Hz",
            format: DisplayFormat::Number { decimals: 0 },
        },
        text: None,
    },
    DisplaySpec {
        name: "feedback",
        label: "Feedback",
        description: "The feedback the comb uses now, from -1 to 1, after its feedback input and assignments.",
        kind: DisplayKind::Level,
        range: DisplayRange {
            min: -1.0,
            max: 1.0,
            unit: "",
            format: DisplayFormat::Number { decimals: 2 },
        },
        text: None,
    }],
    data: &[],
    roles: &[],
};

/// The Comb Filter's face: its teeth, with one handle for the frequency and
/// the feedback, or the depth in Notches (rule 20).
static FACE: FaceSpec = FaceSpec {
    kind: FaceKind::ResponseCurve,
    handles: &[Handle::either("frequency", "feedback", "depth")],
    reads: &["frequency", "feedback"],
    mode: Some("form"),
    draws: FaceDraw::ResponseCurve {
        responses: &["out"],
        magnitude,
        axis: ResponseAxis::Level(FILTER_RANGE_DB),
        every_response: false,
        peaks: None,
        turns: Some(turns),
        whole: None,
        follows_scale: false,
        stand: None,
        line: Some(spoken_line),
    },
};

/// The highest frequency a face shows, so its teeth end there.
const FACE_TOP_HZ: f32 = 20_000.0;

/// How far past the top of the face its turns go on, as a ratio, so the face
/// knows the width of the last tooth on it. The teeth crowd from about the
/// ninth, and the tenth is 10 / 9 of it.
const PAST_TOP: f32 = 1.15;

/// The frequency the comb tunes to for a pitch: no lower than its line
/// holds, and no higher than a third of the sample rate, because the line's
/// shortest delay is three samples (rule 17).
#[inline]
fn comb_hz(pitch_value: f32, sample_rate: f32) -> f32 {
    tuned_hz(pitch_value, sample_rate).clamp(LOWEST_HZ, sample_rate / 3.0)
}

/// What the comb is set to, as the module uses it: the form, the frequency
/// in Hz, the feedback or the depth, and the damping. `None` for a short
/// list.
fn tuned(params: &[f32], sample_rate: f32) -> Option<(Form, f32, f32, f32)> {
    let at = |index: usize| params.get(index).copied();
    let (form, amount) = if is_notches(at(Comb::FORM)?) {
        (Form::Notches, share(at(Comb::DEPTH)?, 0.0, 1.0, 0.0))
    } else {
        (Form::Peaks, share(at(Comb::FEEDBACK)?, -1.0, 1.0, 0.0))
    };
    let hz = comb_hz(pitch::from_hz(at(Comb::FREQUENCY)?), sample_rate);
    Some((form, hz, amount, share(at(Comb::DAMPING)?, 0.0, 1.0, 0.0)))
}

/// The Comb Filter's magnitude for the face, in dB.
fn magnitude(params: &[f32], _response: usize, at_hz: f32, sample_rate: f32) -> f32 {
    tuned(params, sample_rate).map_or(f32::NAN, |(form, hz, amount, damping)| {
        comb::magnitude_db(form, hz, amount, damping, at_hz, sample_rate)
    })
}

/// Every peak and floor of the Comb Filter's teeth on the face, in Hz, and
/// those of the next tooth past it.
fn turns(params: &[f32], sample_rate: f32) -> Vec<f32> {
    tuned(params, sample_rate).map_or_else(Vec::new, |(form, hz, amount, damping)| {
        let top = FACE_TOP_HZ.min(sample_rate * 0.5) * PAST_TOP;
        comb::turns(form, hz, amount, damping, sample_rate, top).collect()
    })
}

/// "Comb Filter, peaks at 261.63 Hz. Feedback 90%." (rule 20). Notches name
/// the depth, and a damping above 0 is added.
fn spoken_line(read: &PanelRead<'_>) -> String {
    let params = read.params;
    let text = |index: usize| COMB.params[index].value_text(params[index]);
    let frequency = text(Comb::FREQUENCY);
    let (form, amount) = if is_notches(params[Comb::FORM]) {
        ("notches", format!("Depth {}", text(Comb::DEPTH)))
    } else {
        ("peaks", format!("Feedback {}", text(Comb::FEEDBACK)))
    };
    let damping = if params[Comb::DAMPING] > 0.0 {
        format!(", damping {}", text(Comb::DAMPING))
    } else {
        String::new()
    };
    format!("Comb Filter, {form} at {frequency}. {amount}{damping}.")
}

/// Whether a `form` value is Notches.
#[inline]
fn is_notches(form: f32) -> bool {
    form >= 0.5
}

/// State for `core.filter.comb`: one channel.
#[derive(Clone)]
struct Comb {
    sample_rate: f32,
    /// One comb per form: 0 Peaks, 1 Notches.
    combs: [CombLine; 2],
    fade: MemberFade,
    /// The frequency in pitch units.
    frequency: Smoothed,
    /// The frequency the last sample used, in Hz: the `frequency` display
    /// value.
    used_hz: f32,
    /// The feedback the last sample used: the `feedback` display value.
    used_feedback: f32,
    feedback: Smoothed,
    depth: Smoothed,
    damping: Smoothed,
    form: f32,
}

impl Comb {
    const FORM: usize = param_index!(COMB, "form");
    const FREQUENCY: usize = param_index!(COMB, "frequency");
    const FEEDBACK: usize = param_index!(COMB, "feedback");
    const DEPTH: usize = param_index!(COMB, "depth");
    const DAMPING: usize = param_index!(COMB, "damping");

    fn new(config: &ModuleConfig) -> Self {
        let params = COMB.params;
        let rate = config.sample_rate;
        let smoothed = |index: usize| Smoothed::new(params[index].default, rate, GLIDE_SECONDS);
        let form = params[Self::FORM].default;
        Self {
            sample_rate: rate,
            combs: [CombLine::new(LOWEST_HZ, rate), CombLine::new(LOWEST_HZ, rate)],
            fade: MemberFade::new((GLIDE_SECONDS * rate).round() as u32, usize::from(is_notches(form))),
            frequency: Smoothed::new(pitch::from_hz(params[Self::FREQUENCY].default), rate, GLIDE_SECONDS),
            used_hz: params[Self::FREQUENCY].default,
            used_feedback: params[Self::FEEDBACK].default,
            feedback: smoothed(Self::FEEDBACK),
            depth: smoothed(Self::DEPTH),
            damping: smoothed(Self::DAMPING),
            form,
        }
    }
}

/// A finite share in `min..=max`; NaN reads `fallback`.
#[inline]
fn share(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_nan() {
        fallback
    } else {
        value.clamp(min, max)
    }
}

impl Module for Comb {
    /// Takes the running state of another instance, copying the lines into
    /// this one's buffers (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        let Some(other) = other.as_any().downcast_ref::<Self>() else {
            return false;
        };
        let [a, b] = &mut self.combs;
        if !(a.copy_from(&other.combs[0]) && b.copy_from(&other.combs[1])) {
            return false;
        }
        self.sample_rate = other.sample_rate;
        self.fade = other.fade;
        self.frequency = other.frequency;
        self.used_hz = other.used_hz;
        self.used_feedback = other.used_feedback;
        self.feedback = other.feedback;
        self.depth = other.depth;
        self.damping = other.damping;
        self.form = other.form;
        true
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (form_p, frequency_p, feedback_p, depth_p, damping_p) = (
            io.param(Self::FORM),
            io.param(Self::FREQUENCY),
            io.param(Self::FEEDBACK),
            io.param(Self::DEPTH),
            io.param(Self::DAMPING),
        );
        // `split` binds by position: `in`, `frequency`, `feedback`, then
        // `out`.
        let ([input, frequency_in, feedback_in], [out]) = io.split::<3, 1>();
        for i in 0..input.len() {
            let x = kudelma_dsp::guard(input[i]);
            let frequency = frequency_p.map_or(i, self.frequency.tick(), pitch::from_hz);
            let hz = comb_hz(frequency + frequency_in[i], self.sample_rate);
            self.used_hz = hz;
            let feedback = share(
                feedback_p.at_or(i, self.feedback.tick()) + kudelma_dsp::guard(feedback_in[i]),
                -1.0,
                1.0,
                0.0,
            );
            self.used_feedback = feedback;
            let depth = share(depth_p.at_or(i, self.depth.tick()), 0.0, 1.0, 0.0);
            let damping = share(damping_p.at_or(i, self.damping.tick()), 0.0, 1.0, 0.0);
            let target = usize::from(is_notches(form_p.at_or(i, self.form)));
            if target != self.fade.member() && !self.fade.is_fading() {
                // The incoming comb starts from rest (rule 7).
                self.combs[target].reset();
            }
            let blend = self.fade.tick_with(target, Law::Linear);
            let rate = self.sample_rate;
            let settings = |member: usize| match member {
                0 => Settings::new(Form::Peaks, hz, feedback, damping, rate),
                _ => Settings::new(Form::Notches, hz, depth, damping, rate),
            };
            let mut y = blend.gain_to * self.combs[blend.to].tick(x, settings(blend.to));
            if blend.from != blend.to {
                y += blend.gain_from * self.combs[blend.from].tick(x, settings(blend.from));
            }
            out[i] = y;
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::FORM => self.form = value,
            Self::FREQUENCY => self.frequency.set_target(pitch::from_hz(value)),
            Self::FEEDBACK => self.feedback.set_target(value),
            Self::DEPTH => self.depth.set_target(value),
            Self::DAMPING => self.damping.set_target(value),
            _ => {}
        }
    }

    /// The frequency and the feedback the last sample used (module-faces.md,
    /// The live curve).
    fn displays(&self, values: &mut [f32]) {
        values[0] = self.used_hz;
        values[1] = self.used_feedback;
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        match index {
            Self::FREQUENCY => self.frequency.gliding().map(pitch::to_hz),
            Self::FEEDBACK => self.feedback.gliding(),
            Self::DEPTH => self.depth.gliding(),
            Self::DAMPING => self.damping.gliding(),
            _ => None,
        }
    }

    /// Clears both combs and snaps the knobs to their targets.
    fn reset(&mut self) {
        for comb in &mut self.combs {
            comb.reset();
        }
        self.fade.reset(usize::from(is_notches(self.form)));
        for smoothed in [
            &mut self.frequency,
            &mut self.feedback,
            &mut self.depth,
            &mut self.damping,
        ] {
            smoothed.reset(smoothed.target());
        }
        self.used_hz = comb_hz(self.frequency.target(), self.sample_rate);
    }
}

#[cfg(test)]
mod tests;
