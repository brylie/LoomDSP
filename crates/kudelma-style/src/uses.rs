//! What each colour token is for, and what it is checked on
//! (visual-system.md, Token export and gallery; How the definition is
//! built). Every colour token has one entry: a colour added to the
//! definition says here what it is, so the floors check it and the token
//! export reports it. The floors' contrast checks iterate this table, so
//! the figures the export gives are the figures CI checks.

use crate::Style;
use crate::export::Token;
use kudelma_ui_core::Color;

/// What a colour token is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Use {
    /// One of the twelve role colours of ADR-0052: a meaning, kept apart
    /// from every other role in every vision.
    Role,
    /// A role's lighter tint, for its text or a second mark.
    Tint,
    /// A ground that other colours are drawn on.
    Surface,
    /// Text.
    Text,
    /// A line or a shape that carries meaning (WCAG 2.2, SC 1.4.11).
    Mark,
    /// A fill under text or a mark that carries the meaning itself.
    Fill,
    /// Decoration: close to its surface on purpose, and never the only cue
    /// (visual-system.md, rule 9).
    Decoration,
    /// A shadow or a scrim: a soft change of light, never a mark.
    Shade,
    /// The text or fill of a control that cannot be used now, which WCAG
    /// 2.2, SC 1.4.3 and 1.4.11, exempt.
    Inactive,
    /// A colour the player picks for their own tiles (FR-CANVAS-07).
    Swatch,
}

impl Use {
    /// The word the token export writes.
    pub const fn word(self) -> &'static str {
        match self {
            Self::Role => "role",
            Self::Tint => "tint",
            Self::Surface => "surface",
            Self::Text => "text",
            Self::Mark => "mark",
            Self::Fill => "fill",
            Self::Decoration => "decoration",
            Self::Shade => "shade",
            Self::Inactive => "inactive",
            Self::Swatch => "swatch",
        }
    }
}

/// A floor a colour must meet against a surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Floor {
    /// Text: [`crate::floors::TEXT_CONTRAST`], 4.5:1.
    Text,
    /// A mark: [`crate::floors::MARK_CONTRAST`], 3:1.
    Mark,
}

impl Floor {
    /// The ratio the floor asks for.
    pub const fn ratio(self) -> f32 {
        match self {
            Self::Text => crate::floors::TEXT_CONTRAST,
            Self::Mark => crate::floors::MARK_CONTRAST,
        }
    }

    /// The words the token export writes.
    pub const fn word(self) -> &'static str {
        match self {
            Self::Text => "text 4.5:1",
            Self::Mark => "mark 3:1",
        }
    }
}

/// One colour token's use: its path, what it is, and each surface, by its
/// token's path, that it must meet a floor on.
#[derive(Debug, Clone, Copy)]
pub struct ColourUse {
    /// The token's path, such as `roles.audio`.
    pub path: &'static str,
    /// What it is.
    pub what: Use,
    /// Each surface it is drawn on and the floor it meets there.
    pub on: &'static [(&'static str, Floor)],
}

/// The surfaces that are made from tokens, not tokens themselves, each
/// with its path and the function that makes it. A made surface's path is
/// `made.` and the function's name, so it never meets a token's path. The
/// floors and the token export read a surface through [`surface`], so both
/// see the same colour.
pub const MADE_SURFACES: &[(&str, MakeSurface)] = &[("made.ghost_on_tile", Style::ghost_on_tile)];

/// The function that makes a surface from a style's tokens.
pub type MakeSurface = fn(&Style) -> Color;

/// The colour of the surface at `path`: a token from `list`, the walk of
/// `style`, or a surface made from them.
pub fn surface(style: &Style, list: &[Token], path: &str) -> Option<Color> {
    let token = list.iter().find(|t| t.path == path).and_then(|t| t.value.colour());
    token.or_else(|| {
        let made = MADE_SURFACES.iter().find(|(made, _)| *made == path);
        made.map(|(_, make)| make(style))
    })
}

/// A row of the table.
const fn colour(path: &'static str, what: Use, on: &'static [(&'static str, Floor)]) -> ColourUse {
    ColourUse { path, what, on }
}

/// The canvas's three grounds: a role colour is drawn on each (the canvas
/// for a cable, the tile for a jack, the face's well for a face's mark).
const CANVAS_MARK: &[(&str, Floor)] = &[
    ("surfaces.canvas", Floor::Mark),
    ("surfaces.tile", Floor::Mark),
    ("surfaces.face_well", Floor::Mark),
];

/// Text on the canvas's three grounds.
const CANVAS_TEXT: &[(&str, Floor)] = &[
    ("surfaces.canvas", Floor::Text),
    ("surfaces.tile", Floor::Text),
    ("surfaces.face_well", Floor::Text),
];

/// A mark on a tile.
const ON_TILE: &[(&str, Floor)] = &[("surfaces.tile", Floor::Mark)];

/// Text on the window's panels.
const PANEL_TEXT: &[(&str, Floor)] = &[("chrome.panel_fill", Floor::Text)];

/// Nothing: what this token is drawn on needs no floor.
const NONE: &[(&str, Floor)] = &[];

/// Every colour token's use, in the walk's order.
pub const COLOUR_USES: &[ColourUse] = &[
    colour("roles.audio", Use::Role, CANVAS_MARK),
    colour("roles.modulation", Use::Role, CANVAS_MARK),
    colour("roles.pitch", Use::Role, CANVAS_MARK),
    colour("roles.gate", Use::Role, CANVAS_MARK),
    colour("roles.phase", Use::Role, CANVAS_MARK),
    // The editable value is text too (floors::TEXT_ROLES).
    colour("roles.value", Use::Role, CANVAS_TEXT),
    colour("roles.assignment", Use::Role, CANVAS_MARK),
    colour("roles.focus", Use::Role, CANVAS_MARK),
    colour("roles.selection", Use::Role, CANVAS_MARK),
    colour("roles.warning", Use::Role, CANVAS_MARK),
    colour("roles.light_on", Use::Role, CANVAS_MARK),
    colour("roles.light_off", Use::Role, CANVAS_MARK),
    colour("roles.phase_text", Use::Tint, CANVAS_TEXT),
    colour("roles.modulation_text", Use::Tint, CANVAS_MARK),
    colour(
        "roles.warning_text",
        Use::Tint,
        &[
            ("surfaces.canvas", Floor::Text),
            ("surfaces.tile", Floor::Text),
            ("surfaces.face_well", Floor::Text),
            ("chrome.raised", Floor::Text),
        ],
    ),
    colour("surfaces.canvas", Use::Surface, NONE),
    colour("surfaces.tile", Use::Surface, NONE),
    colour(
        "surfaces.tile_edge",
        Use::Mark,
        &[("surfaces.tile", Floor::Mark), ("surfaces.canvas", Floor::Mark)],
    ),
    colour("surfaces.header", Use::Surface, NONE),
    colour("surfaces.face_well", Use::Surface, NONE),
    colour("surfaces.knob_body", Use::Decoration, NONE),
    colour("surfaces.canvas_dot", Use::Decoration, NONE),
    colour("surfaces.cap", Use::Fill, NONE),
    colour("surfaces.well", Use::Surface, NONE),
    colour("surfaces.well_hovered", Use::Surface, NONE),
    colour("surfaces.slot", Use::Surface, NONE),
    colour("surfaces.control_body", Use::Fill, NONE),
    colour("surfaces.control_track", Use::Fill, NONE),
    // A box's edge and a list's down mark are read against the box too.
    // The outline of the place a drag exposes onto, and its arrow, are read
    // on the ghost over the panel: their ring in the panel's fill handles
    // what else can be under them.
    colour(
        "surfaces.control_edge",
        Use::Mark,
        &[
            ("surfaces.tile", Floor::Mark),
            ("surfaces.control_body", Floor::Mark),
            ("made.ghost_on_tile", Floor::Mark),
        ],
    ),
    // A key is a mark on the tile, and the two kinds of key on each other.
    // A held key is read against the key it fills (panel-widgets.md, Keys).
    colour(
        "surfaces.key_white",
        Use::Mark,
        &[("surfaces.tile", Floor::Mark), ("surfaces.key_black", Floor::Mark)],
    ),
    colour("surfaces.key_black", Use::Mark, &[("surfaces.key_white", Floor::Mark)]),
    colour(
        "surfaces.key_held_white",
        Use::Mark,
        &[("surfaces.key_white", Floor::Mark)],
    ),
    colour(
        "surfaces.key_held_black",
        Use::Mark,
        &[("surfaces.key_black", Floor::Mark)],
    ),
    // A held key in another octave: dimmed, still read against its key,
    // with the white key's dot and C name on it.
    colour(
        "surfaces.key_away_white",
        Use::Mark,
        &[("surfaces.key_white", Floor::Text)],
    ),
    colour(
        "surfaces.key_away_black",
        Use::Mark,
        &[("surfaces.key_black", Floor::Mark)],
    ),
    // Text on a tile, and a curve widget's line and dots, which lie on
    // the tile's colour in the curve's box: the text floor there covers
    // them (panel-widgets.md, Curve, On a tile). On the canvas's own
    // colour, it is icons view's names, each in a box of that colour
    // (zoom-to-icons.md, rule 5).
    colour(
        "surfaces.text",
        Use::Text,
        &[
            ("surfaces.canvas", Floor::Text),
            ("surfaces.tile", Floor::Text),
            ("surfaces.face_well", Floor::Text),
            ("surfaces.control_track", Floor::Text),
        ],
    ),
    colour(
        "surfaces.text_dim",
        Use::Text,
        &[
            ("surfaces.tile", Floor::Text),
            ("surfaces.face_well", Floor::Text),
            // The edge of a count's step now (module-faces.md, Counting steps).
            ("surfaces.slot", Floor::Mark),
            // A still snapshot's age, inside a display's frame.
            ("surfaces.canvas", Floor::Text),
            ("surfaces.control_body", Floor::Mark),
            // An XY pad's corner ticks (panel-widgets.md, XY pad).
            ("surfaces.knob_body", Floor::Mark),
            // A select's down mark, in its well at rest and hovered.
            ("surfaces.well", Floor::Mark),
            ("surfaces.well_hovered", Floor::Mark),
        ],
    ),
    colour("canvas.title_bar", Use::Decoration, NONE),
    colour("canvas.text_bar", Use::Decoration, NONE),
    colour("canvas.marquee", Use::Shade, NONE),
    colour("canvas.learn_armed", Use::Mark, ON_TILE),
    colour("canvas.drop_target", Use::Mark, &[("surfaces.canvas", Floor::Mark)]),
    colour("canvas.meter_mid", Use::Mark, ON_TILE),
    colour("canvas.part_focus", Use::Mark, ON_TILE),
    colour("canvas.grip", Use::Mark, ON_TILE),
    colour("canvas.port_label", Use::Text, &[("surfaces.tile", Floor::Text)]),
    colour("canvas.part_focus_ring", Use::Mark, ON_TILE),
    colour("canvas.marquee_edge", Use::Mark, &[("surfaces.canvas", Floor::Mark)]),
    colour("canvas.controls.cap_shadow.colour", Use::Shade, NONE),
    colour(
        "canvas.controls.handle_edge",
        Use::Mark,
        &[("surfaces.tile", Floor::Mark), ("surfaces.face_well", Floor::Mark)],
    ),
    // A pressed cell's fill sits on the tile, kept off the bar by a band
    // of tile colour.
    colour("canvas.controls.cell_pressed", Use::Mark, ON_TILE),
    // The tick sits in a band of tile colour inside the cell, over a frame
    // or an outlined bar, so it touches the tile alone.
    colour("canvas.controls.cell_tick", Use::Mark, ON_TILE),
    colour("canvas.tile.shadow.colour", Use::Shade, NONE),
    colour("chrome.panel_fill", Use::Surface, NONE),
    colour(
        "chrome.text",
        Use::Text,
        &[
            ("chrome.panel_fill", Floor::Text),
            ("chrome.raised", Floor::Text),
            ("chrome.menu.fill", Floor::Text),
            // A select's value and a field's text, in their sunk wells.
            ("surfaces.well", Floor::Text),
            ("surfaces.well_hovered", Floor::Text),
        ],
    ),
    // Text on the window's panels and on a raised fill over them: a row
    // or a card the pointer is on, or a popup's selected item. A step
    // grid's scrollbar thumb is this colour on the tile.
    colour(
        "chrome.quiet",
        Use::Text,
        &[
            ("chrome.panel_fill", Floor::Text),
            ("chrome.raised", Floor::Text),
            ("chrome.menu.fill", Floor::Text),
            ("surfaces.tile", Floor::Mark),
            // A field's hint, in its sunk well.
            ("surfaces.well", Floor::Text),
            // An empty patch's hint, on the canvas.
            ("surfaces.canvas", Floor::Text),
        ],
    ),
    colour("chrome.accent", Use::Mark, &[("chrome.panel_fill", Floor::Mark)]),
    colour("chrome.raised", Use::Surface, NONE),
    // The rules between parts of the window sit on the panel and meet the
    // canvas.
    colour(
        "chrome.edge",
        Use::Mark,
        &[("chrome.panel_fill", Floor::Mark), ("surfaces.canvas", Floor::Mark)],
    ),
    colour("chrome.raised_edge", Use::Mark, &[("chrome.raised", Floor::Mark)]),
    // A slider's track only shows the range; its fill and thumb carry the
    // value (WCAG 2.2, Understanding SC 1.4.11; Brylie, 2026-11-27).
    colour("chrome.slider_track", Use::Decoration, NONE),
    // On a raised fill a warning's words take `roles.warning_text`; only the
    // triangle before them keeps this colour there, a mark.
    colour(
        "chrome.error_text",
        Use::Text,
        &[("chrome.panel_fill", Floor::Text), ("chrome.raised", Floor::Mark)],
    ),
    colour("chrome.scrim", Use::Shade, NONE),
    colour("chrome.help_scrim", Use::Shade, NONE),
    colour("chrome.text_selection", Use::Fill, NONE),
    colour("chrome.menu_shadow.colour", Use::Shade, NONE),
    colour("chrome.menu.fill", Use::Surface, NONE),
    // A menu's groups are set apart by their order and, where they have
    // one, a heading: the line only echoes it.
    colour("chrome.menu.separator", Use::Decoration, NONE),
    colour("chrome.sidebar.shadow.colour", Use::Shade, NONE),
    colour("buttons.primary.normal.fill", Use::Fill, NONE),
    colour(
        "buttons.primary.normal.text",
        Use::Text,
        &[("buttons.primary.normal.fill", Floor::Text)],
    ),
    colour("buttons.primary.hovered.fill", Use::Fill, NONE),
    colour(
        "buttons.primary.hovered.text",
        Use::Text,
        &[("buttons.primary.hovered.fill", Floor::Text)],
    ),
    colour("buttons.primary.pressed.fill", Use::Fill, NONE),
    colour(
        "buttons.primary.pressed.text",
        Use::Text,
        &[("buttons.primary.pressed.fill", Floor::Text)],
    ),
    colour("buttons.primary.off.fill", Use::Inactive, NONE),
    colour("buttons.primary.off.text", Use::Inactive, NONE),
    colour("buttons.lit.normal.fill", Use::Fill, NONE),
    colour(
        "buttons.lit.normal.text",
        Use::Text,
        &[("buttons.lit.normal.fill", Floor::Text)],
    ),
    colour("buttons.lit.hovered.fill", Use::Fill, NONE),
    colour(
        "buttons.lit.hovered.text",
        Use::Text,
        &[("buttons.lit.hovered.fill", Floor::Text)],
    ),
    colour("buttons.lit.pressed.fill", Use::Fill, NONE),
    colour(
        "buttons.lit.pressed.text",
        Use::Text,
        &[("buttons.lit.pressed.fill", Floor::Text)],
    ),
    colour("buttons.lit.off.fill", Use::Inactive, NONE),
    colour("buttons.lit.off.text", Use::Inactive, NONE),
    colour("buttons.secondary.normal.fill", Use::Fill, NONE),
    colour(
        "buttons.secondary.normal.text",
        Use::Text,
        &[("buttons.secondary.normal.fill", Floor::Text)],
    ),
    colour("buttons.secondary.hovered.fill", Use::Fill, NONE),
    colour(
        "buttons.secondary.hovered.text",
        Use::Text,
        &[("buttons.secondary.hovered.fill", Floor::Text)],
    ),
    colour("buttons.secondary.pressed.fill", Use::Fill, NONE),
    colour(
        "buttons.secondary.pressed.text",
        Use::Text,
        &[("buttons.secondary.pressed.fill", Floor::Text)],
    ),
    colour("buttons.secondary.off.fill", Use::Inactive, NONE),
    colour("buttons.secondary.off.text", Use::Inactive, NONE),
    colour("buttons.danger.normal.fill", Use::Fill, NONE),
    colour(
        "buttons.danger.normal.text",
        Use::Text,
        &[("buttons.danger.normal.fill", Floor::Text)],
    ),
    colour("buttons.danger.hovered.fill", Use::Fill, NONE),
    colour(
        "buttons.danger.hovered.text",
        Use::Text,
        &[("buttons.danger.hovered.fill", Floor::Text)],
    ),
    colour("buttons.danger.pressed.fill", Use::Fill, NONE),
    colour(
        "buttons.danger.pressed.text",
        Use::Text,
        &[("buttons.danger.pressed.fill", Floor::Text)],
    ),
    colour("buttons.danger.off.fill", Use::Inactive, NONE),
    colour("buttons.danger.off.text", Use::Inactive, NONE),
    // A plain button has no fill at rest: its text is on the panel.
    colour("buttons.plain.normal.fill", Use::Fill, NONE),
    colour("buttons.plain.normal.text", Use::Text, PANEL_TEXT),
    colour("buttons.plain.hovered.fill", Use::Fill, NONE),
    colour(
        "buttons.plain.hovered.text",
        Use::Text,
        &[("buttons.plain.hovered.fill", Floor::Text)],
    ),
    colour("buttons.plain.pressed.fill", Use::Fill, NONE),
    colour(
        "buttons.plain.pressed.text",
        Use::Text,
        &[("buttons.plain.pressed.fill", Floor::Text)],
    ),
    colour("buttons.plain.off.fill", Use::Inactive, NONE),
    colour("buttons.plain.off.text", Use::Inactive, NONE),
    colour("swatches.base.red", Use::Swatch, NONE),
    colour("swatches.base.slate", Use::Swatch, NONE),
    colour("swatches.base.blue", Use::Swatch, NONE),
    colour("swatches.base.violet", Use::Swatch, NONE),
    colour("swatches.base.brown", Use::Swatch, NONE),
    colour("swatches.base.olive", Use::Swatch, NONE),
    colour("swatches.base.green", Use::Swatch, NONE),
    colour("swatches.base.grey", Use::Swatch, NONE),
    colour("faces.grid", Use::Decoration, NONE),
    colour("faces.now", Use::Mark, &[("surfaces.face_well", Floor::Mark)]),
    colour("faces.line.axis", Use::Decoration, NONE),
    colour("faces.ring.track", Use::Decoration, NONE),
    // A sweep's outline, in the dim token, carries its ends.
    colour("faces.taps.sweep", Use::Decoration, NONE),
    colour("faces.chain.web", Use::Decoration, NONE),
    colour("faces.body.band", Use::Decoration, NONE),
    colour("faces.body.glow", Use::Decoration, NONE),
    // A played beat is also said by its place and the words under the row.
    colour("faces.bar.past", Use::Decoration, NONE),
    colour(
        "faces.bar.now",
        Use::Mark,
        &[("surfaces.slot", Floor::Mark), ("surfaces.face_well", Floor::Mark)],
    ),
    colour("faces.levels.body", Use::Mark, &[("surfaces.face_well", Floor::Mark)]),
    // A fork's path before any event is the whole face, so it is a mark
    // read against the tile it stands on (module-faces.md, The fork form).
    colour("faces.fork.idle", Use::Mark, &[("surfaces.tile", Floor::Mark)]),
    // A held voice's number on its lit cell (module-faces.md, The voice
    // cells).
    colour("faces.voices.text", Use::Text, &[("roles.gate", Floor::Text)]),
    // A key column (module-faces.md, The lamp column, Keys): a natural key
    // stands apart from a sharp, the sunk slot, by 3:1, and a lit key's dark name passes
    // 4.5:1. The rest of its floors are in `keys_meet_their_floors`.
    colour("faces.keys.natural", Use::Mark, &[("surfaces.slot", Floor::Mark)]),
    colour("faces.keys.text", Use::Text, &[("roles.light_on", Floor::Text)]),
    // A chord keyboard (module-faces.md, The chord keyboard): a lit key is
    // `roles.pitch`, which meets its floor on the grey in
    // `chord_keys_meet_their_floors`.
    colour("faces.keys.chord_white", Use::Decoration, NONE),
    colour("faces.state.inside", Use::Decoration, NONE),
    // The first and the last of a table's waves (module-faces.md, A table's
    // waves).
    colour(
        "faces.stack.shades.0",
        Use::Mark,
        &[("surfaces.face_well", Floor::Mark)],
    ),
    colour(
        "faces.stack.shades.1",
        Use::Mark,
        &[("surfaces.face_well", Floor::Mark)],
    ),
    // A threshold the time trace dashes is a mark read against the well.
    colour(
        "icons.colour",
        Use::Mark,
        &[("surfaces.tile", Floor::Mark), ("chrome.panel_fill", Floor::Mark)],
    ),
];

/// The use of the colour token at `path`, if the table has it.
pub fn colour_use(path: &str) -> Option<&'static ColourUse> {
    COLOUR_USES.iter().find(|entry| entry.path == path)
}

#[cfg(test)]
mod tests;
