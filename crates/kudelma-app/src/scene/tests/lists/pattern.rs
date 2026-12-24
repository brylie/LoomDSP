//! The pattern set's entries in the lists of `scene/tests/`.

use kudelma_modules::{chaos, pattern};

/// The pattern set's part of [`super::ROWS_OFF_CENTRE`]: the controls stand
/// right of the orbit's picture.
pub(super) const ROWS_OFF_CENTRE: &[(&str, u8)] = &[
    (chaos::ATTRACTOR.id, 3),
    (chaos::ITERATED_MAP.id, 3),
    (pattern::ESCAPE_TIME.id, 3),
];
