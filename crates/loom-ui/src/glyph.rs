//! A drawn mark in two strokes: a select's V, or the tick before a chosen
//! option in its list. The select and its options take the keys and the
//! presses, so the mark only draws.

use crate::paint::{PanelStyle, Segment, TextPainter};
use loom_ui_core::{Color, Point, Rect};

/// A drawn mark: the select's, or a chosen option's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Glyph {
    /// The mark that says a select opens: a small V.
    Opens(Color),
    /// A tick before the chosen option in the list.
    Tick(Color),
}

/// Paints `glyph` in `bounds`, in two strokes.
pub(crate) fn paint(glyph: &Glyph, bounds: Rect, _clip: Rect, painter: &mut dyn TextPainter, style: &PanelStyle) {
    let at = |x: f32, y: f32| Point::new(bounds.x + x * bounds.width, bounds.y + y * bounds.height);
    let (points, colour) = match *glyph {
        Glyph::Opens(colour) => ([at(0.15, 0.35), at(0.5, 0.7), at(0.85, 0.35)], colour),
        Glyph::Tick(colour) => ([at(0.1, 0.55), at(0.4, 0.85), at(0.9, 0.2)], colour),
    };
    for (from, to) in [(points[0], points[1]), (points[1], points[2])] {
        painter.segment(Segment {
            from,
            to,
            width: style.check.stroke * 0.75,
            colour,
        });
    }
}

crate::widget::draws_only!(Glyph);

/// A tick, for the tests that check every widget kind.
#[cfg(test)]
pub(crate) fn sample() -> Glyph {
    Glyph::Tick(crate::draw::tests::PANEL.mark)
}
