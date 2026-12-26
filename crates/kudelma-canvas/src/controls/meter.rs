//! A meter bar's fill (panels.md, Meter widget; panel-widgets.md, Meter on
//! a display value).
//!
//! A level, on an output, takes the decibel zones: green, then amber, then
//! red near full scale, where red means a fault. Any other value, such as a
//! dynamics module's gain reduction, takes one neutral fill with no zones,
//! because a deep reduction is normal work and not a fault.

use super::{GRID, circle};
use kudelma_style::{MeterZone, Style};
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point, Rect, Size};

/// Meter level, from 0 to 1, for a decibel value (-60 dB to 0 dB).
pub(crate) fn level_of_db(db: f32) -> f32 {
    (db + 60.0) / 60.0
}

/// Green below -12 dB, amber up to -3 dB, red above (panels.md, Meter
/// widget).
pub(crate) fn meter_colour(level: f32, style: &Style) -> Color {
    let zone = if level < level_of_db(-12.0) {
        MeterZone::Low
    } else if level < level_of_db(-3.0) {
        MeterZone::Middle
    } else {
        MeterZone::High
    };
    style.meter(zone)
}

/// A meter bar's fill at `level`: the decibel zones for a level on an
/// output, and the neutral fill for any other value, which is not a level.
pub(crate) fn meter_fill(level: f32, is_level: bool, style: &Style) -> Color {
    if is_level {
        meter_colour(level, style)
    } else {
        style.meter_neutral()
    }
}

/// A meter's clip light round `centre`: a ring when off and a filled square
/// when on, so shape says it as well as colour (NFR-UX-03).
pub(super) fn clip_light(centre: Point, lit: bool, style: &Style) -> Shape {
    let controls = &style.canvas.controls;
    if lit {
        let side = controls.clip_lit;
        let square = Rect::new(
            Point::new(centre.x - side / 2.0, centre.y - side / 2.0),
            Size::new(side, side),
        );
        Shape::new(
            square,
            controls.clip_radius,
            style.roles.warning,
            Color::TRANSPARENT,
            0.0,
        )
    } else {
        circle(
            centre,
            controls.clip_ring,
            Color::TRANSPARENT,
            style.surfaces.tile_edge,
            controls.clip_ring_edge,
        )
    }
}

/// Where a meter's peak hold readout is centred: the row below its bar.
pub(crate) fn meter_hold_centre(rect: Rect) -> Point {
    Point::new(rect.center_x(), rect.y + rect.height - GRID * 0.5)
}
