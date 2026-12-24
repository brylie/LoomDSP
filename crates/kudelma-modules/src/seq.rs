//! Sequencers: modules that play steps stored in their own pattern data
//! (`docs/design/p2-modules.md`, Multi-lane sequencer).

pub(crate) mod lanes;
pub use lanes::LANES;

/// The modules of this set, in the order the registry lists them
/// ([`crate::MODULE_SETS`]). A new module of the set goes here, and
/// nowhere else in the crate's lists. One per line, so two new modules
/// merge (CONTRIBUTING.md, Lists Git can merge).
#[rustfmt::skip]
pub(crate) static MODULES: &[&kudelma_core::ModuleDescriptor] = &[
    &LANES,
];
