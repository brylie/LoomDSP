//! The module lists that the checks in `tests.rs` and `tests/` read, joined
//! from one part per module set in `lists/`. A new module adds its entries to
//! its own set's file, and its set to a list's parts here if the set has none
//! yet (CONTRIBUTING.md, Lists Git can merge).

use super::AnyKey;
use kudelma_core::ParamKey;
use kudelma_test::lists::{count, join};

mod acoustic;
mod chaos;
mod clock;
mod display;
mod distort;
mod dynamics;
mod env;
mod eq;
mod field;
mod filter;
mod fx;
mod gate;
mod io;
mod level;
mod lfo;
mod logic;
mod math;
mod midi;
mod mix;
mod note;
mod osc;
mod pattern;
mod phase;
mod phys;
mod pitch;
mod rand;
mod route;
mod seq;
mod time;
mod transport;
mod ui;
mod voice;

/// The entries of [`INSPECTOR_ONLY`]'s sets.
pub(super) const INSPECTOR_ONLY: &[ParamKey] = &join::<_, { count(INSPECTOR_ONLY_PARTS) }>(INSPECTOR_ONLY_PARTS);

/// The sets' parts of [`INSPECTOR_ONLY`], one line each.
const INSPECTOR_ONLY_PARTS: &[&[ParamKey]] = &[
    // keep-sorted start
    acoustic::INSPECTOR_ONLY,
    chaos::INSPECTOR_ONLY,
    display::INSPECTOR_ONLY,
    field::INSPECTOR_ONLY,
    filter::INSPECTOR_ONLY,
    fx::INSPECTOR_ONLY,
    gate::INSPECTOR_ONLY,
    io::INSPECTOR_ONLY,
    lfo::INSPECTOR_ONLY,
    logic::INSPECTOR_ONLY,
    math::INSPECTOR_ONLY,
    midi::INSPECTOR_ONLY,
    note::INSPECTOR_ONLY,
    osc::INSPECTOR_ONLY,
    pattern::INSPECTOR_ONLY,
    phase::INSPECTOR_ONLY,
    phys::INSPECTOR_ONLY,
    pitch::INSPECTOR_ONLY,
    rand::INSPECTOR_ONLY,
    route::INSPECTOR_ONLY,
    seq::INSPECTOR_ONLY,
    ui::INSPECTOR_ONLY,
    voice::INSPECTOR_ONLY,
    // keep-sorted end
];

/// The entries of [`NON_KNOB`]'s sets.
pub(super) const NON_KNOB: &[ParamKey] = &join::<_, { count(NON_KNOB_PARTS) }>(NON_KNOB_PARTS);

/// The sets' parts of [`NON_KNOB`], one line each.
const NON_KNOB_PARTS: &[&[ParamKey]] = &[
    // keep-sorted start
    acoustic::NON_KNOB,
    chaos::NON_KNOB,
    clock::NON_KNOB,
    display::NON_KNOB,
    distort::NON_KNOB,
    dynamics::NON_KNOB,
    env::NON_KNOB,
    eq::NON_KNOB,
    filter::NON_KNOB,
    fx::NON_KNOB,
    gate::NON_KNOB,
    io::NON_KNOB,
    lfo::NON_KNOB,
    logic::NON_KNOB,
    math::NON_KNOB,
    midi::NON_KNOB,
    mix::NON_KNOB,
    note::NON_KNOB,
    osc::NON_KNOB,
    pattern::NON_KNOB,
    phase::NON_KNOB,
    pitch::NON_KNOB,
    rand::NON_KNOB,
    route::NON_KNOB,
    seq::NON_KNOB,
    time::NON_KNOB,
    transport::NON_KNOB,
    ui::NON_KNOB,
    voice::NON_KNOB,
    // keep-sorted end
];

/// The times that must reach 0, so they are on the time mapping: 0 at the
/// bottom, then logarithmic from 1 ms (modulation.md, Parameter mapping).
pub(super) const TIMES_FROM_0: &[ParamKey] = &join::<_, { count(TIMES_FROM_0_PARTS) }>(TIMES_FROM_0_PARTS);

/// The sets' parts of [`TIMES_FROM_0`], one line each.
const TIMES_FROM_0_PARTS: &[&[ParamKey]] = &[
    // keep-sorted start
    clock::TIMES_FROM_0,
    env::TIMES_FROM_0,
    fx::TIMES_FROM_0,
    gate::TIMES_FROM_0,
    midi::TIMES_FROM_0,
    note::TIMES_FROM_0,
    rand::TIMES_FROM_0,
    route::TIMES_FROM_0,
    // keep-sorted end
];

/// The entries of [`TRIMS_IN_DB`]'s sets.
pub(super) const TRIMS_IN_DB: &[ParamKey] = &join::<_, { count(TRIMS_IN_DB_PARTS) }>(TRIMS_IN_DB_PARTS);

/// The sets' parts of [`TRIMS_IN_DB`], one line each.
const TRIMS_IN_DB_PARTS: &[&[ParamKey]] = &[
    // keep-sorted start
    env::TRIMS_IN_DB,
    io::TRIMS_IN_DB,
    level::TRIMS_IN_DB,
    // keep-sorted end
];

/// The entries of [`MULTIPLES`]'s sets.
pub(super) const MULTIPLES: &[ParamKey] = &join::<_, { count(MULTIPLES_PARTS) }>(MULTIPLES_PARTS);

/// The sets' parts of [`MULTIPLES`], one line each.
const MULTIPLES_PARTS: &[&[ParamKey]] = &[
    // keep-sorted start
    acoustic::MULTIPLES,
    dynamics::MULTIPLES,
    env::MULTIPLES,
    eq::MULTIPLES,
    pattern::MULTIPLES,
    phys::MULTIPLES,
    // keep-sorted end
];

/// The entries of [`SWITCHES`]'s sets.
pub(super) const SWITCHES: &[ParamKey] = &join::<_, { count(SWITCHES_PARTS) }>(SWITCHES_PARTS);

/// The sets' parts of [`SWITCHES`], one line each.
const SWITCHES_PARTS: &[&[ParamKey]] = &[
    // keep-sorted start
    display::SWITCHES,
    filter::SWITCHES,
    io::SWITCHES,
    logic::SWITCHES,
    mix::SWITCHES,
    transport::SWITCHES,
    ui::SWITCHES,
    // keep-sorted end
];

/// Keys that use other words than their labels, each for a reason
/// (port-and-parameter-text.md, Keys).
pub(super) const KEYS_NOT_FROM_LABELS: &[AnyKey] =
    &join::<_, { count(KEYS_NOT_FROM_LABELS_PARTS) }>(KEYS_NOT_FROM_LABELS_PARTS);

/// The sets' parts of [`KEYS_NOT_FROM_LABELS`], one line each.
const KEYS_NOT_FROM_LABELS_PARTS: &[&[AnyKey]] = &[
    // keep-sorted start
    clock::KEYS_NOT_FROM_LABELS,
    display::KEYS_NOT_FROM_LABELS,
    filter::KEYS_NOT_FROM_LABELS,
    fx::KEYS_NOT_FROM_LABELS,
    logic::KEYS_NOT_FROM_LABELS,
    note::KEYS_NOT_FROM_LABELS,
    phase::KEYS_NOT_FROM_LABELS,
    pitch::KEYS_NOT_FROM_LABELS,
    seq::KEYS_NOT_FROM_LABELS,
    // keep-sorted end
];

/// The parameters labelled Gain or Level that are saved as a number of dB,
/// because the value is itself a boost or a level of a made signal
/// (ADR-0076, rule 2).
pub(super) const NUMBERS_OF_DB: &[ParamKey] = &join::<_, { count(NUMBERS_OF_DB_PARTS) }>(NUMBERS_OF_DB_PARTS);

/// The sets' parts of [`NUMBERS_OF_DB`], one line each.
const NUMBERS_OF_DB_PARTS: &[&[ParamKey]] = &[
    // keep-sorted start
    eq::NUMBERS_OF_DB,
    math::NUMBERS_OF_DB,
    // keep-sorted end
];

/// Every module that draws seeded random numbers, by its streams
/// ([`crate::rand::Streams`]). A module that declares streams adds them to
/// its set's part, so the check that no two streams start alike covers it.
pub(super) const STREAMS: &[&crate::rand::Streams] = &join::<_, { count(STREAMS_PARTS) }>(STREAMS_PARTS);

/// The sets' parts of [`STREAMS`], one line each.
const STREAMS_PARTS: &[&[&crate::rand::Streams]] = &[
    // keep-sorted start
    acoustic::STREAMS,
    chaos::STREAMS,
    field::STREAMS,
    fx::STREAMS,
    gate::STREAMS,
    logic::STREAMS,
    note::STREAMS,
    osc::STREAMS,
    phase::STREAMS,
    phys::STREAMS,
    rand::STREAMS,
    route::STREAMS,
    seq::STREAMS,
    voice::STREAMS,
    // keep-sorted end
];
