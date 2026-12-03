//! What a sub-patch shows on its own surface, and its form in the file.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;

/// An inner parameter or display exposed on the sub-patch
/// (`docs/design/sub-patches.md`, Exposing).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "RawExposed", into = "RawExposed")]
pub struct Exposed {
    /// The name on the sub-patch. An instance's `params` use it.
    pub name: String,
    /// The inner module's ID in the definition.
    pub module: u32,
    /// What it shows of that module.
    pub item: ItemRef,
    /// A narrower range in the same unit, as `(min, max)`. The value is
    /// clamped to it, not rescaled. Absent means the parameter's own range.
    /// Only a parameter can have one.
    pub range: Option<(f32, f32)>,
}

impl Exposed {
    /// The inner parameter's name, or `None` for a display. Code about
    /// values, ranges, assignments, and MIDI asks this, so a display can
    /// never reach it.
    pub fn param(&self) -> Option<&str> {
        self.item.as_param()
    }

    /// This entry as the level outside sees it: its name on the surface, and
    /// the kind of thing behind it.
    pub fn outward(&self) -> ItemRef {
        ItemRef {
            kind: self.item.kind,
            name: self.name.clone(),
        }
    }

    /// True when [`Exposed::outward`] is `item`.
    pub fn is_outward(&self, item: &ItemRef) -> bool {
        self.item.kind == item.kind && self.name == item.name
    }
}

/// What kind of thing an exposed item stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ItemKind {
    /// A parameter.
    Param,
    /// A display value, which a light or a readout shows.
    Display,
    /// An output's probe, which a meter or a scope shows.
    Output,
}

impl ItemKind {
    /// The kind as an error names it.
    pub fn word(self) -> &'static str {
        match self {
            Self::Param => "parameter",
            Self::Display => "display",
            Self::Output => "output",
        }
    }
}

/// One thing of a module that can be exposed: its kind and its name. A
/// parameter and a display can share a name, so neither is enough alone. On
/// a nested instance the name is one of its exposed names.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ItemRef {
    /// What kind of thing it is.
    pub kind: ItemKind,
    /// Its name.
    pub name: String,
}

impl ItemRef {
    /// The parameter called `name`.
    pub fn param(name: impl Into<String>) -> Self {
        Self {
            kind: ItemKind::Param,
            name: name.into(),
        }
    }

    /// The display value called `name`.
    pub fn display(name: impl Into<String>) -> Self {
        Self {
            kind: ItemKind::Display,
            name: name.into(),
        }
    }

    /// The probe of the output called `name`.
    pub fn output(name: impl Into<String>) -> Self {
        Self {
            kind: ItemKind::Output,
            name: name.into(),
        }
    }

    /// The parameter's name, or `None` for a display.
    pub fn as_param(&self) -> Option<&str> {
        (self.kind == ItemKind::Param).then_some(self.name.as_str())
    }
}

impl fmt::Display for ItemRef {
    /// The kind and the name, as an error says it: "parameter `cutoff`".
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} `{}`", self.kind.word(), self.name)
    }
}

/// An [`Exposed`] as the file writes it: one key says what it stands for
/// (sub-patches.md, File format). Each key is a plain string, and absent
/// when unset.
#[derive(Serialize, Deserialize)]
#[serde(rename = "Exposed")]
struct RawExposed {
    name: String,
    module: u32,
    #[serde(default, skip_serializing_if = "Option::is_none", with = "plain")]
    param: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", with = "plain")]
    display: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", with = "plain")]
    output: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    range: Option<(f32, f32)>,
}

/// An optional string written as itself, not as `Some("...")`.
mod plain {
    use super::{Deserialize, Deserializer, Serialize, Serializer};

    /// Writes the string. The field is skipped when it is absent.
    pub fn serialize<S: Serializer>(value: &Option<String>, serializer: S) -> Result<S::Ok, S::Error> {
        value.as_deref().unwrap_or_default().serialize(serializer)
    }

    /// Reads the string of a key that is present.
    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
        String::deserialize(deserializer).map(Some)
    }
}

impl TryFrom<RawExposed> for Exposed {
    type Error = String;

    /// Refuses an entry with no key or with two, and a range on a
    /// display or an output, naming the item.
    fn try_from(raw: RawExposed) -> Result<Self, Self::Error> {
        let mut keys = [
            raw.param.map(ItemRef::param),
            raw.display.map(ItemRef::display),
            raw.output.map(ItemRef::output),
        ]
        .into_iter()
        .flatten();
        let Some(item) = keys.next() else {
            return Err(format!(
                "exposed item `{}` needs one of `param`, `display`, and `output`",
                raw.name
            ));
        };
        if keys.next().is_some() {
            return Err(format!(
                "exposed item `{}` has more than one of `param`, `display`, and `output`",
                raw.name
            ));
        }
        if raw.range.is_some() && item.kind != ItemKind::Param {
            return Err(format!(
                "exposed item `{}` is not a parameter, and only a parameter has a range",
                raw.name
            ));
        }
        Ok(Self {
            name: raw.name,
            module: raw.module,
            item,
            range: raw.range,
        })
    }
}

impl From<Exposed> for RawExposed {
    /// The entry's one key, and its range.
    fn from(exposed: Exposed) -> Self {
        let (mut param, mut display, mut output) = (None, None, None);
        let name = Some(exposed.item.name);
        match exposed.item.kind {
            ItemKind::Param => param = name,
            ItemKind::Display => display = name,
            ItemKind::Output => output = name,
        }
        Self {
            name: exposed.name,
            module: exposed.module,
            param,
            display,
            output,
            range: exposed.range,
        }
    }
}

#[cfg(test)]
mod tests;
