//! The fx set's entries in the lists of `tests.rs`.

use super::AnyKey;
use crate::fx;
use kudelma_core::{ParamKey, display, param};
/// The fx set's part of [`super::NON_KNOB`].
pub(super) const NON_KNOB: &[ParamKey] = &[
    param!(fx::buffer_repeat::BUFFER_REPEAT, "time_mode"),
    param!(fx::buffer_repeat::BUFFER_REPEAT, "note"),
    param!(fx::buffer_repeat::BUFFER_REPEAT, "reverse"),
    param!(fx::delay::DELAY, "mode"),
    param!(fx::delay::DELAY, "time_mode"),
    param!(fx::delay::DELAY, "note"),
    param!(fx::delay::DELAY, "change"),
    param!(fx::delay::DELAY, "interval"),
    param!(fx::reverb::REVERB, "mode"),
    param!(fx::reverb::REVERB, "interval"),
    param!(fx::modulated_delay::MODULATED_DELAY, "mode"),
    param!(fx::modulated_delay::MODULATED_DELAY, "rate_mode"),
    param!(fx::modulated_delay::MODULATED_DELAY, "note"),
    param!(fx::phaser::PHASER, "stages"),
    param!(fx::phaser::PHASER, "rate_mode"),
    param!(fx::phaser::PHASER, "note"),
    param!(fx::tape::TAPE, "speed"),
    param!(fx::tape::TAPE, "match"),
];

/// The fx set's part of [`super::TIMES_FROM_0`].
pub(super) const TIMES_FROM_0: &[ParamKey] = &[param!(fx::reverb::REVERB, "pre_delay")];

/// The fx set's part of [`super::KEYS_NOT_FROM_LABELS`].
pub(super) const KEYS_NOT_FROM_LABELS: &[AnyKey] = &[
    // The echo time now, a display; its label is what a player calls it.
    AnyKey::Display(display!(fx::delay::DELAY, "time_now")),
    // The key every taps face reads its time from; the label is the knob's.
    AnyKey::Display(display!(fx::modulated_delay::MODULATED_DELAY, "time_now")),
    // Ping-pong: the label is the word players search for, and the key
    // keeps the name patches already save (delay-effect.md, Parameters).
    AnyKey::Param(param!(fx::delay::DELAY, "spread")),
];

/// The fx set's part of [`super::INSPECTOR_ONLY`]: the Doubler's and Tape's
/// seeds, which a player sets once, as Noise's.
pub(super) const INSPECTOR_ONLY: &[ParamKey] = &[
    param!(fx::modulated_delay::MODULATED_DELAY, "seed"),
    param!(fx::tape::TAPE, "seed"),
];

/// The fx set's part of [`super::STREAMS`].
#[rustfmt::skip]
pub(super) const STREAMS: &[&crate::rand::Streams] = &[
    &fx::modulated_delay::MODULATED_DELAY_STREAMS,
    &fx::tape::TAPE_STREAMS,
];
