//! What pitch an isolated string actually plays. The name and the key
//! are deliberately absent. Only compare with a key after measuring.
//!
//! The pitch must explain both the spacing of the partials and the period
//! of the wave. The first test follows the idea of fitting partials to
//! multiples in R. C. Maher and J. W. Beauchamp, JASA 95, 1994. The vote,
//! weights, ranges and tolerances below are our own choices for the review.
//! The second test uses Rabiner's autocorrelation (1977), as in [`tone`].

use super::signals::{RATE, Spectra, bin_hz, bounds, highpass, percentile};
use crate::tone;
use kudelma_dsp::interpolate::catmull_rom;
use serde::Serialize;

/// A little beyond the two ends of the recorded string notes.
const LOW: f64 = 28.0;
const HIGH: f64 = 1800.0;

/// The centre and the spread of the pitches that pass both tests.
/// Only [`Reading::pitch`] is suitable for playing a comparison.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Reading {
    /// Windows examined, including any without a convincing pitch.
    pub windows: usize,
    /// Windows where the harmonics and the period agree.
    pub agreed: usize,
    /// Median spacing of the harmonics in those windows, in hertz.
    pub spacing_hz: Option<f64>,
    /// Median frequency from the period in those windows, in hertz.
    pub period_hz: Option<f64>,
    /// Distance from the tenth to the ninetieth percentile of the
    /// spacing estimates, in cents.
    pub spread_cents: Option<f64>,
}

impl Reading {
    /// A note needs three agreeing windows and at least half the votes.
    /// A large change within the sound can mean two different notes.
    #[must_use]
    pub fn pitch(&self) -> Option<f64> {
        self.spacing_hz.filter(|_| {
            self.agreed >= 3 && self.agreed * 2 >= self.windows && self.spread_cents.is_some_and(|span| span < 60.0)
        })
    }
}

/// One local maximum, with its amplitude relative to the strongest.
#[derive(Clone, Copy)]
struct Peak {
    hz: f64,
    strength: f64,
}

/// Place peaks between bins by a parabola through their log power
/// (Smith and Serra, 1987). The Hann window spreads a tone over several
/// bins. Keep just one peak within two unpadded bin widths.
fn peaks(spectra: &Spectra, x: &[f64]) -> Vec<Peak> {
    let power = spectra.power(x);
    let first = (LOW / bin_hz(1)).ceil() as usize;
    let end = (12_000.0 / bin_hz(1)).floor() as usize;
    let top = power[first..end].iter().copied().fold(0.0, f64::max);
    if top <= 1e-10 {
        return Vec::new();
    }
    let mut peaks = Vec::new();
    for k in first..end {
        let [a, b, c] = [power[k - 1], power[k], power[k + 1]];
        // About 38 dB below the strongest peak. Reject the noise floor.
        if b < top * 0.00015 || b < a || b <= c {
            continue;
        }
        let [a, b, c] = [a, b, c].map(|p| p.max(1e-35).ln());
        let delta = 0.5 * (a - c) / (a + c - 2.0 * b);
        peaks.push(Peak {
            hz: bin_hz(1) * (k as f64 + delta),
            strength: (power[k] / top).sqrt(),
        });
    }
    peaks.sort_by(|a, b| b.strength.total_cmp(&a.strength));
    let native = RATE as f64 / x.len() as f64;
    let mut clear: Vec<Peak> = Vec::new();
    for peak in peaks {
        if clear.iter().all(|other| (other.hz - peak.hz).abs() > 2.0 * native) {
            clear.push(peak);
            if clear.len() == 32 {
                break;
            }
        }
    }
    clear
}

/// A possible spacing and the weight of the evidence for it.
#[derive(Clone, Copy, Default)]
struct Fit {
    hz: f64,
    score: f64,
    count: usize,
}

/// One vote per multiple. A loud low partial that lines up well counts
/// most. For refining the pitch, high partials carry more information
/// since a small change in the spacing moves them further.
fn support(lines: &[Peak], hz: f64, native: f64) -> Fit {
    let mut votes = Fit::default();
    let mut weight = 0.0;
    let mut used = 0_u128;
    for peak in lines {
        let n = (peak.hz / hz).round();
        if !(1.0..=96.0).contains(&n) {
            continue;
        }
        let bit = 1_u128 << (n as u32);
        let width = (0.45 * native + 0.0015 * peak.hz).min(0.18 * hz);
        let distance = (peak.hz - n * hz) / width;
        if distance.abs() > 2.4 || used & bit != 0 {
            continue;
        }
        used |= bit;
        let score = peak.strength / (1.0 + distance * distance) / n.powf(0.2);
        let w = score * (n / width).min(2.0).powi(2);
        weight += w;
        votes.hz += w * peak.hz / n;
        votes.score += score;
        votes.count += 1;
    }
    if weight > 0.0 {
        votes.hz /= weight;
    }
    votes
}

/// Each strong peak might be any of the first 24 partials. The
/// fundamental need not be present. Reject a near tie with a different
/// octave or a fifth, common errors when some partials are very weak.
fn spacing(lines: &[Peak], native: f64) -> Option<f64> {
    let mut best = Fit::default();
    for peak in lines.iter().take(12) {
        for n in 1..=24 {
            let hz = peak.hz / f64::from(n);
            if (LOW..=HIGH).contains(&hz) {
                let fit = support(lines, hz, native);
                if fit.score > best.score {
                    best = fit;
                }
            }
        }
    }
    if best.count < 2 {
        return None;
    }
    let fit = support(lines, best.hz, native);
    let rival = [0.5, 1.5, 2.0, 3.0]
        .into_iter()
        .map(|ratio| support(lines, fit.hz * ratio, native).score)
        .fold(0.0, f64::max);
    (fit.count >= 2 && (LOW..=HIGH).contains(&fit.hz) && rival < 0.925 * fit.score).then_some(fit.hz)
}

/// Check the period in the central 100 ms. Keep the full sample rate
/// so a short period on a high note still spans enough samples.
fn pair(spectra: &Spectra, x: &[f64]) -> Option<(f64, f64)> {
    let hz = spacing(&peaks(spectra, x), RATE as f64 / x.len() as f64)?;
    let len = (RATE / 10).min(x.len());
    let start = (x.len() - len) / 2;
    let middle: Vec<f32> = x[start..start + len].iter().map(|&v| v as f32).collect();
    let mut period = tone::pitch(&middle, RATE as f64, LOW, HIGH)?;
    if tone::cents(period.hz * 2.0, hz).abs() < 12.0 {
        // A bright high note may repeat after a fractional number of
        // samples. Check all lags again, including the half samples.
        let dense: Vec<_> = middle
            .windows(4)
            .flat_map(|w| [w[1], catmull_rom(w[0], w[1], w[2], w[3], 0.5)])
            .collect();
        period = tone::pitch(&dense, 2.0 * RATE as f64, LOW, HIGH)?;
    }
    (tone::cents(period.hz, hz).abs() < 12.0).then_some((hz, period.hz))
}

/// Estimate one sustained string note in a mono signal at the review
/// rate. Ignore low rumble and quiet ends on a copy. Space at most
/// seven windows through the note, each 250 ms long. Short sounds get
/// fewer votes. Never pad a short note with repeated samples.
#[must_use]
pub fn measure(spectra: &Spectra, samples: &[f64]) -> Reading {
    const WIDTH: usize = RATE / 4;
    if samples.len() < WIDTH || samples.iter().any(|v| !v.is_finite()) {
        return Reading::default();
    }
    let mut clean = highpass(samples, 29.0);
    let start = bounds(&clean).0;
    clean.reverse();
    let end = clean.len() - bounds(&clean).0;
    clean.reverse();
    if end < start + WIDTH {
        return Reading::default();
    }
    let span = end - start - WIDTH;
    let intervals = (span / (WIDTH / 3)).min(6);
    let mut data = Reading {
        windows: intervals + 1,
        ..Reading::default()
    };
    let (mut spacing, mut periods) = (Vec::new(), Vec::new());
    for i in 0..=intervals {
        let at = start + i * span / intervals.max(1);
        if let Some((hz, period)) = pair(spectra, &clean[at..at + WIDTH]) {
            spacing.push(hz);
            periods.push(period);
        }
    }
    if !spacing.is_empty() {
        data.agreed = spacing.len();
        data.spacing_hz = Some(percentile(&spacing, 0.5));
        data.period_hz = Some(percentile(&periods, 0.5));
        data.spread_cents = Some(tone::cents(percentile(&spacing, 0.9), percentile(&spacing, 0.1)));
    }
    data
}

#[cfg(test)]
mod tests;
