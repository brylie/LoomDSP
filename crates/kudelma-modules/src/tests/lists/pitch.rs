//! The pitch set's entries in the lists of `tests.rs`.

use super::AnyKey;
use crate::pitch;
use kudelma_core::{ParamKey, display, param};
/// The pitch set's part of [`super::INSPECTOR_ONLY`].
pub(super) const INSPECTOR_ONLY: &[ParamKey] = &[
    // The roots are marked on the keys grid (scale-and-tuning.md), which
    // is not built yet; until then they are set in the inspector.
    param!(pitch::SCALE, "root1"),
    param!(pitch::SCALE, "root2"),
    param!(pitch::SCALE, "root3"),
    param!(pitch::SCALE, "root4"),
    param!(pitch::SCALE, "root5"),
    param!(pitch::SCALE, "root6"),
    param!(pitch::SCALE, "root7"),
    param!(pitch::SCALE, "root8"),
    // Its scale setting is in the inspector, as the Chord Sequencer's is
    // (p2-modules.md, Chord Sequencer, Panel).
    param!(pitch::MATH, "scale"),
];

/// The pitch set's part of [`super::NON_KNOB`].
pub(super) const NON_KNOB: &[ParamKey] = &[
    param!(pitch::SCALE, "tuning"),
    param!(pitch::SCALE, "mode"),
    param!(pitch::QUANTISE, "mode"),
    param!(pitch::QUANTISE, "scale"),
    // Chord's named choices are lists (p2-modules.md, Chord).
    param!(pitch::CHORD, "note"),
    param!(pitch::CHORD, "shape"),
    param!(pitch::CHORD, "drop"),
];

/// The pitch set's part of [`super::KEYS_NOT_FROM_LABELS`].
pub(super) const KEYS_NOT_FROM_LABELS: &[AnyKey] = &[
    // The scale in use, captioned "Scale" beside the scale it shows.
    AnyKey::Display(display!(pitch::SCALE, "active")),
];
