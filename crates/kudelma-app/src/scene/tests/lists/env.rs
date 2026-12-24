//! The env set's entries in the lists of `scene/tests/`.

use kudelma_modules::env;
/// The env set's part of [`super::ROWS_OFF_CENTRE`].
pub(super) const ROWS_OFF_CENTRE: &[(&str, u8)] = &[
    // The knobs stand under their lists, Filter's and Detect's, and the
    // level meter stands the panel's full height on the right.
    (env::ENVELOPE_FOLLOWER.id, 3),
];
