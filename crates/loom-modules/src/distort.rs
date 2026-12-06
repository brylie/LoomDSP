//! Distortion: modules that add harmonics and grit, built from the plain
//! curves in [`loom_dsp::shaper`] (the Shaper, MT-SHAPE-01). Spec:
//! `docs/design/shapers.md`. Explainer: `docs/learn/distortion-and-aliasing.md`.

pub mod shaper;
