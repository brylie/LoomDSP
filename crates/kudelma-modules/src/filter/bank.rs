//! `core.filter.bank`: the Filter Bank (MT-FILTER-09), up to 16 band-pass
//! filters in parallel, spaced evenly, on a harmonic series, or on the notes
//! of the patch scale. Spec: `docs/design/filters.md`, Filter Bank, rules 35
//! to 40. Each band is a [`kudelma_dsp::filter::svf`].

use super::tuned_hz;
use kudelma_core::scale::ScaleView;
use kudelma_core::signal::pitch;
use kudelma_core::{
    Channels, DisplayFormat, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleConfig, ModuleDescriptor,
    ModuleRole, Panel, PanelRead, ParamOptions, ParamSpec, PortDefault, PortIo, PortRange, PortSpec, ProcessContext,
    SignalType, Widget, param_index,
};
use kudelma_dsp::blend::{Law, MemberFade};
use kudelma_dsp::filter::svf::{Coefficients, Svf};
use kudelma_rt::Smoothed;
use kudelma_theory::snap::{self, cents_of_pitch};

mod face;

/// The tunings, in choice order.
const TUNINGS: &[&str] = &["Spaced", "Harmonic", "Scale"];
const SPACED: usize = 0;
const HARMONIC: usize = 1;
const SCALE: usize = 2;

/// The choice that shows Spacing.
const SPACED_ONLY: &[u32] = &[0];

/// The most bands.
const MOST: usize = 16;

/// How long a change of tuning fades, how long a band takes to come or go,
/// and how long the knobs glide (rules 37 and 39).
const GLIDE_SECONDS: f32 = 0.01;

/// The highest band frequency that sounds, as a share of the sample rate
/// (rule 37).
const HIGHEST_SHARE: f32 = 0.45;

/// How far above a scale note, in cents, a frequency may round and still
/// count it as step 0: far above an `f32` pitch's rounding, and far below
/// any step a player hears.
const ON_A_NOTE_CENTS: f64 = 0.01;

/// The highest Q, at Resonance 1 (the lowest is 1, at 0).
const MOST_Q: f32 = 500.0;

/// `core.filter.bank`.
pub static BANK: ModuleDescriptor = ModuleDescriptor {
    id: "core.filter.bank",
    version: 1,
    name: "Filter Bank",
    category: "Filter",
    family: kudelma_core::Family::FiltersAndEffects,
    description: "Many band-pass filters in parallel, spaced evenly, on a harmonic series, or on the notes of the patch scale. With high resonance it rings as a bank of resonators.",
    inputs: &[
        PortSpec {
            name: "in",
            label: "In",
            signal: SignalType::Audio,
            description: "The audio to filter. Noise or a short click makes the bank ring.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "frequency",
            label: "Frequency",
            signal: SignalType::Pitch,
            description: "Moves the whole bank as pitch: each +0.1 raises it one octave.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Audio,
        description: "The sum of the bands.",
        default: PortDefault::Value(0.0),
        range: PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        ParamSpec {
            name: "tuning",
            label: "Tuning",
            description: "Spaced puts the bands an even distance apart, Harmonic on the harmonics of the frequency, and Scale on the notes of the patch scale upward from it.",
            min: 0.0,
            max: 2.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(TUNINGS),
        ParamSpec {
            name: "frequency",
            label: "Frequency",
            description: "The lowest band.",
            min: 20.0,
            max: 5_000.0,
            default: 110.0,
            unit: "Hz",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic()
        .smooth(GLIDE_SECONDS),
        ParamSpec {
            name: "spacing",
            label: "Spacing",
            description: "Spaced only. The distance between neighbouring bands.",
            min: 0.05,
            max: 2.0,
            default: 0.5,
            unit: "oct",
            options: ParamOptions::DEFAULT,
        }
        .smooth(GLIDE_SECONDS)
        .shown_when("tuning", SPACED_ONLY),
        ParamSpec {
            name: "bands",
            label: "Bands",
            description: "How many bands. Bands that come or go fade over 10 ms.",
            min: 1.0,
            max: MOST as f32,
            default: 8.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer(),
        ParamSpec {
            name: "resonance",
            label: "Resonance",
            description: "Narrows every band, from a Q of 1 to 500. High settings ring for seconds after a click.",
            min: 0.0,
            max: 1.0,
            default: 0.3,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent()
        .smooth(GLIDE_SECONDS),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Bank::new(config))),
    // The face, then Tuning, then the knobs. A unit of margin each side, so
    // the edge labels fit. Bands is a count, so a number tile: one row down,
    // its box stands level with the knobs' dials, as on the Delay.
    panel: Panel::new(15, 12, &[
            Widget::face(0, 0, 15, 6, &face::FACE),
            Widget::select(4, 6, "tuning").wide(7),
            Widget::knob(0, 9, "frequency"),
            Widget::knob(4, 9, "spacing"),
            Widget::knob(8, 9, "resonance"),
            Widget::number(12, 9, "bands").wide(3),
        ])
    .spoken(spoken_line),
    displays: &[DisplaySpec {
        name: "frequency",
        label: "Frequency",
        description: "The frequency the bands start from now, after the frequency input and assignments. In Scale, the first band is the scale note at or below it.",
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

/// "Filter Bank. 8 bands, spaced half an octave from 110 Hz. Resonance
/// 30%." (rule 40). Harmonic says "on the harmonics of", and Scale "on the
/// scale from".
fn spoken_line(read: &PanelRead<'_>) -> String {
    let params = read.params;
    let text = |index: usize| BANK.params[index].value_text(params[index]);
    let bands = bands_from(params[Bank::BANDS]);
    let count = if bands == 1 {
        "1 band".to_string()
    } else {
        format!("{bands} bands")
    };
    let frequency = text(Bank::FREQUENCY);
    let tuning = match tuning_index(params[Bank::TUNING]) {
        SPACED => format!("spaced {} from {frequency}", octaves_words(params[Bank::SPACING])),
        HARMONIC => format!("on the harmonics of {frequency}"),
        _ => format!("on the scale from {frequency}"),
    };
    format!("Filter Bank. {count}, {tuning}. Resonance {}.", text(Bank::RESONANCE))
}

/// A spacing in words: "half an octave", "an octave", "2 octaves", or
/// "0.25 octaves".
fn octaves_words(spacing: f32) -> String {
    match spacing {
        0.5 => "half an octave".to_string(),
        1.0 => "an octave".to_string(),
        _ => format!("{} octaves", (spacing * 100.0).round() / 100.0),
    }
}

/// The tuning a `tuning` value names; NaN reads Spaced.
#[inline]
fn tuning_index(value: f32) -> usize {
    if value.is_nan() {
        SPACED
    } else {
        value.round().clamp(0.0, 2.0) as usize
    }
}

/// The band count a `bands` value names, 1 to 16; NaN reads 1.
#[inline]
fn bands_from(value: f32) -> usize {
    if value.is_nan() {
        1
    } else {
        value.round().clamp(1.0, MOST as f32) as usize
    }
}

/// The frequency of every band, in Hz, for one tuning (rule 35). `base_hz`
/// is the lowest band's frequency in Spaced and Harmonic; in Scale the
/// bands start at the scale note at or below it, and a scale with no note
/// in leaves the bands at `base_hz` times their number, as Harmonic.
fn band_hz(tuning: usize, base_pitch: f32, spacing: f32, scale: Option<ScaleView<'_>>, out: &mut [f32; MOST]) {
    let base_hz = pitch::to_hz(base_pitch);
    match (tuning, scale) {
        (SPACED, _) => {
            for (i, hz) in out.iter_mut().enumerate() {
                *hz = base_hz * (i as f32 * spacing).exp2();
            }
        }
        (SCALE, Some(view)) => {
            let (tuning, scale) = (view.tuning, *view.scale);
            // A hair above, so a frequency set on a note counts that note
            // as step 0 though its `f32` pitch lands a rounding below it.
            let cents = cents_of_pitch(base_pitch) + ON_A_NOTE_CENTS;
            let mut note = snap::at_or_below(tuning, scale, cents);
            if note.is_none() {
                // No note is in: the harmonic series, as Harmonic.
                harmonics(base_hz, out);
                return;
            }
            for hz in out.iter_mut() {
                *hz = note.map_or(f32::INFINITY, |note| pitch::to_hz(note.pitch(tuning)));
                note = note.and_then(|note| snap::above(tuning, scale, note));
            }
        }
        _ => harmonics(base_hz, out),
    }
}

/// The damping for a resonance from 0 to 1: a Q from 1 to 500, logarithmic.
#[inline]
fn damping_of(resonance: f32) -> f32 {
    MOST_Q.powf(-resonance)
}

/// The harmonic series of `base_hz`.
fn harmonics(base_hz: f32, out: &mut [f32; MOST]) {
    for (i, hz) in out.iter_mut().enumerate() {
        *hz = base_hz * (i + 1) as f32;
    }
}

/// What a tuning's band frequencies depend on, so they are worked out again
/// only when it changes: the base pitch, the spacing in Spaced, and the
/// patch's tuning and scale in Scale.
#[derive(Clone, Copy, PartialEq)]
struct BandKey {
    base: f32,
    spacing: f32,
    scale: Option<(kudelma_theory::tuning::Tuning, kudelma_theory::scale::Scale)>,
}

/// The bands of one tuning: their filters, settings, and fade levels.
#[derive(Clone, Copy)]
struct Bands {
    filters: [Svf; MOST],
    coefficients: [Coefficients; MOST],
    /// The frequency each band's coefficients were computed for; NaN when
    /// it has none yet.
    tuned: [f32; MOST],
    /// The damping `tuned` was computed with.
    damping: f32,
    /// Each band's level, 0 to 1: it moves toward 1 while the band is in
    /// use and below `0.45 f_s`, and toward 0 when the count drops.
    levels: [f32; MOST],
}

impl Bands {
    fn new() -> Self {
        Self {
            filters: [Svf::new(); MOST],
            coefficients: [Coefficients::new(1_000.0, 1.0, 48_000.0); MOST],
            tuned: [f32::NAN; MOST],
            damping: f32::NAN,
            levels: [0.0; MOST],
        }
    }

    /// Clears every band and sets the levels to those `count` bands need
    /// at once, with no fade.
    fn reset(&mut self, count: usize) {
        *self = Self::new();
        for level in &mut self.levels[..count] {
            *level = 1.0;
        }
    }

    /// One frame of the bands for `x`: the sum of each band's band-pass
    /// times its damping, so each peaks at its level (rule 36). A band at
    /// or above `highest_hz` is silent and cleared (rule 37).
    #[expect(
        clippy::too_many_arguments,
        reason = "per-frame values on the audio path, passed by value so nothing is built per frame"
    )]
    fn tick(
        &mut self,
        x: f32,
        hz: &[f32; MOST],
        count: usize,
        damping: f32,
        highest_hz: f32,
        step: f32,
        rate: f32,
    ) -> f32 {
        let mut sum = 0.0;
        for i in 0..MOST {
            let wanted = i < count;
            if hz[i].is_nan() || hz[i] >= highest_hz {
                // Above the top, or no note: silent, cleared, and faded in
                // from 0 when it comes back.
                if self.levels[i] > 0.0 || self.tuned[i].is_finite() {
                    self.filters[i].reset();
                    self.levels[i] = 0.0;
                    self.tuned[i] = f32::NAN;
                }
                continue;
            }
            let level = &mut self.levels[i];
            *level = if wanted {
                (*level + step).min(1.0)
            } else {
                (*level - step).max(0.0)
            };
            if *level == 0.0 && !wanted {
                if self.tuned[i].is_finite() {
                    self.filters[i].reset();
                    self.tuned[i] = f32::NAN;
                }
                continue;
            }
            if hz[i] != self.tuned[i] || damping != self.damping {
                self.coefficients[i] = Coefficients::new(hz[i], damping, rate);
                self.tuned[i] = hz[i];
            }
            let band = self.filters[i].tick(x, self.coefficients[i]).band;
            self.filters[i].flush();
            sum += self.levels[i] * damping * band;
        }
        self.damping = damping;
        sum
    }
}

/// State for `core.filter.bank`: one channel.
#[derive(Clone)]
struct Bank {
    sample_rate: f32,
    /// One set of bands per tuning, so a change of tuning crossfades.
    bands: [Bands; 3],
    fade: MemberFade,
    /// The frequency in pitch units.
    frequency: Smoothed,
    spacing: Smoothed,
    resonance: Smoothed,
    /// The band count, gliding, for the level `1 / sqrt(bands)`.
    count: Smoothed,
    tuning: f32,
    count_knob: f32,
    /// The band frequencies of each tuning, and what they were worked out
    /// from.
    hz: [[f32; MOST]; 3],
    keys: [Option<BandKey>; 3],
    /// The frequency the last sample used, in Hz: the `frequency` display
    /// value.
    used: f32,
}

impl Bank {
    const TUNING: usize = param_index!(BANK, "tuning");
    const FREQUENCY: usize = param_index!(BANK, "frequency");
    const SPACING: usize = param_index!(BANK, "spacing");
    const BANDS: usize = param_index!(BANK, "bands");
    const RESONANCE: usize = param_index!(BANK, "resonance");

    fn new(config: &ModuleConfig) -> Self {
        let params = BANK.params;
        let rate = config.sample_rate;
        let smoothed = |index: usize| Smoothed::new(params[index].default, rate, GLIDE_SECONDS);
        let tuning = params[Self::TUNING].default;
        let count = params[Self::BANDS].default;
        let mut bands = [Bands::new(); 3];
        bands[tuning_index(tuning)].reset(bands_from(count));
        Self {
            sample_rate: rate,
            bands,
            fade: MemberFade::new((GLIDE_SECONDS * rate).round() as u32, tuning_index(tuning)),
            frequency: Smoothed::new(pitch::from_hz(params[Self::FREQUENCY].default), rate, GLIDE_SECONDS),
            spacing: smoothed(Self::SPACING),
            resonance: smoothed(Self::RESONANCE),
            count: Smoothed::new(count, rate, GLIDE_SECONDS),
            tuning,
            count_knob: count,
            hz: [[0.0; MOST]; 3],
            keys: [None; 3],
            used: params[Self::FREQUENCY].default,
        }
    }

    /// One frame of the bands of `tuning`, before the level.
    #[expect(
        clippy::too_many_arguments,
        reason = "per-frame values on the audio path, passed by value so nothing is built per frame"
    )]
    fn run(
        &mut self,
        ctx: &ProcessContext<'_>,
        frame: usize,
        tuning: usize,
        x: f32,
        base: f32,
        spacing: f32,
        count: usize,
        damping: f32,
    ) -> f32 {
        let rate = self.sample_rate;
        let scale = (tuning == SCALE).then(|| ctx.scale_at(frame));
        let key = Some(BandKey {
            base,
            spacing: if tuning == SPACED { spacing } else { 0.0 },
            scale: scale.map(|view| (*view.tuning, *view.scale)),
        });
        if self.keys[tuning] != key {
            band_hz(tuning, base, spacing, scale, &mut self.hz[tuning]);
            self.keys[tuning] = key;
        }
        let step = 1.0 / (GLIDE_SECONDS * rate);
        self.bands[tuning].tick(x, &self.hz[tuning], count, damping, HIGHEST_SHARE * rate, step, rate)
    }
}

impl Module for Bank {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        let Some(other) = other.as_any().downcast_ref::<Self>() else {
            return false;
        };
        *self = other.clone();
        true
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (tuning_p, frequency_p, spacing_p, bands_p, resonance_p) = (
            io.param(Self::TUNING),
            io.param(Self::FREQUENCY),
            io.param(Self::SPACING),
            io.param(Self::BANDS),
            io.param(Self::RESONANCE),
        );
        // `split` binds by position: `in`, `frequency`, then `out`.
        let ([input, frequency_in], [out]) = io.split::<2, 1>();
        let rate = self.sample_rate;
        let mut last = None;
        for i in 0..input.len() {
            let x = super::guard_ringing(input[i]);
            let frequency = frequency_p.map_or(i, self.frequency.tick(), pitch::from_hz);
            let base = pitch::from_hz(tuned_hz(frequency + frequency_in[i], rate));
            last = Some(base);
            let spacing = spacing_p.at_or(i, self.spacing.tick());
            let spacing = if spacing.is_nan() {
                0.5
            } else {
                spacing.clamp(0.05, 2.0)
            };
            let resonance = resonance_p.at_or(i, self.resonance.tick());
            let resonance = if resonance.is_nan() {
                0.0
            } else {
                resonance.clamp(0.0, 1.0)
            };
            let damping = damping_of(resonance);
            let count = bands_from(bands_p.at_or(i, self.count_knob));
            self.count.set_target(count as f32);
            let level = self.count.tick().max(1.0).sqrt().recip();
            let target = tuning_index(tuning_p.at_or(i, self.tuning));
            if target != self.fade.member() && !self.fade.is_fading() {
                // The incoming tuning starts from rest, with its bands in
                // place (rule 7).
                self.bands[target].reset(count);
            }
            let blend = self.fade.tick_with(target, Law::Linear);
            let mut y = blend.gain_to * self.run(ctx, i, blend.to, x, base, spacing, count, damping);
            if blend.from != blend.to {
                y += blend.gain_from * self.run(ctx, i, blend.from, x, base, spacing, count, damping);
            }
            out[i] = level * y;
        }
        if let Some(base) = last {
            self.used = pitch::to_hz(base);
        }
    }

    /// The frequency the last sample used (module-faces.md, The band).
    fn displays(&self, values: &mut [f32]) {
        values[0] = self.used;
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::TUNING => self.tuning = value,
            Self::FREQUENCY => self.frequency.set_target(pitch::from_hz(value)),
            Self::SPACING => self.spacing.set_target(value),
            Self::BANDS => self.count_knob = value,
            Self::RESONANCE => self.resonance.set_target(value),
            _ => {}
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        match index {
            Self::FREQUENCY => self.frequency.gliding().map(pitch::to_hz),
            Self::SPACING => self.spacing.gliding(),
            Self::RESONANCE => self.resonance.gliding(),
            _ => None,
        }
    }

    /// Clears every band and snaps the knobs to their targets.
    fn reset(&mut self) {
        let (tuning, count) = (tuning_index(self.tuning), bands_from(self.count_knob));
        self.bands = [Bands::new(); 3];
        self.bands[tuning].reset(count);
        self.fade.reset(tuning);
        for smoothed in [&mut self.frequency, &mut self.spacing, &mut self.resonance] {
            smoothed.reset(smoothed.target());
        }
        self.count.reset(count as f32);
    }
}

#[cfg(test)]
mod tests;
