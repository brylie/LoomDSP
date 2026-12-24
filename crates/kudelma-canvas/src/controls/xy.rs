//! The XY pad's geometry: its square, its point, and the modulation bar
//! along each axis's edge (panel-widgets.md, XY pad).

use super::{BAR_REACH_ACROSS, BAR_REACH_ALONG, MIN_THROW};
use crate::input::ControlPart;
use kudelma_style::Style;
use kudelma_ui_core::{Point, Rect, Size};

pub fn xy_area(rect: Rect, style: &Style) -> Rect {
    // The room beside and under the square: its bars, or the focus ring
    // round them where that reaches further, so the ring stays in the cell.
    let controls = &style.canvas.controls;
    let ring = controls.xy_bar * 0.5 + style.chrome.focus.width;
    let away = controls.xy_bar_away + controls.xy_bar.max(ring);
    let inset = style.canvas.controls.xy_inset;
    let side = (rect.height - away - inset).min(rect.width - 2.0 * away);
    Rect::new(
        Point::new(rect.center_x() - side * 0.5, rect.y + inset),
        Size::new(side, side),
    )
}

/// The world point of the pad's point at these positions: `x` grows to the
/// right, and `y` grows upward.
pub(crate) fn xy_point(area: Rect, x: f32, y: f32) -> Point {
    Point::new(area.x + area.width * x, area.y + area.height * (1.0 - y))
}

/// The positions of a world point on the pad, inside its square.
pub(crate) fn xy_position(area: Rect, world: Point) -> (f32, f32) {
    (
        ((world.x - area.x) / area.width).clamp(0.0, 1.0),
        (1.0 - (world.y - area.y) / area.height).clamp(0.0, 1.0),
    )
}

/// The modulation bar of one axis, from position `low` to `high`: along the
/// bottom edge for `x`, and along the left edge for `y`.
pub(super) fn xy_bar(area: Rect, part: ControlPart, low: f32, high: f32, style: &Style) -> Rect {
    let width = style.canvas.controls.xy_bar;
    if part == ControlPart::Second {
        Rect::new(
            Point::new(
                area.x - style.canvas.controls.xy_bar_away - width * 0.5,
                area.y + area.height * (1.0 - high),
            ),
            Size::new(width, area.height * (high - low)),
        )
    } else {
        Rect::new(
            Point::new(
                area.x + area.width * low,
                area.y + area.height + style.canvas.controls.xy_bar_away - width * 0.5,
            ),
            Size::new(area.width * (high - low), width),
        )
    }
}

/// The point at position `t` on one axis's bar. With `t` at 0.5, tests and
/// scripts press here to drag depth.
pub fn xy_edge_point(area: Rect, part: ControlPart, t: f32, style: &Style) -> Point {
    if part == ControlPart::Second {
        Point::new(
            area.x - style.canvas.controls.xy_bar_away,
            area.y + area.height * (1.0 - t),
        )
    } else {
        Point::new(
            area.x + area.width * t,
            area.y + area.height + style.canvas.controls.xy_bar_away,
        )
    }
}

/// The axis whose modulation bar, or its place, is under `world`. There a
/// drag changes depth, not the value.
pub(crate) fn xy_bar_at(area: Rect, world: Point, style: &Style) -> Option<ControlPart> {
    let beside = |distance: f32| {
        let away = style.canvas.controls.xy_bar_away;
        (away - BAR_REACH_ACROSS..=away + BAR_REACH_ACROSS).contains(&distance)
    };
    let along_x = area.x - BAR_REACH_ALONG <= world.x && world.x <= area.x + area.width + BAR_REACH_ALONG;
    let along_y = area.y - BAR_REACH_ALONG <= world.y && world.y <= area.y + area.height + BAR_REACH_ALONG;
    if along_x && beside(world.y - (area.y + area.height)) {
        Some(ControlPart::Main)
    } else if along_y && beside(area.x - world.x) {
        Some(ControlPart::Second)
    } else {
        None
    }
}

/// The axis whose edge is nearest `world`: the bottom edge for `x`, and the
/// left edge for `y`. A dropped cable goes to it (panel-widgets.md, XY pad).
pub(crate) fn xy_nearest_edge(area: Rect, world: Point) -> ControlPart {
    let bottom = (area.y + area.height - world.y).abs();
    let left = (world.x - area.x).abs();
    if bottom <= left {
        ControlPart::Main
    } else {
        ControlPart::Second
    }
}

/// The outline that shows which edge takes a dropped cable.
pub(crate) fn xy_edge_ring(area: Rect, part: ControlPart, style: &Style) -> Rect {
    xy_bar(area, part, 0.0, 1.0, style).expand(1.5)
}

/// How many screen pixels make an XY pad's full range: its square on screen,
/// and at least 200 pixels, as for a fader.
pub(crate) fn xy_throw(area: Rect, zoom: f32) -> f32 {
    (area.width * zoom).max(MIN_THROW)
}
