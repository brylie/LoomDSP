//! The sequencer set's entries in the lists of `scene/tests/`.

use kudelma_modules::seq;

/// The sequencer set's part of [`super::ROWS_OFF_CENTRE`].
pub(super) const ROWS_OFF_CENTRE: &[(&str, u8)] = &[
    // The grid fills the panel's left and each row's length and rate its
    // right. Over them, Read and Division start at the left, and the view of
    // the cells ends at the grid's end.
    (seq::LANES.id, 0),
    (seq::LANES.id, 4),
    (seq::LANES.id, 6),
    (seq::LANES.id, 8),
    (seq::LANES.id, 10),
];
