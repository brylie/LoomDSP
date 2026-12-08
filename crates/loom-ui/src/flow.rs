//! The flows: a row, a column, a stack, a space, and a check box's row.
//! Each only arranges what is inside it; the look around it, its role, and
//! its keys are the element's, not its kind's.

use crate::layout::{Arrange, Grow, Leaf};

/// Which flow an element is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Flow {
    /// Its children side by side.
    Row,
    /// Its children one under another.
    Column,
    /// Its children on top of one another.
    Stack,
    /// Room with nothing in it.
    Space,
    /// A check box: its box beside its label, by its `CheckBox` role
    /// (ui-layer.md, section 6, rule 11).
    CheckBox,
}

/// A row, a column, or a stack arranges its children as it says, aligned
/// as the element says; a check box's box sits at the top of its label's
/// first line; a space has nothing to arrange.
pub(crate) fn arrange(flow: &Flow) -> Arrange {
    match flow {
        Flow::Row => Arrange::Row,
        Flow::Column => Arrange::Column,
        Flow::Stack => Arrange::Stack,
        Flow::CheckBox => Arrange::Labelled,
        Flow::Space => Arrange::Leaf,
    }
}

/// No content of its own: a flow is what is inside it.
pub(crate) fn grow(_flow: Flow, _grow: &mut Grow<'_>) -> Option<Leaf> {
    None
}

/// A row, for the tests that check every block kind.
#[cfg(test)]
pub(crate) fn sample() -> Flow {
    Flow::Row
}
