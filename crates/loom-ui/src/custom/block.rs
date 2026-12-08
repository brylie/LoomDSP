//! A custom element's place in the layout. Its node has no content the
//! layout measures; its record keeps its kind, so the runtime can make,
//! keep, or drop its state at each layout. Everything else it does is the
//! rest of `custom.rs`.

use crate::CustomKind;
use crate::layout::{Arrange, Grow, Leaf};

/// Nothing to arrange: it draws and lays out its own inside.
pub(crate) fn arrange(_kind: &CustomKind) -> Arrange {
    Arrange::Leaf
}

/// No content the layout measures; its kind goes on its record.
pub(crate) fn grow(kind: CustomKind, grow: &mut Grow<'_>) -> Option<Leaf> {
    grow.custom = Some(kind);
    None
}

/// A custom element of the kind "meter", for the tests that check every
/// block kind.
#[cfg(test)]
pub(crate) fn sample() -> CustomKind {
    CustomKind::new("meter")
}
