//! A radio's round mark: a ring, with a dot inside it when its radio is
//! chosen (ui-layer.md, section 6, rule 9).
//!
//! The radio and its group are rows with roles; the keys, a click, and a
//! screen reader reach them, never the mark, so the mark only draws.

use crate::paint::{PanelStyle, Quad, TextPainter};
use loom_ui_core::{Color, Point, Rect, Size};

/// Paints a radio's mark in `bounds`: a ring, and a dot inside it when the
/// radio is `selected`.
pub(crate) fn paint(selected: &bool, bounds: Rect, _clip: Rect, painter: &mut dyn TextPainter, style: &PanelStyle) {
    painter.quad(Quad {
        angle: 0.0,
        rect: bounds,
        fill: Color::TRANSPARENT,
        border: style.mark,
        border_width: style.radio.ring,
        radius: bounds.width.min(bounds.height) / 2.0,
    });
    if *selected {
        let dot = style.radio.dot;
        let centre = Point::new(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0);
        painter.quad(Quad {
            angle: 0.0,
            rect: Rect::new(
                Point::new(centre.x - dot / 2.0, centre.y - dot / 2.0),
                Size::new(dot, dot),
            ),
            fill: style.mark,
            border: Color::TRANSPARENT,
            border_width: 0.0,
            radius: dot / 2.0,
        });
    }
}

crate::widget::draws_only!(bool);

/// A chosen radio's mark, for the tests that check every widget kind.
#[cfg(test)]
pub(crate) fn sample() -> bool {
    true
}
