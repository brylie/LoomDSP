//! Which part of each step a step grid shows and edits: its value, or one
//! of its attributes (`docs/design/panel-widgets.md`, Step grid, Step
//! attributes).

/// What every cell of a step grid shows and edits, as its attribute picker
/// says. Value is the normal view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GridAttribute {
    /// The gate and the value: the normal view.
    #[default]
    Value,
    /// How likely the step plays, from 0 to 1.
    Chance,
    /// How many equal parts the step has, from 1 to 4.
    Repeat,
    /// Whether the step is accented.
    Accent,
}

impl GridAttribute {
    /// Every attribute, in the order the picker lists them.
    pub const ALL: [Self; 4] = [Self::Value, Self::Chance, Self::Repeat, Self::Accent];

    /// The name the picker shows.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Value => "Value",
            Self::Chance => "Chance",
            Self::Repeat => "Repeat",
            Self::Accent => "Accent",
        }
    }

    /// Its place in the picker's list, counted from 0.
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The attribute at `index` in the picker's list, or `None` past its end.
    pub const fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::Value),
            1 => Some(Self::Chance),
            2 => Some(Self::Repeat),
            3 => Some(Self::Accent),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
