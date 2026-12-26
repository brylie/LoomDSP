//! The overlay's marks drawn as plain boxes: rings, strokes, and dashed
//! outlines (visual-system.md, Selection and focus, and Marks on controls).
//! Every width here is given in world units by its caller, from a token in
//! screen pixels over the zoom, so a mark keeps its width on screen at every
//! zoom. A dash is a box of its own, so no new shader stage runs.

use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point, Rect, Size};

/// A box with no fill and a `width` border in `colour`, drawn inside
/// `rect`: a ring whose outer edge is `rect`.
pub(in crate::input) fn ring(rect: Rect, radius: f32, width: f32, colour: Color) -> Shape {
    Shape::new(rect, radius, Color::TRANSPARENT, colour, width)
}

/// A straight stroke `width` wide from `from` to `to`: a box turned to the
/// line's angle about its centre.
pub(in crate::input) fn stroke(from: Point, to: Point, width: f32, colour: Color) -> Shape {
    let delta = to - from;
    let length = delta.x.hypot(delta.y);
    let centre = Point::new((from.x + to.x) * 0.5, (from.y + to.y) * 0.5);
    let rect = Rect::new(
        Point::new(centre.x - length * 0.5, centre.y - width * 0.5),
        Size::new(length, width),
    );
    Shape::new(rect, 0.0, colour, Color::TRANSPARENT, 0.0).turned(delta.y.atan2(delta.x))
}

/// A dashed outline `width` wide drawn inside `rect`, along its four edges:
/// `dash` on and `gap` off, from each corner, each dash a box of its own.
pub(in crate::input) fn dashed(rect: Rect, width: f32, dash: f32, gap: f32, colour: Color) -> Vec<Shape> {
    let mut dashes = Vec::new();
    if dash <= 0.0 || width <= 0.0 {
        return dashes;
    }
    let step = dash + gap.max(0.0);
    let mut run = |start: Point, along: (f32, f32), length: f32| {
        let mut at = 0.0;
        while at < length {
            let piece = dash.min(length - at);
            let origin = Point::new(start.x + along.0 * at, start.y + along.1 * at);
            let size = if along.0 != 0.0 {
                Size::new(piece, width)
            } else {
                Size::new(width, piece)
            };
            dashes.push(Shape::new(
                Rect::new(origin, size),
                0.0,
                colour,
                Color::TRANSPARENT,
                0.0,
            ));
            at += step;
        }
    };
    let (left, top) = (rect.x, rect.y);
    let (right, bottom) = (rect.x + rect.width - width, rect.y + rect.height - width);
    run(Point::new(left, top), (1.0, 0.0), rect.width);
    run(Point::new(left, bottom), (1.0, 0.0), rect.width);
    run(Point::new(left, top), (0.0, 1.0), rect.height);
    run(Point::new(right, top), (0.0, 1.0), rect.height);
    dashes
}

#[cfg(test)]
mod tests;
