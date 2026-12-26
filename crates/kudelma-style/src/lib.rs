//! Kudelma's one style definition (ADR-0054, visual-system.md, The style
//! definition).
//!
//! Every colour, and in time every size, that the app and the canvas draw
//! is a token here, in one plain value, [`Style`]. The code that lays out
//! and draws reads tokens and holds no value of its own, so a restyle is a
//! change to the definition, not a refactor (NFR-OSS-09). [`DARK`] is
//! today's theme; a second theme would be a second value of the same type
//! (FR-PANEL-06).
//!
//! - Every token has a path and a kind, and [`Style::visit`] walks them all
//!   ([`mod@group`] says how a group is written).
//! - A colour made from other tokens is a named function on [`Style`]
//!   ([`colours`]), never a mix written where it is drawn.
//! - [`measure`] holds the WCAG contrast ratio, CIE76 ΔE, and the
//!   colour-vision simulations; [`floors`] holds the accessibility floors
//!   that no theme may break (NFR-UX-08), as data and as checks.
//!
//! Why each signal has a colour and a shape, and how the colours are kept
//! apart: [Colour roles and colour vision](../../docs/learn/colour-roles-and-colour-vision.md).

pub mod colours;
mod dark;
pub mod export;
pub mod floors;
pub mod group;
mod groups;
mod jacks;
pub mod limits;
pub mod measure;
mod metrics;
mod module_icons;
pub mod text;
pub mod tile;
pub mod uses;

pub use colours::{MeterZone, SignalRole};
pub use group::{Describer, Group, Icon, Kind, Path, Value, Visitor};
pub use groups::*;
pub use jacks::{JackBox, JackShape};
pub use metrics::DetailZooms;
pub use module_icons::{choice_icon, choice_icons, icon_param, module_icon, module_icon_ids};

#[doc(hidden)]
pub use kudelma_ui_core::{Color as __Color, Weight as __Weight};

crate::group! {
    /// The whole style definition: every token, in named groups by what
    /// reads them. Plain data, not `Copy`, because it is a few kilobytes.
    pub struct Style {
        /// The role colours of ADR-0052.
        roles: (Roles),
        /// The canvas's neutral surfaces and text.
        surfaces: (Surfaces),
        /// The canvas's own marks and mixes.
        canvas: (Canvas),
        /// The window's palette and the focus ring.
        chrome: (Chrome),
        /// The button roles.
        buttons: (Buttons),
        /// The user colours of FR-CANVAS-07.
        swatches: (Swatches),
        /// The app's text: its font family and sizes.
        type_scale: (TypeScale),
        /// The faces' tokens.
        faces: (Faces),
        /// The icons.
        icons: (Icons),
        /// The picture of a patch.
        picture: (Picture),
    }
}

/// Today's theme, a dark one. Each group's values are in a file of their
/// own under `dark/`.
pub const DARK: Style = Style {
    roles: dark::ROLES,
    surfaces: dark::SURFACES,
    canvas: dark::CANVAS,
    chrome: dark::CHROME,
    buttons: dark::BUTTONS,
    swatches: dark::SWATCHES,
    type_scale: dark::TYPE_SCALE,
    faces: dark::FACES,
    icons: dark::ICONS,
    picture: dark::PICTURE,
};

/// [`DARK`] at one address for the whole program. *Why:* each `&DARK` may be
/// a copy of its own, so only this one lets a reader see by its address that
/// a style is the dark one, without reading every token.
pub fn dark() -> &'static Style {
    static SHARED: Style = DARK;
    &SHARED
}

/// [`DARK`] as it draws when the system asks for more contrast: each tile
/// has its outline back, in `surfaces.tile_edge`, over 3:1 on the canvas
/// and the tile (visual-system.md, Surfaces; ADR-0093), and a level bar is
/// one solid shape in the value colour, with no dim body (panel-widgets.md,
/// Step grid, The bars layout), and a mallet ring shows whole at every
/// hardness (module-faces.md, The bells form). Every other token is the same, so nothing
/// moves.
pub fn more_contrast() -> &'static Style {
    static SHARED: Style = Style {
        canvas: Canvas {
            tile: Tile {
                outline: 1.0,
                ..DARK.canvas.tile
            },
            ..DARK.canvas
        },
        faces: Faces {
            levels: FaceLevels {
                body: DARK.roles.value,
                ..DARK.faces.levels
            },
            body: FaceBody {
                mallet: 1.0,
                ..DARK.faces.body
            },
            ..DARK.faces
        },
        ..DARK
    };
    &SHARED
}

impl Style {
    /// The icon named `name`: a family's (`kudelma_core::Family::icon`), the
    /// sub-patch's, or a triangle's. `None` for a name with no drawing.
    pub fn icon(&self, name: &str) -> Option<Icon> {
        self.icons.named(name)
    }

    /// Calls `visit` once for every token, with its path (`roles.audio`),
    /// its kind, and its value. The tests and the token export walk the
    /// same list.
    pub fn visit(&self, mut visit: impl FnMut(&Path, Kind, Value)) {
        let mut path = Path::default();
        Group::visit_in(self, &mut path, &mut visit);
    }

    /// Calls `describe` once for every field, a token's or a group's, with
    /// its path and its doc comment's lines, each ending in a newline. The
    /// token export's descriptions come from here.
    pub fn describe(&self, mut describe: impl FnMut(&Path, &'static str)) {
        let mut path = Path::default();
        Group::describe_in(self, &mut path, &mut describe);
    }

    /// A number that changes whenever any token's value does, for the
    /// canvas's build keys: two styles with the same fingerprint draw the
    /// same.
    pub fn fingerprint(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::hash::DefaultHasher::new();
        self.visit(|_, kind, value| {
            kind.hash(&mut hasher);
            match value {
                Value::Colour(c) => [c.r, c.g, c.b, c.a].iter().for_each(|v| v.to_bits().hash(&mut hasher)),
                Value::Number(n) => n.to_bits().hash(&mut hasher),
                Value::Weight(w) => (w as u8).hash(&mut hasher),
                Value::Icon((a, b)) => (a, b).hash(&mut hasher),
                Value::FontFamily(name) => name.hash(&mut hasher),
            }
        });
        hasher.finish()
    }
}

impl Default for Style {
    /// [`DARK`], today's only theme.
    fn default() -> Self {
        DARK
    }
}

#[cfg(test)]
mod tests;
