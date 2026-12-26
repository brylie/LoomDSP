//! The Wave Shaper (MT-SHAPE-01): bends a signal through a curve to add
//! harmonics. Spec: `docs/design/shapers.md`, Wave Shaper. The curves, the
//! antiderivative method, and the match table are in [`kudelma_dsp::shaper`];
//! Tone is [`kudelma_dsp::filter::tone`]. Explainer:
//! `docs/learn/distortion-and-aliasing.md`.

use super::reach::{self, Reach};
use crate::fade::Fading;
use crate::fx::{OUTPUT_TOP, TONE_WORDS, output_level};
use crate::time::MappedKnob;
use kudelma_core::safety::DC_CUTOFF_HZ;
use kudelma_core::{
    Channels, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel, PanelRead, ParamOptions, ParamSpec,
    PortDefault, PortIo, PortRange, PortSpec, ProcessContext, SignalType, Widget, param_index,
};
use kudelma_core::{FillsRole, roles};
use kudelma_dsp::decibels::db_to_gain;
use kudelma_dsp::filter::dc_blocker::DcBlocker;
use kudelma_dsp::filter::tone::{self, Tone};
use kudelma_dsp::shaper::match_table::{self, SHAPER_MOST_DB};
use kudelma_dsp::shaper::{Curve, Waveshaper};
use kudelma_rt::Smoothed;

/// The curves' names, in the order they are saved (Curves).
const CURVES: &[&str] = &[
    "Saturate",
    "Soft clip",
    "Hard clip",
    "Fold",
    "Rectify",
    "Half rectify",
    "Harmonic",
];
/// The `curve` choice that shows `harmonic`.
const HARMONIC_CHOICE: &[u32] = &[6];
/// How long a change of curve fades, and how long the continuous
/// parameters and Match's weight glide, in seconds (rules 4, 11, and 12).
const GLIDE_SECONDS: f32 = 0.01;

/// `core.distort.wave-shaper`: one curve, driven, matched, and toned.
pub static SHAPER: ModuleDescriptor = ModuleDescriptor {
    id: "core.distort.wave-shaper",
    version: 2,
    name: "Wave Shaper",
    category: "Distortion",
    family: kudelma_core::Family::FiltersAndEffects,
    description: "Bends a signal through a curve to add harmonics.",
    inputs: &[PortSpec {
        name: "in",
        label: "Input",
        signal: SignalType::Audio,
        description: "The signal to shape.",
        default: PortDefault::Value(0.0),
        range: PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    outputs: &[PortSpec {
        name: "out",
        label: "Output",
        signal: SignalType::Audio,
        description: "The shaped signal.",
        default: PortDefault::Value(0.0),
        range: PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        ParamSpec {
            name: "curve",
            label: "Curve",
            description: "The curve the signal is bent through.",
            min: 0.0,
            max: 6.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(CURVES),
        ParamSpec {
            name: "drive",
            label: "Drive",
            description: "How hard the signal is pushed into the curve, up to +36 dB.",
            min: 0.0,
            max: 1.0,
            default: 0.25,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .reads_in_db(SHAPER_MOST_DB)
        .smooth(GLIDE_SECONDS),
        ParamSpec {
            name: "bias",
            label: "Bias",
            description: "Moves the signal off the curve's centre, which changes its harmonics but adds no offset.",
            min: -1.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
.signed()
        .smooth(GLIDE_SECONDS),
        ParamSpec {
            name: "harmonic",
            label: "Harmonic",
            description: "Which harmonic a full-scale sine becomes, with Drive at 0 dB.",
            min: 2.0,
            max: 8.0,
            default: 3.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .shown_when("curve", HARMONIC_CHOICE),
        ParamSpec {
            name: "tone",
            label: "Tone",
            description: "Turn left to darken the shaped signal, right to thin it. At the middle it changes nothing.",
            min: -1.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .centred(&TONE_WORDS)
        .smooth(GLIDE_SECONDS),
        ParamSpec {
            name: "match",
            label: "Match",
            description: "Keeps the level steady as you turn Drive or change Curve, so you hear the sound change and not the loudness.",
            min: 0.0,
            max: 1.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Off", "On"]),
        ParamSpec {
            name: "mix",
            label: "Mix",
            description: "0 is the input alone, and 1 is the shaped signal alone.",
            min: 0.0,
            max: 1.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .smooth(GLIDE_SECONDS),
        output_level("The level after everything else.", OUTPUT_TOP, GLIDE_SECONDS),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Shaper::new(config))),
    // Harmonic, a count shown only for the Harmonic curve, is a Number
    // beside the Curve it belongs to (module audit A-30).
    panel: Panel::new(15, 12, &[
            Widget::face(0, 0, 15, 6, &face::FACE),
            Widget::select(0, 6, "curve").wide(7),
            Widget::number(7, 6, "harmonic").wide(4),
            Widget::toggle(12, 6, "match"),
            Widget::knob(0, 9, "drive"),
            Widget::knob(3, 9, "bias"),
            Widget::knob(6, 9, "tone"),
            Widget::knob(9, 9, "mix"),
            Widget::knob(12, 9, "output"),
        ])
    .spoken(spoken_line),
    displays: &[reach::DISPLAY],
    data: &[],
    roles: &[FillsRole::of(&roles::SHAPER)],
};

/// The curve for the `curve` and `harmonic` values.
#[inline]
fn curve_of(curve: f32, harmonic: f32) -> Curve {
    Curve::from_choice(curve.round().max(0.0) as u32, harmonic.round().max(0.0) as u32)
}

/// The drive gain for a `drive` from 0 to 1: +36 dB at 1, even in dB.
#[inline]
fn drive_gain(drive: f32) -> f32 {
    db_to_gain(SHAPER_MOST_DB * drive)
}

/// The face's curve: `in` from -1 to 1 across, and `w` for it at the
/// current drive and bias up, from -1 to 1, clipped at the edges. It calls
/// the same curve function as the audio.
fn shape_preview(params: &[f32], x: f32) -> f32 {
    let curve = curve_of(params[Shaper::CURVE], params[Shaper::HARMONIC]);
    let (g, bias) = (
        f64::from(drive_gain(params[Shaper::DRIVE])),
        f64::from(params[Shaper::BIAS]),
    );
    let input = 2.0 * f64::from(x.clamp(0.0, 1.0)) - 1.0;
    let w = curve.f(g * input + bias) - curve.f(bias);
    (((w + 1.0) / 2.0) as f32).clamp(0.0, 1.0)
}

/// The curve's name, and in Harmonic which: "Saturate", "Harmonic 3".
fn curve_name(params: &[f32]) -> String {
    let curve = (params[Shaper::CURVE].round().max(0.0) as usize).min(CURVES.len() - 1);
    if curve == HARMONIC_CHOICE[0] as usize {
        format!("Harmonic {}", params[Shaper::HARMONIC].round())
    } else {
        CURVES[curve].to_string()
    }
}

/// The tile's spoken line: "Wave Shaper, Saturate.
/// Drive +9 dB, bias 0, mix 100%." Harmonic names its harmonic, and Match
/// off ends ", match off".
fn spoken_line(read: &PanelRead<'_>) -> String {
    let params = read.params;
    let name = curve_name(params);
    let spec = |index: usize| &SHAPER.params[index];
    let drive = spec(Shaper::DRIVE).value_text(params[Shaper::DRIVE]);
    let bias = spec(Shaper::BIAS).value_text(params[Shaper::BIAS]);
    let mix = kudelma_core::percent_points(params[Shaper::MIX]);
    let matched = if params[Shaper::MATCH] >= 0.5 {
        ""
    } else {
        ", match off"
    };
    format!("Wave Shaper, {name}. Drive {drive}, bias {bias}, mix {mix}%{matched}.")
}

/// One curve's running state: the method on `u`, and on the bias alone,
/// each with its own memory (rule 8).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Side {
    curve: Curve,
    shaped: Waveshaper,
    centre: Waveshaper,
}

impl Side {
    /// A side at rest on `curve`.
    fn new(curve: Curve) -> Self {
        Self {
            curve,
            shaped: Waveshaper::new(curve),
            centre: Waveshaper::new(curve),
        }
    }

    /// The same running memories on a new curve, with `F` of each memory
    /// computed again (rule 11).
    fn on_curve(mut self, curve: Curve) -> Self {
        self.curve = curve;
        self.shaped.set_curve(curve);
        self.centre.set_curve(curve);
        self
    }

    /// `w = A_f(u) - A_f(bias)`: exactly 0 when `u` and the bias have been
    /// the same.
    #[inline]
    fn tick(&mut self, u: f32, bias: f32) -> f32 {
        (self.shaped.tick(u) - self.centre.tick(bias)) as f32
    }

    /// This side's match gain at `drive`, with Match's weight `s` (rule 12).
    #[inline]
    fn match_gain(&self, drive: f32, s: f32) -> f32 {
        let row = match_table::gain(match_table::shaper_row(self.curve), drive);
        1.0 + s * (row - 1.0)
    }
}

/// State for `core.distort.wave-shaper`: one channel.
#[derive(Clone)]
struct Shaper {
    sample_rate: f32,
    /// The two curves of a fade, and which plays (rule 11).
    fade: Fading<Side>,
    drive: Smoothed,
    bias: Smoothed,
    tone: Smoothed,
    mix: Smoothed,
    output: MappedKnob,
    /// Match's weight `s`, from 0 off to 1 on.
    match_weight: Smoothed,
    curve: f32,
    harmonic: f32,
    match_on: bool,
    dc: DcBlocker,
    tone_filter: Tone,
    tone_coefficients: tone::Coefficients,
    /// The Tone value the coefficients are for; NaN before the first frame.
    last_tone: f32,
    /// How far the input reaches, for the face.
    reach: Reach,
}

impl Shaper {
    const CURVE: usize = param_index!(SHAPER, "curve");
    const DRIVE: usize = param_index!(SHAPER, "drive");
    const BIAS: usize = param_index!(SHAPER, "bias");
    const HARMONIC: usize = param_index!(SHAPER, "harmonic");
    const TONE: usize = param_index!(SHAPER, "tone");
    const MATCH: usize = param_index!(SHAPER, "match");
    const MIX: usize = param_index!(SHAPER, "mix");
    const OUTPUT: usize = param_index!(SHAPER, "output");

    fn new(config: &ModuleConfig) -> Self {
        let params = SHAPER.params;
        let rate = config.sample_rate;
        let smoothed = |index: usize| Smoothed::new(params[index].default, rate, params[index].options.smooth_seconds);
        let (curve, harmonic) = (params[Self::CURVE].default, params[Self::HARMONIC].default);
        let side = Side::new(curve_of(curve, harmonic));
        let match_on = params[Self::MATCH].default >= 0.5;
        Self {
            sample_rate: rate,
            fade: Fading::new(side, (GLIDE_SECONDS * rate).round() as u32),
            drive: smoothed(Self::DRIVE),
            bias: smoothed(Self::BIAS),
            tone: smoothed(Self::TONE),
            mix: smoothed(Self::MIX),
            output: MappedKnob::new(&params[Self::OUTPUT], rate),
            match_weight: Smoothed::new(f32::from(u8::from(match_on)), rate, GLIDE_SECONDS),
            curve,
            harmonic,
            match_on,
            dc: DcBlocker::new(DC_CUTOFF_HZ, rate),
            tone_filter: Tone::new(),
            tone_coefficients: tone::Coefficients::new(0.0, rate),
            last_tone: f32::NAN,
            reach: Reach::new(rate),
        }
    }

    /// The fade's side to move toward for `curve`, loading the other side
    /// with the running memories when a new fade starts (rule 11).
    #[inline]
    fn target(&mut self, curve: Curve) -> usize {
        self.fade
            .target(|side| side.curve == curve, |playing| playing.on_curve(curve))
    }
}

impl Module for Shaper {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (curve_p, drive_p, bias_p, harmonic_p) = (
            io.param(Self::CURVE),
            io.param(Self::DRIVE),
            io.param(Self::BIAS),
            io.param(Self::HARMONIC),
        );
        let (tone_p, match_p, mix_p, output_p) = (
            io.param(Self::TONE),
            io.param(Self::MATCH),
            io.param(Self::MIX),
            io.param(Self::OUTPUT),
        );
        // `split` binds by position: `in`, then `out`.
        let ([input], [out]) = io.split::<1, 1>();
        for i in 0..input.len() {
            let dry = kudelma_dsp::guard(input[i]);
            self.reach.tick(dry);
            // A drive that is not a number is 0, as the table reads it.
            let drive = drive_p.at_or(i, self.drive.tick());
            let drive = if drive >= 0.0 { drive.min(1.0) } else { 0.0 };
            let bias = kudelma_dsp::guard(bias_p.at_or(i, self.bias.tick()));
            let curve = curve_of(curve_p.at_or(i, self.curve), harmonic_p.at_or(i, self.harmonic));
            let target = self.target(curve);
            let blend = self.fade.tick(target);

            let matching = match_p.at_or(i, f32::from(u8::from(self.match_on))) >= 0.5;
            self.match_weight.set_target(f32::from(u8::from(matching)));
            let s = self.match_weight.tick();

            // `u` is formed in f32, as the method asks (rule 7).
            let u = kudelma_dsp::guard(drive_gain(drive) * dry + bias);
            let to = self.fade.side_mut(blend.to);
            let mut wet = blend.gain_to * to.match_gain(drive, s) * to.tick(u, bias);
            if blend.from != blend.to {
                let from = self.fade.side_mut(blend.from);
                wet += blend.gain_from * from.match_gain(drive, s) * from.tick(u, bias);
            }
            let wet = self.dc.tick(wet);

            let tone = tone_p.at_or(i, self.tone.tick()).clamp(-1.0, 1.0);
            if tone != self.last_tone {
                self.last_tone = tone;
                self.tone_coefficients = tone::Coefficients::new(tone, self.sample_rate);
            }
            let wet = self.tone_filter.tick(wet, self.tone_coefficients);

            let mix = mix_p.at_or(i, self.mix.tick()).clamp(0.0, 1.0);
            let gain = output_p.at_or(i, self.output.tick());
            out[i] = gain * ((1.0 - mix) * dry + mix * wet);
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::CURVE => self.curve = value,
            Self::DRIVE => self.drive.set_target(value),
            Self::BIAS => self.bias.set_target(value),
            Self::HARMONIC => self.harmonic = value,
            Self::TONE => self.tone.set_target(value),
            Self::MATCH => self.match_on = value >= 0.5,
            Self::MIX => self.mix.set_target(value),
            Self::OUTPUT => self.output.set_target(value),
            _ => {}
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        match index {
            Self::DRIVE => self.drive.gliding(),
            Self::BIAS => self.bias.gliding(),
            Self::TONE => self.tone.gliding(),
            Self::MIX => self.mix.gliding(),
            Self::OUTPUT => self.output.gliding(),
            _ => None,
        }
    }

    fn reset(&mut self) {
        self.fade.reset(Side::new(curve_of(self.curve, self.harmonic)));
        for smoothed in [&mut self.drive, &mut self.bias, &mut self.tone, &mut self.mix] {
            smoothed.reset(smoothed.target());
        }
        self.output.settle();
        self.match_weight.reset(f32::from(u8::from(self.match_on)));
        self.dc.reset();
        self.tone_filter.reset();
        self.last_tone = f32::NAN;
        self.reach.reset();
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.reach.value();
    }
}

mod face;
#[cfg(test)]
mod tests;
