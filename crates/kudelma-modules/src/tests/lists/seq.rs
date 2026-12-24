//! The sequencer set's entries in the lists of `tests.rs`.

use super::AnyKey;
use crate::seq;
use kudelma_core::{ParamKey, param};

/// The sequencer set's part of [`super::INSPECTOR_ONLY`]: the lane types,
/// the scale, and the seed are in the inspector (p2-modules.md,
/// Multi-lane sequencer, Panel).
pub(super) const INSPECTOR_ONLY: &[ParamKey] = &[
    param!(seq::LANES, "type1"),
    param!(seq::LANES, "type2"),
    param!(seq::LANES, "type3"),
    param!(seq::LANES, "type4"),
    param!(seq::LANES, "scale"),
    param!(seq::LANES, "root"),
    param!(seq::LANES, "seed"),
];

/// The sequencer set's part of [`super::NON_KNOB`]: the source and the
/// rates are select lists. The division and lengths are numbers, in
/// `MOVED` of `panels.rs`.
pub(super) const NON_KNOB: &[ParamKey] = &[
    param!(seq::LANES, "read"),
    param!(seq::LANES, "rate1"),
    param!(seq::LANES, "rate2"),
    param!(seq::LANES, "rate3"),
    param!(seq::LANES, "rate4"),
];

/// The sequencer set's part of [`super::KEYS_NOT_FROM_LABELS`].
pub(super) const KEYS_NOT_FROM_LABELS: &[AnyKey] = &[
    // Chord's step reader, shared, so it keeps Chord's key.
    AnyKey::Param(param!(seq::LANES, "read")),
];

/// The sequencer set's part of [`super::STREAMS`].
pub(super) const STREAMS: &[&crate::rand::Streams] = &[&seq::lanes::LANES_STREAMS];
