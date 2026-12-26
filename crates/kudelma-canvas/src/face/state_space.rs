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
use kudelma_ui_core::{Color, Point, Rect, Size};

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
    /// The point alone.
    Point,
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
    /// A line weaker than the signal, for a shape that moves all the time.
    Edge,
    /// Small dots in the full colour.
    Marks,
    /// The inside of a shape with no hollows, lit, in a live picture only.
    Lit,
    /// A white line from the point now to what it is measured to.
    Reach,
    /// A dashed grey line from a handle to its point.
    Shift,
    /// A grey dot with an edge.
    Held,
    /// Dots from grey to white, each with an edge.
    Orbit,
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
    /// True when the trace carries the shape as it moves
    /// ([`Trace::runs`]), so the still one is drawn at the Reduced step
    /// alone.
    pub moving: bool,
    /// True when an image lies behind the shape
    /// ([`crate::PanelValues::set_face_image`]).
    pub image: bool,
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
    let min_px = style.canvas.trace.min_px;
    if !(full && picture.moving) {
        let at = |[x, y]: [f32; 2]| layout.at(x, y);
        for run in &picture.runs {
            run_lines(run, at, layout.area, picture.signal, style, out.lines);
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
        let (state, grey) = (&style.faces.state, style.surfaces.text_dim);
        let line = |from, to, width| Segment::with_width(from, to, grey, layout.area, width, min_px);
        out.lines.push(line(ends[0], ends[2], state.arm));
        out.lines
            .extend(ends[..2].iter().map(|&joint| line(joint, joint, state.joint)));
    }
}

/// The point now, for the overlay to draw last, over the handles, which it
/// has drawn over the path: a player can then see a handle whole and take
/// hold of it while it plays, and the point is small and passes quickly. A
/// body's bob is as large as a handle and can rest on it, so it stays under:
/// where its middle is behind a handle, the small point shows it there.
/// `None` on a face with no handles, whose path ends in its point.
pub(crate) fn point_over(
    layout: &FaceLayout,
    value: &FaceValue,
    trace: Option<&Trace>,
    style: &Style,
) -> Option<Shape> {
    let trace = trace.filter(|trace| !trace.invalid)?;
    let &[x, y] = trace.points.last()?;
    // A trace runs from -1 to 1 up.
    let centre = layout.at(x.clamp(0.0, 1.0), (y.clamp(-1.0, 1.0) + 1.0) * 0.5);
    let reach = if trace.joints.is_empty() {
        f32::INFINITY
    } else {
        style.faces.handle.size * 0.5
    };
    let mut handles = value.handles.iter().filter(|place| place.shown);
    if !handles.any(|&place| layout.handle_centre(place).distance(centre) <= reach) {
        return None;
    }
    let (size, edge) = (style.faces.contour.dot, style.faces.contour.dot_edge);
    let rect = Rect::new(
        Point::new(centre.x - size * 0.5, centre.y - size * 0.5),
        Size::new(size, size),
    );
    Some(Shape::new(
        rect,
        size * 0.5,
        style.faces.now,
        style.surfaces.face_well,
        edge,
    ))
}

/// The lines and dots of one part of a shape, its points placed by `at` and
/// cut to `area`. A lit part has none: it is a fill ([`lit_strips`]).
fn run_lines(
    run: &ShapeRun,
    at: impl Fn([f32; 2]) -> Point,
    area: Rect,
    signal: SignalRole,
    style: &Style,
    lines: &mut Vec<Segment>,
) {
    let (faces, state) = (&style.faces, &style.faces.state);
    let (colour, width) = match run.look {
        ShapeLook::Faint => (style.face_fade(signal, state.shape), state.shape_width),
        ShapeLook::Dots => (style.face_fade(signal, state.shape), style.canvas.trace.xy_dot),
        ShapeLook::Bright => (style.signal(signal), faces.curve.width),
        ShapeLook::Guide => (faces.grid, faces.grid_width),
        ShapeLook::Edge => (style.face_fade(signal, state.edge), state.edge_width),
        ShapeLook::Marks => (style.signal(signal), state.path_dot),
        ShapeLook::Reach => (faces.now, faces.curve.width),
        ShapeLook::Shift => (style.surfaces.text_dim, style.canvas.controls.live_shape_line),
        ShapeLook::Held | ShapeLook::Orbit => {
            let last = run.points.len().saturating_sub(1).max(1) as f32;
            for (i, &point) in run.points.iter().enumerate() {
                let (colour, dot) = if run.look == ShapeLook::Held {
                    (style.surfaces.text_dim, faces.contour.dot)
                } else {
                    (style.orbit(i as f32 / last), state.path_dot)
                };
                lines.extend(edged_dot(at(point), dot, colour, area, style));
            }
            return;
        }
        ShapeLook::Lit => return,
    };
    let line = |from, to| Segment::with_width(from, to, colour, area, width, style.canvas.trace.min_px);
    let points: Vec<Point> = run.points.iter().map(|&point| at(point)).collect();
    match run.look {
        ShapeLook::Dots | ShapeLook::Marks => lines.extend(points.iter().map(|&p| line(p, p))),
        ShapeLook::Shift => {
            let dashes = crate::controls::live_dashes(&points, style);
            lines.extend(dashes.into_iter().map(|(from, to)| line(from, to)));
        }
        _ => lines.extend(points.windows(2).map(|pair| line(pair[0], pair[1]))),
    }
}

/// How high a strip is drawn, as a share of the way to the next one.
const OVERLAP: f32 = 1.3;

/// The inside of the shape with `corners`, which has no hollows, as flat
/// strips `high` each: the trace buffer fills only boxes. The
/// edges drawn over it hide the steps at a strip's ends.
fn lit_strips(corners: &[Point], area: Rect, high: f32) -> Vec<Rect> {
    let count = (area.height / high).ceil().max(0.0) as usize;
    let strip = |i: usize| {
        let top = area.y + i as f32 * high;
        // Each reaches a little under the next, so no line of the well shows
        // where two meet between pixels. Their colour is solid, so where
        // they overlap looks the same.
        let bottom = (top + high * OVERLAP).min(area.y + area.height);
        let middle = top + high * 0.5;
        let mut ends = [f32::INFINITY, f32::NEG_INFINITY];
        for (i, a) in corners.iter().enumerate() {
            let b = corners[(i + 1) % corners.len()];
            if (a.y <= middle) != (b.y <= middle) {
                let x = a.x + (b.x - a.x) * (middle - a.y) / (b.y - a.y);
                ends = [ends[0].min(x), ends[1].max(x)];
            }
        }
        let (left, right) = (ends[0].max(area.x), ends[1].min(area.x + area.width));
        let rect = Rect::new(Point::new(left, top), Size::new(right - left, bottom - top));
        (right > left).then_some(rect)
    };
    (0..count).filter_map(strip).collect()
}

/// A moving shape as it is now, in `plot`, cut to the face's `area`: its lit
/// parts under the trace buffer's lines, then its lines and dots.
fn live_shape(
    plot: Rect,
    area: Rect,
    trace: &Trace,
    signal: SignalRole,
    style: &Style,
    segments: &mut Vec<Segment>,
    fills: &mut Vec<Shape>,
) {
    let at = |[x, y]: [f32; 2]| Point::new(plot.x + x * plot.width, plot.y + (1.0 - y) * plot.height);
    for run in &trace.runs {
        if run.look == ShapeLook::Lit {
            let corners: Vec<Point> = run.points.iter().map(|&point| at(point)).collect();
            let colour = style.face_fade(signal, style.faces.state.lit);
            let strips = lit_strips(&corners, plot, style.faces.state.strip).into_iter();
            fills.extend(strips.map(|strip| Shape::new(strip, 0.0, colour, Color::TRANSPARENT, 0.0)));
        } else {
            run_lines(run, at, area, signal, style, segments);
        }
    }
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

/// The moving shape, the path, and the dot in `plot`, drawn in that order,
/// clipped to the face's `area`. Older pieces fade toward the well, down to
/// `faces.state.fadest`, or `faces.state.oldest_dot` for a map's dots.
/// A held point is drawn once.
pub(crate) fn path(
    plot: Rect,
    area: Rect,
    trace: &Trace,
    (signal, form): (SignalRole, PathForm),
    style: &Style,
    segments: &mut Vec<Segment>,
    fills: &mut Vec<Shape>,
) {
    live_shape(plot, area, trace, signal, style, segments, fills);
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
        PathForm::Point => {}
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
    // path.
    let dot = if trace.joints.is_empty() {
        style.faces.contour.dot
    } else {
        state.bob
    };
    let centre = at(newest);
    segments.extend(edged_dot(centre, dot, style.faces.now, area, style));
}

/// A dot `wide` across with an edge of the well around it. The trace buffer
/// draws fills under lines, so both are lines of no length.
fn edged_dot(centre: Point, wide: f32, colour: Color, area: Rect, style: &Style) -> [Segment; 2] {
    let edge = wide + 2.0 * style.faces.contour.dot_edge;
    [(edge, style.surfaces.face_well), (wide, colour)]
        .map(|(width, colour)| Segment::with_width(centre, centre, colour, area, width, style.canvas.trace.min_px))
}

#[cfg(test)]
mod tests;
