//! The filter set's entries in the lists of `scene/tests/`.

use kudelma_modules::filter;

/// The filter set's part of [`super::ROWS_OFF_CENTRE`].
pub(super) const ROWS_OFF_CENTRE: &[(&str, u8)] = &[
    // Each back coefficient under the forward one of the same delay.
    (filter::biquad::BIQUAD.id, 3),
];
