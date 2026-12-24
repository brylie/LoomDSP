//! How far apart two level curves are, at the same time and at the same fall.
//!
//! The tracks keep their own clocks. We never stretch a stroke to make the
//! curves match. The windows and cut-offs are our choices for the review
//! (2026). See docs/dev/acoustic-review.md for what can mislead the eye.

mod waves;

use super::signals::{RATE, db, level, round_to};
use serde::Serialize;
use std::f64::consts::TAU;

pub use waves::{Motion, Wave, motion};

/// Time between readings, in ms.
pub const STEP_MS: usize = 5;

/// Half of the smooth window, in ms. The first complete window starts at zero.
pub const CENTRE_MS: usize = 30;

/// Fall below each track's own peak, in dB.
pub const FALL_DB: [usize; 4] = [10, 20, 30, 40];

/// Near silence even a tiny change makes a large difference in dB.
const DEPTH_DB: f64 = 48.0;

/// One step at the review sample rate.
const STEP: usize = RATE * STEP_MS / 1000;

/// A full smooth window. It contains nearly five cycles at 80 Hz.
const WIDTH: usize = RATE * (CENTRE_MS * 2) / 1000;

/// Measured from the onset. The short readings start at 0 ms. The long
/// readings are centred at 30 ms, 35 ms and so on. Both are before gain.
#[derive(Debug, Clone, Serialize)]
pub struct Curve {
    /// RMS over each complete 5 ms, including the first contact.
    pub short_dbfs: Vec<f64>,
    /// Power averaged with Hann weights, expressed in dBFS.
    pub smooth_dbfs: Vec<f64>,
    /// Highest smooth level, unless silent.
    pub peak_dbfs: Option<f64>,
    /// First time the curve reaches the highest level.
    pub peak_ms: Option<usize>,
    /// Final falls through 10, 20, 30 and 40 dB down, in ms from onset.
    pub fall_ms: [Option<usize>; 4],
}

/// The same time range on the first track, the second and the difference.
#[derive(Debug, Clone, Serialize)]
pub struct Stretch {
    /// Time of the first measurement, in ms from onset.
    pub from_ms: usize,
    /// Time of the last measurement, in ms from onset.
    pub to_ms: usize,
    /// How the first track moves.
    pub first: Motion,
    /// How the second track moves.
    pub second: Motion,
    /// How the signed difference moves.
    pub difference: Motion,
}

/// First minus second throughout. A positive time means the first is later.
#[derive(Debug, Clone, Serialize)]
pub struct Pair {
    /// Difference in the original levels, in dB, at each smooth reading.
    pub raw_db: Vec<Option<f64>>,
    /// Difference in level relative to each track's own peak, in dB.
    pub shape_db: Vec<Option<f64>>,
    /// Time between the two peaks, in ms.
    pub peak_ms: Option<i64>,
    /// Times between the two falls at each depth, in ms.
    pub fall_ms: [Option<i64>; 4],
    /// Longest continuous overlap, then its first and second halves.
    pub stretches: Vec<Stretch>,
    /// Longest unbroken time both tracks spend within 10 dB of their peaks.
    pub near_peak: Option<Stretch>,
    /// From the later of the two confirmed 10 dB falls to the first gap.
    pub fade: Option<Stretch>,
}

/// Time of a smooth reading, in ms.
fn time(index: usize) -> usize {
    CENTRE_MS + index * STEP_MS
}

/// The first reading below the threshold after the last one above it.
/// A last dip shorter than 50 ms may just be the end of the file.
fn fall(levels: &[f64], threshold: f64) -> Option<usize> {
    let at = levels.iter().rposition(|&x| x >= threshold)? + 1;
    (levels.len() - at >= 50 / STEP_MS).then(|| time(at))
}

/// Measure one track from its onset. The input is mono at 48 kHz.
/// Weight power, so a signal at a constant level keeps that level.
#[must_use]
pub fn measure(samples: &[f64]) -> Curve {
    let short_dbfs = samples
        .as_chunks::<STEP>()
        .0
        .iter()
        .map(|w| round_to(level(w), 3))
        .collect();
    let weights: Vec<f64> = (0..WIDTH)
        .map(|k| 1.0 - (TAU * k as f64 / (WIDTH - 1) as f64).cos())
        .collect();
    let total = weights.iter().sum::<f64>();
    let smooth_dbfs: Vec<_> = samples
        .windows(WIDTH)
        .step_by(STEP)
        .map(|w| {
            let energy: f64 = w.iter().zip(&weights).map(|(x, weight)| x * x * weight).sum();
            round_to(db(energy / total), 3)
        })
        .collect();
    let peak_dbfs = smooth_dbfs.iter().copied().reduce(f64::max).filter(|&p| p > db(0.0));
    let peak_ms = peak_dbfs
        .and_then(|peak| smooth_dbfs.iter().position(|&x| x == peak))
        .map(time);
    let fall_ms = FALL_DB.map(|drop| {
        let threshold = peak_dbfs? - drop as f64;
        if threshold <= db(0.0) {
            return None;
        }
        fall(&smooth_dbfs, threshold)
    });
    Curve {
        short_dbfs,
        smooth_dbfs,
        peak_dbfs,
        peak_ms,
        fall_ms,
    }
}

/// A missing peak or fall must not be interpreted as the end of the note.
fn delay(a: Option<usize>, b: Option<usize>) -> Option<i64> {
    Some(a? as i64 - b? as i64)
}

/// Retain gaps. Joining two sections across silence changes the rate.
fn shared(present: impl Iterator<Item = bool>) -> std::ops::Range<usize> {
    let mut best = 0..0;
    let mut start = 0;
    for (i, valid) in present.enumerate() {
        if !valid {
            start = i + 1;
        } else if i + 1 - start > best.len() {
            best = start..i + 1;
        }
    }
    best
}

/// Stop the fade as soon as either reading disappears. A later noise
/// above the floor cannot extend an earlier tail across a gap.
fn fade_range(a: &Curve, b: &Curve, delta: &[Option<f64>]) -> Option<std::ops::Range<usize>> {
    let ms = a.fall_ms[0]?.max(b.fall_ms[0]?);
    let start = ms.checked_sub(CENTRE_MS)? / STEP_MS;
    let length = delta.get(start..)?.iter().take_while(|d| d.is_some()).count();
    Some(start..start + length)
}

/// Compare complete windows at equal times from two onsets. Each curve
/// continues in its own right after the other one ends.
#[must_use]
pub fn compare(a: &Curve, b: &Curve) -> Pair {
    let peaks = a.peak_dbfs.zip(b.peak_dbfs);
    let mut raw_db = Vec::new();
    let mut shape_db = Vec::new();
    for (&x, &y) in a.smooth_dbfs.iter().zip(&b.smooth_dbfs) {
        let signal = |level: f64, peak: f64| level > db(0.0) && level >= peak - DEPTH_DB;
        let present = peaks.filter(|&(p, q)| signal(x, p) && signal(y, q));
        raw_db.push(present.map(|_| round_to(x - y, 3)));
        shape_db.push(present.map(|(p, q)| round_to((x - p) - (y - q), 3)));
    }
    let range = shared(shape_db.iter().map(Option::is_some));
    let middle = range.start + range.len() / 2;
    let read = |section: std::ops::Range<usize>| {
        if section.len() < 3 {
            return None;
        }
        let diff: Vec<_> = shape_db[section.clone()].iter().flatten().copied().collect();
        Some(Stretch {
            from_ms: time(section.start),
            to_ms: time(section.end - 1),
            first: motion(&a.smooth_dbfs[section.clone()]),
            second: motion(&b.smooth_dbfs[section]),
            difference: motion(&diff),
        })
    };
    let stretches: Vec<_> = [range.clone(), range.start..middle, middle..range.end]
        .into_iter()
        .filter_map(&read)
        .collect();
    let near_peak = peaks.and_then(|(p, q)| {
        let down = FALL_DB[0] as f64;
        let high = shared(
            shape_db
                .iter()
                .enumerate()
                .map(|(i, v)| v.is_some() && a.smooth_dbfs[i] >= p - down && b.smooth_dbfs[i] >= q - down),
        );
        if high == range {
            stretches.first().cloned()
        } else {
            read(high)
        }
    });
    let fade = fade_range(a, b, &shape_db).and_then(read);
    Pair {
        raw_db,
        shape_db,
        peak_ms: delay(a.peak_ms, b.peak_ms),
        fall_ms: std::array::from_fn(|i| delay(a.fall_ms[i], b.fall_ms[i])),
        stretches,
        near_peak,
        fade,
    }
}

#[cfg(test)]
mod tests;
