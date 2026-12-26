//! A state space face in its shape form: the still shape a system moves on,
//! faint; the last stretch of its path, bright and fading with age; and a
//! white dot where it is now (module-faces.md, The shape form).
//!
//! The shape is the face's still picture, built when a setting changes. The
//! path and the dot are the face's trace, which the app sends from the
//! telemetry thread and the canvas draws in the trace buffer, so a moving
//! point builds no tile again.

use super::{FaceLayout, Picture};
use crate::trace::{Segment, Trace};
use kudelma_style::{SignalRole, Style};
use kudelma_ui_core::{Point, Rect};

/// The still shape under the path.
#[derive(Debug, Clone, PartialEq)]
pub struct StatePicture {
    /// The colour of the output it draws across, as the path takes.
    pub signal: SignalRole,
    /// Its lines, or its sets of dots, each point from 0 to 1 on both axes.
    pub runs: Vec<Vec<[f32; 2]>>,
    /// True for a map, whose points are dots and never joined.
    pub dots: bool,
}

/// The still picture: every line of the shape, or every dot of it, in its
/// signal's colour at `faces.state.shape`. The same at the Reduced step,
/// where it is all the face draws.
pub(crate) fn build(layout: &FaceLayout, picture: &StatePicture, style: &Style, out: &mut Picture<'_>) {
    let state = &style.faces.state;
    let colour = style.face_fade(picture.signal, state.shape);
    let min_px = style.canvas.trace.min_px;
    for run in &picture.runs {
        let points = run.iter().map(|&[x, y]| layout.at(x, y));
        if picture.dots {
            out.lines.extend(
                points.map(|p| Segment::with_width(p, p, colour, layout.area, style.canvas.trace.xy_dot, min_px)),
            );
        } else {
            let points: Vec<Point> = points.collect();
            out.lines.extend(
                points
                    .windows(2)
                    .map(|pair| Segment::with_width(pair[0], pair[1], colour, layout.area, state.shape_width, min_px)),
            );
        }
    }
}

/// The path and the dot in `plot`, drawn in that order, clipped to the
/// face's `area`. Older pieces fade toward the well, down to
/// `faces.state.fadest`, or `faces.state.oldest_dot` for a map, whose points
/// are dots, a held one drawn once.
pub(crate) fn path(
    plot: Rect,
    area: Rect,
    trace: &Trace,
    signal: SignalRole,
    style: &Style,
    segments: &mut Vec<Segment>,
) {
    let at = |[x, y]: [f32; 2]| {
        Point::new(
            plot.x + x.clamp(0.0, 1.0) * plot.width,
            plot.center_y() - y.clamp(-1.0, 1.0) * plot.height * 0.5,
        )
    };
    let Some(&newest) = trace.points.last() else {
        return;
    };
    let state = &style.faces.state;
    let min_px = style.canvas.trace.min_px;
    let last = trace.points.len().saturating_sub(1).max(1) as f32;
    let oldest = if trace.dots { state.oldest_dot } else { state.fadest };
    let shade = |i: usize| style.face_fade(signal, oldest + (1.0 - oldest) * i as f32 / last);
    if trace.dots {
        let mut previous = None;
        for (i, &point) in trace.points.iter().enumerate() {
            if previous.replace(point) != Some(point) {
                let p = at(point);
                segments.push(Segment::with_width(p, p, shade(i), area, state.path_dot, min_px));
            }
        }
    } else {
        segments.extend(trace.points.windows(2).enumerate().map(|(i, pair)| {
            Segment::with_width(
                at(pair[0]),
                at(pair[1]),
                shade(i + 1),
                area,
                style.faces.curve.width,
                min_px,
            )
        }));
    }
    // The point now, white with an edge of the well so it reads over the
    // path: the trace buffer draws fills under lines, so both are lines of
    // no length.
    let (centre, dot) = (at(newest), style.faces.contour.dot);
    let edge = dot + 2.0 * style.faces.contour.dot_edge;
    for (width, colour) in [(edge, style.surfaces.face_well), (dot, style.faces.now)] {
        segments.push(Segment::with_width(centre, centre, colour, area, width, min_px));
    }
}

#[cfg(test)]
mod tests;
