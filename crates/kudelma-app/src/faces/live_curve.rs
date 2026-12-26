//! The live curve of a response curve: the response at the values the module
//! plays now, dashed over the solid one at the knobs' values
//! (module-faces.md, The live curve). A face that draws several outputs has a
//! mark at each frequency in use instead.

use super::*;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// How far from the solid curve, in dB, a live curve must be at some place
/// to be drawn.
const MOVED_DB: f32 = 0.5;

/// How far from the solid curve, in cycles, a live phase must be at some
/// place to be drawn.
const MOVED_CYCLES: f32 = 0.01;

/// How far from the knob's place, in px at 100% zoom, a live mark must be to
/// be drawn.
const MARK_APART: f32 = 2.0;

/// How long a live curve or mark stays after it came back to what is set, so
/// one that crosses it does not flicker.
const HOLD: Duration = Duration::from_millis(250);

/// One output's response at the values in use now.
pub(crate) struct LiveCurve {
    /// The output's index in the module's output list.
    pub(crate) output: usize,
    /// Its line, left to right, as the solid curve's.
    pub(crate) points: Vec<[f32; 2]>,
    /// True when it is at least [`MOVED_DB`], or [`MOVED_CYCLES`], from the
    /// solid curve somewhere.
    pub(crate) moved: bool,
}

/// One frequency in use now, on a face that draws several outputs.
pub(crate) struct LiveMark {
    /// The parameter it is the live value of, by its index.
    pub(crate) param: usize,
    /// Its place across the graph, from 0 to 1.
    pub(crate) place: f32,
    /// True when it is at least [`MARK_APART`] from the knob's place.
    pub(crate) moved: bool,
}

/// The frequencies a face with several outputs marks: one for each handle
/// shown, at its value in `params`, the values in use now. `knobs` has the
/// knobs' values, and `width` is the face's width in px at 100% zoom.
///
/// The outputs share these frequencies, so one mark says what a live curve
/// for each output would, and no line of its is taken for another output's.
pub(crate) fn live_marks(
    d: &ModuleDescriptor,
    face: &FaceSpec,
    (knobs, params): (&[f32], &[f32]),
    sample_rate: f32,
    width: f32,
) -> Vec<LiveMark> {
    let handles = face.placed_handles().filter_map(|handle| d.param_index(handle.along));
    handles
        .filter(|&param| d.is_shown(param, params))
        .map(|param| {
            let used = params[param];
            let place = axis_position(used);
            let knob = axis_position(band::knob_as_played(knobs[param], used, sample_rate));
            let moved = (place - knob).abs() * width >= MARK_APART;
            LiveMark { param, place, moved }
        })
        .collect()
}

/// What a face holds on screen for a while after it settles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Held {
    /// The live curve of an output, by its index.
    Curve(usize),
    /// The live mark of a parameter, by its index.
    Mark(usize),
}

/// The responses a face draws at `params`, the values in use now, each
/// compared with the solid curve of its output in `solid`.
pub(crate) fn live_curves<'c>(
    d: &ModuleDescriptor,
    face: &FaceSpec,
    solid: &[FaceCurve],
    params: &[f32],
    context: impl Into<ResponseContext<'c>>,
    patched: &dyn Fn(super::Port<'_>) -> bool,
) -> Vec<LiveCurve> {
    let FaceDraw::ResponseCurve { responses, axis, .. } = face.draws else {
        return Vec::new();
    };
    let moved = match axis {
        kudelma_core::ResponseAxis::Level(_) => MOVED_DB,
        kudelma_core::ResponseAxis::Phase => MOVED_CYCLES,
    };
    let [low, high] = axis.range();
    let apart = moved / (high - low);
    curve_lines(d, face, params, &context.into(), patched, true)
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

/// When each live curve or mark was last apart from what is set, by module,
/// widget, and what it is, so it can stay for [`HOLD`] after it settles.
#[derive(Debug, Default)]
pub(crate) struct HeldCurves {
    /// The time each was last seen apart.
    apart: HashMap<(u32, usize, Held), Instant>,
    /// True when a curve on screen is drawn only because of the hold, so a
    /// later frame must take it away.
    waiting: bool,
}

impl HeldCurves {
    /// Starts a refresh of the curves.
    pub(crate) fn begin(&mut self) {
        self.waiting = false;
    }

    /// Whether `what` of face `(module, widget)`, which has `moved` or not, is
    /// drawn at `now`.
    pub(crate) fn keeps(&mut self, (module, widget): (u32, usize), what: Held, moved: bool, now: Instant) -> bool {
        let key = (module, widget, what);
        if moved {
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
