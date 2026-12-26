//! The panel a player designs for a sub-patch or for the whole patch, and
//! its form in the file (`docs/design/panels.md`, The panel editor, Saved
//! format).
//!
//! A saved panel places one widget for every exposed item, with labels and
//! frames around them, on the same grid as tiles. With no saved panel, the
//! surface flows its widgets by itself. What a widget *is* follows from the
//! item it shows ([`kinds`]), and a saved panel that does not match its
//! items is put right by [`DesignedPanel::settle`], so a patch always opens.
//!
//! Numbers are wide here, so a whole number no panel can use is put right
//! and is not a parse error. A place or a size that is no whole number of 64
//! bits is one, and so is a kind that carries a value. In a settled panel
//! every number fits a `u8`.

use serde::de::{self, EnumAccess, VariantAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;

pub mod arrange;
mod flow;
mod front;
mod grid;
mod keys;
pub mod kinds;
mod order;
mod settle;
#[cfg(any(test, feature = "test-follows"))]
pub mod test_support;

pub use flow::flow_places;
pub(crate) use flow::surface_size;
pub use grid::Area;
pub use keys::MarkKey;
pub use kinds::ItemFacts;
pub use order::Reading;
pub use settle::{PanelItem, PanelRepair};

/// The largest panel an edit can make, in grid units each way. A panel only
/// grows taller on load, when its items do not fit.
pub const MAX_SIDE: u8 = 64;

/// The most labels, and the most frames, a panel can have. A file that has
/// more loses the rest, so reading it stays quick (panels.md, Saved format).
pub const MOST_MARKS: usize = 256;

/// The width a panel flows its widgets in, in grid units: four knobs
/// (panels.md, Default panels, Layout).
pub const FLOW_WIDTH: u8 = 12;

/// The least a panel is shown as, in grid units: an empty surface, so a
/// tile's name and ports fit.
pub const LEAST_PANEL: (u8, u8) = (10, 2);

/// A designed panel: the saved layout of a surface.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename = "Panel")]
pub struct DesignedPanel {
    /// Width and height in grid units. Never smaller than what is on it.
    #[serde(default)]
    pub size: (i64, i64),
    /// The widgets, each bound to an exposed item.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub widgets: Vec<PanelWidget>,
    /// Static text.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub labels: Vec<PanelLabel>,
    /// Groups: a border with an optional title.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub frames: Vec<PanelFrame>,
}

/// A widget on a designed panel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename = "Widget")]
pub struct PanelWidget {
    /// What it looks like.
    pub kind: PanelKind,
    /// Its top-left corner, as column and row.
    #[serde(default)]
    pub at: (i64, i64),
    /// The exposed item it shows, by its name on the surface.
    pub bind: String,
    /// The text under it on this panel only. Absent or empty means the
    /// exposed name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
    /// On the front panel, the controller slot, 1 to 16, it is fixed to
    /// (midi-learn.md, Device mappings). Absent means it is given one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<i64>,
    /// The size of a widget that can grow, when it is larger than its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<(i64, i64)>,
}

/// Static text on a designed panel.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename = "Label")]
pub struct PanelLabel {
    /// Its top-left corner.
    #[serde(default)]
    pub at: (i64, i64),
    /// What it says.
    #[serde(default)]
    pub text: String,
    /// What holds it while the patch is open. Not saved and not compared.
    #[serde(skip)]
    pub key: MarkKey,
}

impl PartialEq for PanelLabel {
    fn eq(&self, other: &Self) -> bool {
        let Self { at, text, key: _ } = self;
        (at, text) == (&other.at, &other.text)
    }
}

/// A group on a designed panel. The widgets inside its rectangle belong to
/// it.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename = "Frame")]
pub struct PanelFrame {
    /// Its top-left corner.
    #[serde(default)]
    pub at: (i64, i64),
    /// Width and height.
    #[serde(default)]
    pub size: (i64, i64),
    /// What the group is called.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// What holds it while the patch is open. Not saved and not compared.
    #[serde(skip)]
    pub key: MarkKey,
}

impl PartialEq for PanelFrame {
    fn eq(&self, other: &Self) -> bool {
        let Self {
            at,
            size,
            title,
            key: _,
        } = self;
        (at, size, title) == (&other.at, &other.size, &other.title)
    }
}

impl PanelLabel {
    /// The room it takes, in grid units: one row, and half a unit for each
    /// letter. A letter of the label's text size is at most that wide on
    /// average.
    pub fn size(&self) -> (u8, u8) {
        let letters = self.text.chars().count().clamp(1, usize::from(2 * MAX_SIDE));
        (u8::try_from(letters.div_ceil(2)).unwrap_or(MAX_SIDE), 1)
    }

    /// Its rectangle.
    pub fn area(&self) -> Area {
        Area::new(self.at, self.size())
    }
}

impl PanelFrame {
    /// Its rectangle.
    pub fn area(&self) -> Area {
        Area::wide(self.at, self.size)
    }
}

impl DesignedPanel {
    /// The widget that shows the item called `name`.
    pub fn widget(&self, name: &str) -> Option<&PanelWidget> {
        self.widgets.iter().find(|w| w.bind == name)
    }

    /// Follows an exposed item that was renamed.
    pub fn rename(&mut self, from: &str, to: &str) {
        for widget in &mut self.widgets {
            if widget.bind == from {
                widget.bind = to.to_string();
                // A caption that is the name goes with it.
                widget.caption.take_if(|caption| caption == from);
            }
        }
    }

    /// Removes the widget of an item that is no longer exposed.
    pub fn drop_item(&mut self, name: &str) {
        self.widgets.retain(|w| w.bind != name);
    }
}

/// The look of a widget on a designed panel. The rest of a widget, such as
/// a number's symbol, follows from its item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PanelKind {
    /// A rotary knob.
    Knob,
    /// A vertical fader.
    Fader,
    /// A horizontal fader.
    HorizontalFader,
    /// A number field.
    Number,
    /// An on and off switch.
    Toggle,
    /// A select list.
    Select,
    /// A box for a choice of exactly two names, which a click changes.
    TwoWay,
    /// A play button.
    Button,
    /// A light.
    Light,
    /// A value as text.
    Readout,
    /// A meter.
    Meter,
    /// A scope.
    Scope,
    /// A whole crossing grid, one widget for all of its parts. It is the
    /// only kind a grid can have, and it keeps its own size.
    Crossings,
    /// A name this build does not know. Settling replaces it.
    Unknown,
}

impl PanelKind {
    /// Every kind with the name the file writes.
    const NAMES: &'static [(&'static str, Self)] = &[
        ("Knob", Self::Knob),
        ("Fader", Self::Fader),
        ("HorizontalFader", Self::HorizontalFader),
        ("Number", Self::Number),
        ("Toggle", Self::Toggle),
        ("Select", Self::Select),
        ("TwoWay", Self::TwoWay),
        ("Button", Self::Button),
        ("Light", Self::Light),
        ("Readout", Self::Readout),
        ("Meter", Self::Meter),
        ("Scope", Self::Scope),
        ("Crossings", Self::Crossings),
    ];

    /// The kind as the file writes it.
    pub fn name(self) -> &'static str {
        Self::NAMES
            .iter()
            .find(|(_, kind)| *kind == self)
            .map_or("Unknown", |(name, _)| name)
    }

    /// The kind a file's name stands for.
    fn named(name: &str) -> Self {
        Self::NAMES
            .iter()
            .find(|(n, _)| *n == name)
            .map_or(Self::Unknown, |(_, kind)| *kind)
    }
}

impl Serialize for PanelKind {
    /// Writes the bare name.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let index = Self::NAMES.iter().position(|(_, kind)| kind == self);
        let index = u32::try_from(index.unwrap_or(Self::NAMES.len())).unwrap_or(u32::MAX);
        serializer.serialize_unit_variant("PanelKind", index, self.name())
    }
}

impl<'de> Deserialize<'de> for PanelKind {
    /// Reads any bare name: one from a newer build is not an error, so the
    /// patch opens.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Kind;
        impl<'de> Visitor<'de> for Kind {
            type Value = PanelKind;

            /// What was expected, for an error.
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("the name of a widget")
            }

            /// The bare name.
            fn visit_enum<A: EnumAccess<'de>>(self, access: A) -> Result<PanelKind, A::Error> {
                let (Name(kind), rest) = access.variant::<Name>()?;
                rest.unit_variant()?;
                Ok(kind)
            }
        }
        deserializer.deserialize_enum("PanelKind", &[], Kind)
    }
}

/// The name of a [`PanelKind`] in a file.
struct Name(PanelKind);

impl<'de> Deserialize<'de> for Name {
    /// Reads an identifier.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Word;
        impl Visitor<'_> for Word {
            type Value = Name;

            /// What was expected, for an error.
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("the name of a widget")
            }

            /// The word.
            fn visit_str<E: de::Error>(self, word: &str) -> Result<Name, E> {
                Ok(Name(PanelKind::named(word)))
            }
        }
        deserializer.deserialize_identifier(Word)
    }
}

#[cfg(test)]
mod tests;
