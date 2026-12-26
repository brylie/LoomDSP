//! Built-in DSP modules for Kudelma.
//!
//! The Phase 0 set is small on purpose: enough to build a playable synth from
//! primitives and to test feedback loops. Each module follows the same rules
//! as third-party modules (FR-SDK-01).
//!
//! Module IDs are stable. Never rename a released ID, port, or parameter.
//! Add a new version instead.

#![warn(missing_docs)]
// The real-time bans (CONTRIBUTING, "Rules for audio code"). The audio
// thread must not panic, print, or stop. A control-thread module or a
// build-time check opts out with an `expect` attribute that gives a reason.
// Tests may unwrap, panic, and print: `allow-*-in-tests` in clippy.toml.
#![deny(
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::dbg_macro,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::todo,
    clippy::unimplemented
)]

use kudelma_core::{KudelmaError, ModuleDescriptor, Registry};
pub use search_words::search_words;
use std::sync::Arc;

pub mod acoustic;
mod cached;
pub mod chaos;
pub mod clock;
pub mod display;
pub mod distort;
pub mod dynamics;
pub mod env;
pub mod eq;
mod fade;
pub mod field;
pub mod filter;
pub mod fx;
pub mod gate;
pub mod io;
pub mod level;
pub mod lfo;
pub mod logic;
pub mod math;
pub mod midi;
pub mod mix;
pub mod note;
pub mod osc;
mod own_phase;
pub mod pattern;
pub mod phase;
pub mod phys;
pub mod pitch;
pub mod rand;
mod refresh;
pub mod route;
#[cfg(feature = "test-modules")]
pub mod sample;
mod search_words;
pub mod seq;
mod steps;
pub mod structure;
mod symbols;
#[cfg(feature = "test-modules")]
pub mod test_modules;
pub mod time;
pub mod transport;
pub mod ui;
pub mod voice;

/// The module sets: one per module of this crate that defines built-in
/// modules, one line each, in name order. Each lists its own modules in its
/// `MODULES`, so a new module touches only its own file (CONTRIBUTING.md,
/// Lists Git can merge). A set is where the code lives, not what the user
/// sees: the browser's groups are [`kudelma_core::Family`].
pub static MODULE_SETS: &[&[&ModuleDescriptor]] = &[
    // keep-sorted start
    acoustic::MODULES,
    chaos::MODULES,
    clock::MODULES,
    display::MODULES,
    distort::MODULES,
    dynamics::MODULES,
    env::MODULES,
    eq::MODULES,
    field::MODULES,
    filter::MODULES,
    fx::MODULES,
    gate::MODULES,
    io::MODULES,
    level::MODULES,
    lfo::MODULES,
    logic::MODULES,
    math::MODULES,
    midi::MODULES,
    mix::MODULES,
    note::MODULES,
    osc::MODULES,
    pattern::MODULES,
    phase::MODULES,
    phys::MODULES,
    pitch::MODULES,
    rand::MODULES,
    route::MODULES,
    seq::MODULES,
    structure::MODULES,
    time::MODULES,
    transport::MODULES,
    ui::MODULES,
    voice::MODULES,
    // keep-sorted end
];

/// The number of modules in all of `sets`.
const fn count(sets: &[&[&ModuleDescriptor]]) -> usize {
    let (mut n, mut i) = (0, 0);
    while i < sets.len() {
        n += sets[i].len();
        i += 1;
    }
    n
}

/// The modules of all of `sets`, one set after another. `N` is their
/// [`count`].
const fn join<const N: usize>(sets: &[&[&'static ModuleDescriptor]]) -> [&'static ModuleDescriptor; N] {
    let mut out = [&structure::INPUT; N];
    let (mut n, mut i) = (0, 0);
    while i < sets.len() {
        let mut j = 0;
        while j < sets[i].len() {
            out[n] = sets[i][j];
            n += 1;
            j += 1;
        }
        i += 1;
    }
    out
}

/// [`ALL`] as an array.
static JOINED: [&ModuleDescriptor; count(MODULE_SETS)] = join(MODULE_SETS);

/// Every built-in module, set by set ([`MODULE_SETS`]).
pub static ALL: &[&ModuleDescriptor] = &JOINED;

// Every built-in port and parameter has a label and a description, or this
// crate does not compile.
const _: () = kudelma_core::assert_documented(ALL);

/// The modules in [`ALL`] that the editor adds itself and never offers to
/// the player: the swap fade, and the modules the flattener adds for
/// sub-patch modes. Registered as internal, so the browser and
/// the help pages leave them out, while every check that runs over `ALL`
/// still covers them.
pub static INTERNAL: &[&ModuleDescriptor] = &[
    &structure::FADE,
    &structure::modes::SUM,
    &structure::modes::SPREAD_SUM,
    &structure::modes::MEMBER,
    &structure::modes::SELECT,
];

/// Adds every built-in module, the internal modules, and every initial
/// role to a registry.
pub fn register_all(registry: &mut Registry) -> Result<(), KudelmaError> {
    for role in kudelma_core::roles::ALL {
        registry.register_role(role)?;
    }
    for descriptor in ALL {
        if INTERNAL.iter().any(|d| std::ptr::eq(*d, *descriptor)) {
            registry.register_internal(descriptor)?;
        } else {
            registry.register(descriptor)?;
        }
    }
    Ok(())
}

/// A registry with every built-in module.
#[expect(
    clippy::expect_used,
    reason = "the built-in modules are fixed; every test that loads the registry checks them"
)]
pub fn registry() -> Arc<Registry> {
    let mut registry = Registry::new();
    register_all(&mut registry).expect("built-in modules are valid and unique");
    Arc::new(registry)
}

#[cfg(test)]
mod tests;
