//! The sweep face (module-faces.md, The sweep face): a frequency that moves
//! from a start to an end, time across and frequency up on a logarithmic
//! axis. The app gives the path as the face's one curve; the dot is live,
//! drawn by the overlay as a contour's is.

use super::taps::Side;
use super::{FaceLayout, FaceValue, HandlePlace, Picture};
use crate::trace::Segment;
use kudelma_style::{DARK, SignalRole, Style};
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point, Rect, Size};

/// The space between the axis's labels and the plot.
const LABEL_GAP: f32 = DARK.chrome.space.gap;

/// What a sweep face draws beyond its path.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SweepPicture {
    /// The path of the curve not chosen.
    pub other: Vec<[f32; 2]>,
    /// The axis's lines: what each says and its height, from 0 to 1.
    pub lines: Vec<(String, f32)>,
    /// The path at the modulated values, dashed over the set one in the
    /// assignment colour; empty while it lies on it.
    pub live: Vec<[f32; 2]>,
}

/// The width kept left of the plot for the axis's labels, "100" the widest.
pub(crate) fn label_column() -> f32 {
    crate::scene::text_width("100", crate::tile_text::LABEL_SIZE) + LABEL_GAP
}

/// A bar's centre: half its length inside the plot, so its outer end meets
/// the end of the path, and exactly at its frequency's height. The plot
/// already keeps the handle margin above and below, so a bar at either end of
/// the range fits.
pub fn handle_centre(layout: &FaceLayout, place: HandlePlace) -> Point {
    let half = (DARK.faces.handle.bar[0] * 0.5).min(layout.plot.width * 0.5);
    let at = layout.at(place.x, place.y);
    let (left, right) = (layout.plot.x + half, layout.plot.x + layout.plot.width - half);
    Point::new(at.x.max(left).min(right), at.y)
}

/// The still picture: the axis's lines, the path not chosen, the path, and
/// the path at the modulated values, with the handles on top at the Full
/// step. The labels are the tile's words ([`labels`]).
pub(crate) fn build(
    layout: &FaceLayout,
    value: &FaceValue,
    picture: &SweepPicture,
    full: bool,
    style: &Style,
    out: &mut Picture<'_>,
) {
    let plot = layout.plot;
    let grid = style.faces.grid_width;
    for (_, height) in &picture.lines {
        out.shapes.push(Shape::new(
            Rect::new(
                Point::new(plot.x, layout.at(0.0, *height).y - grid * 0.5),
                Size::new(plot.width, grid),
            ),
            0.0,
            style.faces.grid,
            Color::TRANSPARENT,
            0.0,
        ));
    }
    let min_px = style.canvas.trace.min_px;
    let thin = style.canvas.controls.live_shape_line;
    let mut draw = |line: &[[f32; 2]], colour: Color, width: f32, dashed: bool| {
        let points: Vec<Point> = line.iter().map(|&[x, y]| layout.at(x, y)).collect();
        let pieces = if dashed {
            crate::controls::live_dashes(&points, style)
        } else {
            points.windows(2).map(|pair| (pair[0], pair[1])).collect()
        };
        out.lines.extend(
            pieces
                .into_iter()
                .map(|(from, to)| Segment::with_width(from, to, colour, layout.area, width, min_px)),
        );
    };
    draw(&picture.other, style.trace_faint(SignalRole::Audio), thin, false);
    for curve in &value.curves {
        draw(
            &curve.points,
            style.signal(SignalRole::Audio),
            style.faces.curve.width,
            false,
        );
    }
    draw(&picture.live, style.roles.assignment, thin, true);
    if full {
        out.over.extend(super::handle_marks(layout, value, style));
    }
}

/// The axis's labels, each right of its text's end and level with its line.
pub fn labels<'a>(layout: &FaceLayout, picture: &'a SweepPicture) -> Vec<(&'a str, Point, Side)> {
    let x = layout.plot.x - LABEL_GAP;
    let place = |height: f32| Point::new(x, layout.at(0.0, height).y);
    let lines = picture.lines.iter();
    lines
        .map(|(text, height)| (text.as_str(), place(*height), Side::End))
        .collect()
}

#[cfg(test)]
mod tests;
