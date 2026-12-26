//! Drive (MT-FX-14): a finished overdrive, distortion, or saturation, chosen
//! by one Mode list. A filter before, a curve, filters after, and level
//! match. Spec: `docs/design/shapers.md`, Drive. The curves, the method, and
//! the modes' settings and match rows are in [`kudelma_dsp::shaper`]; the
//! filters are [`kudelma_dsp::filter::eq`]. Explainer:
//! `docs/learn/distortion-and-aliasing.md`.

use super::reach::{self, Reach};
use crate::fade::Fading;
use crate::fx::{OUTPUT_TOP, TONE_WORDS, output_level};
use crate::time::MappedKnob;
use kudelma_core::safety::DC_CUTOFF_HZ;
use kudelma_core::signal::pitch;
use kudelma_core::{
    Channels, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel, PanelRead, ParamOptions, ParamSpec,
    PortDefault, PortIo, PortRange, PortSpec, ProcessContext, SignalType, Widget, param_index,
};
use kudelma_core::{FillsRole, roles};
use kudelma_dsp::decibels::db_to_gain;
use kudelma_dsp::filter::dc_blocker::DcBlocker;
use kudelma_dsp::filter::eq::{BUTTERWORTH_Q, Coefficients, Section, Shape};
use kudelma_dsp::filter::tone::{self, Tone};
use kudelma_dsp::shaper::Waveshaper;
use kudelma_dsp::shaper::match_table::{self, DRIVE_MODES, DriveMode};
use kudelma_rt::Smoothed;

/// The modes' names, in the order they are saved, from the modes' settings.
const MODES: [&str; DRIVE_MODES.len()] = [
    DRIVE_MODES[0].name,
    DRIVE_MODES[1].name,
    DRIVE_MODES[2].name,
    DRIVE_MODES[3].name,
    DRIVE_MODES[4].name,
    DRIVE_MODES[5].name,
];
/// Each mode's most drive in dB, which `drive` reads in at 1.
const MOST_DB: [f32; DRIVE_MODES.len()] = [
    DRIVE_MODES[0].most_db,
    DRIVE_MODES[1].most_db,
    DRIVE_MODES[2].most_db,
    DRIVE_MODES[3].most_db,
    DRIVE_MODES[4].most_db,
    DRIVE_MODES[5].most_db,
];
/// Overdrive, the default mode.
const OVERDRIVE: f32 = 3.0;
/// How long a change of mode fades, and how long the continuous parameters
/// and Match's weight glide, in seconds (rules 4, 12, and 37).
const GLIDE_SECONDS: f32 = 0.01;
/// Every filter's frequency is held at this share of the sample rate or
/// below, so a fixed voicing stays a filter at a low sample rate (Modes).
pub(crate) const HELD_SHARE: f32 = 0.45;
/// The most filters before the curve, and after it, in any mode.
const MOST_BEFORE: usize = 1;
const MOST_AFTER: usize = 2;

const _: () = {
    let mut i = 0;
    while i < DRIVE_MODES.len() {
        assert!(DRIVE_MODES[i].before.len() <= MOST_BEFORE);
        assert!(DRIVE_MODES[i].after.len() <= MOST_AFTER);
        i += 1;
    }
    assert!(OVERDRIVE as usize == 3);
};

/// `core.distort.drive`: a filter, a curve, and filters, set by one Mode.
pub static DRIVE: ModuleDescriptor = ModuleDescriptor {
    id: "core.distort.drive",
    version: 2,
    name: "Drive",
    category: "Distortion",
    family: kudelma_core::Family::FiltersAndEffects,
    description: "Six kinds of drive, from gentle saturation to fuzz: pick a Mode, then set how hard to push it.",
    inputs: &[PortSpec {
        name: "in",
        label: "Input",
        signal: SignalType::Audio,
        description: "The signal to drive.",
        default: PortDefault::Value(0.0),
        range: PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    outputs: &[PortSpec {
        name: "out",
        label: "Output",
        signal: SignalType::Audio,
        description: "The driven signal.",
        default: PortDefault::Value(0.0),
        range: PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        ParamSpec {
            name: "mode",
            label: "Mode",
            description: "The voicing, gentle to harsh: the curve, how hard it can be driven, and the filters around it.",
            min: 0.0,
            max: (DRIVE_MODES.len() - 1) as f32,
            default: OVERDRIVE,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&MODES),
        ParamSpec {
            name: "drive",
            label: "Drive",
            description: "How hard the signal is pushed into the curve, up to the mode's most.",
            min: 0.0,
            max: 1.0,
            default: 0.4,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .reads_in_db_per("mode", &MOST_DB)
        .smooth(GLIDE_SECONDS),
        ParamSpec {
            name: "low_cut",
            label: "Low cut",
            description: "Removes bass before the curve, so it does not muddy the harmonics.",
            min: 20.0,
            max: 1_000.0,
            default: 30.0,
            unit: "Hz",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic()
        .smooth(GLIDE_SECONDS),
        ParamSpec {
            name: "tone",
            label: "Tone",
            description: "Turn left to darken the driven signal, right to thin it. At the middle it changes nothing.",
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
            description: "Keeps the level steady as you turn Drive or change Mode, so you hear the sound change and not the loudness.",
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
            description: "0 is the input alone, and 1 is the driven signal alone.",
            min: 0.0,
            max: 1.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .smooth(GLIDE_SECONDS),
        output_level("The level after everything else.", OUTPUT_TOP, GLIDE_SECONDS),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Drive::new(config))),
    // The Wave Shaper's grid, so the two read as one family: Low cut takes
    // Bias's place (Drive panel).
    panel: Panel::new(15, 12, &[
            Widget::face(0, 0, 15, 6, &face::FACE),
            Widget::select(0, 6, "mode").wide(7),
            Widget::toggle(12, 6, "match"),
            Widget::knob(0, 9, "drive"),
            Widget::knob(3, 9, "low_cut"),
            Widget::knob(6, 9, "tone"),
            Widget::knob(9, 9, "mix"),
            Widget::knob(12, 9, "output"),
        ])
    .spoken(spoken_line),
    displays: &[reach::DISPLAY],
    data: &[],
    roles: &[FillsRole::of(&roles::SHAPER), FillsRole::of(&roles::EFFECT)],
};

/// The mode for a `mode` value, held to the list.
#[inline]
fn mode_of(value: f32) -> usize {
    let mode = value.round();
    if mode > 0.0 {
        (mode as usize).min(DRIVE_MODES.len() - 1)
    } else {
        0
    }
}

/// A `drive` value from 0 to 1, with one that is not a number at 0, as the
/// table reads it.
#[inline]
pub(crate) fn drive_value(drive: f32) -> f32 {
    if drive >= 0.0 { drive.min(1.0) } else { 0.0 }
}

/// The drive gain of `mode` at `drive` from 0 to 1: the mode's most at 1,
/// even in dB.
#[inline]
pub(crate) fn drive_gain(mode: &DriveMode, drive: f32) -> f32 {
    db_to_gain(mode.most_db * drive)
}

/// The face's curve at the panel's Mode and Drive ([`curve_height`]).
fn shape_preview(params: &[f32], x: f32) -> f32 {
    curve_height(&DRIVE_MODES[mode_of(params[Drive::MODE])], params[Drive::DRIVE], x)
}

/// A mode's curve for a picture: `in` from -1 to 1 across, `x` from 0 to 1,
/// and `w` for it at `drive` and the mode's bias up, from -1 to 1, clipped at
/// the edges. It draws the curve alone: a transfer curve cannot show a filter
/// (Drive panel). Tape draws its curve with it too.
pub(crate) fn curve_height(mode: &DriveMode, drive: f32, x: f32) -> f32 {
    let g = f64::from(drive_gain(mode, drive_value(drive)));
    let bias = f64::from(mode.bias);
    let input = 2.0 * f64::from(x.clamp(0.0, 1.0)) - 1.0;
    let w = mode.curve.f(g * input + bias) - mode.curve.f(bias);
    (((w + 1.0) / 2.0) as f32).clamp(0.0, 1.0)
}

/// The tile's spoken line: "Drive, Overdrive.
/// Drive +12 dB, low cut 30 Hz, mix 100%." Match off ends ", match off"
/// (rule 40).
fn spoken_line(read: &PanelRead<'_>) -> String {
    let params = read.params;
    let mode = DRIVE_MODES[mode_of(params[Drive::MODE])].name;
    let text = |index: usize| {
        DRIVE
            .spec_at(index, params)
            .map(|spec| spec.value_text(params[index]))
            .unwrap_or_default()
    };
    let (drive, lowcut) = (text(Drive::DRIVE), text(Drive::LOWCUT));
    let mix = kudelma_core::percent_points(params[Drive::MIX]);
    let matched = if params[Drive::MATCH] >= 0.5 { "" } else { ", match off" };
    format!("Drive, {mode}. Drive {drive}, low cut {lowcut}, mix {mix}%{matched}.")
}

/// A mode's filters, with their frequencies held below half the sample rate.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Filters<const N: usize> {
    sections: [Section; N],
    coefficients: [Coefficients; N],
    count: usize,
}

impl<const N: usize> Filters<N> {
    /// `shapes` at rest, each held at [`HELD_SHARE`] of `sample_rate`.
    fn new(shapes: &[Shape], sample_rate: f32) -> Self {
        let held = HELD_SHARE * sample_rate;
        let mut coefficients = [Coefficients::new(
            Shape::LowCut {
                hz: 1.0,
                q: BUTTERWORTH_Q,
            },
            sample_rate,
        ); N];
        for (c, shape) in coefficients.iter_mut().zip(shapes) {
            *c = Coefficients::new(shape.at_most(held), sample_rate);
        }
        Self {
            sections: [Section::new(); N],
            coefficients,
            count: shapes.len().min(N),
        }
    }

    /// `input` through the filters in order.
    #[inline]
    fn tick(&mut self, input: f32) -> f32 {
        let mut y = input;
        for (section, &c) in self.sections.iter_mut().zip(&self.coefficients).take(self.count) {
            y = section.tick(y, c);
        }
        y
    }
}

/// One mode's chain, steps 2 to 7: its filters before, the curve with its
/// own memories, its match gain, its DC blocker, and its filters after
/// (rule 37).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Chain {
    mode: usize,
    before: Filters<MOST_BEFORE>,
    /// The method on `u`, and on the bias alone, each with its own memory.
    shaped: Waveshaper,
    centre: Waveshaper,
    dc: DcBlocker,
    after: Filters<MOST_AFTER>,
}

impl Chain {
    /// Mode `mode` from rest: its filters clear, and the curve's memories
    /// taking their own first inputs (rule 37).
    fn new(mode: usize, sample_rate: f32) -> Self {
        let settings = &DRIVE_MODES[mode];
        Self {
            mode,
            before: Filters::new(settings.before, sample_rate),
            shaped: Waveshaper::new(settings.curve),
            centre: Waveshaper::new(settings.curve),
            dc: DcBlocker::new(DC_CUTOFF_HZ, sample_rate),
            after: Filters::new(settings.after, sample_rate),
        }
    }

    /// Steps 2 to 7 for `v`, the input after Low cut, at `drive` from 0 to
    /// 1, with Match's weight `s`.
    #[inline]
    fn tick(&mut self, v: f32, drive: f32, s: f32) -> f32 {
        let settings = &DRIVE_MODES[self.mode];
        let v = self.before.tick(v);
        // `u` is formed in f32, as the method asks (rule 7).
        let u = kudelma_dsp::guard(drive_gain(settings, drive) * v + settings.bias);
        let w = (self.shaped.tick(u) - self.centre.tick(settings.bias)) as f32;
        let row = match_table::gain(match_table::drive_row(self.mode), drive);
        let m = 1.0 + s * (row - 1.0);
        let y = self.dc.tick(m * w);
        self.after.tick(y)
    }
}

/// State for `core.distort.drive`: one channel.
#[derive(Clone)]
struct Drive {
    sample_rate: f32,
    /// Low cut, shared by both chains (rule 37).
    low_cut: Section,
    low_cut_coefficients: Coefficients,
    /// The Low cut value the coefficients are for; NaN before the first
    /// frame.
    last_low_cut: f32,
    /// The two chains of a fade, and which plays.
    fade: Fading<Chain>,
    drive: Smoothed,
    /// Low cut in pitch units, so it glides as its knob's position does.
    lowcut: Smoothed,
    tone: Smoothed,
    mix: Smoothed,
    output: MappedKnob,
    /// Match's weight `s`, from 0 off to 1 on.
    match_weight: Smoothed,
    mode: f32,
    match_on: bool,
    tone_filter: Tone,
    tone_coefficients: tone::Coefficients,
    /// The Tone value the coefficients are for; NaN before the first frame.
    last_tone: f32,
    /// How far the signal reaches after Low cut, for the face.
    reach: Reach,
}

impl Drive {
    const MODE: usize = param_index!(DRIVE, "mode");
    const DRIVE: usize = param_index!(DRIVE, "drive");
    const LOWCUT: usize = param_index!(DRIVE, "low_cut");
    const TONE: usize = param_index!(DRIVE, "tone");
    const MATCH: usize = param_index!(DRIVE, "match");
    const MIX: usize = param_index!(DRIVE, "mix");
    const OUTPUT: usize = param_index!(DRIVE, "output");

    fn new(config: &ModuleConfig) -> Self {
        let params = DRIVE.params;
        let rate = config.sample_rate;
        let smoothed = |index: usize| Smoothed::new(params[index].default, rate, params[index].options.smooth_seconds);
        let mode = params[Self::MODE].default;
        let match_on = params[Self::MATCH].default >= 0.5;
        Self {
            sample_rate: rate,
            low_cut: Section::new(),
            low_cut_coefficients: low_cut(params[Self::LOWCUT].default, rate),
            last_low_cut: f32::NAN,
            fade: Fading::new(Chain::new(mode_of(mode), rate), (GLIDE_SECONDS * rate).round() as u32),
            drive: smoothed(Self::DRIVE),
            lowcut: Smoothed::new(
                pitch::from_hz(params[Self::LOWCUT].default),
                rate,
                params[Self::LOWCUT].options.smooth_seconds,
            ),
            tone: smoothed(Self::TONE),
            mix: smoothed(Self::MIX),
            output: MappedKnob::new(&params[Self::OUTPUT], rate),
            match_weight: Smoothed::new(f32::from(u8::from(match_on)), rate, GLIDE_SECONDS),
            mode,
            match_on,
            tone_filter: Tone::new(),
            tone_coefficients: tone::Coefficients::new(0.0, rate),
            last_tone: f32::NAN,
            reach: Reach::new(rate),
        }
    }
}

/// Low cut's coefficients at `hz`, held between 20 Hz and [`HELD_SHARE`] of
/// the sample rate (step 1).
#[inline]
fn low_cut(hz: f32, sample_rate: f32) -> Coefficients {
    let hz = if hz >= 20.0 { hz } else { 20.0 };
    Coefficients::new(
        Shape::LowCut { hz, q: BUTTERWORTH_Q }.at_most(HELD_SHARE * sample_rate),
        sample_rate,
    )
}

impl Module for Drive {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (mode_p, drive_p, lowcut_p, tone_p) = (
            io.param(Self::MODE),
            io.param(Self::DRIVE),
            io.param(Self::LOWCUT),
            io.param(Self::TONE),
        );
        let (match_p, mix_p, output_p) = (io.param(Self::MATCH), io.param(Self::MIX), io.param(Self::OUTPUT));
        let rate = self.sample_rate;
        // `split` binds by position: `in`, then `out`.
        let ([input], [out]) = io.split::<1, 1>();
        for i in 0..input.len() {
            let dry = kudelma_dsp::guard(input[i]);

            // In hertz from pitch: an assigned value is in hertz as it is.
            let lowcut = pitch::to_hz(lowcut_p.map_or(i, self.lowcut.tick(), pitch::from_hz));
            if lowcut != self.last_low_cut {
                self.last_low_cut = lowcut;
                self.low_cut_coefficients = low_cut(lowcut, rate);
            }
            let v = self.low_cut.tick(dry, self.low_cut_coefficients);
            self.reach.tick(v);

            let drive = drive_value(drive_p.at_or(i, self.drive.tick()));
            let mode = mode_of(mode_p.at_or(i, self.mode));
            let target = self.fade.target(|chain| chain.mode == mode, |_| Chain::new(mode, rate));
            let blend = self.fade.tick(target);

            let matching = match_p.at_or(i, f32::from(u8::from(self.match_on))) >= 0.5;
            self.match_weight.set_target(f32::from(u8::from(matching)));
            let s = self.match_weight.tick();

            let mut wet = blend.gain_to * self.fade.side_mut(blend.to).tick(v, drive, s);
            if blend.from != blend.to {
                wet += blend.gain_from * self.fade.side_mut(blend.from).tick(v, drive, s);
            }

            let tone = tone_p.at_or(i, self.tone.tick()).clamp(-1.0, 1.0);
            if tone != self.last_tone {
                self.last_tone = tone;
                self.tone_coefficients = tone::Coefficients::new(tone, rate);
            }
            let wet = self.tone_filter.tick(wet, self.tone_coefficients);

            let mix = mix_p.at_or(i, self.mix.tick()).clamp(0.0, 1.0);
            let gain = output_p.at_or(i, self.output.tick());
            out[i] = gain * ((1.0 - mix) * dry + mix * wet);
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::MODE => self.mode = value,
            Self::DRIVE => self.drive.set_target(value),
            Self::LOWCUT => self.lowcut.set_target(pitch::from_hz(value)),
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
            // Low cut glides in pitch. The engine glides in the knob's
            // position, which is also logarithmic, so the paths match.
            Self::LOWCUT => self.lowcut.gliding().map(pitch::to_hz),
            Self::TONE => self.tone.gliding(),
            Self::MIX => self.mix.gliding(),
            Self::OUTPUT => self.output.gliding(),
            _ => None,
        }
    }

    fn reset(&mut self) {
        self.low_cut.reset();
        self.last_low_cut = f32::NAN;
        self.fade.reset(Chain::new(mode_of(self.mode), self.sample_rate));
        for smoothed in [&mut self.drive, &mut self.lowcut, &mut self.tone, &mut self.mix] {
            smoothed.reset(smoothed.target());
        }
        self.output.settle();
        self.match_weight.reset(f32::from(u8::from(self.match_on)));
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
