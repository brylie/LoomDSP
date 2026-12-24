//! The logic set's entries in the lists of `tests.rs`.

use super::AnyKey;
use crate::logic;
use kudelma_core::{ParamKey, display, output, param};

/// The logic set's part of [`super::INSPECTOR_ONLY`].
pub(super) const INSPECTOR_ONLY: &[ParamKey] = &[param!(logic::SHIFT_REGISTER, "seed")];

/// The logic set's part of [`super::NON_KNOB`].
pub(super) const NON_KNOB: &[ParamKey] = &[
    param!(logic::COMPARE, "mode"),
    param!(logic::LOGIC, "mode"),
    param!(logic::LOGIC, "invert"),
    param!(logic::MEMORY, "mode"),
    param!(logic::SHIFT_REGISTER, "mode"),
    param!(logic::SHIFT_REGISTER, "source"),
    param!(logic::VALUE_STACK, "order"),
];

/// The logic set's part of [`super::SWITCHES`].
pub(super) const SWITCHES: &[ParamKey] = &[param!(logic::LOGIC, "invert")];

/// The logic set's part of [`super::KEYS_NOT_FROM_LABELS`].
pub(super) const KEYS_NOT_FROM_LABELS: &[AnyKey] = &[
    // Lights named for their event, captioned with the event's verb.
    AnyKey::Display(display!(logic::COUNTER, "wrapped")),
    // Gates labelled with the state each is high in, which the lamp beside
    // it lights for. The key says what the jack gives.
    AnyKey::Output(output!(logic::STATE_MACHINE, "gate1")),
    AnyKey::Output(output!(logic::STATE_MACHINE, "gate2")),
    AnyKey::Output(output!(logic::STATE_MACHINE, "gate3")),
    AnyKey::Output(output!(logic::STATE_MACHINE, "gate4")),
    AnyKey::Output(output!(logic::STATE_MACHINE, "gate5")),
    AnyKey::Output(output!(logic::STATE_MACHINE, "gate6")),
    AnyKey::Output(output!(logic::STATE_MACHINE, "gate7")),
    AnyKey::Output(output!(logic::STATE_MACHINE, "gate8")),
];

/// The logic set's part of [`super::STREAMS`].
#[rustfmt::skip]
pub(super) const STREAMS: &[&crate::rand::Streams] = &[
    &logic::shift_register::SHIFT_REGISTER_STREAMS,
];
