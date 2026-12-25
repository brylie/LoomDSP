//! A state space face in its shape form: the still shape a system moves on,
//! faint; the last stretch of its path, bright and fading with age; and a
//! white dot where it is now (module-faces.md, The shape form). A map of
//! one number draws its rule bright instead, with the staircase of its last
//! steps against it.
//!
//! The shape is the face's still picture, built when a setting changes. The
//! path and the dot are the face's trace, which the app sends from the
//! telemetry thread and the canvas draws in the trace buffer, so a moving
//! point builds no tile again.

use super::{FaceLayout, FaceValue, Picture};
use crate::trace::{Segment, Trace};
use kudelma_style::{SignalRole, Style};
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Point, Rect, Size};

/// How a path is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathForm {
    /// A line through its points.
    Line,
    /// A dot each, none joined: a map's points are a set.
    Dots,
    /// From each point level to the diagonal, then upright to the next: how
    /// each value of a map becomes the one after it.
    Stairs,
}

/// How one part of a still shape is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeLook {
    /// A faint line in the signal's colour.
    Faint,
    /// Faint dots in it.
    Dots,
    /// A line in the full colour, as wide as a curve's.
    Bright,
    /// A grey line, as a face's grid.
    Guide,
}

/// One part of a still shape, each point from 0 to 1 on both axes.
#[derive(Debug, Clone, PartialEq)]
pub struct ShapeRun {
    /// How it is drawn.
    pub look: ShapeLook,
    /// Its points, in order.
    pub points: Vec<[f32; 2]>,
}

/// The still shape under the path, and what its handles look like.
#[derive(Debug, Clone, PartialEq)]
pub struct StatePicture {
    /// The colour of the output it draws across, as the path takes.
    pub signal: SignalRole,
    /// The shape's parts, drawn in order.
    pub runs: Vec<ShapeRun>,
    /// For each handle, true for the bar of one that moves up and down
    /// only; else it is a dot.
    pub bars: Vec<bool>,
    /// The bright rule at the values the module plays, drawn dashed over the
    /// set one; empty where the two are the same.
    pub live: Vec<[f32; 2]>,
    /// Where the dashed line to the first handle starts, from 0 to 1 on both
    /// axes, if it has one.
    pub tether: Option<[f32; 2]>,
}

/// The still picture: the shape, and the handles over it at the Full step.
/// At the Reduced step the shape is all the face draws.
pub(crate) fn build(
    layout: &FaceLayout,
    value: &FaceValue,
    picture: &StatePicture,
    full: bool,
    style: &Style,
    out: &mut Picture<'_>,
) {
    let (faces, min_px) = (&style.faces, style.canvas.trace.min_px);
    for run in &picture.runs {
        let (colour, width) = match run.look {
            ShapeLook::Faint => (
                style.face_fade(picture.signal, faces.state.shape),
                faces.state.shape_width,
            ),
            ShapeLook::Dots => (
                style.face_fade(picture.signal, faces.state.shape),
                style.canvas.trace.xy_dot,
            ),
            ShapeLook::Bright => (style.signal(picture.signal), faces.curve.width),
            ShapeLook::Guide => (faces.grid, faces.grid_width),
        };
        let line = |from, to| Segment::with_width(from, to, colour, layout.area, width, min_px);
        let points: Vec<Point> = run.points.iter().map(|&[x, y]| layout.at(x, y)).collect();
        if run.look == ShapeLook::Dots {
            out.lines.extend(points.iter().map(|&p| line(p, p)));
        } else {
            out.lines.extend(points.windows(2).map(|pair| line(pair[0], pair[1])));
        }
    }
    if !picture.live.is_empty() {
        let points: Vec<Point> = picture.live.iter().map(|&[x, y]| layout.at(x, y)).collect();
        let (colour, width) = (style.roles.assignment, style.canvas.controls.live_shape_line);
        out.lines.extend(
            crate::controls::live_dashes(&points, style)
                .into_iter()
                .map(|(from, to)| Segment::with_width(from, to, colour, layout.area, width, min_px)),
        );
    }
    if full {
        // The dashed line from the pivot to where the handle holds the body.
        if let (Some([x, y]), Some(place)) = (picture.tether, value.handles.first().filter(|place| place.shown)) {
            let ends = [layout.at(x, y), layout.handle_centre(*place)];
            let width = style.canvas.controls.live_shape_line;
            out.lines.extend(
                crate::controls::live_dashes(&ends, style)
                    .into_iter()
                    .map(|(from, to)| Segment::with_width(from, to, style.roles.value, layout.area, width, min_px)),
            );
        }
        out.over.extend(super::handle_marks(layout, value, style));
    } else if let (Some([x, y]), Some(place)) = (picture.tether, value.handles.first()) {
        // The Reduced step has no path and no moving arms, so the body
        // stands in one line where its handle holds it, or the shape would
        // look like an empty picture.
        let ends =
            [[x, y], [(x + place.x) * 0.5, (y + place.y) * 0.5], [place.x, place.y]].map(|[x, y]| layout.at(x, y));
        let (state, grey) = (&faces.state, style.surfaces.text_dim);
        let line = |from, to, width| Segment::with_width(from, to, grey, layout.area, width, min_px);
        out.lines.push(line(ends[0], ends[2], state.arm));
        out.lines
            .extend(ends[..2].iter().map(|&joint| line(joint, joint, state.joint)));
    }
}

/// What the overlay draws over the path: the handles again, so a player can
/// see one and take hold of it while it plays, then the point now over them,
/// as it is small and passes quickly. A body's bob is as large as a handle
/// and can rest on it, so it stays under: where its middle is behind a
/// handle, the small point shows it there. Nothing on a face with no
/// handles, whose path ends in its point.
pub(crate) fn marks(layout: &FaceLayout, value: &FaceValue, trace: Option<&Trace>, style: &Style) -> Vec<Shape> {
    let mut shapes = super::handle_marks(layout, value, style);
    if let Some(trace) = trace.filter(|trace| !trace.invalid)
        && let Some(&[x, y]) = trace.points.last()
        && !shapes.is_empty()
    {
        // A trace runs from -1 to 1 up.
        let centre = layout.at(x.clamp(0.0, 1.0), (y.clamp(-1.0, 1.0) + 1.0) * 0.5);
        let behind = || {
            let mut handles = value.handles.iter().filter(|place| place.shown);
            handles.any(|&place| layout.handle_centre(place).distance(centre) <= style.faces.handle.size * 0.5)
        };
        if trace.joints.is_empty() || behind() {
            let (size, edge) = (style.faces.contour.dot, style.faces.contour.dot_edge);
            let rect = Rect::new(
                Point::new(centre.x - size * 0.5, centre.y - size * 0.5),
                Size::new(size, size),
            );
            shapes.push(Shape::new(
                rect,
                size * 0.5,
                style.faces.now,
                style.surfaces.face_well,
                edge,
            ));
        }
    }
    shapes
}

/// The corners of the staircase through `points`, each with the index of
/// the point it leaves: from a point level to the diagonal, then upright to
/// the next. A value held for a while is one point. Where the next point
/// does not follow from the last, as after a reset, the staircase breaks.
fn stairs(points: &[[f32; 2]]) -> Vec<(usize, [[f32; 2]; 3])> {
    let mut steps: Vec<(usize, [f32; 2])> = points.iter().copied().enumerate().collect();
    steps.dedup_by(|a, b| a.1 == b.1);
    steps
        .windows(2)
        .filter_map(|pair| {
            let ((i, from), (_, to)) = (pair[0], pair[1]);
            // Up runs from -1 to 1 and across from 0 to 1.
            let turn = (from[1] + 1.0) * 0.5;
            ((to[0] - turn).abs() < FOLLOWS).then_some((i, [from, [turn, from[1]], to]))
        })
        .collect()
}

/// How far across the next point may be from the last value and still
/// follow from it: a point's rounding, a few times over.
const FOLLOWS: f32 = 0.002;

/// The path and the dot in `plot`, drawn in that order, clipped to the
/// face's `area`. Older pieces fade toward the well, down to
/// `faces.state.fadest`, or `faces.state.oldest_dot` for a map's dots.
/// A held point is drawn once.
pub(crate) fn path(
    plot: Rect,
    area: Rect,
    trace: &Trace,
    (signal, form): (SignalRole, PathForm),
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
    let oldest = if form == PathForm::Dots {
        state.oldest_dot
    } else {
        state.fadest
    };
    let shade = |i: usize| style.face_fade(signal, oldest + (1.0 - oldest) * i as f32 / last);
    let width = if form == PathForm::Stairs {
        state.stair_width
    } else {
        style.faces.curve.width
    };
    let line = |from, to, i| Segment::with_width(at(from), at(to), shade(i), area, width, min_px);
    match form {
        PathForm::Line => {
            let pairs = trace.points.windows(2).enumerate();
            segments.extend(pairs.map(|(i, pair)| line(pair[0], pair[1], i + 1)));
        }
        PathForm::Dots => {
            let mut previous = None;
            for (i, &point) in trace.points.iter().enumerate() {
                if previous.replace(point) != Some(point) {
                    let p = at(point);
                    segments.push(Segment::with_width(p, p, shade(i), area, state.path_dot, min_px));
                }
            }
        }
        PathForm::Stairs => {
            for (i, [from, turn, to]) in stairs(&trace.points) {
                segments.extend([line(from, turn, i), line(turn, to, i)]);
            }
        }
    }
    // The arms over the path, grey, each joint a dot, so the eye follows the
    // bright tip.
    let arm = style.surfaces.text_dim;
    for pair in trace.joints.windows(2) {
        segments.push(Segment::with_width(
            at(pair[0]),
            at(pair[1]),
            arm,
            area,
            state.arm,
            min_px,
        ));
        segments.push(Segment::with_width(
            at(pair[0]),
            at(pair[0]),
            arm,
            area,
            state.joint,
            min_px,
        ));
    }
    // The point now, white with an edge of the well so it reads over the
    // path: the trace buffer draws fills under lines, so both are lines of
    // no length.
    let dot = if trace.joints.is_empty() {
        style.faces.contour.dot
    } else {
        state.bob
    };
    let centre = at(newest);
    let edge = dot + 2.0 * style.faces.contour.dot_edge;
    for (width, colour) in [(edge, style.surfaces.face_well), (dot, style.faces.now)] {
        segments.push(Segment::with_width(centre, centre, colour, area, width, min_px));
    }
}

#[cfg(test)]
mod tests;
