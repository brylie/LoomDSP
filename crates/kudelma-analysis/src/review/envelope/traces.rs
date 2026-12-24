//! Moving band levels for the matched listener. Each band uses the
//! transform and clock of its existing peak and fall measurements.

use super::{Band, bands, timing};
use crate::review::signals::{db, round_to};
use serde::Serialize;

/// A complete window has a centre time of (index + 2) × width / 4.
/// A missing level can indicate a quiet moment or an unsupported band.
#[derive(Serialize)]
pub(crate) struct Trace {
    /// Frequency limits, multiples, and width in milliseconds.
    #[serde(flatten)]
    band: Band,
    /// Each point gives dBFS and the power share in dB.
    points: Vec<Option<[f64; 2]>>,
}

/// A band follows one clock. Its level and share use exactly the same
/// window. The denominator includes the full power of the window.
pub(crate) fn measure(samples: &[f64], rate: f64, hz: Option<f64>, peak: Option<f64>) -> Vec<Trace> {
    let ranges = bands(hz);
    let mut traces: Vec<_> = ranges
        .iter()
        .cloned()
        .map(|band| Trace {
            band,
            points: Vec::new(),
        })
        .collect();
    for width in timing::WIDTHS {
        let frames = timing::frames(samples, width, &ranges, rate * 0.5);
        for (i, trace) in traces.iter_mut().enumerate() {
            if timing::width_for(&trace.band) != width {
                continue;
            }
            trace.band.width_ms = width as f64;
            let Some(top) = peak else { continue };
            if !rate.is_finite() || trace.band.high_hz > rate * 0.5 {
                continue;
            }
            trace.points = frames
                .iter()
                .map(|p| {
                    let total = p[timing::TOTAL];
                    let level = db(p[i]);
                    if p[i] <= 0. || total <= 0. || level < top - 80. {
                        return None;
                    }
                    Some([round_to(level, 3), round_to(db(p[i] / total), 3)])
                })
                .collect();
        }
    }
    traces
}
