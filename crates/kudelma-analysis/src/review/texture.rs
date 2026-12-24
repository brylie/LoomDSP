//! What a waveform and a spectrogram do not show at a glance: how bright a
//! sound is, how much of it is tone and how much noise, how fast it
//! speaks, how its loudness wavers, and how its separate hits fall in time.
//!
//! The methods are old and published:
//!
//! - **Brightness** is the spectral centroid, the mean frequency weighted
//!   by power (J. M. Grey and J. W. Gordon, "Perceptual effects of spectral
//!   modifications on musical timbres", *JASA* 63(5), 1978).
//! - **Tone against noise** is the spectral flatness, the geometric mean of
//!   the power over its arithmetic mean (A. H. Gray and J. D. Markel, "A
//!   spectral-flatness measure for studying the autocorrelation method of
//!   linear prediction of speech analysis", *IEEE Trans. ASSP* 22(3), 1974).
//! - **Hits** are found where the level of short blocks jumps up (W. A.
//!   Schloss, *On the Automatic Transcription of Percussive Music*, Stanford
//!   CCRMA report STAN-M-27, 1985).
//! - **Attack time** is the time the level takes from a tenth to nine
//!   tenths of its highest (the rise time of J. M. Grey, "Multidimensional
//!   perceptual scaling of musical timbres", *JASA* 61(5), 1977).

use super::signals::{RATE, Spectra, bin_hz, db, frame, level};
use serde::Serialize;

/// The lowest and the highest frequency that are measured, in hertz.
const BAND: (f64, f64) = (80.0, 12_000.0);

/// Samples in one block of the search for hits, 2 ms.
const HIT_BLOCK: usize = RATE / 500;

/// How far the level must jump over 4 ms to be a hit, in decibels.
const HIT_RISE_DB: f64 = 6.0;

/// How far below the loudest block a hit may be, in decibels.
const HIT_FLOOR_DB: f64 = 40.0;

/// The least time between two hits, in blocks: 8 ms.
const HIT_APART: usize = 4;

/// The bins of `power` in the measured band, each with its frequency.
fn in_band(power: &[f64]) -> impl Iterator<Item = (f64, f64)> + '_ {
    power
        .iter()
        .enumerate()
        .map(|(k, &p)| (bin_hz(k), p))
        .filter(|&(hz, _)| hz >= BAND.0 && hz < BAND.1)
}

/// The mean frequency of `power` from 80 Hz to 12 kHz, weighted by power, in
/// hertz. `None` for silence.
#[must_use]
pub fn centroid(power: &[f64]) -> Option<f64> {
    let (weighted, total) = in_band(power).fold((0.0, 0.0), |(w, t), (hz, p)| (w + hz * p, t + p));
    (total > 0.0).then_some(weighted / total)
}

/// How like noise `power` is from 80 Hz to 12 kHz, in decibels: the
/// geometric mean over the arithmetic mean. A steady tone is far below
/// -20 dB, and white noise is near -2.5 dB. `None` for silence.
#[must_use]
pub fn flatness(power: &[f64]) -> Option<f64> {
    let (mut logs, mut total, mut count) = (0.0, 0.0, 0.0);
    for (_, p) in in_band(power) {
        logs += p.max(1e-30).ln();
        total += p;
        count += 1.0;
    }
    (total > 0.0).then(|| db((logs / count).exp() / (total / count)))
}

/// The seconds the level of `y` takes to rise from a tenth to nine tenths of
/// its highest in the first 300 ms. `y` starts at the onset. `None` for
/// silence or a sound under 5 ms.
#[must_use]
pub fn attack_seconds(y: &[f64]) -> Option<f64> {
    const SMOOTH: usize = RATE / 1000;
    let part = frame(y, 0.0, 0.3);
    if part.len() < 5 * SMOOTH {
        return None;
    }
    // The size of the sound over each millisecond, one sample at a time.
    let mut sums = Vec::with_capacity(part.len() + 1);
    sums.push(0.0);
    for v in part {
        sums.push(sums[sums.len() - 1] + v.abs());
    }
    let size: Vec<f64> = (SMOOTH..=part.len()).map(|i| sums[i] - sums[i - SMOOTH]).collect();
    let top = size.iter().copied().fold(0.0, f64::max);
    if top <= 0.0 {
        return None;
    }
    let low = size.iter().position(|&v| v >= 0.1 * top)?;
    let high = size.iter().position(|&v| v >= 0.9 * top)?;
    Some(high.saturating_sub(low) as f64 / RATE as f64)
}

/// The separate hits of a sound, such as the grains of a shaker.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Hits {
    /// When each hit starts, in seconds.
    pub times: Vec<f64>,
    /// Hits in each second of the sound.
    pub per_second: f64,
    /// How uneven the time between hits is: its standard deviation over its
    /// mean. 0 is a steady pulse, and hits at random times are near 1.
    /// `None` for fewer than three hits.
    pub unevenness: Option<f64>,
    /// The distance from the 10th to the 90th percentile of the hits' peak
    /// levels, in decibels. `None` for fewer than three hits.
    pub level_spread_db: Option<f64>,
}

/// The value a share `q` of the way through `values` in order.
fn percentile(values: &[f64], q: f64) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let at = q * (sorted.len() - 1) as f64;
    let low = at.floor() as usize;
    let high = (low + 1).min(sorted.len() - 1);
    sorted[low] + (sorted[high] - sorted[low]) * (at - low as f64)
}

/// Finds the hits of `x`: each place where the level of 2 ms blocks jumps
/// by 6 dB within 4 ms, no further than 40 dB below the loudest block, and
/// at least 8 ms after the hit before.
#[must_use]
pub fn hits(x: &[f64]) -> Hits {
    let levels: Vec<f64> = x
        .as_chunks::<HIT_BLOCK>()
        .0
        .iter()
        .map(|block| db(block.iter().map(|v| v * v).sum::<f64>() / HIT_BLOCK as f64))
        .collect();
    let top = levels.iter().copied().fold(f64::MIN, f64::max);
    let (mut times, mut peaks, mut last) = (Vec::new(), Vec::new(), None::<usize>);
    for i in 0..levels.len() {
        let before = levels[i.saturating_sub(2)..i]
            .iter()
            .copied()
            .fold(if i == 0 { db(0.0) } else { f64::MAX }, f64::min);
        let risen = levels[i] - before >= HIT_RISE_DB && levels[i] > top - HIT_FLOOR_DB;
        if risen && last.is_none_or(|l| i - l >= HIT_APART) {
            times.push((i * HIT_BLOCK) as f64 / RATE as f64);
            peaks.push(
                levels[i..(i + HIT_APART).min(levels.len())]
                    .iter()
                    .copied()
                    .fold(f64::MIN, f64::max),
            );
        }
        if risen {
            last = Some(i);
        }
    }
    let seconds = x.len() as f64 / RATE as f64;
    let gaps: Vec<f64> = times.windows(2).map(|pair| pair[1] - pair[0]).collect();
    let unevenness = (gaps.len() >= 2).then(|| {
        let mean = gaps.iter().sum::<f64>() / gaps.len() as f64;
        (gaps.iter().map(|g| (g - mean).powi(2)).sum::<f64>() / gaps.len() as f64).sqrt() / mean
    });
    Hits {
        per_second: if seconds > 0.0 {
            times.len() as f64 / seconds
        } else {
            0.0
        },
        unevenness,
        level_spread_db: (peaks.len() >= 3).then(|| percentile(&peaks, 0.9) - percentile(&peaks, 0.1)),
        times,
    }
}

/// How the loudness of a held sound wavers.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Waver {
    /// The rate of the strongest waver from 1 to 20 Hz, in hertz.
    pub hz: f64,
    /// The size of that waver, from its lowest to its highest, in decibels.
    pub depth_db: f64,
}

/// The strongest waver of the level of `y`, read in 10 ms blocks with any
/// steady rise or fall taken out. `None` for a sound under half a second.
#[must_use]
pub fn waver(y: &[f64]) -> Option<Waver> {
    const STEP: f64 = 0.01;
    let levels: Vec<f64> = y
        .as_chunks::<{ RATE / 100 }>()
        .0
        .iter()
        .map(|block| level(block))
        .collect();
    let n = levels.len();
    if n < 50 {
        return None;
    }
    // Take out the straight line that fits best, so a decay is not a waver.
    let mean_t = (n - 1) as f64 / 2.0;
    let mean_l = levels.iter().sum::<f64>() / n as f64;
    let slope = levels
        .iter()
        .enumerate()
        .map(|(i, l)| (i as f64 - mean_t) * (l - mean_l))
        .sum::<f64>()
        / (0..n).map(|i| (i as f64 - mean_t).powi(2)).sum::<f64>();
    let flat: Vec<f64> = levels
        .iter()
        .enumerate()
        .map(|(i, l)| l - mean_l - slope * (i as f64 - mean_t))
        .collect();
    // One sine of each rate, fitted through the Hann window.
    let window = |i: usize| 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / (n - 1) as f64).cos();
    let weight: f64 = (0..n).map(window).sum();
    let mut best = Waver { hz: 0.0, depth_db: 0.0 };
    for step in 4..=80 {
        let hz = f64::from(step) * 0.25;
        if hz * n as f64 * STEP < 1.5 {
            continue;
        }
        let (mut re, mut im) = (0.0, 0.0);
        for (i, v) in flat.iter().enumerate() {
            let angle = std::f64::consts::TAU * hz * i as f64 * STEP;
            re += v * window(i) * angle.cos();
            im += v * window(i) * angle.sin();
        }
        let depth = 4.0 * re.hypot(im) / weight;
        if depth > best.depth_db {
            best = Waver { hz, depth_db: depth };
        }
    }
    Some(best)
}

/// The measures of one sound that starts at the start of `y`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Texture {
    /// The brightness of the first 80 ms, in hertz.
    pub attack_brightness_hz: Option<f64>,
    /// The brightness from 180 to 550 ms, in hertz.
    pub body_brightness_hz: Option<f64>,
    /// How like noise the first 80 ms are, in decibels ([`flatness`]).
    pub attack_flatness_db: Option<f64>,
    /// How like noise the sound is from 180 to 550 ms.
    pub body_flatness_db: Option<f64>,
    /// The rise time, in milliseconds.
    pub attack_ms: Option<f64>,
    /// Hits in each second of the first two seconds.
    pub hits_per_second: f64,
    /// How uneven the time between those hits is.
    pub hit_unevenness: Option<f64>,
    /// How far the hits' levels are spread, in decibels.
    pub hit_spread_db: Option<f64>,
    /// The rate of the strongest waver of the level, in hertz.
    pub waver_hz: Option<f64>,
    /// The size of that waver, in decibels.
    pub waver_db: Option<f64>,
}

/// Measures the texture of a sound that starts at the start of `y`.
#[must_use]
pub fn texture(spectra: &Spectra, y: &[f64]) -> Texture {
    let read = |a: f64, b: f64| {
        let part = frame(y, a, b);
        (part.len() >= 64 && level(part) > -90.0).then(|| spectra.power(part))
    };
    let (attack, body) = (read(0.0, 0.08), read(0.18, 0.55));
    let found = hits(frame(y, 0.0, 2.0));
    let moved = waver(frame(y, 0.15, 4.0));
    Texture {
        attack_brightness_hz: attack.as_deref().and_then(centroid),
        body_brightness_hz: body.as_deref().and_then(centroid),
        attack_flatness_db: attack.as_deref().and_then(flatness),
        body_flatness_db: body.as_deref().and_then(flatness),
        attack_ms: attack_seconds(y).map(|s| s * 1000.0),
        hits_per_second: found.per_second,
        hit_unevenness: found.unevenness,
        hit_spread_db: found.level_spread_db,
        waver_hz: moved.map(|w| w.hz),
        waver_db: moved.map(|w| w.depth_db),
    }
}

#[cfg(test)]
mod tests;
