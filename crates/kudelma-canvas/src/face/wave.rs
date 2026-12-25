//! A waveform face: one cycle of a module's output at its settings, its
//! handles, and a white dot where the cycle is now (module-faces.md, The
//! Waveform face). The app lays the cycle out and gives its points as the
//! face's one curve, heights from 0 at the axis's bottom to 1 at its top;
//! the dot is live, drawn by the overlay as a contour's is.

use super::{FaceLayout, FaceValue, HandlePlace, Picture};
use crate::trace::Segment;
use kudelma_style::{SignalRole, Style};
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point, Rect, Size};

/// How a waveform face's handle is drawn: its shape says which way it moves
/// (module-faces.md, The contour form, The handles).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum WaveMark {
    /// A short level bar, for a handle that moves up and down.
    #[default]
    Level,
    /// A short upright bar, for a handle that moves sideways.
    Sideways,
    /// The round handle of a response curve, for one that moves both ways.
    Both,
}

/// What a waveform face draws beyond its curve.
#[derive(Debug, Clone, PartialEq)]
pub struct WavePicture {
    /// The signal colour of the output it draws, which the line takes.
    pub signal: SignalRole,
    /// The height of the axis's 0, from 0 at the bottom to 1 at the top,
    /// where a faint line runs across.
    pub zero: f32,
    /// How each handle is drawn, in handle order.
    pub marks: Vec<WaveMark>,
    /// The height of the wave's top, for the faint dashed guide the Amount
    /// handle sits on; `None` for none.
    pub top: Option<f32>,
    /// What goes in, a thin faint line under the cycle on the same axis;
    /// empty for none.
    pub under: Vec<[f32; 2]>,
    /// The place across, from 0 to 1, of a short tick on the plot's floor;
    /// `None` for none.
    pub tick: Option<f32>,
    /// Whether `notes` are the module's own words, which start at the left
    /// of the row under the picture. The voices' notes end at its right.
    pub own_row: bool,
    /// The words at the picture's right: the voices' notes, "C4, E4, G4",
    /// in the readout row under it, or the module's own words, as the
    /// LFO's table, at its top right. Empty for none.
    pub notes: String,
    /// The cycle at the modulated values, dashed over the set one in the
    /// assignment colour, as a contour's; empty while it lies on it.
    pub live: Vec<[f32; 2]>,
}

impl Default for WavePicture {
    fn default() -> Self {
        Self {
            signal: SignalRole::Modulation,
            zero: 0.5,
            marks: Vec::new(),
            top: None,
            under: Vec::new(),
            tick: None,
            own_row: false,
            notes: String::new(),
            live: Vec::new(),
        }
    }
}

/// The still picture: the 0 line in the grid colour, the guide to the top,
/// the cycle in its signal colour, and the handles over it at the Full step.
pub(crate) fn build(
    layout: &FaceLayout,
    value: &FaceValue,
    picture: &WavePicture,
    full: bool,
    style: &Style,
    pictures: &mut Picture<'_>,
) {
    let plot = layout.plot;
    let width = style.faces.grid_width;
    let zero = layout.at(0.0, picture.zero).y;
    pictures.shapes.push(Shape::new(
        Rect::new(Point::new(plot.x, zero - width * 0.5), Size::new(plot.width, width)),
        0.0,
        style.faces.grid,
        Color::TRANSPARENT,
        0.0,
    ));
    if full && let Some(top) = picture.top {
        let a = layout.at(0.0, top);
        let b = layout.at(1.0, top);
        let min_px = style.canvas.trace.min_px;
        pictures.lines.extend(
            crate::controls::live_dashes(&[a, b], style)
                .into_iter()
                .map(|(from, to)| Segment::with_width(from, to, style.faces.grid, layout.area, width, min_px)),
        );
    }
    // What goes in, under what comes out: thin and faint, as a time trace's
    // input is, so the two differ by more than their colour.
    let faint = style.trace_faint(picture.signal);
    for run in inside_runs(&picture.under) {
        let points: Vec<Point> = run.iter().map(|&[x, y]| layout.at(x, y)).collect();
        pictures.lines.extend(points.windows(2).map(|pair| {
            Segment::with_width(
                pair[0],
                pair[1],
                faint,
                layout.area,
                style.faces.trace.input,
                style.canvas.trace.min_px,
            )
        }));
    }
    if let Some(at) = picture.tick {
        // Half as long as a handle's bar, so it does not read as one.
        let height = style.faces.handle.bar[0] * 0.5;
        let foot = layout.at(at, 0.0);
        let wide = style.faces.trace.input;
        pictures.shapes.push(Shape::new(
            Rect::new(
                Point::new(foot.x - wide * 0.5, foot.y - height),
                Size::new(wide, height),
            ),
            0.0,
            style.surfaces.text_dim,
            Color::TRANSPARENT,
            0.0,
        ));
    }
    let colour = style.signal(picture.signal);
    let (line, min_px) = (style.faces.curve.width, style.canvas.trace.min_px);
    for curve in &value.curves {
        for run in inside_runs(&curve.points) {
            let points: Vec<Point> = run.iter().map(|&[x, y]| layout.at(x, y)).collect();
            for pair in points.windows(2) {
                pictures
                    .lines
                    .push(Segment::with_width(pair[0], pair[1], colour, layout.area, line, min_px));
            }
        }
    }
    // The cycle at the modulated values: a thin dashed line in the
    // assignment colour, under the handles, which stay on the set cycle.
    let (colour, width) = (style.roles.assignment, style.canvas.controls.live_shape_line);
    for run in inside_runs(&picture.live) {
        let points: Vec<Point> = run.iter().map(|&[x, y]| layout.at(x, y)).collect();
        pictures.lines.extend(
            crate::controls::live_dashes(&points, style)
                .into_iter()
                .map(|(from, to)| Segment::with_width(from, to, colour, layout.area, width, min_px)),
        );
    }
    if full {
        pictures.over.extend(handle_marks(layout, value, picture, style));
    }
}

/// The parts of a curve, in unit places, that lie inside the plot's
/// height, 0 to 1. Each segment is cut where it crosses an edge, so a wave
/// that runs past the plot keeps its slope up to the edge and is not drawn
/// beyond it. Contiguous parts join into one run.
pub(crate) fn inside_runs(points: &[[f32; 2]]) -> Vec<Vec<[f32; 2]>> {
    let mut runs: Vec<Vec<[f32; 2]>> = Vec::new();
    let mut joined = false;
    for pair in points.windows(2) {
        let Some((from, to)) = clip_height(pair[0], pair[1]) else {
            joined = false;
            continue;
        };
        match runs.last_mut() {
            Some(run) if joined && run.last() == Some(&from) => run.push(to),
            _ => runs.push(vec![from, to]),
        }
        // A cut end leaves the plot, so the next part starts a new run.
        joined = to == pair[1];
    }
    runs
}

/// The part of the segment from `a` to `b` whose height is 0 to 1, or
/// `None` when it lies wholly outside.
fn clip_height(a: [f32; 2], b: [f32; 2]) -> Option<([f32; 2], [f32; 2])> {
    let (dy, (mut t0, mut t1)) = (b[1] - a[1], (0.0_f32, 1.0_f32));
    if dy == 0.0 {
        return (0.0..=1.0).contains(&a[1]).then_some((a, b));
    }
    // Where the segment meets height 0 and height 1, along it.
    let (low, high) = ((0.0 - a[1]) / dy, (1.0 - a[1]) / dy);
    let (enter, leave) = if low < high { (low, high) } else { (high, low) };
    t0 = t0.max(enter);
    t1 = t1.min(leave);
    if t0 > t1 {
        return None;
    }
    let at = |t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + dy * t];
    let from = if t0 == 0.0 { a } else { at(t0) };
    let to = if t1 == 1.0 { b } else { at(t1) };
    Some((from, to))
}

/// Each shown handle's mark.
pub(crate) fn handle_marks(layout: &FaceLayout, value: &FaceValue, picture: &WavePicture, style: &Style) -> Vec<Shape> {
    (0..value.handles.len())
        .filter_map(|handle| handle_mark(layout, value, picture, handle, style))
        .collect()
}

/// Handle `handle`'s mark: a level bar or an upright bar, in the value
/// colour. `None` for a handle not shown.
pub(crate) fn handle_mark(
    layout: &FaceLayout,
    value: &FaceValue,
    picture: &WavePicture,
    handle: usize,
    style: &Style,
) -> Option<Shape> {
    let place = value.handles.get(handle).filter(|place| place.shown)?;
    let [wide, high] = style.faces.handle.bar;
    let [wide, high] = match picture.marks.get(handle).copied().unwrap_or_default() {
        WaveMark::Level => [wide, high],
        WaveMark::Sideways => [high, wide],
        WaveMark::Both => return Some(super::handle_disc(layout.handle_rect(*place), style)),
    };
    let centre = handle_centre(layout, *place);
    let rect = Rect::new(
        Point::new(centre.x - wide * 0.5, centre.y - high * 0.5),
        Size::new(wide, high),
    );
    Some(Shape::new(
        rect,
        style.canvas.controls.handle_radius,
        style.roles.value,
        style.canvas.controls.handle_edge,
        style.canvas.controls.handle_edge_width,
    ))
}

#[cfg(test)]
mod tests;

/// A handle's centre on a waveform face: at its place on the axes, kept
/// half a handle bar's length inside the plot, so the Offset bar at the
/// left edge and the Amount bar at the right do not hang over the well's
/// edge (module-faces.md, Every handle stays inside the plot). The cycle
/// keeps its true places.
pub fn handle_centre(layout: &FaceLayout, place: HandlePlace) -> Point {
    let at = layout.at(place.x, place.y);
    let half = kudelma_style::DARK.faces.handle.bar[0] * 0.5;
    let plot = layout.plot;
    let inside = |value: f32, low: f32, high: f32| {
        if low + half <= high - half {
            value.clamp(low + half, high - half)
        } else {
            (low + high) * 0.5
        }
    };
    Point::new(
        inside(at.x, plot.x, plot.x + plot.width),
        inside(at.y, plot.y, plot.y + plot.height),
    )
}
