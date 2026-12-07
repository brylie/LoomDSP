//! The Shaper (MT-SHAPE-01): bends a signal through a curve to add
//! harmonics. Spec: `docs/design/shapers.md`, Shaper. The curves, the
//! antiderivative method, and the match table are in [`loom_dsp::shaper`];
//! Tone is [`loom_dsp::filter::tone`]. Explainer:
//! `docs/learn/distortion-and-aliasing.md`.

use crate::fx::TONE_WORDS;
use loom_core::safety::DC_CUTOFF_HZ;
use loom_core::{
    Channels, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel, PanelRead, ParamOptions, ParamSpec,
    PortDefault, PortIo, PortRange, PortSpec, ProcessContext, SignalType, Widget,
};
use loom_core::{FillsRole, roles};
use loom_dsp::blend::{Law, MemberFade};
use loom_dsp::decibels::db_to_gain;
use loom_dsp::filter::dc_blocker::DcBlocker;
use loom_dsp::filter::tone::{self, Tone};
use loom_dsp::shaper::match_table::{self, SHAPER_MOST_DB};
use loom_dsp::shaper::{Curve, Waveshaper};
use loom_rt::Smoothed;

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

/// `loom.distort.shaper`: one curve, driven, matched, and toned.
pub static SHAPER: ModuleDescriptor = ModuleDescriptor {
    id: "loom.distort.shaper",
    version: 1,
    name: "Shaper",
    category: "Distortion",
    family: loom_core::Family::FiltersAndEffects,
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
            description: "Darkens the shaped signal below the middle and thins it above.",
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
        ParamSpec {
            name: "output",
            label: "Output",
            description: "The level after everything else.",
            min: -24.0,
            max: 24.0,
            default: 0.0,
            unit: "dB",
            options: ParamOptions::DEFAULT,
        }
        .smooth(GLIDE_SECONDS),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Shaper::new(config))),
    // Harmonic, a count shown only for the Harmonic curve, is a Number
    // beside the Curve it belongs to (module audit A-30).
    panel: Panel::new(
        14,
        14,
        &[
            Widget::shape(0, 0, 14, "out", "Shape", |params, x, _| shape_preview(params, x)).decoration(),
            Widget::select(0, 6, "curve"),
            Widget::number(6, 6, "harmonic"),
            Widget::toggle(11, 6, "match"),
            Widget::knob(1, 8, "drive"),
            Widget::knob(5, 8, "bias"),
            Widget::knob(9, 8, "tone"),
            Widget::knob(3, 11, "mix"),
            Widget::knob(7, 11, "output"),
        ],
    )
    .spoken(spoken_line),
    displays: &[],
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

/// The shape preview: `in` from -1 to 1 across, and `w` for it at the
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

/// The tile's spoken line, until its face is built: "Shaper, Saturate.
/// Drive +9 dB, bias 0, mix 100%." Harmonic names its harmonic, and Match
/// off ends ", match off".
fn spoken_line(read: &PanelRead<'_>) -> String {
    let params = read.params;
    let curve = (params[Shaper::CURVE].round().max(0.0) as usize).min(CURVES.len() - 1);
    let name = if curve == HARMONIC_CHOICE[0] as usize {
        format!("Harmonic {}", params[Shaper::HARMONIC].round())
    } else {
        CURVES[curve].to_string()
    };
    let spec = |index: usize| &SHAPER.params[index];
    let drive = spec(Shaper::DRIVE).value_text(params[Shaper::DRIVE]);
    let bias = spec(Shaper::BIAS).value_text(params[Shaper::BIAS]);
    let mix = (params[Shaper::MIX] * 100.0).round() + 0.0;
    let matched = if params[Shaper::MATCH] >= 0.5 {
        ""
    } else {
        ", match off"
    };
    format!("Shaper, {name}. Drive {drive}, bias {bias}, mix {mix}%{matched}.")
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

/// State for `loom.distort.shaper`: one channel.
#[derive(Clone)]
struct Shaper {
    sample_rate: f32,
    /// The two curves of a fade; `fade` says which plays.
    sides: [Side; 2],
    fade: MemberFade,
    drive: Smoothed,
    bias: Smoothed,
    tone: Smoothed,
    mix: Smoothed,
    output: Smoothed,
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
}

impl Shaper {
    const CURVE: usize = SHAPER.param_index("curve").unwrap();
    const DRIVE: usize = SHAPER.param_index("drive").unwrap();
    const BIAS: usize = SHAPER.param_index("bias").unwrap();
    const HARMONIC: usize = SHAPER.param_index("harmonic").unwrap();
    const TONE: usize = SHAPER.param_index("tone").unwrap();
    const MATCH: usize = SHAPER.param_index("match").unwrap();
    const MIX: usize = SHAPER.param_index("mix").unwrap();
    const OUTPUT: usize = SHAPER.param_index("output").unwrap();

    fn new(config: &ModuleConfig) -> Self {
        let params = SHAPER.params;
        let rate = config.sample_rate;
        let smoothed = |index: usize| Smoothed::new(params[index].default, rate, params[index].options.smooth_seconds);
        let (curve, harmonic) = (params[Self::CURVE].default, params[Self::HARMONIC].default);
        let side = Side::new(curve_of(curve, harmonic));
        let match_on = params[Self::MATCH].default >= 0.5;
        Self {
            sample_rate: rate,
            sides: [side; 2],
            fade: MemberFade::new((GLIDE_SECONDS * rate).round() as u32, 0),
            drive: smoothed(Self::DRIVE),
            bias: smoothed(Self::BIAS),
            tone: smoothed(Self::TONE),
            mix: smoothed(Self::MIX),
            output: smoothed(Self::OUTPUT),
            match_weight: Smoothed::new(f32::from(u8::from(match_on)), rate, GLIDE_SECONDS),
            curve,
            harmonic,
            match_on,
            dc: DcBlocker::new(DC_CUTOFF_HZ, rate),
            tone_filter: Tone::new(),
            tone_coefficients: tone::Coefficients::new(0.0, rate),
            last_tone: f32::NAN,
        }
    }

    /// The fade's member to move toward for `curve`, loading the other
    /// side with the running memories when a new fade starts (rule 11).
    #[inline]
    fn target(&mut self, curve: Curve) -> usize {
        let playing = self.fade.member();
        if self.sides[playing].curve == curve {
            return playing;
        }
        let other = 1 - playing;
        if self.fade.is_fading() {
            // Back to the curve fading out turns the fade around; a third
            // curve waits until this fade ends.
            return if self.sides[other].curve == curve {
                other
            } else {
                playing
            };
        }
        self.sides[other] = self.sides[playing].on_curve(curve);
        other
    }
}

impl Module for Shaper {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        loom_core::copy_state(self, other)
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
            let dry = loom_dsp::guard(input[i]);
            // A drive that is not a number is 0, as the table reads it.
            let drive = drive_p.at_or(i, self.drive.tick());
            let drive = if drive >= 0.0 { drive.min(1.0) } else { 0.0 };
            let bias = loom_dsp::guard(bias_p.at_or(i, self.bias.tick()));
            let curve = curve_of(curve_p.at_or(i, self.curve), harmonic_p.at_or(i, self.harmonic));
            let target = self.target(curve);
            let blend = self.fade.tick_with(target, Law::Linear);

            let matching = match_p.at_or(i, f32::from(u8::from(self.match_on))) >= 0.5;
            self.match_weight.set_target(f32::from(u8::from(matching)));
            let s = self.match_weight.tick();

            // `u` is formed in f32, as the method asks (rule 7).
            let u = loom_dsp::guard(drive_gain(drive) * dry + bias);
            let to = &mut self.sides[blend.to];
            let mut wet = blend.gain_to * to.match_gain(drive, s) * to.tick(u, bias);
            if blend.from != blend.to {
                let from = &mut self.sides[blend.from];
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
            let gain = db_to_gain(output_p.at_or(i, self.output.tick()));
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
        self.sides = [Side::new(curve_of(self.curve, self.harmonic)); 2];
        self.fade.reset(0);
        for smoothed in [
            &mut self.drive,
            &mut self.bias,
            &mut self.tone,
            &mut self.mix,
            &mut self.output,
        ] {
            smoothed.reset(smoothed.target());
        }
        self.match_weight.reset(f32::from(u8::from(self.match_on)));
        self.dc.reset();
        self.tone_filter.reset();
        self.last_tone = f32::NAN;
    }
}

#[cfg(test)]
mod tests;
