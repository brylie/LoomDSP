//! Least-squares frequency analysis (N. R. Lomb, 1976). A peak in a
//! difference says nothing about which of the two sources moved. Fit all
//! three curves separately. Our own reporting choices (2026) are meant
//! to describe a few visible cycles, not to give statistical confidence.

use super::{STEP_MS, round_to};
use serde::Serialize;
use std::f64::consts::TAU;

/// One fitted wave. Depth is the peak, not the peak-to-peak excursion.
#[derive(Clone, Debug, Serialize)]
pub struct Wave {
    /// Cycles per second.
    pub hz: f64,
    /// Peak amplitude on the smooth level curve, in dB.
    pub depth_db: f64,
    /// Number of periods in this stretch.
    pub cycles: f64,
    /// How much of the variation after the slow bend the fit explains.
    pub percent: f64,
}

/// Slow and recurring variation in a stretch of one level curve.
#[derive(Clone, Debug, Serialize)]
pub struct Motion {
    /// The 90th percentile minus the 10th, in dB.
    pub span_db: f64,
    /// Constant, linear and quadratic terms of the slow bend in dB.
    /// The first reading is at -1, the centre at zero and the last at 1.
    pub trend_db: [f64; 3],
    /// RMS distance from the slow bend, in dB.
    pub ripple_db: f64,
    /// Up to three separated peaks, in decreasing order of fit.
    pub waves: Vec<Wave>,
}

/// A basis for constant, linear and quadratic motion on equally spaced
/// readings. Centring time makes the odd and even parts orthogonal.
struct Bend {
    /// Time, time squared less its mean and the residual at each step.
    points: Vec<[f64; 3]>,
    /// Squared lengths of the three basis vectors.
    lengths: [f64; 3],
    /// Sum of squared residuals in dB squared.
    energy: f64,
}

impl Bend {
    /// Project out the slow motion once. Its coefficients give the line
    /// that a reader can put back over the measured points.
    fn new(levels: &[f64]) -> (Self, [f64; 3]) {
        let n = levels.len() as f64;
        let width = (n - 1.0).max(1.0);
        let mean_square = (n + 1.0) / (3.0 * width);
        let mut lengths = [n, 0.0, 0.0];
        let mut amounts = [0.0; 3];
        let mut points = Vec::with_capacity(levels.len());
        for (i, &y) in levels.iter().enumerate() {
            let t = (2.0 * i as f64 + 1.0 - n) / width;
            let q = t * t - mean_square;
            lengths[1] += t * t;
            lengths[2] += q * q;
            amounts[0] += y;
            amounts[1] += y * t;
            amounts[2] += y * q;
            points.push([t, q, y]);
        }
        let [a, b, c] = std::array::from_fn(|i| amounts[i] / lengths[i]);
        let mut energy = 0.0;
        for [t, q, y] in &mut points {
            *y -= a + b * *t + c * *q;
            energy += *y * *y;
        }
        (
            Self {
                points,
                lengths,
                energy,
            },
            [a - c * mean_square, b, c],
        )
    }

    /// Fit sine and cosine together with the bend. Project the same bend
    /// out of the waves as out of the data. Otherwise a slow wave loses a
    /// large share of its depth. The sine is odd, the cosine even.
    fn fit(&self, cycles: f64, seconds: f64) -> Wave {
        let [n, linear, square] = self.lengths;
        let (mut s, mut c) = (-TAU * 0.5 * cycles).sin_cos();
        let (turn, stay) = (TAU * cycles / (n - 1.0)).sin_cos();
        let (mut co, mut si, mut c0, mut s1, mut c2, mut cc) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        for &[t, q, y] in &self.points {
            co += c * y;
            si += s * y;
            c0 += c;
            s1 += s * t;
            c2 += c * q;
            cc += c * c;
            (c, s) = (c * stay - s * turn, s * stay + c * turn);
        }
        let cosine = co / (cc - c0 * c0 / n - c2 * c2 / square);
        let sine = si / (n - cc - s1 * s1 / linear);
        Wave {
            hz: cycles / seconds,
            depth_db: cosine.hypot(sine),
            cycles,
            percent: (100.0 * (co * cosine + si * sine) / self.energy).clamp(0.0, 100.0),
        }
    }

    /// Look for separate local maxima. A steep attack or one swell can
    /// leave a slope towards the lowest rate, so include a neighbour on
    /// either side before calling a peak.
    fn waves(&self) -> Vec<Wave> {
        let seconds = (self.lengths[0] - 1.0) * STEP_MS as f64 / 1000.0;
        if seconds < 2.5 / 18.0 || self.energy < self.lengths[0] * 0.05f64.powi(2) {
            return Vec::new();
        }
        let steps = 8.0;
        let lo = (steps * (0.3 * seconds).max(2.5)).ceil() as usize;
        let hi = (steps * 18.0 * seconds).floor() as usize;
        let grid: Vec<_> = (lo - 1..=hi + 1).map(|k| self.fit(k as f64 / steps, seconds)).collect();
        let mut peaks: Vec<_> = grid
            .windows(3)
            .filter_map(|three| {
                let w = &three[1];
                (w.percent > three[0].percent
                    && w.percent >= three[2].percent
                    && w.depth_db >= 0.15
                    && w.percent >= 12.0)
                    .then_some(w)
            })
            .collect();
        peaks.sort_by(|a, b| b.percent.total_cmp(&a.percent));
        let mut chosen: Vec<Wave> = Vec::new();
        for peak in peaks {
            if chosen.iter().any(|w| (w.cycles - peak.cycles).abs() < 1.0) {
                continue;
            }
            chosen.push(Wave {
                hz: round_to(peak.hz, 3),
                depth_db: round_to(peak.depth_db, 3),
                cycles: peak.cycles,
                percent: round_to(peak.percent, 2),
            });
            if chosen.len() == 3 {
                break;
            }
        }
        chosen
    }
}

/// Read a continuous series at 5 ms intervals. No interpolation over gaps.
/// Fewer than three readings support a level alone.
#[must_use]
pub fn motion(levels: &[f64]) -> Motion {
    let mut sorted = levels.to_vec();
    sorted.sort_by(f64::total_cmp);
    let span_db = if sorted.is_empty() {
        0.0
    } else {
        let p = (sorted.len() - 1) as f64 / 10.0;
        round_to(sorted[(9.0 * p).round() as usize] - sorted[p.round() as usize], 3)
    };
    if levels.len() < 3 {
        return Motion {
            span_db,
            trend_db: [levels.first().copied().unwrap_or(0.0), 0.0, 0.0],
            ripple_db: 0.0,
            waves: Vec::new(),
        };
    }
    let (bend, trend) = Bend::new(levels);
    Motion {
        span_db,
        trend_db: trend.map(|k| round_to(k, 5)),
        ripple_db: round_to((bend.energy / levels.len() as f64).sqrt(), 3),
        waves: bend.waves(),
    }
}
