//! The curve widget's picture (panel-widgets.md, Curve): where a curve's
//! points and line lie in its widget, and the shapes and line pieces that
//! draw them. The geometry takes a rectangle, not a tile, so the editor host
//! and pointer code can place a curve anywhere with the same mapping.

use crate::scene::GRID;
use crate::stats::{Counter, count};
use crate::trace::Segment;
use loom_style::Style;
use loom_ui::paint::Shape;
use loom_ui_core::{Point, Rect, Size};

/// A curve widget on a panel: what stays the same while the panel does.
#[derive(Debug, Clone, PartialEq)]
pub struct CurveView {
    /// Width and height in grid units.
    pub size: (u8, u8),
    /// What `x` means, in plain lowercase words, for hover text and a
    /// screen reader ("time").
    pub x_word: String,
    /// What `y` means, in the same form ("level").
    pub y_word: String,
}

/// What a curve shows now. Both axes run from 0 to 1, with `y` up. The app
/// reads the curve, so the canvas needs no knowledge of how a bend shapes a
/// segment: it draws the line it is given.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CurveData {
    /// The points, left to right, as `[x, y]`.
    pub points: Vec<[f32; 2]>,
    /// The line through them, each segment sampled along its bend, as
    /// `[x, y]`. Two points at one `x` give an upright piece: a jump.
    pub line: Vec<[f32; 2]>,
    /// What a screen reader and the hover text say of it, in its axis
    /// words: a summary, then its points when there are few.
    pub words: String,
}

/// Where a curve lies in its widget's rectangle: the plot, a box above the
/// caption row, and the area inside it where `x` and `y` from 0 to 1 fall,
/// inset by half a point and a preview's margin, so a point at an edge is
/// drawn whole and clear of the box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurveLayout {
    plot: Rect,
    area: Rect,
}

impl CurveLayout {
    /// The layout of a curve widget at `rect`, in world units.
    pub fn new(rect: Rect, style: &Style) -> Self {
        let [side, top] = style.canvas.controls.plot_inset;
        let plot = Rect::new(
            Point::new(rect.x + side, rect.y + top),
            Size::new(
                (rect.width - 2.0 * side).max(0.0),
                (rect.height - GRID - top - side).max(0.0),
            ),
        );
        Self::in_plot(plot, style)
    }

    /// The layout of a curve that fills `plot`, with no caption row: the
    /// form a larger view takes.
    pub fn in_plot(plot: Rect, style: &Style) -> Self {
        let controls = &style.canvas.controls;
        let inset = (controls.curve_point * 0.5 + controls.edge + controls.preview_inset)
            .min(plot.width * 0.5)
            .min(plot.height * 0.5);
        let area = Rect::new(
            Point::new(plot.x + inset, plot.y + inset),
            Size::new(plot.width - 2.0 * inset, plot.height - 2.0 * inset),
        );
        Self { plot, area }
    }

    /// The box the curve draws in.
    pub fn plot(&self) -> Rect {
        self.plot
    }

    /// The world point of curve place `at`, `[x, y]` from 0 to 1.
    pub fn to_world(&self, at: [f32; 2]) -> Point {
        Point::new(
            self.area.x + self.area.width * at[0],
            self.area.y + self.area.height * (1.0 - at[1]),
        )
    }

    /// The curve place of world point `point`, held to 0 to 1 on each axis.
    pub fn to_curve(&self, point: Point) -> [f32; 2] {
        let along = |offset: f32, length: f32| {
            if length > 0.0 {
                (offset / length).clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        [
            along(point.x - self.area.x, self.area.width),
            1.0 - along(point.y - self.area.y, self.area.height),
        ]
    }
}

/// One curve's picture: its box and its points as shapes, its line as
/// pieces drawn like a scope trace, so the line stays smooth at every zoom.
#[derive(Debug, Clone, Default)]
pub(crate) struct CurvePicture {
    /// The box, then a dot on each point.
    pub shapes: Vec<Shape>,
    /// The line through the points.
    pub lines: Vec<Segment>,
}

impl CurvePicture {
    /// How many shapes and pieces it holds: what the frame budget counts.
    pub fn len(&self) -> usize {
        self.shapes.len() + self.lines.len()
    }
}

/// The picture of `data` at `layout`: a box as a display's, the line in
/// text colour, and a dot of the same colour on each point, while the
/// points lie at least `curve_point_room` apart across on average. Closer,
/// the dots would merge, and the line shows alone.
pub(crate) fn curve_picture(data: &CurveData, layout: &CurveLayout, style: &Style) -> CurvePicture {
    count(Counter::DataBuilds);
    let controls = &style.canvas.controls;
    let plot = layout.plot();
    let mut shapes = vec![Shape::new(
        plot,
        controls.display_radius,
        style.surfaces.tile,
        style.surfaces.tile_edge,
        controls.edge,
    )];
    let colour = style.surfaces.text;
    let (width, min_px) = (controls.curve_line, style.canvas.trace.min_px);
    let lines = data
        .line
        .windows(2)
        .map(|pair| {
            let (from, to) = (layout.to_world(pair[0]), layout.to_world(pair[1]));
            Segment::with_width(from, to, colour, plot, width, min_px)
        })
        .collect();
    let side = controls.curve_point;
    let gaps = data.points.len().saturating_sub(1).max(1) as f32;
    let roomy = layout.area.width / gaps >= controls.curve_point_room;
    shapes.extend(data.points.iter().filter(|_| roomy).map(|&at| {
        let centre = layout.to_world(at);
        let dot = Rect::new(
            Point::new(centre.x - side * 0.5, centre.y - side * 0.5),
            Size::new(side, side),
        );
        Shape::new(dot, side * 0.5, colour, colour, 0.0)
    }));
    CurvePicture { shapes, lines }
}

#[cfg(test)]
mod tests;
