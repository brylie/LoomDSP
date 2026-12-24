//! An icon: one of the host's vector drawings, in one colour
//! (ui-layer.md, section 8, rule 11). The element around it takes the keys
//! and presses, so the icon only draws. Its look, `IconLook`, is part of
//! the public API, so it stays in `element.rs`.

use crate::element::IconLook;
use crate::paint::{IconRun, PanelStyle, TextPainter};
use kudelma_ui_core::Rect;

/// Paints the icon to fill `bounds`, cut to `clip`.
pub(crate) fn paint(look: &IconLook, bounds: Rect, clip: Rect, painter: &mut dyn TextPainter, _style: &PanelStyle) {
    painter.icon(&IconRun {
        icon: look.icon,
        grid: look.grid,
        rect: bounds,
        stroke: look.stroke,
        colour: look.colour,
        clip,
    });
}

crate::widget::draws_only!(IconLook);

/// A diagonal line, for the tests that check every widget kind.
#[cfg(test)]
pub(crate) fn sample() -> IconLook {
    IconLook {
        icon: crate::paint::VectorIcon {
            stroke: "M2 2L22 22",
            fill: "",
        },
        grid: 24.0,
        stroke: 1.5,
        colour: crate::draw::tests::PANEL.mark,
    }
}
