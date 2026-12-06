//! The static level match of the Shaper and Drive (`docs/design/shapers.md`,
//! rules 12 and 38), and Drive's mode settings.
//!
//! A match gain `m` keeps a sine at [`REFERENCE`] (-6 dBFS) at its own RMS
//! level as the drive and the curve change:
//! `m = R(x) / R(f(g x + bias) - f(bias) - mean)`, with `R` the RMS level over
//! one cycle of [`POINTS`] points. A row holds `m` in dB at [`STEPS`] even
//! steps of drive from 0 to 1, limited to ±[`CAP_DB`]. [`gain`] reads a row
//! with a straight line in dB.
//!
//! The rows are built by [`build_row`], once, and checked in as data
//! (`match_table/rows.rs`), so nothing is computed when a module is made.
//! The writer lives in this module's tests:
//! `LOOM_UPDATE_MATCH=1 cargo test -p loom-dsp match_table` writes the rows,
//! and a test builds them again and compares the numbers within 1e-5 dB,
//! because platforms differ in the last bits of their maths. Drive's rows
//! take the gain of its filters before the curve from [`DriveMode::pre_gain_db`],
//! a constant, so they do not depend on a sample rate or on a platform's
//! `f32` maths; a test checks each constant against the filters' analogue
//! response.
//!
//! ```
//! use loom_dsp::shaper::match_table::{gain, shaper_row};
//! use loom_dsp::shaper::Curve;
//!
//! // A gentle curve at no drive needs almost no match.
//! let m = gain(shaper_row(Curve::Saturate), 0.0);
//! assert!((m - 1.0).abs() < 0.1);
//! ```

use super::{Curve, Order};
use crate::filter::eq::{BUTTERWORTH_Q, Shape};

mod rows;

/// Steps of drive from 0 to 1 in a row.
pub const STEPS: usize = 257;
/// Points of one cycle of the reference sine.
pub const POINTS: usize = 4096;
/// The reference sine's amplitude: -6 dBFS. A higher one would make a
/// -6 dBFS signal louder, a lower one a full-scale signal louder still.
pub const REFERENCE: f64 = 0.5;
/// The most `m` moves the level, either way, in dB, as Dynamics' match.
pub const CAP_DB: f64 = 24.0;
/// The Shaper's drive range: `drive` 1 is +36 dB.
pub const SHAPER_MOST_DB: f32 = 36.0;
/// Drive's Low cut at its default, whose gain at 1 kHz its rows count.
pub const LOW_CUT_DEFAULT_HZ: f32 = 30.0;
/// The frequency at which the filters before the curve are counted in a
/// Drive row's gain, by their analogue response (rule 38).
pub const FILTERS_AT_HZ: f32 = 1_000.0;

/// One of Drive's modes: a curve, a bias, the most drive, and a fixed voicing
/// (`docs/design/shapers.md`, Modes). The numbers are starting values from the
/// curves' theory, to be tuned by listening.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DriveMode {
    /// The mode's name, as the Mode list shows it.
    pub name: &'static str,
    /// The curve.
    pub curve: Curve,
    /// Added after the drive gain, before the curve.
    pub bias: f32,
    /// The gain at `drive` 1, in dB.
    pub most_db: f32,
    /// The analogue gain at [`FILTERS_AT_HZ`] of Low cut at its default and
    /// of the filters before the curve, in dB, which the mode's row counts
    /// in the drive gain (rule 38). A test checks it against the filters.
    pub pre_gain_db: f64,
    /// The filters before the curve, after Low cut, in order.
    pub before: &'static [Shape],
    /// The filters after the curve, after the DC blocker, in order.
    pub after: &'static [Shape],
}

/// Tape's shelf, boosted before the curve and cut after it by the same
/// amount, so a quiet signal passes flat (rule 36).
const TAPE_SHELF_DB: f32 = 6.0;
/// Tape's shelf frequency.
const TAPE_SHELF_HZ: f32 = 3_000.0;

/// A low-pass after the curve: the section's 12 dB per octave high cut.
const fn low_pass(hz: f32) -> Shape {
    Shape::HighCut { hz, q: BUTTERWORTH_Q }
}

/// Drive's modes, gentle to harsh. Saved choices are numbers, so the order
/// is fixed.
pub const DRIVE_MODES: [DriveMode; 6] = [
    DriveMode {
        name: "Warm",
        curve: Curve::Saturate,
        bias: 0.1,
        most_db: 12.0,
        pre_gain_db: -0.000004,
        before: &[],
        after: &[],
    },
    DriveMode {
        name: "Tape",
        curve: Curve::Saturate,
        bias: 0.0,
        most_db: 24.0,
        pre_gain_db: 0.078890,
        before: &[Shape::HighShelf {
            hz: TAPE_SHELF_HZ,
            gain_db: TAPE_SHELF_DB,
            q: BUTTERWORTH_Q,
        }],
        after: &[
            Shape::HighShelf {
                hz: TAPE_SHELF_HZ,
                gain_db: -TAPE_SHELF_DB,
                q: BUTTERWORTH_Q,
            },
            low_pass(12_000.0),
        ],
    },
    DriveMode {
        name: "Tube",
        curve: Curve::Saturate,
        bias: 0.2,
        most_db: 30.0,
        pre_gain_db: -0.000004,
        before: &[],
        after: &[low_pass(9_000.0)],
    },
    DriveMode {
        name: "Overdrive",
        curve: Curve::SoftClip,
        bias: 0.0,
        most_db: 30.0,
        pre_gain_db: 3.629409,
        before: &[Shape::Bell {
            hz: 800.0,
            gain_db: 4.0,
            q: 0.7,
        }],
        after: &[low_pass(6_000.0)],
    },
    DriveMode {
        name: "Distortion",
        curve: Curve::HardClip,
        bias: 0.0,
        most_db: 40.0,
        pre_gain_db: 5.604743,
        before: &[Shape::Bell {
            hz: 1_200.0,
            gain_db: 6.0,
            q: 0.7,
        }],
        after: &[low_pass(5_000.0)],
    },
    DriveMode {
        name: "Fuzz",
        curve: Curve::HardClip,
        bias: 0.3,
        most_db: 48.0,
        pre_gain_db: -0.000004,
        before: &[],
        after: &[low_pass(4_000.0)],
    },
];

/// The index of Drive's default mode, Overdrive.
pub const DRIVE_DEFAULT_MODE: usize = 3;

/// The Shaper's row for `curve`, at bias 0. Harmonic has one row per order.
#[inline]
pub fn shaper_row(curve: Curve) -> &'static [f64; STEPS] {
    &rows::SHAPER[shaper_index(curve)]
}

/// Drive's row for mode `mode`, held to the list.
#[inline]
pub fn drive_row(mode: usize) -> &'static [f64; STEPS] {
    &rows::DRIVE[mode.min(DRIVE_MODES.len() - 1)]
}

/// The match gain for `drive` from 0 to 1, read from `row` with a straight
/// line between steps in dB, as a gain.
#[inline]
pub fn gain(row: &[f64; STEPS], drive: f32) -> f32 {
    let place = f64::from(drive.clamp(0.0, 1.0)) * (STEPS - 1) as f64;
    let step = (place as usize).min(STEPS - 2);
    let db = row[step] + (row[step + 1] - row[step]) * (place - step as f64);
    10.0_f64.powf(db / 20.0) as f32
}

/// One match row: `m` in dB at each of [`STEPS`] steps of drive, for the
/// curve `f` at `bias`, with `most_db` at drive 1 and `pre_gain_db` the gain
/// of any filters before the curve. `m = R(x) / R(f(g x + bias) - f(bias))`,
/// each RMS level taken over one cycle of [`POINTS`] points with its mean
/// removed, limited to ±[`CAP_DB`]. It allocates nothing, so a control thread
/// can build a row for drawn data.
#[inline]
pub fn build_row(f: impl Fn(f64) -> f64, bias: f64, most_db: f64, pre_gain_db: f64) -> [f64; STEPS] {
    let sine = |t: usize| REFERENCE * (core::f64::consts::TAU * t as f64 / POINTS as f64).sin();
    let level = rms(sine);
    let at_bias = f(bias);
    let mut row = [0.0; STEPS];
    for (step, value) in row.iter_mut().enumerate() {
        let g = 10.0_f64.powf((most_db * step as f64 / (STEPS - 1) as f64 + pre_gain_db) / 20.0);
        let shaped = rms(|t| f(g * sine(t) + bias) - at_bias);
        let db = if shaped == 0.0 {
            CAP_DB
        } else {
            20.0 * (level / shaped).log10()
        };
        *value = db.clamp(-CAP_DB, CAP_DB);
    }
    row
}

/// The RMS level of `y` over `t` from 0 to [`POINTS`], with its mean removed.
fn rms(y: impl Fn(usize) -> f64) -> f64 {
    let mean = (0..POINTS).map(&y).sum::<f64>() / POINTS as f64;
    let power = (0..POINTS).map(|t| (y(t) - mean) * (y(t) - mean)).sum::<f64>() / POINTS as f64;
    power.sqrt()
}

/// The place of `curve`'s row among the Shaper's rows: the six plain curves,
/// then Harmonic from its lowest order.
const fn shaper_index(curve: Curve) -> usize {
    match curve {
        Curve::Saturate => 0,
        Curve::SoftClip => 1,
        Curve::HardClip => 2,
        Curve::Fold => 3,
        Curve::Rectify => 4,
        Curve::HalfRectify => 5,
        Curve::Harmonic(order) => 6 + (order.n() - Order::LOWEST) as usize,
    }
}

/// The number of the Shaper's rows: six curves and seven Harmonic orders.
const SHAPER_ROWS: usize = 6 + (Order::HIGHEST - Order::LOWEST + 1) as usize;

#[cfg(test)]
mod tests;
