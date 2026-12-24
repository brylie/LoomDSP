//! Measurements on a tone: its pitch, its harmonics, and how each grows and
//! dies.
//!
//! Every function takes one channel of samples, reads no file and no clock,
//! and builds for WebAssembly, so a test, a command, and a web page get the
//! same numbers. Spec: `docs/design/instrument-lab.md`.
//!
//! The methods are old and published:
//!
//! - **Pitch** is the lag where the signal best matches itself, the normalised
//!   autocorrelation (L. R. Rabiner, "On the Use of Autocorrelation Analysis
//!   for Pitch Detection", *IEEE Transactions on Acoustics, Speech, and Signal
//!   Processing* 25(1), 1977).
//! - **Spectra and harmonics** are read through the Hann window (F. J. Harris,
//!   "On the Use of Windows for Harmonic Analysis with the Discrete Fourier
//!   Transform", *Proceedings of the IEEE* 66(1), 1978).
//! - **Partials** are the peaks of a spectrum, each placed between bins by a
//!   parabola through its level (J. O. Smith and X. Serra, "PARSHL", *Proc.
//!   ICMC*, 1987).
//! - **Brightness** is the spectral centroid, the mean frequency weighted by
//!   size (J. M. Grey and J. W. Gordon, *JASA* 63(5), 1978).
//! - **Decay** is a straight line fitted by least squares to a level in
//!   decibels.
//!
//! Levels are in decibels where a sine of peak 1 is 0 dB.

use kudelma_dsp::fft::{Complex, Fft};
use serde::Serialize;
use std::f64::consts::{SQRT_2, TAU};

/// The level given to silence, in decibels.
pub const SILENCE_DB: f64 = -140.0;

/// The least [`Pitch::clarity`] that counts as a pitch.
pub const LEAST_CLARITY: f64 = 0.8;

/// How near the best match an earlier lag must be to win. A signal matches
/// itself after two and three periods as well as after one, so the shortest
/// lag that is nearly the best is the period.
const NEARLY_BEST: f64 = 0.02;

/// Periods in the window that reads one harmonic. The Hann window's main lobe
/// is 4 bins wide, so after 4 periods the neighbours fall on its zeros.
const PERIODS: f64 = 4.0;

/// How far below its peak a decay is followed, in decibels.
const DECAY_SPAN_DB: f64 = 40.0;

/// Samples in the blocks that find the onset.
const ONSET_SECONDS: f64 = 0.005;

/// A pitch, and how surely it was found.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Pitch {
    /// The frequency, in hertz.
    pub hz: f64,
    /// How well the signal matches itself one period later: 1 for a signal
    /// that repeats exactly, near 0 for noise.
    pub clarity: f64,
}

/// The distance from `reference` to `hz` in cents, hundredths of a semitone.
#[must_use]
pub fn cents(hz: f64, reference: f64) -> f64 {
    1200.0 * (hz / reference).log2()
}

/// An amplitude as a level in decibels, never below [`SILENCE_DB`].
#[must_use]
pub fn level(amplitude: f64) -> f64 {
    (20.0 * amplitude.log10()).max(SILENCE_DB)
}

/// The Hann window's value `i` samples into a window of `len`.
fn hann(i: usize, len: usize) -> f64 {
    0.5 - 0.5 * (TAU * i as f64 / len as f64).cos()
}

/// The pitch of `samples`, looked for from `lowest` to `highest` hertz.
///
/// `None` when the samples hold fewer than two of the longest periods, or
/// match themselves less than [`LEAST_CLARITY`]. The cost is the samples times
/// the lags, so give it a tenth of a second or so.
#[must_use]
pub fn pitch(samples: &[f32], rate: f64, lowest: f64, highest: f64) -> Option<Pitch> {
    if !(lowest > 0.0 && highest > lowest && rate > 0.0) {
        return None;
    }
    let short = ((rate / highest) as usize).max(2) - 1;
    let long = (rate / lowest).ceil() as usize + 1;
    if samples.len() < 2 * long {
        return None;
    }
    let mean = samples.iter().map(|&x| f64::from(x)).sum::<f64>() / samples.len() as f64;
    let x: Vec<f64> = samples.iter().map(|&x| f64::from(x) - mean).collect();
    let span = x.len() - long;
    let head = &x[..span];
    let energy: f64 = head.iter().map(|v| v * v).sum();
    let matches: Vec<f64> = (short..=long)
        .map(|lag| {
            let tail = &x[lag..lag + span];
            let (product, other) = head
                .iter()
                .zip(tail)
                .fold((0.0, 0.0), |(p, o), (a, b)| (p + a * b, o + b * b));
            let size = (energy * other).sqrt();
            if size > 0.0 { product / size } else { 0.0 }
        })
        .collect();
    let peaks = || (1..matches.len() - 1).filter(|&i| matches[i] >= matches[i - 1] && matches[i] > matches[i + 1]);
    let best = peaks().map(|i| matches[i]).fold(0.0, f64::max);
    if best < LEAST_CLARITY {
        return None;
    }
    let at = peaks().find(|&i| matches[i] >= best - NEARLY_BEST)?;
    // A parabola through the peak and its neighbours finds the lag between
    // samples.
    let (before, top, after) = (matches[at - 1], matches[at], matches[at + 1]);
    let between = 0.5 * (before - after) / (before - 2.0 * top + after);
    Some(Pitch {
        hz: rate / ((short + at) as f64 + between),
        clarity: top.min(1.0),
    })
}

/// Reads spectra of one length through the Hann window.
#[derive(Debug, Clone)]
pub struct Spectrum {
    fft: Fft,
    window: Vec<f64>,
    work: Vec<Complex>,
}

impl Spectrum {
    /// A reader of `len` samples at a time. `len` is raised to a power of two.
    #[must_use]
    pub fn new(len: usize) -> Self {
        let len = len.max(2).next_power_of_two();
        Self {
            fft: Fft::new(len),
            window: (0..len).map(|i| hann(i, len)).collect(),
            work: vec![Complex::default(); len],
        }
    }

    /// How many samples one spectrum reads.
    #[must_use]
    pub fn samples(&self) -> usize {
        self.window.len()
    }

    /// How many levels one spectrum gives. Level `k` is at
    /// `k · rate / samples`.
    #[must_use]
    pub fn bins(&self) -> usize {
        self.window.len() / 2 + 1
    }

    /// Writes the level of each bin into `levels`, in decibels. Missing samples
    /// count as silence, and samples past the length are not read.
    pub fn read(&mut self, samples: &[f32], levels: &mut [f32]) {
        for (i, (slot, w)) in self.work.iter_mut().zip(&self.window).enumerate() {
            let x = samples.get(i).copied().filter(|x| x.is_finite()).unwrap_or(0.0);
            *slot = Complex::new(f64::from(x) * w, 0.0);
        }
        self.fft.forward(&mut self.work);
        // A sine of peak 1 gives half the window's sum, which is len / 4.
        let scale = 4.0 / self.window.len() as f64;
        for (level_db, bin) in levels.iter_mut().zip(&self.work) {
            *level_db = level(bin.re.hypot(bin.im) * scale) as f32;
        }
    }
}

/// One steady part of a sound, in tune with the others or not.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Partial {
    /// Its frequency, in hertz.
    pub hz: f64,
    /// Its level, in decibels.
    pub level: f64,
}

/// How far below the strongest partial another is still listed, in decibels.
const PARTIAL_SPAN_DB: f64 = 60.0;

/// Near a strong partial, the window leaves smaller peaks that are not in the
/// sound: within this many bins, one this much weaker is left out.
const SKIRT: (usize, f64) = (10, 28.0);

/// The strongest `count` partials, lowest first, from the `levels` that
/// [`Spectrum::read`] gave at `rate`. Two partials nearer than 4 bins read as
/// one.
#[must_use]
pub fn partials(levels: &[f32], rate: f64, count: usize) -> Vec<Partial> {
    let bin = rate / (2 * (levels.len().max(2) - 1)) as f64;
    let at = |i: usize| f64::from(levels[i]);
    let mut peaks: Vec<(usize, f64)> = (1..levels.len().saturating_sub(1))
        .filter(|&i| at(i) >= at(i - 1) && at(i) > at(i + 1) && at(i) > SILENCE_DB)
        .map(|i| (i, at(i)))
        .collect();
    peaks.sort_by(|a, b| b.1.total_cmp(&a.1));
    let Some(&(_, top)) = peaks.first() else {
        return Vec::new();
    };
    let mut kept: Vec<(usize, f64)> = Vec::new();
    for (i, level) in peaks {
        if kept.len() == count || level < top - PARTIAL_SPAN_DB {
            break;
        }
        if !kept
            .iter()
            .any(|&(k, strong)| k.abs_diff(i) <= SKIRT.0 && strong - level > SKIRT.1)
        {
            kept.push((i, level));
        }
    }
    kept.sort_unstable_by_key(|&(i, _)| i);
    kept.into_iter()
        .map(|(i, level)| {
            let (before, after) = (at(i - 1), at(i + 1));
            let between = 0.5 * (before - after) / (before - 2.0 * level + after);
            Partial {
                hz: (i as f64 + between) * bin,
                level: level - 0.25 * (before - after) * between,
            }
        })
        .collect()
}

/// The frequency of the strongest partial within `within` cents of `hz`, read
/// over all of `samples`. `None` when the level falls towards `hz` from outside
/// that range, or there is only silence.
///
/// The range is read in steps a quarter as wide as the window can tell apart,
/// and a parabola through the highest three places the peak, as for
/// [`partials`].
#[must_use]
pub fn partial_near(samples: &[f32], rate: f64, hz: f64, within: f64) -> Option<f64> {
    if samples.len() < 4 || !(hz > 0.0 && within > 0.0 && rate > 0.0) {
        return None;
    }
    let low = hz * (-within / 1200.0).exp2();
    let high = hz * (within / 1200.0).exp2();
    let step = (rate / samples.len() as f64 / 4.0).min((high - low) / 8.0);
    let steps = ((high - low) / step).ceil() as usize;
    let levels: Vec<f64> = (0..=steps)
        .map(|i| level_at(samples, rate, low + step * i as f64))
        .collect();
    let at = (1..steps)
        .filter(|&i| levels[i] >= levels[i - 1] && levels[i] > levels[i + 1])
        .max_by(|&a, &b| levels[a].total_cmp(&levels[b]))?;
    if levels[at] <= SILENCE_DB {
        return None;
    }
    let (before, top, after) = (levels[at - 1], levels[at], levels[at + 1]);
    let between = 0.5 * (before - after) / (before - 2.0 * top + after);
    Some(low + step * (at as f64 + between))
}

/// The middle of each band that [`bands`] reads, in hertz. They end where a
/// sound at 44.1 kHz still holds the whole band.
pub const BANDS: [f64; 8] = [62.5, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0];

/// The level in each octave of [`BANDS`] over all of `samples`, in decibels:
/// the colour of a sound with no pitch, or of the same note at two sample
/// rates.
#[must_use]
pub fn bands(samples: &[f32], rate: f64) -> [f64; 8] {
    let fft = Fft::new(samples.len().max(2).next_power_of_two());
    let len = samples.len().max(2).next_power_of_two();
    let mut work: Vec<Complex> = (0..len)
        .map(|i| {
            let x = samples.get(i).copied().filter(|x| x.is_finite()).unwrap_or(0.0);
            Complex::new(f64::from(x), 0.0)
        })
        .collect();
    fft.forward(&mut work);
    BANDS.map(|middle| {
        let edge = |hz: f64| ((hz * len as f64 / rate).round() as usize).min(len / 2);
        let (low, high) = (edge(middle / SQRT_2), edge(middle * SQRT_2));
        let sum: f64 = work[low..high]
            .iter()
            .map(|bin| bin.re * bin.re + bin.im * bin.im)
            .sum();
        // Both halves of the spectrum, and a sine of peak 1 at 0 dB.
        level((4.0 * sum / len as f64 / samples.len().max(1) as f64).sqrt())
    })
}

/// How loud the loudest fifth of a second sounds, as [`loudness`]: about how
/// long the ear takes to add up the loudness of a short sound (E. Zwicker and
/// H. Fastl, *Psychoacoustics*, 1990). It compares a note that rings long with
/// one that does not.
#[must_use]
pub fn loudest(samples: &[f32], rate: f64) -> f64 {
    let mut weighting = kudelma_dsp::loudness::KWeighting::new(rate as f32);
    let squares: Vec<f64> = samples
        .iter()
        .map(|&x| f64::from(weighting.tick(if x.is_finite() { x } else { 0.0 })).powi(2))
        .collect();
    let window = ((0.2 * rate) as usize).max(1);
    let hop = (window / 20).max(1);
    let most = (0..squares.len())
        .step_by(hop)
        .map(|at| squares[at..(at + window).min(squares.len())].iter().sum::<f64>())
        .fold(0.0, f64::max);
    level((2.0 * most / window as f64).sqrt())
}

/// How bright a sound is: the mean frequency of `levels` from
/// [`Spectrum::read`], weighted by size, in hertz. `None` for silence.
#[must_use]
pub fn brightness(levels: &[f32], rate: f64) -> Option<f64> {
    let bin = rate / (2 * (levels.len().max(2) - 1)) as f64;
    let (sum, total) = levels
        .iter()
        .enumerate()
        .filter(|(_, level)| f64::from(**level) > SILENCE_DB)
        .map(|(i, &level)| (i as f64 * bin, 10f64.powf(f64::from(level) / 20.0)))
        .fold((0.0, 0.0), |(sum, total), (hz, size)| (sum + hz * size, total + size));
    (total > 0.0).then_some(sum / total)
}

/// The level at exactly `hz`, read through a Hann window over all of
/// `samples`.
fn level_at(samples: &[f32], rate: f64, hz: f64) -> f64 {
    let len = samples.len();
    if len < 4 || hz >= rate / 2.0 {
        return SILENCE_DB;
    }
    let step = TAU * hz / rate;
    let (mut re, mut im) = (0.0, 0.0);
    for (i, &x) in samples.iter().enumerate() {
        let (sin, cos) = (step * i as f64).sin_cos();
        let x = f64::from(x) * hann(i, len);
        re += x * cos;
        im -= x * sin;
    }
    level(re.hypot(im) * 4.0 / len as f64)
}

/// How many samples [`harmonics`] needs to tell the harmonics of `hz` apart.
#[must_use]
pub fn harmonic_window(rate: f64, hz: f64) -> usize {
    (PERIODS * rate / hz).round() as usize
}

/// The levels of the first `count` harmonics of `hz`, in decibels, over all of
/// `samples`. A harmonic above half the rate is silent. Fewer samples than
/// [`harmonic_window`] blur neighbours together.
#[must_use]
pub fn harmonics(samples: &[f32], rate: f64, hz: f64, count: usize) -> Vec<f64> {
    (1..=count).map(|k| level_at(samples, rate, hz * k as f64)).collect()
}

/// How the whole sound and each of its harmonics change over time.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Envelopes {
    /// Seconds from one value to the next.
    pub step: f64,
    /// The level of the whole sound at each step: the RMS, raised by 3 dB so a
    /// sine of peak 1 is 0 dB here too.
    pub whole: Vec<f64>,
    /// One list per harmonic, the first harmonic first.
    pub harmonics: Vec<Vec<f64>>,
}

/// The envelopes of `samples` and of the first `count` harmonics of `hz`, one
/// value every `step` seconds. Each value is read over the window that starts
/// there, four periods of `hz` long, so a change faster than that is blurred.
#[must_use]
pub fn envelopes(samples: &[f32], rate: f64, hz: f64, count: usize, step: f64) -> Envelopes {
    let window = harmonic_window(rate, hz).max(4);
    let hop = ((step * rate).round() as usize).max(1);
    let mut out = Envelopes {
        step: hop as f64 / rate,
        whole: Vec::new(),
        harmonics: vec![Vec::new(); count],
    };
    let mut at = 0;
    while at + window <= samples.len() {
        let part = &samples[at..at + window];
        out.whole.push(level(rms(part) * SQRT_2));
        for (list, value) in out.harmonics.iter_mut().zip(harmonics(part, rate, hz, count)) {
            list.push(value);
        }
        at += hop;
    }
    out
}

/// The root mean square of `samples`, 0 when there are none.
fn rms(samples: &[f32]) -> f64 {
    let sum: f64 = samples.iter().map(|&x| f64::from(x) * f64::from(x)).sum();
    (sum / samples.len().max(1) as f64).sqrt()
}

/// The time a level takes to fall by 60 dB, in seconds, from `levels` read
/// every `step` seconds.
///
/// A straight line is fitted from the highest level down to 40 dB below it, or
/// to the end. `None` when that is fewer than 4 values, or the level does not
/// fall.
#[must_use]
pub fn decay_seconds(levels: &[f64], step: f64) -> Option<f64> {
    let top = levels.iter().copied().fold(f64::MIN, f64::max);
    if top <= SILENCE_DB {
        return None;
    }
    let start = levels.iter().position(|&l| l == top)?;
    let fall: Vec<f64> = levels[start..]
        .iter()
        .copied()
        .take_while(|&l| l > top - DECAY_SPAN_DB)
        .collect();
    if fall.len() < 4 {
        return None;
    }
    let n = fall.len() as f64;
    let middle = (n - 1.0) / 2.0;
    let mean = fall.iter().sum::<f64>() / n;
    let (mut up, mut down) = (0.0, 0.0);
    for (i, l) in fall.iter().enumerate() {
        let t = i as f64 - middle;
        up += t * (l - mean);
        down += t * t;
    }
    let slope = up / down / step;
    (slope < 0.0).then_some(-60.0 / slope)
}

/// When a note speaks: the seconds from the start of `samples` until its level,
/// over blocks of 5 ms, first comes within 6 dB of its highest. `None` for
/// silence.
#[must_use]
pub fn onset_seconds(samples: &[f32], rate: f64) -> Option<f64> {
    let block = ((ONSET_SECONDS * rate) as usize).max(1);
    let levels: Vec<f64> = samples.chunks_exact(block).map(rms).collect();
    let top = levels.iter().copied().fold(0.0, f64::max);
    if level(top) <= SILENCE_DB {
        return None;
    }
    let at = levels.iter().position(|&l| l >= top / 2.0)?;
    Some((at * block) as f64 / rate)
}

/// How loud `samples` sound, as their level after the K-weighting of ITU-R
/// BS.1770, in decibels. The difference between two sounds is the gain that
/// makes them equally loud.
#[must_use]
pub fn loudness(samples: &[f32], rate: f64) -> f64 {
    let mut weighting = kudelma_dsp::loudness::KWeighting::new(rate as f32);
    let sum: f64 = samples
        .iter()
        .map(|&x| {
            let y = f64::from(weighting.tick(if x.is_finite() { x } else { 0.0 }));
            y * y
        })
        .sum();
    level((sum / samples.len().max(1) as f64).sqrt() * SQRT_2)
}

#[cfg(test)]
mod tests;
