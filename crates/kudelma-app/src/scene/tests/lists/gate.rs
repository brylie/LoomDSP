//! The gate set's entries in the lists of `scene/tests/`.

use kudelma_modules::gate;

/// The gate set's part of [`super::ROWS_OFF_CENTRE`].
pub(super) const ROWS_OFF_CENTRE: &[(&str, u8)] = &[
    // Each knob stands under its mode list, so Length and Delay line up with
    // Length mode and Delay mode, and Retrigger has none under it.
    (gate::SHAPER.id, 3),
];
