//! The pattern set's entries in the lists of `scene/tests/`.

use kudelma_modules::pattern;

/// The pattern set's part of [`super::ROWS_OFF_CENTRE`]: the controls stand
/// right of the orbit's picture.
pub(super) const ROWS_OFF_CENTRE: &[(&str, u8)] = &[(pattern::ESCAPE_TIME.id, 3)];
