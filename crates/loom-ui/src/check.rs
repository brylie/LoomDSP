//! The runtime's check box mark: the box beside a check box's label, off
//! or on (ui-layer.md, section 6, rule 11).
//!
//! The check box itself is a row with the `CheckBox` role. Keys, a click,
//! and a screen reader's Click reach it by that role, as for a switch
//! (`Activation::Switch` in the runtime), so the mark takes no key, step,
//! or press of its own. It only draws.

use crate::paint::{PanelStyle, Quad, Segment, TextPainter};
use crate::widget::Cx;
use loom_ui_core::{Color, Key, Modifiers, Point, Rect};

/// Paints a check box's box in `bounds`: off, its edge; on, filled, with
/// a check mark on the fill (`PanelStyle::check`).
pub(crate) fn paint(on: &bool, bounds: Rect, painter: &mut dyn TextPainter, style: &PanelStyle) {
    let on = *on;
    let look = style.check;
    painter.quad(Quad {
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

/// Takes no key: the check box row's role does (see the module docs).
pub(crate) fn key(_on: &bool, _cx: &mut Cx<'_>, _key: Key, _modifiers: Modifiers) -> bool {
    false
}

/// Takes no Increment or Decrement: a check box has none.
pub(crate) fn step(_on: &bool, _cx: &mut Cx<'_>, _up: bool) -> bool {
    false
}

/// Takes no press: a press on the check box row is a click, by its role.
pub(crate) fn press(_on: &bool, _cx: &mut Cx<'_>, _bounds: Rect, _point: Point) -> bool {
    false
}

/// False: a press on the mark is the check box row's click, so a drag
/// source around it may still start its drag.
pub(crate) fn grabs(_on: &bool) -> bool {
    false
}

/// A mark for the tests that check every widget kind.
#[cfg(test)]
pub(crate) fn sample() -> bool {
    true
}
