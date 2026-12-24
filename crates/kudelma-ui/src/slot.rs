//! A slot: the place of another panel, by its key, laid out inside this
//! one (ui-layer.md, section 4). Its size, when it shrinks, is the panel's.

use crate::layout::{Arrange, Grow, Leaf};
use kudelma_ui_core::UiId;

/// Nothing to arrange: the panel in it is laid out on its own.
pub(crate) fn arrange(_panel: &UiId) -> Arrange {
    Arrange::Leaf
}

/// A leaf that asks the panel its size when it shrinks, numbered among
/// the layout's slots, with the panel kept on its record.
pub(crate) fn grow(panel: UiId, grow: &mut Grow<'_>) -> Option<Leaf> {
    let index = grow.slots.len();
    grow.slots.push((panel.clone(), grow.index));
    grow.slot = Some(panel.clone());
    Some(Leaf::Slot {
        panel,
        index,
        shrink_width: grow.shrinks.0,
        shrink_height: grow.shrinks.1,
    })
}

/// A slot for the panel "inner", for the tests that check every block
/// kind.
#[cfg(test)]
pub(crate) fn sample() -> UiId {
    UiId::panel("inner")
}
