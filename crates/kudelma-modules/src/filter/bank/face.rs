//! The Filter Bank's face: the level of the whole sum of its bands
//! (`docs/design/filters.md`, rule 40). It places the bands with the same
//! code as the sound, so the picture is the sound.

use super::{
    BANK, Bank, HIGHEST_SHARE, MOST, SPACED, band_hz, bands_from, damping_of, spoken_line, tuned_hz, tuning_index,
};
use kudelma_core::signal::pitch;
use kudelma_core::{FaceDraw, FaceKind, FaceSpec, Handle, HandleStand, ResponseAxis, ResponseContext};
use kudelma_dsp::filter::prewarp;
use kudelma_dsp::filter::svf::band_sum_db;

/// The face: the response of the whole bank, with a handle at Frequency, and
/// in Spaced one on the highest band in sight for Spacing.
pub(super) static FACE: FaceSpec = FaceSpec {
    kind: FaceKind::ResponseCurve,
    handles: &[Handle::along("frequency"), Handle::along("spacing")],
    reads: &["frequency"],
    mode: None,
    draws: FaceDraw::ResponseCurve {
        responses: &["out"],
        magnitude,
        axis: ResponseAxis::Level([-48.0, 24.0]),
        every_response: false,
        peaks: Some(places),
        turns: None,
        whole: Some(levels),
        follows_scale: true,
        stand: Some(HandleStand {
            param: "spacing",
            at: spacing_stands,
        }),
        line: Some(spoken_line),
    },
};

/// The bank at rest at one set of parameter values: what its curve is drawn
/// from.
pub(super) struct Settled {
    /// The frequency of each band that sounds, in Hz, low to high.
    pub(super) hz: Vec<f32>,
    /// The damping of every band.
    damping: f32,
    /// The level of the sum in dB, `1 / sqrt(bands)`. It counts the bands
    /// asked for, as the sound does, so it does not change when one leaves
    /// the top.
    level_db: f32,
}

impl Settled {
    /// The bank at `params`, following the scale of `context`. A value that is not a number
    /// reads as the default, and the rest are held to their ranges.
    pub(super) fn new(params: &[f32], context: &ResponseContext<'_>) -> Self {
        let sample_rate = context.sample_rate;
        let value = |index: usize| {
            let spec = &BANK.params[index];
            let value = params.get(index).copied().unwrap_or(spec.default);
            if value.is_nan() {
                spec.default
            } else {
                value.clamp(spec.min, spec.max)
            }
        };
        let count = bands_from(value(Bank::BANDS));
        let base = pitch::from_hz(tuned_hz(pitch::from_hz(value(Bank::FREQUENCY)), sample_rate));
        let mut hz = [0.0; MOST];
        let tuning = tuning_index(value(Bank::TUNING));
        band_hz(tuning, base, value(Bank::SPACING), Some(context.scale), &mut hz);
        // A band at or above the top is silent (rule 37).
        let sounds = |hz: &f32| *hz < HIGHEST_SHARE * sample_rate;
        Self {
            hz: hz.into_iter().take(count).filter(sounds).collect(),
            damping: damping_of(value(Bank::RESONANCE)),
            level_db: -10.0 * (count as f32).log10(),
        }
    }

    /// The level of the sum at each place in `at_hz`, in dB.
    pub(super) fn levels(&self, at_hz: &[f32], sample_rate: f32) -> Vec<f32> {
        let gains: Vec<f32> = self.hz.iter().map(|&hz| prewarp(hz, sample_rate)).collect();
        let sum = |&hz: &f32| band_sum_db(&gains, self.damping, hz, sample_rate);
        at_hz.iter().map(|hz| self.level_db + sum(hz)).collect()
    }
}

/// The bank's level at one frequency in a patch with no scale of its own, in
/// dB, or NaN for a response it does not have. The face draws [`levels`],
/// which follow the scale.
fn magnitude(params: &[f32], response: usize, at_hz: f32, sample_rate: f32) -> f32 {
    levels(params, response, &[at_hz], &sample_rate.into())[0]
}

/// The bank's level at every place in `at_hz`, in dB, with the bands placed
/// once on the scale in force.
fn levels(params: &[f32], response: usize, at_hz: &[f32], context: &ResponseContext<'_>) -> Vec<f32> {
    if response != 0 {
        return vec![f32::NAN; at_hz.len()];
    }
    Settled::new(params, context).levels(at_hz, context.sample_rate)
}

/// The highest frequency the face's axis shows, in Hz.
const AXIS_TOP: f32 = 20_000.0;

/// Where the Spacing handle stands: on the highest band the face shows, or on
/// band `held` while a drag holds it, wherever that went. Nowhere in the
/// other tunings, or where only the lowest band shows, because Spacing is
/// the distance between two.
fn spacing_stands(params: &[f32], context: &ResponseContext<'_>, held: Option<usize>) -> Option<(usize, f32)> {
    if tuning_index(params[Bank::TUNING]) != SPACED {
        return None;
    }
    let hz = Settled::new(params, context).hz;
    let shown = || hz.iter().rposition(|&hz| hz <= AXIS_TOP);
    let band = held.or_else(shown).filter(|&band| band > 0)?;
    let base = *hz.first()?;
    Some((band, base * (band as f32 * params[Bank::SPACING]).exp2()))
}

/// The frequency of every band that sounds, for a point at its top and a tick
/// under it (module-faces.md, The curve's points).
fn places(params: &[f32], context: &ResponseContext<'_>) -> Vec<f32> {
    Settled::new(params, context).hz
}
