//! A meter bar's fill (panels.md, Meter widget; panel-widgets.md, Meter on
//! a display value).
//!
//! A level, on an output, takes the decibel zones: green, then amber, then
//! red near full scale, where red means a fault. Any other value, such as a
//! dynamics module's gain reduction, takes one neutral fill with no zones,
//! because a deep reduction is normal work and not a fault.

use kudelma_style::{MeterZone, Style};
use kudelma_ui_core::Color;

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
