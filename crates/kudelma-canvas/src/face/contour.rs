//! A contour face: the shape a gate starts, with handles on its corners and
//! a white dot where each playing voice is (module-faces.md, The contour
//! form, One voice). The app lays the shape out and gives its points as the
//! face's one curve; the dots are live, drawn by the overlay.

use super::{FaceLayout, FaceValue, Picture};
use crate::trace::Segment;
use kudelma_style::{SignalRole, Style};
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point, Rect, Size};

/// What a contour face draws beyond its curve: the colour of its line,
/// and which handle is a level.
#[derive(Debug, Clone, PartialEq)]
pub struct ContourPicture {
    /// The signal colour of the module's output, which the line takes.
    pub signal: SignalRole,
    /// The level handle, which moves only up and down: drawn as a short
    /// bar, where each time handle is round (module-faces.md, The contour
    /// form, The handles).
    pub bar: Option<usize>,
    /// The shape at the values the module plays now, while a parameter is
    /// modulated, on the set shape's axis: drawn dashed over the solid
    /// line. Empty draws none (module-faces.md, The contour form, A
    /// modulated parameter).
    pub live: Vec<[f32; 2]>,
}

impl Default for ContourPicture {
    fn default() -> Self {
        Self {
            signal: SignalRole::Modulation,
            bar: None,
            live: Vec::new(),
        }
    }
}

/// The most dots a contour face draws; past them it says "+N"
/// (module-faces.md, One voice).
pub const CONTOUR_DOTS: usize = 8;

/// Where the contour's voices are now, which the overlay draws, so that a
/// playing note builds no tile again (module-faces.md, The contour form,
/// Drawing). A fixed list, so it stays a copy.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ContourLive {
    /// A dot for each of the first [`CONTOUR_DOTS`] playing voices, `[x, y]`
    /// on the axes from 0 to 1, in voice order, then `None`. An idle voice
    /// has no dot and takes no place.
    pub dots: [Option<[f32; 2]>; CONTOUR_DOTS],
    /// How many voices play past the dots, said as "+N".
    pub more: usize,
    /// True when the dots come from every voice; false when the module
    /// publishes voice 1 only, whose one dot is labelled "voice 1".
    pub every_voice: bool,
}

impl ContourLive {
    /// True when any voice has a dot.
    pub fn any(&self) -> bool {
        self.dots.iter().any(Option::is_some)
    }
}

/// The still picture: a baseline at 0 in the grid colour, the shape in its
/// signal colour, and the handles over it at the Full step.
pub(crate) fn build(
    layout: &FaceLayout,
    value: &FaceValue,
    picture: &ContourPicture,
    full: bool,
    style: &Style,
    pictures: &mut Picture<'_>,
) {
    let plot = layout.plot;
    let width = style.faces.grid_width;
    let floor = layout.at(0.0, 0.0).y;
    pictures.shapes.push(Shape::new(
        Rect::new(Point::new(plot.x, floor - width * 0.5), Size::new(plot.width, width)),
        0.0,
        style.faces.grid,
        Color::TRANSPARENT,
        0.0,
    ));
    let colour = style.signal(picture.signal);
    let (line, min_px) = (style.faces.curve.width, style.canvas.trace.min_px);
    // While a drag holds the axis, the shape can run past the plot's right
    // edge. It is cut where it crosses the edge, keeping its slope, and its
    // last stretch fades out, so it reads as going on (module-faces.md, The
    // contour form, The axis holds still during a drag).
    let fade = style.faces.curve.fade.min(plot.width);
    let over = value.curves.iter().any(|curve| curve.points.iter().any(|p| p[0] > 1.0));
    for curve in &value.curves {
        let points = cut_at_edge(&curve.points);
        let points: Vec<Point> = points.iter().map(|&[x, y]| layout.at(x, y)).collect();
        for pair in points.windows(2) {
            for (a, b) in faded(pair[0], pair[1], plot.x + plot.width, if over { fade } else { 0.0 }) {
                let shade = 1.0 - ((a.x + b.x) * 0.5 - (plot.x + plot.width - fade)).max(0.0) / fade.max(1.0);
                let colour = if over {
                    colour.faded(shade.clamp(0.0, 1.0))
                } else {
                    colour
                };
                pictures
                    .lines
                    .push(Segment::with_width(a, b, colour, layout.area, line, min_px));
            }
        }
    }
    // The shape at the modulated values: a thin dashed line in the
    // assignment colour, as a shape preview's live shape, under the
    // handles, which stay on the set shape where the hand is.
    if !picture.live.is_empty() {
        let points: Vec<Point> = cut_at_edge(&picture.live)
            .iter()
            .map(|&[x, y]| layout.at(x, y))
            .collect();
        let controls = &style.canvas.controls;
        let (colour, width) = (style.roles.assignment, controls.live_shape_line);
        pictures.lines.extend(
            crate::controls::live_dashes(&points, style)
                .into_iter()
                .map(|(from, to)| Segment::with_width(from, to, colour, layout.area, width, min_px)),
        );
    }
    if full {
        pictures.over.extend(handle_discs(layout, value, picture, style));
        // A handle past the edge stays at it, with an arrow that says the
        // shape goes on.
        for place in value.handles.iter().filter(|place| place.shown && place.x > 1.0) {
            let rect = layout.handle_rect(*place);
            let base = style.canvas.controls.arrow[0];
            let at = Point::new(rect.x - base, rect.center_y());
            pictures.over.extend(crate::controls::triangle(
                at,
                crate::controls::Pointing::Right,
                base,
                style,
            ));
        }
    }
}

/// Where the corner words stand: the middle of the title band, or of the
/// face's top row when it has no band.
pub fn words_place(layout: &FaceLayout) -> Point {
    let band = match layout.archetype {
        super::Archetype::Contour { band } => f32::from(band.max(1)) * kudelma_style::tile::GRID,
        _ => kudelma_style::tile::GRID,
    };
    Point::new(layout.area.center_x(), layout.area.y + band * 0.5)
}

/// The points of a shape up to x = 1, with the point where it crosses 1 in
/// place of the ones past it.
pub(crate) fn cut_at_edge(points: &[[f32; 2]]) -> Vec<[f32; 2]> {
    cut_at(points, 1.0)
}

/// The points of a shape up to x = `limit`, with the point where it crosses
/// `limit` in place of the ones past it.
pub(crate) fn cut_at(points: &[[f32; 2]], limit: f32) -> Vec<[f32; 2]> {
    let mut out = Vec::with_capacity(points.len());
    for (i, &p) in points.iter().enumerate() {
        if p[0] <= limit {
            out.push(p);
            continue;
        }
        if let Some(&q) = i.checked_sub(1).and_then(|j| points.get(j))
            && q[0] < limit
        {
            let t = (limit - q[0]) / (p[0] - q[0]);
            out.push([limit, q[1] + (p[1] - q[1]) * t]);
        }
        break;
    }
    out
}

/// Where a thickened line stops: at the plot's edge, or where the fade
/// starts when the shape runs past the edge, so the fade shows under it.
pub(crate) fn emphasis_limit(layout: &FaceLayout, points: &[[f32; 2]], style: &Style) -> f32 {
    if points.iter().any(|p| p[0] > 1.0) && layout.plot.width > 0.0 {
        1.0 - style.faces.curve.fade.min(layout.plot.width) / layout.plot.width
    } else {
        1.0
    }
}

/// A segment split at the start of the fade, so the stretch inside it can
/// take its own shade. One piece when there is no fade.
fn faded(a: Point, b: Point, edge: f32, fade: f32) -> Vec<(Point, Point)> {
    let start = edge - fade;
    if fade <= 0.0 || b.x <= start || a.x >= start || (b.x - a.x).abs() < f32::EPSILON {
        return vec![(a, b)];
    }
    let t = (start - a.x) / (b.x - a.x);
    let mid = Point::new(start, a.y + (b.y - a.y) * t);
    let mut pieces = vec![(a, mid)];
    // The fading stretch in short steps, so the shade falls smoothly.
    let steps = 6;
    for k in 0..steps {
        let (t0, t1) = (k as f32 / steps as f32, (k + 1) as f32 / steps as f32);
        let p = |t: f32| Point::new(mid.x + (b.x - mid.x) * t, mid.y + (b.y - mid.y) * t);
        pieces.push((p(t0), p(t1)));
    }
    pieces
}

/// Each shown handle's disc, with no line under it: a contour's corners
/// are the shape's own.
pub(crate) fn handle_discs(
    layout: &FaceLayout,
    value: &FaceValue,
    picture: &ContourPicture,
    style: &Style,
) -> Vec<Shape> {
    (0..value.handles.len())
        .filter_map(|handle| handle_mark(layout, value, picture, handle, style))
        .collect()
}

/// Handle `handle`'s mark: a disc for a time, a short bar for the level.
/// `None` for a handle not shown.
pub(crate) fn handle_mark(
    layout: &FaceLayout,
    value: &FaceValue,
    picture: &ContourPicture,
    handle: usize,
    style: &Style,
) -> Option<Shape> {
    let place = value.handles.get(handle).filter(|place| place.shown)?;
    if picture.bar != Some(handle) {
        return Some(super::handle_disc(layout.handle_rect(*place), style));
    }
    let [wide, high] = style.faces.handle.bar;
    let centre = layout.handle_centre(*place);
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

/// The live marks: a white dot where each voice is, ringed in the well's
/// colour so it reads over the line, a handle, and another dot. A later
/// voice draws over an earlier one.
pub(crate) fn marks(layout: &FaceLayout, live: &ContourLive, style: &Style) -> Vec<Shape> {
    let size = style.faces.contour.dot;
    live.dots
        .iter()
        .flatten()
        .map(|&[x, y]| {
            let centre = layout.at(x, y);
            Shape::new(
                Rect::new(
                    Point::new(centre.x - size * 0.5, centre.y - size * 0.5),
                    Size::new(size, size),
                ),
                size * 0.5,
                style.faces.now,
                style.surfaces.face_well,
                style.faces.contour.dot_edge,
            )
        })
        .collect()
}

/// The words at the face's top right: "+N" past the dots, or "voice 1"
/// while a module that publishes one voice plays more (module-faces.md,
/// One voice).
pub fn corner_words(live: &ContourLive, voices: usize) -> Option<String> {
    if live.every_voice {
        (live.more > 0).then(|| format!("+{}", live.more))
    } else {
        (voices > 1 && live.any()).then(|| super::number_line::VOICE_ONE.to_string())
    }
}

#[cfg(test)]
mod tests;
