//! The window's palette. `raised`, `edge`, and `quiet` are the exact
//! `f32`s recorded from the running app on 2026-11-27 (visual-system.md,
//! Palette tokens).

use super::hex;
use crate::{Chrome, Focus, Shadow};
use loom_ui_core::Color;

/// The dark theme's window colours.
pub(crate) const CHROME: Chrome = Chrome {
    panel_fill: hex(0x22242A),
    text: hex(0xE6E8EE),
    quiet: Color::rgb(0.66, 0.69, 0.75),
    accent: hex(0xF5A623),
    raised: Color::rgb(0.224_145_3, 0.238_989_3, 0.284_014_14),
    edge: Color::rgb(0.272_034_94, 0.290_621_07, 0.347_204_1),
    error_text: hex(0xEB6B6B),
    warning_text: hex(0xF5A623),
    scrim: Color::rgba(0.0, 0.0, 0.0, 0.4),
    help_scrim: Color::rgba(0.0, 0.0, 0.0, 0.55),
    text_selection: hex(0x7A5520),
    card_alpha: 0.5,
    menu_shadow: Shadow {
        colour: Color::rgba(0.0, 0.0, 0.0, 0.35),
        offset_x: 0.0,
        offset_y: 4.0,
        blur: 12.0,
    },
    focus: Focus { width: 2.0, gap: 2.0 },
};
