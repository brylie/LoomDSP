//! A drawing: boxes the app places by hand, from the element's top left
//! corner, such as a small chart. The element around it takes the keys and
//! presses, so the drawing only draws.

use crate::paint::{PanelStyle, Quad, TextPainter};
use kudelma_ui_core::Rect;

/// Paints each box, moved to the element's place at `bounds`.
pub(crate) fn paint(quads: &Vec<Quad>, bounds: Rect, _clip: Rect, painter: &mut dyn TextPainter, _style: &PanelStyle) {
    for quad in quads {
        let mut quad = *quad;
        quad.rect.x += bounds.x;
        quad.rect.y += bounds.y;
        painter.quad(quad);
    }
}

crate::widget::draws_only!(Vec<Quad>);

/// Two boxes, for the tests that check every widget kind.
#[cfg(test)]
pub(crate) fn sample() -> Vec<Quad> {
    use kudelma_ui_core::{Point, Size};
    [(0.0, 4.0), (20.0, 10.0)]
        .into_iter()
        .map(|(x, height)| {
            Quad::filled(
                Rect::new(Point::new(x, 24.0 - height), Size::new(16.0, height)),
                crate::draw::tests::PANEL.mark,
                0.0,
            )
        })
        .collect()
}
