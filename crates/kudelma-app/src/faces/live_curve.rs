//! The live curve of a response curve: the response at the values the module
//! plays now, dashed over the solid one at the knobs' values
//! (module-faces.md, The live curve).

use super::*;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// How far from the solid curve, in dB, a live curve must be at some place
/// to be drawn.
const MOVED_DB: f32 = 0.5;

/// How long a live curve stays after it came back to the solid one, so one
/// that crosses it does not flicker.
const HOLD: Duration = Duration::from_millis(250);

/// One output's response at the values in use now.
pub(crate) struct LiveCurve {
    /// The output's index in the module's output list.
    pub(crate) output: usize,
    /// Its line, left to right, as the solid curve's.
    pub(crate) points: Vec<[f32; 2]>,
    /// True when it is at least [`MOVED_DB`] from the solid curve somewhere.
    pub(crate) moved: bool,
}

/// The responses a face draws at `params`, the values in use now, each
/// compared with the solid curve of its output in `solid`.
pub(crate) fn live_curves(
    d: &ModuleDescriptor,
    face: &FaceSpec,
    solid: &[FaceCurve],
    params: &[f32],
    sample_rate: f32,
    patched: &dyn Fn(&str) -> bool,
) -> Vec<LiveCurve> {
    let FaceDraw::ResponseCurve {
        responses, range_db, ..
    } = face.draws
    else {
        return Vec::new();
    };
    let apart = MOVED_DB / (range_db[1] - range_db[0]);
    curve_lines(d, face, params, sample_rate, patched, true)
        .into_iter()
        .map(|Line { index, points, .. }| {
            let output = d.outputs.iter().position(|p| p.name == responses[index]).unwrap_or(0);
            let moved = solid.iter().find(|curve| curve.output == output).is_none_or(|curve| {
                points
                    .iter()
                    .filter(|point| point[0] <= 1.0)
                    .any(|&[x, y]| (y.clamp(0.0, 1.0) - height_at(&curve.points, x)).abs() >= apart)
            });
            LiveCurve { output, points, moved }
        })
        .collect()
}

/// When each live curve was last apart from its solid one, by module,
/// widget, and output, so it can stay for [`HOLD`] after it settles.
#[derive(Debug, Default)]
pub(crate) struct HeldCurves {
    /// The time each was last seen apart.
    apart: HashMap<(u32, usize, usize), Instant>,
    /// True when a curve on screen is drawn only because of the hold, so a
    /// later frame must take it away.
    waiting: bool,
}

impl HeldCurves {
    /// Starts a refresh of the curves.
    pub(crate) fn begin(&mut self) {
        self.waiting = false;
    }

    /// Whether `curve` of face `(module, widget)` is drawn at `now`.
    pub(crate) fn keeps(&mut self, (module, widget): (u32, usize), curve: &LiveCurve, now: Instant) -> bool {
        let key = (module, widget, curve.output);
        if curve.moved {
            self.apart.insert(key, now);
            return true;
        }
        let held = self
            .apart
            .get(&key)
            .is_some_and(|&at| now.saturating_duration_since(at) < HOLD);
        if held {
            self.waiting = true;
        } else {
            self.apart.remove(&key);
        }
        held
    }

    /// Forgets the curves of face `(module, widget)`, which nothing moves.
    pub(crate) fn forget(&mut self, (module, widget): (u32, usize)) {
        self.apart.retain(|key, _| (key.0, key.1) != (module, widget));
    }

    /// True when no curve was apart from its solid one of late.
    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.apart.is_empty() && !self.waiting
    }

    /// True while a settled curve waits to go, so a live frame must come.
    pub(crate) fn waiting(&self) -> bool {
        self.waiting
    }
}

#[cfg(test)]
mod tests;
