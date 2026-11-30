//! The canvas's neutral surfaces (visual-system.md, Surfaces).

use super::hex;
use crate::Surfaces;

/// The dark theme's surfaces.
pub(crate) const SURFACES: Surfaces = Surfaces {
    canvas: hex(0x1C1E23),
    tile: hex(0x2B2E35),
    tile_edge: hex(0x777D88),
    header: hex(0x2B2E35),
    face_well: hex(0x22252B),
    knob_body: hex(0x262A31),
    canvas_dot: hex(0x262B32),
    control_body: hex(0x3A3E47),
    control_track: hex(0x454954),
    control_edge: hex(0x888E9A),
    text: hex(0xECEEF2),
    text_dim: hex(0x9AA0AD),
};
