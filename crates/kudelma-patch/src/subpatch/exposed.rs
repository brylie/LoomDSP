//! What a sub-patch shows on its own surface, and its form in the file.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;

/// An inner parameter or display exposed on the sub-patch
/// (`docs/design/sub-patches.md`, Exposing). A whole crossing grid is one
/// entry in the file, of [`ItemKind::Control`]; the hierarchy opens it into one
/// member entry for each parameter, each with its [`Exposed::grid`], and
/// closes them into one again when it writes the file.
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
    /// The hover text of its control on the sub-patch, in place of the inner
    /// item's description. Absent means the inner item's.
    pub hover: Option<String>,
    /// For a member of an opened grid: the grid it belongs to. Never in the
    /// file, which writes the grid as one entry.
    pub grid: Option<GridOf>,
}

/// The grid an opened member entry belongs to (sub-patches.md, Exposing a
/// whole crossing grid).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GridOf {
    /// The grid's name on the surface. The member's name is this, a space,
    /// and [`GridOf::param`].
    pub name: String,
    /// What the grid entry names: the module's grid key, or a nested
    /// instance's grid by its name on that instance's surface.
    pub key: String,
    /// The module's own parameter this member stands for, at every level.
    pub param: String,
    /// How many parts the whole grid has, so closing it up for the file can
    /// check that none is missing.
    pub parts: usize,
}

impl Exposed {
    /// An entry called `name` for `item` of the member `module`, with no
    /// range, hover text, or grid.
    pub fn new(name: impl Into<String>, module: u32, item: ItemRef) -> Self {
        Self {
            hover: None,
            name: name.into(),
            module,
            item,
            range: None,
            grid: None,
        }
    }

    /// The name of the member of grid `grid` for the module's parameter
    /// `param`: the grid's name, a space, and the parameter's.
    pub fn member_name(grid: &str, param: &str) -> String {
        format!("{grid} {param}")
    }

    /// The grid entry of `exposed` whose part is called `name`, and the
    /// part's parameter. `has` says whether a grid has that parameter, or
    /// `None` when no build can know, as for a grid on a placeholder. Of
    /// grids whose names both start `name`, such as "Mix" and "Mix A", a
    /// grid that lacks the parameter is passed over, and then the longest
    /// name wins: the name says all that is known of a placeholder's grid.
    pub fn part_of<'a, 'n>(
        exposed: &'a [Exposed],
        name: &'n str,
        has: impl Fn(&Exposed, &str) -> Option<bool>,
    ) -> Option<(&'a Exposed, &'n str)> {
        exposed
            .iter()
            .filter(|e| e.is_control())
            .filter_map(|grid| Some((grid, name.strip_prefix(grid.name.as_str())?.strip_prefix(' ')?)))
            .filter(|(grid, param)| has(grid, param) != Some(false))
            .max_by_key(|(grid, _)| grid.name.len())
    }

    /// True when this entry gives a parameter called `name` on its
    /// surface: its own, or as a whole grid one of its parts, which take
    /// the grid's name and a space in front. The flattener checks that the
    /// part is one of the grid's.
    pub fn gives_param(&self, name: &str) -> bool {
        match self.item.kind {
            ItemKind::Param => self.name == name,
            ItemKind::Control => name
                .strip_prefix(self.name.as_str())
                .is_some_and(|rest| rest.starts_with(' ')),
            ItemKind::Display | ItemKind::Output => false,
        }
    }

    /// True for a grid entry that is not opened, as the file has it, or as a
    /// placeholder module keeps it.
    pub fn is_control(&self) -> bool {
        self.item.kind == ItemKind::Control
    }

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
    /// A whole control of the module's panel, by its key: one surface item
    /// for everything it binds. Today only a crossing grid has a key
    /// (sub-patches.md, Exposing a whole crossing grid).
    Control,
}

impl ItemKind {
    /// The kind as an error names it.
    pub fn word(self) -> &'static str {
        match self {
            Self::Param => "parameter",
            Self::Display => "display",
            Self::Output => "output",
            Self::Control => "control",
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

    /// The whole control whose key is `name`, such as a crossing grid.
    pub fn control(name: impl Into<String>) -> Self {
        Self {
            kind: ItemKind::Control,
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
    #[serde(default, skip_serializing_if = "Option::is_none", with = "plain")]
    control: Option<String>,
    /// The key a whole control had before it was `control`. It is read only
    /// to be refused by name, never written, so an old file says what to
    /// change and never drops the control's values without a word.
    #[serde(default, skip_serializing, with = "plain")]
    grid: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    range: Option<(f32, f32)>,
    #[serde(default, skip_serializing_if = "Option::is_none", with = "plain")]
    hover: Option<String>,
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

    /// Refuses an entry with no key or with two, the old `grid` key, and a
    /// range on a display, an output, or a whole control, naming the item.
    fn try_from(raw: RawExposed) -> Result<Self, Self::Error> {
        if let Some(key) = &raw.grid {
            return Err(format!(
                "exposed item `{}` uses `grid`, which is now `control`: write `control: \"{key}\"`",
                raw.name
            ));
        }
        let mut keys = [
            raw.param.map(ItemRef::param),
            raw.display.map(ItemRef::display),
            raw.output.map(ItemRef::output),
            raw.control.map(ItemRef::control),
        ]
        .into_iter()
        .flatten();
        let Some(item) = keys.next() else {
            return Err(format!(
                "exposed item `{}` needs one of `param`, `display`, `output`, and `control`",
                raw.name
            ));
        };
        if keys.next().is_some() {
            return Err(format!(
                "exposed item `{}` has more than one of `param`, `display`, `output`, and `control`",
                raw.name
            ));
        }
        if raw.range.is_some() && item.kind == ItemKind::Control {
            return Err(format!(
                "exposed item `{}` is a whole control, and only a parameter has a range",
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
            hover: raw.hover,
            grid: None,
        })
    }
}

impl From<Exposed> for RawExposed {
    /// The entry's one key, and its range.
    fn from(exposed: Exposed) -> Self {
        let (mut param, mut display, mut output, mut control) = (None, None, None, None);
        let name = Some(exposed.item.name);
        match exposed.item.kind {
            ItemKind::Param => param = name,
            ItemKind::Display => display = name,
            ItemKind::Output => output = name,
            ItemKind::Control => control = name,
        }
        Self {
            name: exposed.name,
            module: exposed.module,
            param,
            display,
            output,
            control,
            grid: None,
            range: exposed.range,
            hover: exposed.hover,
        }
    }
}

#[cfg(test)]
mod tests;
