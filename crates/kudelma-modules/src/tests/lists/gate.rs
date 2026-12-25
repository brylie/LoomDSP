//! The gate set's entries in the lists of `tests.rs`.

use crate::gate;
use kudelma_core::{ParamKey, param};

/// The gate set's part of [`super::INSPECTOR_ONLY`].
pub(super) const INSPECTOR_ONLY: &[ParamKey] = &[
    param!(gate::AUTOMATON, "seed"),
    // Its scale setting is in the inspector, as Pitch Math's is
    // (generators.md, Melody Chain, Panel).
    param!(gate::MARKOV, "scale"),
];

/// The gate set's part of [`super::NON_KNOB`].
pub(super) const NON_KNOB: &[ParamKey] = &[
    param!(gate::EUCLID, "source"),
    param!(gate::SHAPER, "length_mode"),
    param!(gate::SHAPER, "delay_mode"),
    param!(gate::SHAPER, "retrigger"),
    param!(gate::REPEATER, "mode"),
    param!(gate::REPEATER, "time_mode"),
    param!(gate::AUTOMATON, "source"),
    param!(gate::AUTOMATON, "start"),
    param!(gate::MARKOV, "source"),
    param!(gate::MARKOV, "learn"),
    param!(gate::MARKOV, "style"),
];

/// The gate set's part of [`super::TIMES_FROM_0`].
pub(super) const TIMES_FROM_0: &[ParamKey] = &[param!(gate::SHAPER, "delay")];

/// The gate set's part of [`super::STREAMS`].
#[rustfmt::skip]
pub(super) const STREAMS: &[&crate::rand::Streams] = &[
    &crate::gate::automaton::AUTOMATON_STREAMS,
    &crate::gate::markov::MARKOV_STREAMS,
];
