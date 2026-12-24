//! The module lists that the module view source checks in `sources/tests.rs`
//! read, joined from one part per module set in `lists/`. A new module adds its
//! entries to its own set's file, and its set to a list's parts here if the set
//! has none yet (CONTRIBUTING.md, Lists Git can merge).

use kudelma_core::OutputKey;
use kudelma_test::lists::{count, join};

mod clock;
mod env;
mod gate;
mod io;
mod level;
mod logic;
mod math;
mod midi;
mod mix;
mod note;
mod phase;
mod route;
mod structure;
mod test_modules;
mod transport;
mod ui;
mod voice;

/// The outputs that stay at 0 for the whole run, each with its reason.
pub(super) const QUIET: &[(OutputKey, &str)] = &join::<_, { count(QUIET_PARTS) }>(QUIET_PARTS);

/// The sets' parts of [`QUIET`], one line each.
const QUIET_PARTS: &[&[(OutputKey, &str)]] = &[
    // keep-sorted start
    env::QUIET,
    gate::QUIET,
    io::QUIET,
    logic::QUIET,
    math::QUIET,
    midi::QUIET,
    mix::QUIET,
    note::QUIET,
    phase::QUIET,
    route::QUIET,
    structure::QUIET,
    test_modules::QUIET,
    ui::QUIET,
    voice::QUIET,
    // keep-sorted end
];

/// The outputs that hold one value for the whole run, each with its reason.
pub(super) const STEADY: &[(OutputKey, &str)] = &join::<_, { count(STEADY_PARTS) }>(STEADY_PARTS);

/// The sets' parts of [`STEADY`], one line each.
const STEADY_PARTS: &[&[(OutputKey, &str)]] = &[
    // keep-sorted start
    clock::STEADY,
    env::STEADY,
    level::STEADY,
    midi::STEADY,
    note::STEADY,
    test_modules::STEADY,
    transport::STEADY,
    ui::STEADY,
    // keep-sorted end
];
