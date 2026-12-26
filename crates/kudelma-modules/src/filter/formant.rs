//! `core.filter.formant`: Formant (MT-FILTER-08), a few peaks spread
//! evenly around a centre frequency, for the coloured body of a voice. Spec:
//! `docs/design/filters.md`, Formant. Each peak is a matched bell from
//! [`kudelma_dsp::filter::eq`], and the peaks run in series.
//!
//! One core places the peaks and works out the trim, and the sound, the
//! face, and the spoken line all read it, so the picture is the sound.

use super::guard_ringing;
use crate::cached::Cached;
use kudelma_core::signal::pitch;
use kudelma_core::{
    Channels, DisplayFormat, DisplayKind, DisplayRange, DisplaySpec, FaceDraw, FaceKind, FaceSpec, Handle, Module,
    ModuleConfig, ModuleDescriptor, ModuleRole, Panel, PanelRead, ParamOptions, ParamSpec, PortDefault, PortIo,
    PortRange, PortSpec, ProcessContext, ResponseAxis, ResponseContext, SignalType, Widget, param_index,
};
use kudelma_dsp::filter::eq::{Coefficients, Section, Shape};
use kudelma_rt::Smoothed;

/// The most peaks.
pub(crate) const MOST: usize = 5;

/// How long the knobs glide, and how long a peak takes to come or go
/// (rules 3 to 5).
const GLIDE_SECONDS: f32 = 0.01;

/// The highest peak frequency that sounds, as a share of the sample rate
/// (filters.md, rule 56).
const HIGHEST_SHARE: f32 = 0.45;

/// The lowest frequency a peak runs at, as every filter holds its cutoff
/// (filters.md, rule 2).
const LOWEST_HZ: f32 = 5.0;

/// The furthest a peak can be from the centre, as a ratio: 8 octaves, the
/// first to the last peak at the widest spacing, 2 octaves. A test checks it
/// against the spacing's range.
const REACH: f32 = (1 << (2 * (MOST - 1))) as f32;

/// The Q at Resonance 1. It is 1 at Resonance 0.
const MOST_Q: f32 = 20.0;

/// The dB axis of the face, 30 dB as on the design board: the trimmed
/// curve tops out at 0 dB, and the floor between peaks sits at most 24 dB
/// under it (filters.md, rule 53).
const RANGE_DB: [f32; 2] = [-27.0, 3.0];

/// `core.filter.formant`.
pub static FORMANT: ModuleDescriptor = ModuleDescriptor {
    id: "core.filter.formant",
    version: 1,
    name: "Formant",
    category: "Filter",
    family: kudelma_core::Family::FiltersAndEffects,
    description: "A few resonant peaks spread evenly around a centre frequency, for the coloured, vowel-like body of a voice. The centre input adds pitch: each +0.1 raises every peak one octave.",
    inputs: &[
        PortSpec {
            name: "in",
            label: "In",
            signal: SignalType::Audio,
            description: "The audio to colour. A bright sound, such as a saw or noise, shows the peaks best.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "centre",
            label: "Centre",
            signal: SignalType::Pitch,
            description: "Moves every peak as pitch: each +0.1 raises them one octave.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Audio,
        description: "The coloured audio. Its loudest frequency is never louder than the input.",
        default: PortDefault::Value(0.0),
        range: PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        ParamSpec {
            name: "centre",
            label: "Centre",
            description: "The middle of the peaks.",
            min: 100.0,
            max: 5_000.0,
            default: 1_400.0,
            unit: "Hz",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic()
        .smooth(GLIDE_SECONDS),
        ParamSpec {
            name: "spacing",
            label: "Spacing",
            description: "The distance between neighbouring peaks.",
            min: 0.25,
            max: 2.0,
            default: 0.85,
            unit: "oct",
            options: ParamOptions::DEFAULT,
        }
        .smooth(GLIDE_SECONDS),
        ParamSpec {
            name: "peaks",
            label: "Peaks",
            description: "How many peaks. Peaks that come or go fade over 10 ms.",
            min: 1.0,
            max: MOST as f32,
            default: 3.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer(),
        ParamSpec {
            name: "depth",
            label: "Depth",
            description: "How far the peaks stand above the rest. At 0 dB the sound passes unchanged.",
            min: 0.0,
            max: 24.0,
            default: 12.0,
            unit: "dB",
            options: ParamOptions::DEFAULT,
        }
        .smooth(GLIDE_SECONDS),
        ParamSpec {
            name: "resonance",
            label: "Resonance",
            description: "Narrows every peak, from a Q of 1 to 20. High settings sound more like speech.",
            min: 0.0,
            max: 1.0,
            default: 0.4,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .smooth(GLIDE_SECONDS),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Formant::new(config))),
    // The design board's order (2026-12-14): the face, then Peaks, then
    // the four knobs in one row, as Multimode Filter reads view, then knobs. The face is
    // 12 units, the width that keeps three peaks an octave apart as three
    // peaks, centred over the knob row.
    panel: Panel::new(
        16,
        9,
        &[
            Widget::face(0, 0, 16, 6, &FACE),
            Widget::number(0, 6, "peaks").wide(3),
            Widget::knob(3, 6, "centre"),
            Widget::knob(6, 6, "spacing"),
            Widget::knob(9, 6, "depth"),
            Widget::knob(13, 6, "resonance"),
        ],
    ),
    displays: &[DisplaySpec {
        name: "centre",
        label: "Centre",
        description: "The centre the peaks use now, after the centre input and assignments.",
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

/// The face: the summed response of the peaks, trimmed, with one handle on
/// the middle peak for Centre and Resonance (module-faces.md, Formant).
static FACE: FaceSpec = FaceSpec {
    kind: FaceKind::ResponseCurve,
    handles: &[Handle::both("centre", "resonance")],
    reads: &["centre"],
    mode: None,
    draws: FaceDraw::ResponseCurve {
        responses: &["out"],
        magnitude,
        axis: ResponseAxis::Level(RANGE_DB),
        every_response: false,
        peaks: Some(peak_places),
        turns: None,
        whole: Some(levels),
        follows_scale: false,
        stand: None,
        line: Some(spoken_line),
    },
};

/// The settings the peaks are placed from, in their units, after the same
/// clamps the module uses.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Settings {
    /// The centre in hertz, after the centre input.
    pub center_hz: f32,
    /// Octaves between neighbouring peaks.
    pub spacing: f32,
    /// The peak index that sits on the centre: `(n − 1) / 2`, gliding when
    /// the count changes.
    pub middle: f32,
    /// The gain at each peak's centre, before the trim.
    pub depth_db: f32,
    /// How narrow every peak is.
    pub q: f32,
}

impl Settings {
    /// The settings from parameter values, with NaN read as the default and
    /// the rest clamped to each range, as the knobs hold still.
    pub(crate) fn from_params(params: &[f32]) -> (Self, usize) {
        let value = |index: usize| {
            let spec = &FORMANT.params[index];
            let v = params.get(index).copied().unwrap_or(spec.default);
            if v.is_nan() {
                spec.default
            } else {
                v.clamp(spec.min, spec.max)
            }
        };
        let count = peak_count(value(Formant::PEAKS));
        (
            Self {
                center_hz: value(Formant::CENTER),
                spacing: value(Formant::SPACING),
                middle: middle_of(count),
                depth_db: value(Formant::DEPTH),
                q: q_of(value(Formant::RESONANCE)),
            },
            count,
        )
    }

    /// Peak `i`'s frequency in hertz before the module holds it in range:
    /// `centre × 2^((i − middle) × spacing)` (filters.md, rule 51).
    #[inline]
    pub(crate) fn ideal_hz(&self, i: usize) -> f32 {
        self.center_hz * ((i as f32 - self.middle) * self.spacing).exp2()
    }
}

/// The Q for a resonance from 0 to 1: 1 to 20, logarithmic.
#[inline]
pub(crate) fn q_of(resonance: f32) -> f32 {
    MOST_Q.powf(resonance.clamp(0.0, 1.0))
}

/// The peak count a `peaks` value names, 1 to 5; NaN reads 1.
#[inline]
pub(crate) fn peak_count(value: f32) -> usize {
    if value.is_nan() {
        1
    } else {
        value.round().clamp(1.0, MOST as f32) as usize
    }
}

/// The centre the peaks are placed around (filters.md, rule 51): NaN reads
/// the default, and the rest is held [`REACH`] past the peaks' own
/// limits. No peak is further than that from the centre, so every peak is
/// already at its limit there and the hold moves none. *Why:* an extreme
/// centre input makes the centre 0 or infinite in hertz, and the trim needs
/// each peak's distance from it.
#[inline]
fn held_center(center_hz: f32, sample_rate: f32) -> f32 {
    held(
        center_hz,
        FORMANT.params[Formant::CENTER].default,
        LOWEST_HZ / REACH,
        HIGHEST_SHARE * sample_rate * REACH,
    )
}

/// The index of the middle peak for `count` peaks: `(count − 1) / 2`.
#[inline]
fn middle_of(count: usize) -> f32 {
    (count as f32 - 1.0) * 0.5
}

/// Where each peak runs and how loud, given its level from 0 to 1 (the
/// fades of rules 4 and 5).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Placed {
    /// Each peak's bell, held between 5 Hz and `0.45 f_s`. A peak at level
    /// 0 has gain 0.
    pub shapes: [Shape; MOST],
    /// True for a peak whose place is at or above `0.45 f_s`: it fades out.
    pub above: [bool; MOST],
    /// True for a peak held away from its place, at either end.
    pub held: [bool; MOST],
}

/// Places every peak for `settings` at `levels` (filters.md, rule 51).
pub(crate) fn place(settings: &Settings, levels: &[f32; MOST], sample_rate: f32) -> Placed {
    let top = HIGHEST_SHARE * sample_rate;
    let mut placed = Placed {
        shapes: [Shape::Bell {
            hz: 1_000.0,
            gain_db: 0.0,
            q: 1.0,
        }; MOST],
        above: [false; MOST],
        held: [false; MOST],
    };
    for i in 0..MOST {
        let ideal = settings.ideal_hz(i);
        let hz = if ideal.is_nan() {
            top
        } else {
            ideal.clamp(LOWEST_HZ, top)
        };
        placed.above[i] = ideal.is_nan() || ideal >= top;
        placed.held[i] = hz != ideal;
        placed.shapes[i] = Shape::Bell {
            hz,
            gain_db: settings.depth_db * levels[i],
            q: settings.q,
        };
    }
    placed
}

/// The trim in dB that brings the summed response's highest point to 0 dB
/// (filters.md, rule 53): minus the highest point. It is 0 exactly when every peak has
/// gain 0, so Depth 0 passes the input untouched.
///
/// The highest point is found near each sounding peak and each midpoint
/// between neighbours, with one parabola step on three points spread an
/// eighth of the gap each side. Across every count, spacing, depth, and Q,
/// that finds the true highest point within 0.08 dB. The analogue bell is
/// used: the matched bell the audio runs keeps its shape.
pub(crate) fn trim_db(shapes: &[Shape; MOST]) -> f32 {
    let mut sounding = [(0.0_f32, 0.0_f32); MOST];
    let mut n = 0;
    for shape in shapes {
        if let Shape::Bell { hz, gain_db, .. } = *shape
            && gain_db != 0.0
        {
            sounding[n] = (hz.log2(), gain_db);
            n += 1;
        }
    }
    if n == 0 {
        return 0.0;
    }
    let level = |octave: f32| -> f32 {
        let hz = octave.exp2();
        shapes.iter().map(|shape| shape.analogue_gain_db(hz)).sum()
    };
    let mut highest = f32::NEG_INFINITY;
    let mut look = |at: f32, half_width: f32| {
        let (a, b, c) = (level(at - half_width), level(at), level(at + half_width));
        highest = highest.max(a).max(b).max(c);
        let bend = a - 2.0 * b + c;
        if bend < 0.0 {
            let step = (0.5 * (a - c) / bend).clamp(-1.0, 1.0);
            highest = highest.max(level(at + step * half_width));
        }
    };
    for k in 0..n {
        let here = sounding[k].0;
        let gap = if n > 1 {
            let left = if k > 0 { here - sounding[k - 1].0 } else { f32::INFINITY };
            let right = if k + 1 < n {
                sounding[k + 1].0 - here
            } else {
                f32::INFINITY
            };
            left.min(right).abs()
        } else {
            0.0
        };
        look(here, (gap / 8.0).max(0.01));
        if k + 1 < n {
            let next = sounding[k + 1].0;
            look((here + next) * 0.5, ((next - here).abs() / 8.0).max(0.01));
        }
    }
    -highest.max(0.0)
}

/// The face's magnitude: the sum of every peak's matched bell at `at_hz`,
/// plus the trim, at the knobs' values with each fade settled.
fn magnitude(params: &[f32], response: usize, at_hz: f32, sample_rate: f32) -> f32 {
    if response != 0 {
        return f32::NAN;
    }
    let (shapes, trim) = settled(params, sample_rate);
    let sum: f32 = shapes.iter().map(|shape| shape.gain_db(at_hz, sample_rate)).sum();
    sum + trim
}

/// [`magnitude`] at every place in `at_hz`, with the peaks and the trim, which
/// take most of the work, found once.
fn levels(params: &[f32], response: usize, at_hz: &[f32], context: &ResponseContext<'_>) -> Vec<f32> {
    let sample_rate = context.sample_rate;
    if response != 0 {
        return vec![f32::NAN; at_hz.len()];
    }
    let (shapes, trim) = settled(params, sample_rate);
    let sum = |&hz: &f32| -> f32 { shapes.iter().map(|shape| shape.gain_db(hz, sample_rate)).sum() };
    at_hz.iter().map(|hz| sum(hz) + trim).collect()
}

/// The peaks and the trim at the knobs' values, with every fade settled:
/// the peaks in the count and below `0.45 f_s` sound, the rest do not.
pub(crate) fn settled(params: &[f32], sample_rate: f32) -> ([Shape; MOST], f32) {
    let (settings, count) = Settings::from_params(params);
    let mut levels = [0.0; MOST];
    for level in levels.iter_mut().take(count) {
        *level = 1.0;
    }
    let Placed { mut shapes, above, .. } = place(&settings, &levels, sample_rate);
    for (shape, above) in shapes.iter_mut().zip(above) {
        if above && let Shape::Bell { gain_db, .. } = shape {
            *gain_db = 0.0;
        }
    }
    let trim = trim_db(&shapes);
    (shapes, trim)
}

/// Where each peak of the count is, for the face's curve, which needs a
/// point at a narrow peak's top, and for its ticks (module-faces.md, The
/// curve's points). A peak at or above `0.45 f_s` is left out, because it
/// cannot sound. At Depth 0 the peaks keep their places, so the ticks show
/// where they will rise.
fn peak_places(params: &[f32], context: &ResponseContext<'_>) -> Vec<f32> {
    let (settings, count) = Settings::from_params(params);
    let placed = place(&settings, &[1.0; MOST], context.sample_rate);
    (placed.shapes.iter().zip(placed.above).take(count))
        .filter_map(|(shape, above)| match *shape {
            Shape::Bell { hz, .. } if !above => Some(hz),
            _ => None,
        })
        .collect()
}

/// "Formant. 3 peaks: 780 Hz, 1.4 kHz, 2.5 kHz. Depth 12 dB, resonance
/// 0.40." (filters.md, rule 59). A peak above the top is left out of the
/// list, and the count then says so, "4 of 5 peaks", so the words agree with
/// the Peaks control. At Depth 0 the line says the sound passes unchanged.
fn spoken_line(read: &PanelRead<'_>) -> String {
    let params = read.params;
    let text = |index: usize| FORMANT.params[index].value_text(params[index]);
    let depth = text(Formant::DEPTH);
    // In the face readout's words, two decimals (module-faces.md, G8).
    let r = &FORMANT.params[Formant::RESONANCE];
    let resonance = params.get(Formant::RESONANCE).copied().unwrap_or(r.default);
    let resonance = format!("{:.2}", held(resonance, r.default, r.min, r.max));
    // The face reads at 48 kHz when it has no rate: only the top peak's
    // place depends on it.
    let places = peak_places(params, &48_000.0.into());
    let (settings, count) = Settings::from_params(params);
    if settings.depth_db == 0.0 {
        return format!("Formant. Depth 0 dB: the sound passes unchanged. Resonance {resonance}.");
    }
    let hz: Vec<String> = places.iter().map(|&hz| hz_words(hz)).collect();
    let number = match hz.len() {
        n if n < count => format!("{n} of {count} peaks"),
        1 => "1 peak".to_string(),
        n => format!("{n} peaks"),
    };
    let peaks = format!("{number}: {}", hz.join(", "));
    format!("Formant. {peaks}. Depth {depth}, resonance {resonance}.")
}

/// A peak's frequency in the words a knob uses for hertz: two figures,
/// "780 Hz", "1.4 kHz", "2.5 kHz".
fn hz_words(hz: f32) -> String {
    let figures = |x: f32| {
        let digits = x.abs().log10().floor() as i32;
        let unit = 10f32.powi(digits - 1);
        (x / unit).round() * unit
    };
    let hz = figures(hz);
    if hz >= 1_000.0 {
        let khz = hz / 1_000.0;
        if khz >= 10.0 {
            format!("{} kHz", khz.round())
        } else {
            format!("{} kHz", (khz * 10.0).round() / 10.0)
        }
    } else {
        format!("{} Hz", hz.round())
    }
}

/// What the trim depends on: each peak's place relative to the first's, in
/// octaves, its gain, and the Q. The shape of a sum of bells does not move
/// with the centre on a log axis, so a centre that moves leaves it. A peak
/// at gain 0 adds nothing to the sum, so its place reads 0.
#[derive(Debug, Clone, Copy, PartialEq)]
struct TrimKey {
    places: [f32; MOST],
    gains: [f32; MOST],
    q: f32,
}

impl TrimKey {
    fn of(placed: &Placed, settings: &Settings) -> Self {
        let mut places = [0.0; MOST];
        let mut gains = [0.0; MOST];
        for i in 0..MOST {
            if let Shape::Bell { hz, gain_db, .. } = placed.shapes[i]
                && gain_db != 0.0
            {
                // A peak in range sits at its ideal offset, so float
                // rounding of a moving centre does not wake the trim.
                places[i] = if placed.held[i] {
                    (hz / settings.center_hz).log2()
                } else {
                    (i as f32 - settings.middle) * settings.spacing
                };
                gains[i] = gain_db;
            }
        }
        Self {
            places,
            gains,
            q: settings.q,
        }
    }

    /// The trim for this key: the peaks put back on a 1 kHz centre, as the
    /// sum's shape is the same at any centre.
    fn trim(self) -> f32 {
        let mut shapes = [Shape::Bell {
            hz: 1_000.0,
            gain_db: 0.0,
            q: 1.0,
        }; MOST];
        for i in 0..MOST {
            shapes[i] = Shape::Bell {
                hz: 1_000.0 * self.places[i].exp2(),
                gain_db: self.gains[i],
                q: self.q,
            };
        }
        trim_db(&shapes)
    }

    /// The trim as a gain, exactly 1 at a trim of 0 dB, so Depth 0 passes
    /// the input untouched.
    fn gain(self) -> f32 {
        let db = self.trim();
        if db == 0.0 {
            1.0
        } else {
            kudelma_dsp::decibels::db_to_gain(db)
        }
    }
}

/// State for `core.filter.formant`: one channel.
#[derive(Clone)]
struct Formant {
    sample_rate: f32,
    sections: [Section; MOST],
    coefficients: [Cached<Shape, Coefficients>; MOST],
    /// Each peak's level, 0 to 1: it moves toward 1 while the peak is in
    /// the count and below `0.45 f_s`, and toward 0 otherwise.
    levels: [f32; MOST],
    /// The trim as a gain: exactly 1 when every peak has gain 0.
    trim: Cached<TrimKey, f32>,
    /// The centre in pitch units.
    center: Smoothed,
    spacing: Smoothed,
    depth: Smoothed,
    resonance: Smoothed,
    /// The middle peak's index, gliding when the count changes, so the
    /// peaks that stay slide to their new places (filters.md, rule 55).
    middle: Smoothed,
    count_knob: f32,
    /// The centre the last sample used, in hertz: the `centre` display.
    used_center: f32,
}

impl Formant {
    const CENTER: usize = param_index!(FORMANT, "centre");
    const SPACING: usize = param_index!(FORMANT, "spacing");
    const PEAKS: usize = param_index!(FORMANT, "peaks");
    const DEPTH: usize = param_index!(FORMANT, "depth");
    const RESONANCE: usize = param_index!(FORMANT, "resonance");

    fn new(config: &ModuleConfig) -> Self {
        let params = FORMANT.params;
        let rate = config.sample_rate;
        let smoothed = |index: usize| Smoothed::new(params[index].default, rate, GLIDE_SECONDS);
        let count = params[Self::PEAKS].default;
        let defaults: Vec<f32> = params.iter().map(|p| p.default).collect();
        let (settings, n) = Settings::from_params(&defaults);
        let mut levels = [0.0; MOST];
        for level in &mut levels[..n] {
            *level = 1.0;
        }
        let placed = place(&settings, &levels, rate);
        let compute = |shape| Coefficients::new(shape, rate);
        let key = TrimKey::of(&placed, &settings);
        Self {
            sample_rate: rate,
            sections: [Section::new(); MOST],
            coefficients: placed.shapes.map(|shape| Cached::new(shape, compute)),
            levels,
            trim: Cached::new(key, TrimKey::gain),
            center: Smoothed::new(pitch::from_hz(params[Self::CENTER].default), rate, GLIDE_SECONDS),
            spacing: smoothed(Self::SPACING),
            depth: smoothed(Self::DEPTH),
            resonance: smoothed(Self::RESONANCE),
            middle: Smoothed::new(middle_of(n), rate, GLIDE_SECONDS),
            count_knob: count,
            used_center: params[Self::CENTER].default,
        }
    }
}

/// A parameter's value for a frame: NaN reads `fallback`, and the rest is
/// held in range.
#[inline]
fn held(value: f32, fallback: f32, min: f32, max: f32) -> f32 {
    if value.is_nan() {
        fallback
    } else {
        value.clamp(min, max)
    }
}

impl Module for Formant {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        let Some(other) = other.as_any().downcast_ref::<Self>() else {
            return false;
        };
        *self = other.clone();
        true
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (center_p, spacing_p, peaks_p, depth_p, resonance_p) = (
            io.param(Self::CENTER),
            io.param(Self::SPACING),
            io.param(Self::PEAKS),
            io.param(Self::DEPTH),
            io.param(Self::RESONANCE),
        );
        // `split` binds by position: `in`, `centre`, then `out`.
        let ([input, center_in], [out]) = io.split::<2, 1>();
        let rate = self.sample_rate;
        let step = 1.0 / (GLIDE_SECONDS * rate);
        let spec = |index: usize| &FORMANT.params[index];
        for i in 0..input.len() {
            let x = guard_ringing(input[i]);
            let center = center_p.map_or(i, self.center.tick(), pitch::from_hz);
            let center_hz = held_center(pitch::to_hz(center + center_in[i]), rate);
            let s = spec(Self::SPACING);
            let spacing = held(spacing_p.at_or(i, self.spacing.tick()), s.default, s.min, s.max);
            let d = spec(Self::DEPTH);
            let depth_db = held(depth_p.at_or(i, self.depth.tick()), d.default, d.min, d.max);
            let resonance = held(resonance_p.at_or(i, self.resonance.tick()), 0.0, 0.0, 1.0);
            let count = peak_count(peaks_p.at_or(i, self.count_knob));
            self.middle.set_target(middle_of(count));
            let settings = Settings {
                center_hz,
                spacing,
                middle: self.middle.tick(),
                depth_db,
                q: q_of(resonance),
            };
            // Fade each peak toward sounding or not (rules 4 and 5). Where a
            // peak sits does not depend on its level, only its gain does.
            let above = place(&settings, &self.levels, rate).above;
            for k in 0..MOST {
                let wanted = k < count && !above[k];
                let level = &mut self.levels[k];
                let was = *level;
                *level = if wanted {
                    (*level + step).min(1.0)
                } else {
                    (*level - step).max(0.0)
                };
                // A peak that has faded out starts from rest when it comes
                // back.
                if *level == 0.0 && was > 0.0 {
                    self.sections[k].reset();
                }
            }
            let placed = place(&settings, &self.levels, rate);
            let trim = self.trim.get(TrimKey::of(&placed, &settings), TrimKey::gain);
            let mut y = x;
            for k in 0..MOST {
                if self.levels[k] == 0.0 {
                    continue;
                }
                let coefficients = self.coefficients[k].get(placed.shapes[k], |shape| Coefficients::new(shape, rate));
                y = self.sections[k].tick(y, coefficients);
            }
            self.used_center = center_hz;
            out[i] = y * trim;
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::CENTER => self.center.set_target(pitch::from_hz(value)),
            Self::SPACING => self.spacing.set_target(value),
            Self::PEAKS => self.count_knob = value,
            Self::DEPTH => self.depth.set_target(value),
            Self::RESONANCE => self.resonance.set_target(value),
            _ => {}
        }
    }

    /// The centre the last sample used (module-faces.md, The band).
    fn displays(&self, values: &mut [f32]) {
        values[0] = self.used_center;
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        match index {
            Self::CENTER => self.center.gliding().map(pitch::to_hz),
            Self::SPACING => self.spacing.gliding(),
            Self::DEPTH => self.depth.gliding(),
            Self::RESONANCE => self.resonance.gliding(),
            _ => None,
        }
    }

    /// Clears every peak, snaps the knobs to their targets, and sets the
    /// levels the count needs at once.
    fn reset(&mut self) {
        for section in &mut self.sections {
            section.reset();
        }
        for smoothed in [
            &mut self.center,
            &mut self.spacing,
            &mut self.depth,
            &mut self.resonance,
        ] {
            smoothed.reset(smoothed.target());
        }
        let count = peak_count(self.count_knob);
        self.middle.reset(middle_of(count));
        self.levels = [0.0; MOST];
        for level in &mut self.levels[..count] {
            *level = 1.0;
        }
        self.used_center = pitch::to_hz(self.center.target());
    }
}

#[cfg(test)]
mod tests;
