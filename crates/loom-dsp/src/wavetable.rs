//! Wavetables: copies of each frame with fewer harmonics, the levels, so a
//! reader can play any pitch without aliasing, and the built-in tables.
//!
//! A frame is one cycle of a wave. [`levels::LevelBuilder`] brings a frame of
//! any length to 2,048 samples through its spectrum and cuts it at the top
//! harmonic of each level. [`builtin::BuiltinBuilder`] makes the frames of the
//! built-in tables, and their levels, from their harmonic sums.
//!
//! The design, and why the levels are as they are, is in
//! `docs/design/wavetables.md` and ADR-0065. The explainer is
//! `docs/learn/wavetables.md`.

pub mod builtin;
pub mod levels;
pub mod reader;
