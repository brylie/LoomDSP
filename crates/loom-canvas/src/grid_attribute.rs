//! Which part of each step a step grid shows and edits: its value, or one
//! of its attributes (`docs/design/panel-widgets.md`, Step grid, Step
//! attributes).
//!
//! An attribute view keeps the grid's gestures, keys, and screen reader
//! nodes: Chance and Repeat take a lane as a value lane does, and Accent as
//! a gate lane does. A chord lane stays a chord lane in every view. The
//! canvas reads each lane and cell through [`GridAttribute::form`] and
//! [`GridAttribute::cell`]; the app writes an edit to the attribute that
//! showed when it was made.

use crate::data_view::{GridCell, LaneForm};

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

    /// How a lane of `form` takes the pointer and the keys in this view:
    /// as a value lane for Chance and Repeat, a gate lane for Accent, and
    /// as itself in the Value view and for chords.
    pub const fn form(self, form: LaneForm) -> LaneForm {
        match (self, form) {
            (_, LaneForm::Chords) | (Self::Value, _) => form,
            (Self::Chance | Self::Repeat, _) => LaneForm::Values,
            (Self::Accent, _) => LaneForm::Gates,
        }
    }

    /// `cell`, of a lane of `form`, as this view's gestures and keys read
    /// it: its chance or its repeat as the value, from 0 to 1, or its
    /// accent as the gate. Drawing and the screen reader read the cell
    /// itself, since an off gate shows apart.
    pub fn cell(self, form: LaneForm, cell: GridCell) -> GridCell {
        match (self, form) {
            (_, LaneForm::Chords) | (Self::Value, _) => cell,
            (Self::Chance, _) => GridCell {
                value: cell.chance,
                ..cell
            },
            (Self::Repeat, _) => GridCell {
                value: repeat_value(cell.repeat),
                ..cell
            },
            (Self::Accent, _) => GridCell {
                on: cell.accent,
                ..cell
            },
        }
    }

    /// What `cell`, of a lane of `form`, says in this view after its place:
    /// "chance 50%", "repeat 2 times" ("repeat 1 time" at 1), or "accent
    /// on", and ", gate off" after it for an off gate, the cue the faint
    /// fill and the tick give the eye. `None` in the Value view and for a
    /// chord, which say what they say there.
    pub fn words(self, form: LaneForm, cell: GridCell) -> Option<String> {
        let said = match (self, form) {
            (_, LaneForm::Chords) | (Self::Value, _) => return None,
            (Self::Chance, _) => format!("chance {}%", (cell.chance * 100.0).round()),
            (Self::Repeat, _) => {
                let times = if cell.repeat == 1 { "time" } else { "times" };
                format!("repeat {} {times}", cell.repeat)
            }
            (Self::Accent, _) => format!("accent {}", if cell.accent { "on" } else { "off" }),
        };
        let off = matches!(form, LaneForm::Gates | LaneForm::Both) && !cell.on;
        Some(if off { format!("{said}, gate off") } else { said })
    }

    /// A cell's `value` from 0 to 1, as this view reads it, one step up or
    /// down, as a screen reader's Increment and Decrement move it: one
    /// stop of a repeat, or 1% ([`crate::grid_value_step`]).
    pub fn stepped(self, value: f32, up: bool) -> f32 {
        match self {
            Self::Repeat => {
                let by = if up { REPEAT_STOP } else { -REPEAT_STOP };
                repeat_value(repeat_of(value + by))
            }
            _ => crate::grid_value_step(value, up),
        }
    }

    /// The cell's value from 0 to 1 that a screen reader's SetValue of
    /// `number` sets in this view: a repeat from 1 to 4, rounded, or a
    /// number kept from 0 to 1.
    pub fn from_number(self, number: f64) -> f32 {
        match self {
            Self::Repeat => repeat_value(number.round().clamp(1.0, f64::from(MOST_REPEAT)) as u8),
            _ => (number as f32).clamp(0.0, 1.0),
        }
    }

    /// One arrow's step on a grabbed cell in this view, from 0 to 1: one
    /// stop of a repeat, with Shift too, or `step` for a value or a
    /// chance.
    pub fn arrow_step(self, step: f32) -> f32 {
        match self {
            Self::Repeat => REPEAT_STOP,
            _ => step,
        }
    }

    /// One Page key's step on a grabbed cell in this view: the whole range
    /// for a repeat, so Page Up goes to 4 and Page Down to 1, or `page`
    /// for a value or a chance.
    pub fn page_step(self, page: f32) -> f32 {
        match self {
            Self::Repeat => 1.0,
            _ => page,
        }
    }
}

/// The most parts a step's repeat has: its stops are 1 to this.
pub const MOST_REPEAT: u8 = 4;

/// One repeat stop as a cell's value from 0 to 1: a third.
pub const REPEAT_STOP: f32 = 1.0 / (MOST_REPEAT - 1) as f32;

/// `repeat` as a cell's value from 0 to 1: 1 at 0 and 4 at 1, its stops a
/// third apart.
pub fn repeat_value(repeat: u8) -> f32 {
    f32::from(repeat.clamp(1, MOST_REPEAT) - 1) * REPEAT_STOP
}

/// The repeat a cell's `value` from 0 to 1 stands for: the nearest stop, so
/// a drag by height snaps to 1 to 4.
pub fn repeat_of(value: f32) -> u8 {
    1 + (value.clamp(0.0, 1.0) / REPEAT_STOP).round() as u8
}

#[cfg(test)]
mod tests;
