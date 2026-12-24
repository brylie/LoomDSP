//! Measurements on windows of a sound at 48 kHz. Times are in seconds from
//! the start of the slice given, and levels are in decibels.

use super::Fault;
use kudelma_dsp::fft::{Complex, Fft};
use serde::Serialize;
use std::f64::consts::TAU;

/// The sample rate every measurement works at.
pub const RATE: usize = 48_000;

/// The points in one spectrum. A window is padded with zeros to this length,
/// so a peak is placed to 0.73 Hz.
pub(super) const POINTS: usize = 65_536;

/// The distance between two bins of a spectrum, in hertz.
const BIN_HZ: f64 = RATE as f64 / POINTS as f64;

/// Samples in the blocks that find where a sound starts and ends, 5 ms.
const BLOCK: usize = RATE / 200;

/// The power of `power` in decibels. Silence is given -140 dB.
#[must_use]
pub fn db(power: f64) -> f64 {
    10.0 * power.max(1e-14).log10()
}

/// The mean power of `x` in decibels, or `None` for no samples.
#[must_use]
pub fn rms(x: &[f64]) -> Option<f64> {
    (!x.is_empty()).then(|| db(x.iter().map(|v| v * v).sum::<f64>() / x.len() as f64))
}

/// The mean power of `x` in decibels, with no samples counted as silence.
#[must_use]
pub fn level(x: &[f64]) -> f64 {
    rms(x).unwrap_or_else(|| db(0.0))
}

/// The sample nearest to `seconds`. A half goes to the even sample.
#[must_use]
pub fn sample_at(seconds: f64) -> usize {
    (seconds * RATE as f64).round_ties_even().max(0.0) as usize
}

/// The part of `x` from `start` to `end` seconds. A time outside the sound
/// is moved to its nearest end.
#[must_use]
pub fn frame(x: &[f64], start: f64, end: f64) -> &[f64] {
    let last = sample_at(end).min(x.len());
    let first = sample_at(start).min(last);
    &x[first..last]
}

/// Where a sound starts and where it ends, in samples.
///
/// The start is the first 5 ms block within 28 dB of the loudest block. The
/// end is the end of the last block within 12 dB of it.
#[must_use]
pub fn bounds(x: &[f64]) -> (usize, usize) {
    let levels: Vec<f64> = x
        .as_chunks::<BLOCK>()
        .0
        .iter()
        .map(|block| db(block.iter().map(|v| v * v).sum::<f64>() / BLOCK as f64))
        .collect();
    if levels.is_empty() {
        return (0, x.len());
    }
    let top = levels.iter().copied().fold(f64::MIN, f64::max);
    let first = levels.iter().position(|&l| l > top - 28.0).unwrap_or(0);
    let last = levels.iter().rposition(|&l| l > top - 12.0).unwrap_or(0);
    (first * BLOCK, (last + 1) * BLOCK)
}

/// The frequency of bin `index` of a spectrum, in hertz.
#[must_use]
pub fn bin_hz(index: usize) -> f64 {
    index as f64 * BIN_HZ
}

/// Reads power spectra of short windows.
pub struct Spectra {
    fft: Fft,
}

impl Default for Spectra {
    fn default() -> Self {
        Self::new()
    }
}

impl Spectra {
    /// A reader. It holds the tables of the transform, so make one for a run.
    #[must_use]
    pub fn new() -> Self {
        Self { fft: Fft::new(POINTS) }
    }

    /// The power in each bin of `x` through the symmetric Hann window, from
    /// 0 Hz to 24 kHz. Samples past 65,536 are not read.
    #[must_use]
    pub fn power(&self, x: &[f64]) -> Vec<f64> {
        let span = x.len().saturating_sub(1).max(1) as f64;
        let mut work = vec![Complex::default(); POINTS];
        for (i, (slot, &v)) in work.iter_mut().zip(x).enumerate() {
            let window = if x.len() == 1 {
                1.0
            } else {
                0.5 - 0.5 * (TAU * i as f64 / span).cos()
            };
            *slot = Complex::new(v * window, 0.0);
        }
        self.fft.forward(&mut work);
        work[..=POINTS / 2].iter().map(|c| c.re * c.re + c.im * c.im).collect()
    }
}

/// The first bin at or above `hz`.
fn bin_from(hz: f64, bins: usize) -> usize {
    (0..bins).find(|&k| bin_hz(k) >= hz).unwrap_or(bins)
}

/// The sum of `power` in the bins from `low` up to, not including, `high`
/// hertz.
#[must_use]
pub fn band(power: &[f64], low: f64, high: f64) -> f64 {
    let (a, b) = (bin_from(low, power.len()), bin_from(high, power.len()));
    power.get(a..b).map_or(0.0, |part| part.iter().sum())
}

/// The largest bin within `width` hertz of `hz`: its frequency and its power.
///
/// # Errors
///
/// When no bin is in that range.
pub fn peak(power: &[f64], hz: f64, width: f64) -> Result<(f64, f64), Fault> {
    let (a, b) = (bin_from(hz - width, power.len()), bin_from(hz + width, power.len()));
    if a >= b {
        return Err(Fault::new("peak outside the measured band"));
    }
    let mut at = a;
    for k in a..b {
        if power[k] > power[at] {
            at = k;
        }
    }
    Ok((bin_hz(at), power[at]))
}

/// The value a share `q` of the way through `values` in order, with a
/// straight line between two neighbours.
pub(super) fn percentile(values: &[f64], q: f64) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let at = q * (sorted.len() - 1) as f64;
    let low = at.floor() as usize;
    let high = (low + 1).min(sorted.len() - 1);
    sorted[low] + (sorted[high] - sorted[low]) * (at - low as f64)
}

/// The middle value of `values`, or `None` for none.
pub(super) fn median(mut values: Vec<f64>) -> Option<f64> {
    values.sort_by(f64::total_cmp);
    let n = values.len();
    match n {
        0 => None,
        _ if n % 2 == 1 => Some(values[n / 2]),
        _ => Some(f64::midpoint(values[n / 2 - 1], values[n / 2])),
    }
}

/// How the level and the second to sixth harmonics move in a held note.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Motion {
    /// The note could not be measured.
    Unavailable {
        /// Why not.
        reason: String,
    },
    /// The note was measured in 11 windows of 80 ms, 40 ms apart, from
    /// 120 ms after its start.
    Measured {
        /// The distance from the 10th to the 90th percentile of the level,
        /// then of each harmonic from the second to the sixth, in decibels.
        /// `None` where a harmonic was lost in any window.
        span_db: Vec<Option<f64>>,
        /// For each window, the level in dBFS, then each harmonic's level
        /// below the fundamental. `None` where a harmonic is not clear of
        /// the noise.
        windows_db: Vec<Vec<Option<f64>>>,
    },
}

impl Motion {
    /// The spans, or six `None` for a note that could not be measured.
    #[must_use]
    pub fn spans(&self) -> Vec<Option<f64>> {
        match self {
            Self::Measured { span_db, .. } => span_db.clone(),
            Self::Unavailable { .. } => vec![None; 6],
        }
    }
}

/// Measures how a held note of nominal pitch `hz` moves. `y` starts at the
/// note's onset, and `rate` is the sample rate of the file it came from.
#[must_use]
pub fn motion(spectra: &Spectra, y: &[f64], hz: Option<f64>, rate: f64) -> Motion {
    let unavailable = |reason: &str| Motion::Unavailable {
        reason: reason.to_owned(),
    };
    let Some(hz) = hz.filter(|&hz| (100.0..=1800.0).contains(&hz) && 6.4 * hz < rate / 2.0) else {
        return unavailable("Need a known pitch with six resolvable harmonics");
    };
    if y.len() < sample_at(0.6) {
        return unavailable("Need 600 ms after onset");
    }
    let mut windows = Vec::new();
    for i in 0..11 {
        let t = 0.12 + 0.04 * f64::from(i);
        let window = frame(y, t, t + 0.08);
        let loud = level(window);
        let p = spectra.power(window);
        let top = p.iter().copied().fold(0.0, f64::max);
        let Ok((fundamental, power)) = peak(&p, hz, 0.045 * hz) else {
            return unavailable("Weak or off-pitch fundamental");
        };
        // Reject a missing or ambiguous fundamental and unsupported noise peaks.
        if loud < -80.0 || power < 0.001 * top || (fundamental / hz - 1.0).abs() > 0.04 {
            return unavailable("Weak or off-pitch fundamental");
        }
        let mut harmonics = Vec::new();
        for k in 1..=6 {
            let centre = fundamental * f64::from(k);
            let value = peak(&p, centre, 3.0 * f64::from(k)).map_or(0.0, |found| found.1);
            let near: Vec<f64> = p
                .iter()
                .enumerate()
                .filter(|&(j, _)| {
                    let distance = (bin_hz(j) - centre).abs();
                    distance > (0.22 * hz).max(32.0) && distance < 0.46 * hz
                })
                .map(|(_, &v)| v)
                .collect();
            let clear = median(near).is_some_and(|floor| value > 16.0 * floor) && value > 1e-7 * power;
            harmonics.push(clear.then(|| db(value / power)));
        }
        if harmonics[0].is_none() {
            return unavailable("Fundamental indistinguishable from noise");
        }
        let mut row = vec![Some(loud)];
        row.extend_from_slice(&harmonics[1..]);
        windows.push(row);
    }
    let span_db = (0..6)
        .map(|column| {
            let values: Option<Vec<f64>> = windows.iter().map(|row| row[column]).collect();
            values.map(|v| round_to(percentile(&v, 0.9) - percentile(&v, 0.1), 3))
        })
        .collect();
    Motion::Measured {
        span_db,
        windows_db: windows,
    }
}

/// `value` to `places` decimal places.
#[must_use]
pub fn round_to(value: f64, places: i32) -> f64 {
    let scale = 10.0_f64.powi(places);
    (value * scale).round_ties_even() / scale
}

/// The share of the power from 80 Hz to 12 kHz in each of four bands, in
/// decibels, with a floor of -45 dB.
///
/// The bands end at 1.5, 3.5, and 5.5 times `pitch`: the fundamental, the
/// second and third harmonics, the fourth and fifth, and everything above.
///
/// # Errors
///
/// When there is no power from 80 Hz to 12 kHz.
pub fn shares(spectra: &Spectra, signal: &[f64], pitch: f64) -> Result<[f64; 4], Fault> {
    let p = spectra.power(signal);
    let total: f64 = p
        .iter()
        .enumerate()
        .filter(|&(k, _)| bin_hz(k) > 80.0 && bin_hz(k) < 12_000.0)
        .map(|(_, &v)| v)
        .sum();
    if total <= 0.0 {
        return Err(Fault::new("empty measurement band"));
    }
    let edges = [80.0, 1.5 * pitch, 3.5 * pitch, 5.5 * pitch, 12_000.0];
    Ok(std::array::from_fn(|i| {
        db(band(&p, edges[i], edges[i + 1]) / total).max(-45.0)
    }))
}

/// What is compared between a model and a recording of one note.
#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
pub struct Features {
    /// The band shares of the attack ([`shares`]).
    pub attack: [f64; 4],
    /// The band shares of the body.
    pub body: [f64; 4],
    /// The level at five times through the note, each less the body's level.
    pub envelope: [f64; 5],
    /// The pitch found in the body, in hertz.
    pub pitch_hz: f64,
    /// That pitch against the nominal one, in cents.
    pub cents: f64,
    /// The level after the note, less the body's level. `None` when the
    /// sound stops before it.
    pub tail_db: Option<f64>,
}

/// The attack and body windows of a note that starts at the start of `y`.
/// A struck bar (`bar`) is read sooner than a held note.
#[must_use]
pub fn windows(y: &[f64], bar: bool) -> (&[f64], &[f64]) {
    if bar {
        (frame(y, 0.0, 0.04), frame(y, 0.04, 0.2))
    } else {
        (frame(y, 0.0, 0.08), frame(y, 0.18, 0.55))
    }
}

/// Measures one note of nominal pitch `hz` for a comparison.
///
/// # Errors
///
/// When the note is shorter than 650 ms, too quiet, or not near `hz`.
pub fn compare_features(spectra: &Spectra, x: &[f64], hz: f64, bar: bool) -> Result<Features, Fault> {
    let (onset, end) = bounds(x);
    let y = &x[onset..];
    let (attack, body) = windows(y, bar);
    if (y.len() as f64) < 0.65 * RATE as f64 || level(body) < -80.0 {
        return Err(Fault::new("insufficient active material for fitting"));
    }
    let p = spectra.power(body);
    let top = p.iter().copied().fold(0.0, f64::max);
    let (pitch, power) = peak(&p, hz, 0.12 * hz)?;
    if power < 0.0001 * top || (pitch / hz - 1.0).abs() > 0.06 {
        return Err(Fault::new(format!("check pitch near {hz:.1} Hz")));
    }
    let tail = if bar {
        frame(y, 0.45, 0.6)
    } else {
        frame(&x[end.min(x.len())..], 0.045, 0.145)
    };
    let times = [0.0, 0.08, 0.2, 0.4, if bar { 0.6 } else { 0.55 }];
    Ok(Features {
        attack: shares(spectra, attack, pitch)?,
        body: shares(spectra, body, pitch)?,
        envelope: times.map(|t| level(frame(y, t, t + 0.04)) - level(body)),
        pitch_hz: pitch,
        cents: 1200.0 * (pitch / hz).log2(),
        tail_db: rms(tail).map(|tail| tail - level(body)),
    })
}

/// How far a model is from a recording, in decibels.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, serde::Deserialize)]
pub struct Gaps {
    /// The mean distance between the attack shares.
    pub attack: f64,
    /// The mean distance between the body shares.
    pub body: f64,
    /// The mean distance between the envelopes.
    pub envelope: f64,
    /// The mean of the three.
    pub mean: f64,
}

/// The gaps between what was `measured` and the `reference`.
#[must_use]
pub fn gaps(measured: &Features, reference: &Features) -> Gaps {
    let apart = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(a, b)| (a - b).abs()).sum::<f64>() / a.len() as f64;
    let attack = apart(&measured.attack, &reference.attack);
    let body = apart(&measured.body, &reference.body);
    let envelope = apart(&measured.envelope, &reference.envelope);
    Gaps {
        attack,
        body,
        envelope,
        mean: (attack + body + envelope) / 3.0,
    }
}

/// The quietest 10 ms of a sound.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Minimum {
    /// The middle of that window, in milliseconds from the start of the sound.
    pub centre_ms: f64,
    /// Its level, in dBFS.
    pub level_dbfs: f64,
}

/// The quietest whole 10 ms window of `x` from `a` to `b` seconds, looked
/// for one sample at a time.
///
/// # Errors
///
/// When the part is shorter than 10 ms.
pub fn minimum(x: &[f64], a: f64, b: f64) -> Result<Minimum, Fault> {
    const WINDOW: usize = RATE / 100;
    let piece = frame(x, a, b);
    if piece.len() < WINDOW {
        return Err(Fault::new("need 10 ms to find the quietest window"));
    }
    let mut total = Vec::with_capacity(piece.len() + 1);
    total.push(0.0);
    let mut sum = 0.0;
    for v in piece {
        sum += v * v;
        total.push(sum);
    }
    let power = |j: usize| (total[j + WINDOW] - total[j]) / WINDOW as f64;
    let mut at = 0;
    for j in 0..=piece.len() - WINDOW {
        if power(j) < power(at) {
            at = j;
        }
    }
    Ok(Minimum {
        centre_ms: round_to(a * 1000.0 + (at + WINDOW / 2) as f64 / (RATE as f64 / 1000.0), 3),
        level_dbfs: db(power(at)),
    })
}

/// A small picture of a spectrum: the largest power in each of 512 groups
/// from 0 to 12 kHz, in decibels below the largest group, down to -80 dB.
/// Empty for a window under 64 samples or below -90 dBFS.
#[must_use]
pub fn thumbnail(spectra: &Spectra, signal: &[f64]) -> Vec<f64> {
    if signal.len() < 64 || level(signal) < -90.0 {
        return Vec::new();
    }
    let p = spectra.power(signal);
    let groups: Vec<f64> = (0..512)
        .map(|g| {
            (g * 32..g * 32 + 32)
                .filter(|&k| bin_hz(k) >= 80.0)
                .map(|k| p[k])
                .fold(0.0, f64::max)
        })
        .collect();
    let top = groups.iter().copied().fold(0.0, f64::max);
    if top <= 0.0 {
        return Vec::new();
    }
    groups.iter().map(|&v| round_to(db(v / top).max(-80.0), 1)).collect()
}

/// The gain for each preview of one case.
///
/// With `matched` seconds given, each track is brought to -21 dBFS over that
/// long from its start in `times`, measured on its analysis channel in
/// `channels`. Then one reduction is applied to all, so the loudest sample
/// stays under 0.78. `peaks` holds each track's largest sample on any
/// channel.
#[must_use]
pub fn playback_gains(peaks: &[f64], channels: &[&[f64]], times: &[usize], matched: Option<f64>) -> Vec<f64> {
    let mut gains = vec![1.0; channels.len()];
    if let Some(seconds) = matched.filter(|&s| s > 0.0) {
        for ((gain, x), &at) in gains.iter_mut().zip(channels).zip(times) {
            let from = at.min(x.len());
            let to = (at + sample_at(seconds)).min(x.len());
            if let Some(loud) = rms(&x[from..to]).filter(|&l| l > -80.0) {
                *gain = 10.0_f64.powf((-21.0 - loud) / 20.0);
            }
        }
    }
    let top = peaks
        .iter()
        .zip(&gains)
        .fold(1e-8_f64, |top, (peak, gain)| top.max(peak * gain));
    let scale = (0.78 / top).min(1.0);
    gains.iter().map(|g| g * scale).collect()
}

/// `x` through a second-order Butterworth high-pass filter at `hz`, run
/// forward once from rest (S. Butterworth, "On the Theory of Filter
/// Amplifiers", *Wireless Engineer* 7, 1930, made digital by the bilinear
/// transform).
#[must_use]
pub fn highpass(x: &[f64], hz: f64) -> Vec<f64> {
    let k = (std::f64::consts::PI * hz / RATE as f64).tan();
    let norm = 1.0 / (1.0 + std::f64::consts::SQRT_2 * k + k * k);
    let (b0, b1, b2) = (norm, -2.0 * norm, norm);
    let (a1, a2) = (
        2.0 * (k * k - 1.0) * norm,
        (1.0 - std::f64::consts::SQRT_2 * k + k * k) * norm,
    );
    let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
    x.iter()
        .map(|&v| {
            let y = b0 * v + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
            (x2, x1, y2, y1) = (x1, v, y1, y);
            y
        })
        .collect()
}

/// The largest sample of `x`, with its sign dropped.
#[must_use]
pub fn largest(x: &[f64]) -> f64 {
    x.iter().fold(0.0, |m, v| m.max(v.abs()))
}

#[cfg(test)]
mod tests;
