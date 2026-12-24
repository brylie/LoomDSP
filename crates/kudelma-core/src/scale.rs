//! The patch's tuning and scales, as modules read them
//! (`docs/design/scale-and-tuning.md`, Following the scale).
//!
//! The values come from `kudelma-theory` (ADR-0067). The compiler builds one
//! [`ScaleTables`] from the patch's Scale and Tuning module on the control
//! thread, and the engine lends it to every module through
//! [`ProcessContext`](crate::ProcessContext), with the active scale's index
//! for each frame. Reading them never allocates.

pub use kudelma_theory::scale::{MAX_SCALES, Scale, ScaleSet};
pub use kudelma_theory::tuning::{BuiltIn, Tuning};

use crate::SlotData;

/// Module ID of the Scale and Tuning module, the patch's one source of its
/// tuning and scales (`docs/design/scale-and-tuning.md`). A patch has one, at
/// the top level, as it has one Transport
/// ([`TRANSPORT_MODULE`](crate::TRANSPORT_MODULE)).
pub const SCALE_MODULE: &str = "core.pitch.scale";

/// The patch's tuning and its one to eight scales: fixed-size values, so the
/// audio thread reads them without allocating.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScaleTables {
    /// How the period is divided.
    pub tuning: Tuning,
    /// The stored scales, of which one is active at a time.
    pub scales: ScaleSet,
}

impl ScaleTables {
    /// What a patch with no Scale and Tuning module plays: 12 equal
    /// divisions, every class in, root 0 (rule 4).
    pub const DEFAULT: ScaleTables = ScaleTables {
        tuning: Tuning::EQUAL_12,
        scales: ScaleSet::CHROMATIC,
    };

    /// The scale an active-scale value names. The value is a phase, "which
    /// one of N" as a Selector reads it: scale `floor(value × N)`, from 0,
    /// for N stored scales, held to the last. The Scale and Tuning module
    /// writes it with the count of the same tables, the ones
    /// `ProcessContext::scale_tables` gives every reader in that block, so
    /// the two agree. NaN and values below 0 give the first scale. A value
    /// past the last scale gives the last, since a change to the number of
    /// scales and its new tables may land on different blocks.
    #[inline]
    pub fn index(&self, value: f32) -> usize {
        let count = self.scales.count();
        let scaled = value * count as f32;
        if scaled.is_nan() || scaled < 1.0 {
            return 0;
        }
        (scaled as usize).min(count - 1)
    }

    /// Scale `index` over the tuning, held to the stored scales.
    #[inline]
    pub fn view(&self, index: usize) -> ScaleView<'_> {
        let scales = self.scales.scales();
        ScaleView {
            tuning: &self.tuning,
            scale: &scales[index.min(scales.len() - 1)],
        }
    }
}

impl Default for ScaleTables {
    /// [`ScaleTables::DEFAULT`].
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// One scale over the patch tuning, borrowed for one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScaleView<'a> {
    /// The patch tuning. A module never has its own (scale-and-tuning.md,
    /// Scale awareness).
    pub tuning: &'a Tuning,
    /// The scale: the patch's active one, or the module's own.
    pub scale: &'a Scale,
}

/// Builds a Scale and Tuning module's tables from its parameter values and
/// its data, one value per slot. Declared by the module, called by the
/// compiler and the controller on the control thread.
pub type ScaleTablesFn = fn(params: &[f32], data: &[SlotData]) -> ScaleTables;

#[cfg(test)]
mod tests;
