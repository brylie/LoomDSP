//! Outputs in bands (panels.md, Beside the ports): a sunk band for each row
//! of a panel, a symbol for each output in it, and a dotted thread from the
//! row to its band, so repeated outputs need no number.

use crate::controls::sunk;
use crate::face::phase_ring::segment;
use crate::scene::{ModuleView, PortSymbol};
use kudelma_style::Style;
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Point, Rect, Size};

/// The points a thread is measured at, to place its dots evenly.
const THREAD_STEPS: usize = 48;

/// What a tile's output bands draw: the bands, their threads, and the
/// symbols. Empty for a tile with a plain output column.
pub(crate) fn shapes(module: &ModuleView, style: &Style) -> Vec<Shape> {
    let mut shapes = Vec::new();
    for (band, [from, to]) in module.bands() {
        shapes.push(sunk(band, style.canvas.controls.display_radius, style));
        let side = style.canvas.bands.line;
        let colour = style.surfaces.control_edge;
        shapes.extend(thread_dots(from, to, style.canvas.bands.dots).into_iter().map(|at| {
            let dot = Rect::new(Point::new(at.x - side * 0.5, at.y - side * 0.5), Size::new(side, side));
            Shape::new(dot, side * 0.5, colour, colour, 0.0)
        }));
    }
    let side = style.canvas.bands.symbol;
    for index in 0..module.outputs.len() {
        if let Some(symbol) = module.port_symbol(index) {
            let row = module.port_row(true, index);
            let label_end = row.x + row.width - module.label_start(true, index);
            let middle = Point::new(label_end - side * 0.5, row.center_y());
            shapes.extend(port_symbol(symbol, middle, style));
        }
    }
    shapes
}

/// The dots of the thread from `from` to `to`, `spacing` apart along it: a
/// curve that leaves and arrives level, the same from both ends.
fn thread_dots(from: Point, to: Point, spacing: f32) -> Vec<Point> {
    let bend = (to.x - from.x) * 0.55;
    let (near, far) = (Point::new(from.x + bend, from.y), Point::new(to.x - bend, to.y));
    let at = |t: f32| {
        let u = 1.0 - t;
        let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
        Point::new(
            a * from.x + b * near.x + c * far.x + d * to.x,
            a * from.y + b * near.y + c * far.y + d * to.y,
        )
    };
    let points: Vec<Point> = (0..=THREAD_STEPS).map(|i| at(i as f32 / THREAD_STEPS as f32)).collect();
    let lengths: Vec<f32> = points
        .windows(2)
        .map(|ends| (ends[1].x - ends[0].x).hypot(ends[1].y - ends[0].y))
        .collect();
    let total: f32 = lengths.iter().sum();
    // Whole gaps, so a dot stands at each end and the two halves mirror.
    let gaps = (total / spacing).round().max(1.0);
    let step = total / gaps;
    let mut dots = vec![from];
    let (mut walked, mut next) = (0.0, step);
    for (ends, length) in points.windows(2).zip(&lengths) {
        while next <= walked + length && dots.len() < gaps as usize {
            let t = (next - walked) / length.max(f32::EPSILON);
            dots.push(Point::new(
                ends[0].x + (ends[1].x - ends[0].x) * t,
                ends[0].y + (ends[1].y - ends[0].y) * t,
            ));
            next += step;
        }
        walked += length;
    }
    dots.push(to);
    dots
}

/// The lines of `symbol` in a square about `middle`.
fn port_symbol(symbol: PortSymbol, middle: Point, style: &Style) -> Vec<Shape> {
    let side = style.canvas.bands.symbol;
    let at = |[x, y]: [f32; 2]| Point::new(middle.x + (x - 0.5) * side, middle.y + (y - 0.5) * side);
    let (lines, width): (&[&[[f32; 2]]], f32) = match symbol {
        PortSymbol::Gate => (
            &[&[
                [0.1, 0.75],
                [0.3, 0.75],
                [0.3, 0.25],
                [0.7, 0.25],
                [0.7, 0.75],
                [0.9, 0.75],
            ]],
            1.0,
        ),
        PortSymbol::Value => (
            &[
                &[[0.2, 0.8], [0.2, 0.6]],
                &[[0.5, 0.8], [0.5, 0.2]],
                &[[0.8, 0.8], [0.8, 0.4]],
            ],
            1.5,
        ),
        PortSymbol::Accent => (&[&[[0.2, 0.25], [0.8, 0.5], [0.2, 0.75]]], 1.0),
    };
    let (width, colour) = (style.canvas.bands.line * width, style.canvas.port_label);
    lines
        .iter()
        .flat_map(|points| points.windows(2))
        .map(|ends| segment(at(ends[0]), at(ends[1]), width, colour))
        .collect()
}

#[cfg(test)]
mod tests;
