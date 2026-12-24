//! The icons' tokens: the designer's drawings for Kudelma (JacksIcons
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
    unknown: (
        "M4.5 5.25C4.5 1 11.5 1 11.5 5.25C11.5 8 8 7.5 8 10.25",
        "M6.8 13.5a1.2 1.2 0 1 0 2.4 0a1.2 1.2 0 1 0 -2.4 0Z",
    ),
    warning: ("M8 1.75L14.5 13.5H1.5ZM8 6v3.5M8 11.5v.25", ""),
    error: (
        "M8 1.75L14.5 13.5H1.5Z",
        "M8 1.75L14.5 13.5H1.5ZM7.25 6A.75.75 0 0 1 8.75 6V9.5A.75.75 0 0 1 7.25 9.5ZM7.25 11.5A.75.75 0 0 1 8.75 11.5V11.75A.75.75 0 0 1 7.25 11.75Z",
    ),
    drop_arrow: ("", "M16 0V16H0Z"),
    // The window's buttons (app-frame layout, 2026-12-17), drawn on a
    // 20-unit grid and set here on the 16-unit one.
    undo: ("M5.6 4L2.8 6.8L5.6 9.6M3.2 6.8H9.6A3.6 3.6 0 0 1 9.6 14H7.2", ""),
    redo: ("M10.4 4L13.2 6.8L10.4 9.6M12.8 6.8H6.4A3.6 3.6 0 0 0 6.4 14H8.8", ""),
    add: ("M8 3.2V12.8M3.2 8H12.8", ""),
    menu: ("M4 6L8 10L12 6", ""),
    sidebar: (
        "M3.6 3.2H12.4A1.6 1.6 0 0 1 14 4.8V11.2A1.6 1.6 0 0 1 12.4 12.8H3.6A1.6 1.6 0 0 1 2 11.2V4.8A1.6 1.6 0 0 1 3.6 3.2ZM10 3.2V12.8",
        "",
    ),
    help: (
        "M8 1.5A6.5 6.5 0 1 1 8 14.5A6.5 6.5 0 1 1 8 1.5ZM6 6.3C6 3.8 10 3.8 10 6.3C10 7.9 8 7.6 8 9.3",
        "M7.3 11.3a0.7 0.7 0 1 0 1.4 0a0.7 0.7 0 1 0 -1.4 0Z",
    ),
    submenu: ("", "M5 2.5L12 8L5 13.5Z"),
    expanded: ("", "M2.5 5H13.5L8 12Z"),
    remove: ("M4 4L12 12M12 4L4 12", ""),
    // A push-pin standing up: a cap, a body that widens to a flange, and
    // the point under it. Pinned fills the body.
    pin: ("M5.5 1.75H10.5M6.5 1.75V6.5L4 9H12L9.5 6.5V1.75M8 9V14.25", ""),
    pinned: (
        "M5.5 1.75H10.5M6.5 1.75V6.5L4 9H12L9.5 6.5V1.75M8 9V14.25",
        "M6.5 1.75H9.5V6.5L12 9H4L6.5 6.5Z",
    ),
    colour: hex(0xC5CBD3),
    stroke: 1.5,
    header: 16.0,
    row: 12.0,
    button: 20.0,
};
