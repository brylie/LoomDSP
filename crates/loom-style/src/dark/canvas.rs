//! The canvas's own marks and mixes.

use super::{hex, hexa};
use crate::Canvas;
use loom_ui_core::Color;

/// The dark theme's canvas marks.
pub(crate) const CANVAS: Canvas = Canvas {
    title_bar: hexa(0xECEEF2, 0.4),
    text_bar: hexa(0x9AA0AD, 0.3),
    marquee: hexa(0xF5A623, 0.12),
    // Today's orange; #943 gives the marks on controls their values.
    learn_armed: hex(0xF5A623),
    drop_target: Color::WHITE,
    part_focus: hex(0xF5A623),
    // Today's focus blue; #943 draws the grip in strokes.
    grip: hex(0x6CB4F0),
    // Until #945 moves hover to the port's row.
    port_hover: Color::WHITE,
    cable_dim: 0.4,
    veil: 0.6,
    clock_mark_mix: 0.5,
    clock_mark_alpha: 0.8,
    assignment_off_alpha: 0.4,
    family_tint_mix: 0.55,
    trace_bright_mix: 0.5,
    trace_dim_mix: 0.7,
    grid_dot_spacing: 24.0,
    grid_dot_radius: 0.9,
    grid_dot_fade: 8.0,
};
