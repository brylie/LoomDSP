//! The envelope of a note in each frequency band, from its onset.
//!
//! Upper tones can enter and die away at different times (J. M. Grey,
//! "Multidimensional perceptual scaling of musical timbres", JASA, 1977).
//! Keep time from the strike as well as time relative to the body of the
//! note. The bands, windows and decision thresholds are our own choices
//! for the offline review (2026). See docs/dev/acoustic-review.md.

mod timing;
pub(crate) mod traces;

use super::signals::{POINTS, RATE, Spectra, bin_hz, db, median, round_to};
use serde::Serialize;

/// Octaves down from 20 kHz, with the bottom two joined to include bass drums.
const EDGES: [f64; 10] = [20., 78.125, 156.25, 312.5, 625., 1250., 2500., 5000., 10000., 20000.];

/// Number of intervals between the band edges.
const BANDS: usize = EDGES.len() - 1;

/// Last multiple of the note in each group. The fundamental and
/// second harmonic have their own bands. The rest widen in octaves.
const LAST: [u16; 8] = [1, 2, 4, 8, 16, 32, 64, 128];

/// Frames per millisecond at the review rate.
const MS: usize = RATE / 1000;

/// Window boundaries in milliseconds. Even the longest fits one transform.
const TIMES: [usize; 10] = [0, 12, 35, 85, 150, 310, 550, 1000, 1800, 3000];

/// Discard energy more than 80 dB below the reference in that track.
const FLOOR: f64 = 1e-8;

/// Consecutive multiples of the nominal pitch, including both ends.
/// A band can contain inharmonic tones and noise as well.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Multiples {
    /// Pitch supplied by the case, shared by every track.
    pub note_hz: f64,
    /// First multiple in the band.
    pub first: u16,
    /// Last multiple in the band.
    pub last: u16,
}

/// How one band develops. Time starts at the onset in the original signal.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Band {
    /// The range relative to the note, absent in a fixed frequency band.
    pub multiples: Option<Multiples>,
    /// Lower edge in Hz, included.
    pub low_hz: f64,
    /// Upper edge in Hz, excluded.
    pub high_hz: f64,
    /// Width of the moving window for timing this band.
    pub width_ms: f64,
    /// Centre of the loudest moving window, in ms from onset.
    pub peak_ms: Option<f64>,
    /// Time after the peak to a sustained drop by 10 dB.
    pub fall_10_ms: Option<f64>,
    /// Time after the peak to a sustained drop by 20 dB.
    pub fall_20_ms: Option<f64>,
}

/// One cell of a time and frequency table.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Reading {
    /// Mean power through a Hann window relative to the first 80 ms.
    pub level_db: f64,
    /// Share of all the power in the same window, in per cent.
    pub share_percent: f64,
    /// Effective number of equally strong bins as a percentage of the band.
    pub spread_percent: Option<f64>,
    /// Frequency of the largest bin, when the band is wide enough.
    pub peak_hz: Option<f64>,
    /// Largest bin above the median bin in this band, in dB.
    pub above_median_db: Option<f64>,
}

/// How a window was chosen.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Part {
    /// Same times for every track.
    Fixed,
    /// From the start until the level has risen and the spectrum settles.
    Attack,
    /// A sample of the settled sound.
    Body,
    /// A sample of the final quiet sound.
    Tail,
}

/// A complete interval. Unresolved or inaudible bands are absent.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Window {
    /// Time from the onset, or part of this particular note.
    pub part: Part,
    /// First millisecond, included.
    pub from_ms: usize,
    /// End in ms, excluded.
    pub to_ms: usize,
    /// Measurements in the same order as the bands.
    pub readings: Vec<Option<Reading>>,
}

/// Fixed and note-specific readings. All levels share one reference power.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Envelope {
    /// Fixed bands followed by any bands relative to the pitch.
    pub bands: Vec<Band>,
    /// Fixed windows, followed by any parts that could be located.
    pub windows: Vec<Window>,
}

/// Bins spaced by `step` Hz that fall inside a band.
fn bins(band: &Band, step: f64) -> std::ops::Range<usize> {
    (band.low_hz / step).ceil() as usize..(band.high_hz / step).ceil() as usize
}

/// One-sided mean power for real signals away from DC and Nyquist.
/// Parseval gives the transform length in the denominator. The sum of
/// squared weights for the symmetric Hann is 3(N-1)/8 for N > 3.
/// See F. J. Harris, "On the use of windows for harmonic analysis with
/// the discrete Fourier transform", Proceedings of the IEEE, 1978.
fn scale(points: usize, samples: usize) -> f64 {
    2.0 / (points as f64 * 0.375 * (samples - 1) as f64)
}

/// Only count the resolution of the original window. Padding gives a
/// denser grid of frequencies without separating two neighbouring tones.
fn reading(band: &Band, p: &[f64], len: usize, reference: f64, total: f64) -> Option<Reading> {
    let count = (band.high_hz - band.low_hz) * len as f64 / RATE as f64;
    if count < 1.5 {
        return None;
    }
    let range = bins(band, bin_hz(1));
    let first = range.start;
    let values = &p[range];
    let sum = values.iter().sum::<f64>();
    let relative = sum * scale(POINTS, len) / reference;
    if relative < FLOOR {
        return None;
    }
    let mut result = Reading {
        level_db: round_to(db(relative), 2),
        share_percent: round_to(100. * sum / total, 5),
        spread_percent: None,
        peak_hz: None,
        above_median_db: None,
    };
    if count >= 8.0 {
        let (at, &top) = values.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1))?;
        let middle = median(values.to_vec())?;
        // M. O. Hill (1973), order two. Four equally strong bins give
        // four, independent of their total energy or their order.
        let squares = values.iter().map(|p| (p / sum).powi(2)).sum::<f64>();
        result.spread_percent = Some(round_to(100. / (values.len() as f64 * squares), 2));
        result.peak_hz = Some(round_to(bin_hz(first + at), 1));
        result.above_median_db = Some(round_to(-db(middle / top), 2));
    }
    Some(result)
}

/// Measures a 48 kHz channel starting at onset. `source_rate` is the
/// original rate before conversion. A missing or silent first 80 ms
/// cannot provide a level reference.
#[must_use]
pub fn measure(spectra: &Spectra, y: &[f64], source_rate: f64) -> Option<Envelope> {
    with_pitch(spectra, y, source_rate, None)
}

/// Group all energy between the midpoints around successive multiples.
/// Omit a group that would cross the top of the spectrum. Keep the same
/// groups between tracks, even when a lower source rate leaves a gap.
fn bands(pitch: Option<f64>) -> Vec<Band> {
    let mut out: Vec<_> = EDGES
        .windows(2)
        .map(|p| Band {
            low_hz: p[0],
            high_hz: p[1],
            ..Band::default()
        })
        .collect();
    if let Some(note_hz) = pitch.filter(|hz| (20.0..=EDGES[BANDS]).contains(hz)) {
        let mut first = 1;
        for last in LAST {
            let high_hz = (f64::from(last) + 0.5) * note_hz;
            if high_hz > EDGES[BANDS] {
                break;
            }
            out.push(Band {
                multiples: Some(Multiples { note_hz, first, last }),
                low_hz: (f64::from(first) - 0.5) * note_hz,
                high_hz,
                ..Band::default()
            });
            first = last + 1;
        }
    }
    out
}

/// Measures fixed bands and, when the caller knows the pitch, the
/// multiples of that pitch through the very same windows and transform.
#[must_use]
pub fn with_pitch(spectra: &Spectra, y: &[f64], source_rate: f64, pitch: Option<f64>) -> Option<Envelope> {
    let y = &y[..y.len().min(TIMES[TIMES.len() - 1] * MS)];
    if !source_rate.is_finite() || source_rate <= 0. || !y.iter().all(|v| v.is_finite()) {
        return None;
    }
    let first = y.get(..80 * MS)?;
    let reference = first.iter().map(|x| x * x).sum::<f64>() / first.len() as f64;
    if reference <= 1e-14 || !reference.is_finite() {
        return None;
    }
    let mut bands = bands(pitch);
    let nyquist = source_rate * 0.5;
    let parts = timing::measure(y, reference, nyquist, &mut bands);
    let fixed = TIMES.windows(2).map(|w| (Part::Fixed, w[0], w[1]));
    let windows = fixed
        .chain(parts)
        .filter_map(|(part, from_ms, to_ms)| {
            let samples = y.get(from_ms * MS..to_ms * MS)?;
            let p = spectra.power(samples);
            // Count each pair of mirror bins once. DC and Nyquist have
            // no mirror, so they contribute half as much here.
            let last = p.len() - 1;
            let total = p[1..last].iter().sum::<f64>() + 0.5 * (p[0] + p[last]);
            let readings = bands
                .iter()
                .map(|band| {
                    if band.high_hz > nyquist {
                        return None;
                    }
                    reading(band, &p, samples.len(), reference, total)
                })
                .collect();
            Some(Window {
                part,
                from_ms,
                to_ms,
                readings,
            })
        })
        .collect();
    Some(Envelope { bands, windows })
}

#[cfg(test)]
mod tests;
