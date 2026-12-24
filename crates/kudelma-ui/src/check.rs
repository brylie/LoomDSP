//! The runtime's check box mark: the box beside a check box's label, off
//! or on (ui-layer.md, section 6, rule 11).
//!
//! The check box itself is a row with the `CheckBox` role. Keys, a click,
//! and a screen reader's Click reach it by that role, as for a switch
//! (`Activation::Switch` in the runtime), so the mark takes no key, step,
//! or press of its own. It only draws.

use crate::paint::{PanelStyle, Quad, Segment, TextPainter};
use kudelma_ui_core::{Color, Point, Rect};

/// Paints a check box's box in `bounds`: off, its edge; on, filled, with
/// a check mark on the fill (`PanelStyle::check`).
pub(crate) fn paint(on: &bool, bounds: Rect, _clip: Rect, painter: &mut dyn TextPainter, style: &PanelStyle) {
    let on = *on;
    let look = style.check;
    painter.quad(Quad {
        relief: Default::default(),
        angle: 0.0,
        rect: bounds,
        fill: if on { look.fill } else { Color::TRANSPARENT },
        border: if on { look.fill } else { look.edge },
        border_width: look.border,
        radius: look.radius,
    });
    if on {
        // A tick: down from the left, then up to the right.
        let at = |x: f32, y: f32| Point::new(bounds.x + x * bounds.width, bounds.y + y * bounds.height);
        let (start, low, end) = (at(0.24, 0.52), at(0.42, 0.70), at(0.76, 0.32));
        for (from, to) in [(start, low), (low, end)] {
            painter.segment(Segment {
                from,
                to,
                width: look.stroke,
                colour: look.mark,
            });
        }
    }
}

crate::widget::draws_only!(bool);

/// A mark for the tests that check every widget kind.
#[cfg(test)]
pub(crate) fn sample() -> bool {
    true
}
