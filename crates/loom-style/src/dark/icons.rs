//! The icons' tokens: the designer's drawings for LoomDSP (JacksIcons
//! board, 2026-11-29; SvfSpec board, 2026-11-30), as the visual system
//! lists them.

use super::hex;
use crate::Icons;

/// The dark theme's icons.
pub(crate) const ICONS: Icons = Icons {
    sources: ("M1.5 8C3.5 2.5 5.5 2.5 8 8S12.5 13.5 14.5 8", ""),
    filters_and_effects: ("M1.5 5.5H7.5C9 5.5 9.5 3.5 10.5 4.5C11.5 5.5 12.5 11 14.5 13.5", ""),
    modulation: ("M1.5 14L4.5 2.5L8 8.5H11L14.5 14", ""),
    time_and_rhythm: ("M8 1.75A6.25 6.25 0 1 1 7.99 1.75M8 8L11 5", ""),
    notes_and_pitch: (
        "M8 12.5V2.5C10 3.5 12.5 4 12.5 7",
        "M3 12.5a2.5 2 0 1 0 5 0a2.5 2 0 1 0 -5 0Z",
    ),
    logic_and_math: ("M2 5.5H7M4.5 3V8M9 11.5H14", ""),
    level_and_routing: ("M5 2V14M11 2V14M3.25 10.5H6.75M9.25 5H12.75", ""),
    interface: (
        "M5 1.75V6M11 1.75V6M8 11V14.5M3 6H13V7.5A5 4 0 0 1 3 7.5Z",
        "M3 6H13V7.5A5 4 0 0 1 3 7.5Z",
    ),
    sub_patch: ("M1.75 1.75H14.25V14.25H1.75ZM5.5 5.5H10.5V10.5H5.5Z", ""),
    warning: ("M8 1.75L14.5 13.5H1.5ZM8 6v3.5M8 11.5v.25", ""),
    error: (
        "M8 1.75L14.5 13.5H1.5Z",
        "M8 1.75L14.5 13.5H1.5ZM7.25 6A.75.75 0 0 1 8.75 6V9.5A.75.75 0 0 1 7.25 9.5ZM7.25 11.5A.75.75 0 0 1 8.75 11.5V11.75A.75.75 0 0 1 7.25 11.75Z",
    ),
    drop_arrow: ("", "M16 0V16H0Z"),
    colour: hex(0xC5CBD3),
    stroke: 1.5,
    header: 16.0,
    row: 12.0,
};
