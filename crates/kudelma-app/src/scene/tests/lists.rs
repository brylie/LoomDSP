//! The module lists that the scene checks in `scene/tests.rs` and
//! `scene/tests/` read, joined from one part per module set in `lists/`. A new
//! module adds its entries to its own set's file, and its set to a list's parts
//! here if the set has none yet (CONTRIBUTING.md, Lists Git can merge).

use kudelma_test::lists::{count, join};

mod env;
mod filter;
mod gate;
mod mix;
mod pattern;
mod seq;

/// The rows that are not centred, each with its reason: they keep the columns
/// of the row over them, or centring would make two captions touch. Module
/// and row.
pub(super) const ROWS_OFF_CENTRE: &[(&str, u8)] = &join::<_, { count(ROWS_OFF_CENTRE_PARTS) }>(ROWS_OFF_CENTRE_PARTS);

/// The sets' parts of [`ROWS_OFF_CENTRE`], one line each.
const ROWS_OFF_CENTRE_PARTS: &[&[(&str, u8)]] = &[
    // keep-sorted start
    env::ROWS_OFF_CENTRE,
    filter::ROWS_OFF_CENTRE,
    gate::ROWS_OFF_CENTRE,
    mix::ROWS_OFF_CENTRE,
    pattern::ROWS_OFF_CENTRE,
    seq::ROWS_OFF_CENTRE,
    // keep-sorted end
];
