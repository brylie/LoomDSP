//! The acoustic set's entries in the lists of `tests.rs`.

use crate::acoustic;
use kudelma_core::{ParamKey, param};

/// The acoustic set's part of [`super::MULTIPLES`]: how big it is and how long
/// it rings next to the real one are ratios.
pub(super) const MULTIPLES: &[ParamKey] = &[
    param!(acoustic::BARS, "ring"),
    param!(acoustic::BELLS, "ring"),
    param!(acoustic::CYMBAL, "ring"),
    param!(acoustic::CYMBAL, "size"),
    param!(acoustic::DRUM, "ring"),
    param!(acoustic::PLUCKED_STRING, "ring"),
    param!(acoustic::SHAKER, "settling"),
    param!(acoustic::SHAKER, "size"),
    param!(acoustic::SHAKER, "ring"),
];

/// The acoustic set's part of [`super::INSPECTOR_ONLY`]: Octave is set once
/// for a part, as a cello line under a violin's, and rarely played.
pub(super) const INSPECTOR_ONLY: &[ParamKey] = &[
    param!(acoustic::BARS, "octave"),
    param!(acoustic::BELLS, "octave"),
    param!(acoustic::BOWED_STRING, "octave"),
    param!(acoustic::DRUM, "octave"),
    param!(acoustic::PLUCKED_STRING, "octave"),
    param!(acoustic::STRING_SECTION, "octave"),
];

/// The acoustic set's part of [`super::NON_KNOB`].
pub(super) const NON_KNOB: &[ParamKey] = &[
    param!(acoustic::BARS, "instrument"),
    param!(acoustic::BARS, "let_ring"),
    param!(acoustic::BELLS, "instrument"),
    param!(acoustic::BELLS, "let_ring"),
    param!(acoustic::BOWED_STRING, "instrument"),
    param!(acoustic::BOWED_STRING, "technique"),
    param!(acoustic::BOWED_STRING, "bow_length"),
    param!(acoustic::CYMBAL, "instrument"),
    param!(acoustic::DRUM, "instrument"),
    param!(acoustic::PLUCKED_STRING, "instrument"),
    param!(acoustic::PLUCKED_STRING, "technique"),
    param!(acoustic::PLUCKED_STRING, "let_ring"),
    param!(acoustic::SHAKER, "instrument"),
    param!(acoustic::STRING_SECTION, "instrument"),
    param!(acoustic::STRING_SECTION, "technique"),
    param!(acoustic::STRING_SECTION, "bow_length"),
    param!(acoustic::STRING_SECTION, "players"),
];

/// The acoustic set's part of [`super::STREAMS`].
#[rustfmt::skip]
pub(super) const STREAMS: &[&crate::rand::Streams] = &[
    &acoustic::BOWED_STREAMS,
    &acoustic::CYMBAL_STREAMS,
    &acoustic::DRUM_STREAMS,
    &acoustic::SECTION_STREAMS,
    &acoustic::SHAKEN_STREAMS,
];
