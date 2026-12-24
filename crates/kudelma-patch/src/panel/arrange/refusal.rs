//! Why a change to a panel is refused, as the status line says it
//! (`docs/design/panels.md`, What is said).

use super::{MOST_MARKS, Way};
use std::fmt;

/// Why a change to a panel is refused. It leaves the panel as it was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// There is no free place that way.
    NoRoom(Way),
    /// There is no free place at all.
    NoRoomThere,
    /// What this name belongs to is in the way. Empty for a frame with no
    /// title.
    InTheWay(String),
    /// [`Refusal::InTheWay`] of a resize.
    CannotResize(String),
    /// This item cannot grow.
    OneSize(String),
    /// It is as small as it can be.
    Smallest,
    /// Align would make items overlap. The items go to one column, so they
    /// are to be in rows of their own.
    OverlapInRows,
    /// Align would make items overlap. The items go to one row.
    OverlapInColumns,
    /// The items do not fit between the first and the last.
    NotEnoughRoom,
    /// Nothing that can be moved is selected.
    SelectItem,
    /// Two items are needed.
    SelectTwo,
    /// Three items are needed.
    SelectThree,
    /// One item that can grow is needed.
    SelectOne,
    /// A widget is needed.
    SelectControl,
    /// A frame is needed.
    SelectFrame,
    /// A frame is selected, and frames do not nest.
    FrameInFrame,
    /// The item of this name has no such widget.
    OtherGroup(String),
    /// A label must say something. It keeps this text.
    LabelNeedsText(String),
    /// There is no place for a new label.
    NoRoomForLabel,
    /// There is no place for a new frame.
    NoRoomForFrame,
    /// There are as many labels as there can be.
    MostLabels,
    /// There are as many frames as there can be.
    MostFrames,
}

/// What the item called `name` is called at the start of a sentence.
fn called(name: &str) -> &str {
    if name.is_empty() { "A frame" } else { name }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::NoRoom(Way::Left) => "No room to the left",
            Self::NoRoom(Way::Right) => "No room to the right",
            Self::NoRoom(Way::Up) => "No room above",
            Self::NoRoom(Way::Down) => "No room below",
            Self::NoRoomThere => "No room there. Nothing moved.",
            Self::InTheWay(name) => return write!(f, "{} is in the way. Move it first.", called(name)),
            Self::CannotResize(name) => return write!(f, "Cannot resize: {} is in the way.", called(name)),
            Self::OneSize(name) => return write!(f, "{name} has one size."),
            Self::Smallest => "Already at its smallest size.",
            Self::OverlapInRows => "These would overlap. Align them one row at a time.",
            Self::OverlapInColumns => "These would overlap. Align them one column at a time.",
            Self::NotEnoughRoom => "Not enough room to distribute. Move the first and last apart, or select fewer.",
            Self::SelectItem => "Select an item",
            Self::SelectTwo => "Select two or more items",
            Self::SelectThree => "Select three or more items",
            Self::SelectOne => "Select one control or frame that can grow",
            Self::SelectControl => "Select a control",
            Self::SelectFrame => "Select a frame",
            Self::FrameInFrame => "A frame cannot hold a frame",
            Self::OtherGroup(name) => return write!(f, "{name} has no such widget."),
            Self::LabelNeedsText(kept) => return write!(f, "A label needs text. Kept \"{kept}\"."),
            Self::NoRoomForLabel => "No room for a label. Move something first.",
            Self::NoRoomForFrame => "No room for a frame. Move something first.",
            Self::MostLabels => return write!(f, "The panel has {MOST_MARKS} labels, the most it can have."),
            Self::MostFrames => return write!(f, "The panel has {MOST_MARKS} frames, the most it can have."),
        };
        f.write_str(text)
    }
}
