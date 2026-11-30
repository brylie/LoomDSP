//! The window's palette. `raised`, `edge`, and `quiet` are the exact
//! `f32`s recorded from the running app on 2026-11-27 (visual-system.md,
//! Palette tokens).

use super::hex;
use crate::{
    Bars, Button, Check, Chrome, Field, Focus, Hint, Panels, Radii, Radio, Scroll, Select, Shadow, Slider, Space,
    Window,
};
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
    bars: Bars {
        toolbar: 40.0,
        breadcrumb: 32.0,
        stats: 24.0,
        right_tabs: 37.0,
    },
    right_column: 280.0,
    window: Window {
        min_width: 1050.0,
        min_height: 300.0,
        title_min: 120.0,
    },
    space: Space {
        hair: 1.0,
        tight: 2.0,
        small: 4.0,
        gap: 6.0,
        row: 8.0,
        group: 12.0,
        section: 16.0,
    },
    radius: Radii {
        overlay: 2.0,
        button: 2.0,
        plain: 0.0,
        menu: 6.0,
        menu_item: 3.0,
        field: 2.0,
        browser_field: 4.0,
        swatch: 2.0,
        tag: 4.0,
        tab: 4.0,
        card: 5.0,
        row: 4.0,
    },
    rule: 1.0,
    button: Button {
        padding_y: 5.0,
        padding_x: 10.0,
        spacing: 6.0,
    },
    field: Field {
        border: 1.5,
        invalid: 3.0,
        padding: 5.0,
        caret_margin: 2.0,
    },
    check: Check {
        size: 14.0,
        gap: 6.0,
        border: 1.5,
        radius: 2.0,
        stroke: 2.0,
    },
    radio: Radio {
        size: 14.0,
        gap: 6.0,
        ring: 1.5,
        dot: 6.0,
        spacing: 10.0,
        indent: 20.0,
    },
    slider: Slider {
        thumb: 14.0,
        target: 24.0,
        track: 4.0,
        ghost: 10.0,
        ghost_border: 1.5,
    },
    scroll: Scroll {
        width: 6.0,
        inset: 2.0,
        radius: 3.0,
        min_thumb: 24.0,
        spare: 2.0,
    },
    select: Select {
        border: 1.0,
        padding_x: 8.0,
        padding_y: 4.0,
        mark: 10.0,
        mark_gap: 6.0,
        row_padding_x: 8.0,
        row_padding_y: 3.0,
    },
    hint: Hint {
        padding: 6.0,
        max_width: 480.0,
    },
    panels: Panels {
        help_width: 720.0,
        question_width: 460.0,
        chooser_width: 560.0,
        chooser_height: 720.0,
    },
};
