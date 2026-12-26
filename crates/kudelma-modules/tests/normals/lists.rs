//! The module lists that the normal-input checks in `normals.rs` read, joined
//! from one part per module set in `lists/`. A new module adds its entries to
//! its own set's file, and its set to a list's parts here if the set has none
//! yet (CONTRIBUTING.md, Lists Git can merge).

use kudelma_core::InputKey;
use kudelma_test::lists::{count, join};

mod acoustic;
mod clock;
mod dynamics;
mod fx;
mod gate;
mod lfo;
mod logic;
mod note;
mod pitch;
mod rand;
mod route;
mod seq;

/// Inputs that switch to another source, or take no part, when nothing
/// reaches them (ADR-0043, decision 3): `(module id, input name, why)`.
pub(super) const SWITCHED: &[(InputKey, &str)] = &join::<_, { count(SWITCHED_PARTS) }>(SWITCHED_PARTS);

/// The sets' parts of [`SWITCHED`], one line each.
///
/// A `phase` input listed here picks its source by mode only while it is
/// unplugged; a cable always drives the module (ADR-0066). Its default is
/// the bar phase, which the check in `normals.rs` does not test, so it is
/// listed for the record and for `every_mode_source_input_is_switched`.
const SWITCHED_PARTS: &[&[(InputKey, &str)]] = &[
    // keep-sorted start
    acoustic::SWITCHED,
    clock::SWITCHED,
    dynamics::SWITCHED,
    fx::SWITCHED,
    gate::SWITCHED,
    lfo::SWITCHED,
    logic::SWITCHED,
    note::SWITCHED,
    pitch::SWITCHED,
    rand::SWITCHED,
    route::SWITCHED,
    seq::SWITCHED,
    // keep-sorted end
];
