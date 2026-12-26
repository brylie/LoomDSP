//! Distortion: modules that add harmonics and grit, built from the plain
//! curves in [`kudelma_dsp::shaper`] (the Wave Shaper, MT-SHAPE-01, and Drive,
//! MT-FX-14), and the Bit Reducer (MT-SHAPE-02), from [`kudelma_dsp::reduce`]. Spec:
//! `docs/design/shapers.md`. Explainer: `docs/learn/distortion-and-aliasing.md`.

pub mod drive;
mod reach;
pub mod reducer;
pub mod shaper;

/// The modules of this set, in the order the registry lists them
/// ([`crate::MODULE_SETS`]). A new module of the set goes here, and
/// nowhere else in the crate's lists. One per line, so two new modules
/// merge (CONTRIBUTING.md, Lists Git can merge).
#[rustfmt::skip]
pub(crate) static MODULES: &[&kudelma_core::ModuleDescriptor] = &[
    &shaper::SHAPER,
    &reducer::REDUCER,
    &drive::DRIVE,
];
