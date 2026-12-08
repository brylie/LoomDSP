//! Distortion: modules that add harmonics and grit, built from the plain
//! curves in [`loom_dsp::shaper`] (the Shaper, MT-SHAPE-01, and Drive,
//! MT-FX-14), and the Bit Reducer (MT-SHAPE-02), from [`loom_dsp::reduce`]. Spec:
//! `docs/design/shapers.md`. Explainer: `docs/learn/distortion-and-aliasing.md`.

pub mod drive;
mod fade;
pub mod reducer;
pub mod shaper;
