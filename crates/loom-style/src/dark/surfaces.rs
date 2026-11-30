//! The canvas's neutral surfaces (visual-system.md, Surfaces).

use super::hex;
use crate::Surfaces;
use loom_ui_core::Color;

/// The dark theme's surfaces.
pub(crate) const SURFACES: Surfaces = Surfaces {
    canvas: hex(0x1C1E23),
    tile: hex(0x2B2E35),
    tile_edge: hex(0x777D88),
    header: hex(0x2B2E35),
    face_well: hex(0x22252B),
    knob_body: hex(0x262A31),
    // White at 9% over the canvas, as the grid draws it today. #943 sets
    // the designer's `#262B32`.
    canvas_dot: Color::rgba(1.0, 1.0, 1.0, 0.09),
    control_body: hex(0x3A3E47),
    control_track: hex(0x454954),
    control_edge: hex(0x888E9A),
    text: hex(0xECEEF2),
    text_dim: hex(0x9AA0AD),
};
