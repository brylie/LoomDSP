//! The canvas's neutral surfaces (visual-system.md, Surfaces).

use super::hex;
use crate::Surfaces;

/// The dark theme's surfaces.
pub(crate) const SURFACES: Surfaces = Surfaces {
    canvas: hex(0x1C1E23),
    tile: hex(0x2B2E35),
    tile_edge: hex(0x777D88),
    header: hex(0x2B2E35),
    face_well: hex(0x1E2025),
    knob_body: hex(0x262A31),
    canvas_dot: hex(0x262B32),
    cap: hex(0x565C69),
    well: hex(0x1E2025),
    well_hovered: hex(0x262A31),
    slot: hex(0x15171B),
    control_body: hex(0x3A3E47),
    control_track: hex(0x454954),
    control_edge: hex(0x888E9A),
    key_white: hex(0xD3D7DE),
    key_black: hex(0x262A31),
    key_held_white: hex(0x7C4E06),
    key_held_black: hex(0xF5A623),
    key_away_white: hex(0x6A5A44),
    key_away_black: hex(0xA8956F),
    text: hex(0xECEEF2),
    text_dim: hex(0x9AA0AD),
};
