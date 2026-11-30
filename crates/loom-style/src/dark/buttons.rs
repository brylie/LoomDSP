//! The button role tables (visual-system.md, Role tokens).

use super::hex;
use crate::{ButtonRole, ButtonState, Buttons};
use loom_ui_core::Color;

/// A state with a fill.
const fn filled(fill: Color, text: Color) -> ButtonState {
    ButtonState { fill, text }
}

/// A state with no fill.
const fn bare(text: Color) -> ButtonState {
    ButtonState {
        fill: Color::TRANSPARENT,
        text,
    }
}

/// The dark theme's buttons.
pub(crate) const BUTTONS: Buttons = Buttons {
    primary: ButtonRole {
        normal: filled(hex(0xF5A623), hex(0x2A1A00)),
        hovered: filled(hex(0xF9C876), hex(0x2A1A00)),
        pressed: filled(hex(0xDC8D0A), hex(0x2A1A00)),
        off: filled(hex(0x5C4A2E), hex(0xCDBD9E)),
    },
    secondary: ButtonRole {
        normal: filled(hex(0x7F828D), hex(0x0E0E10)),
        hovered: filled(hex(0x9497A0), hex(0x0E0E10)),
        pressed: filled(hex(0x6C6F7A), hex(0xF2F3F6)),
        off: filled(hex(0x3E414B), hex(0xAEB1BB)),
    },
    danger: ButtonRole {
        normal: filled(hex(0xE04F4F), hex(0x0E0E10)),
        hovered: filled(hex(0xE77474), hex(0x0E0E10)),
        pressed: filled(hex(0xD42525), hex(0xF2F3F6)),
        off: filled(hex(0x5A3434), hex(0xC9ABAB)),
    },
    plain: ButtonRole {
        normal: bare(hex(0xE6E8EE)),
        hovered: filled(hex(0x40444F), hex(0xE6E8EE)),
        pressed: filled(hex(0x50556A), hex(0xE6E8EE)),
        off: bare(hex(0x8E929C)),
    },
};
