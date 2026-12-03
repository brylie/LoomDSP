//! Module data: the values of data slots (ADR-0032,
//! `docs/design/module-data.md`).
//!
//! Data is built on the control thread and shared by [`Arc`]. The engine
//! holds it next to each module instance, not inside it, and lends it to the
//! module through [`PortIo`](crate::PortIo). So the module never owns data
//! that it could free on the audio thread, and every copy of a module reads
//! one allocation. A changed value is swapped in at a buffer boundary and the
//! old one goes back to the control thread to be freed.

use crate::descriptor::{DataKind, DataSlotSpec};
use crate::error::LoomError;
use crate::graph::ModuleId;
use std::path::Path;
use std::sync::Arc;

mod buffer;
pub use buffer::{Buffer, Cleaned, ConvertError, Samples};

/// The value of one data slot.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum SlotData {
    /// The slot's default: silence for a buffer.
    #[default]
    Empty,
    /// Audio.
    Buffer(Arc<Buffer>),
    /// Audio the patch names that is not in memory: it is still being read,
    /// or it could not be. Silent. A save writes the name back.
    File(Arc<AudioFile>),
}

/// Audio a patch names by its file.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AudioFile {
    /// The file, relative to the patch: one folder name, `/`, one file name.
    pub file: String,
    /// The frame length the file was written with, if the slot has one.
    pub frame_length: Option<u32>,
    /// Slice points, in the file's frames.
    pub slices: Vec<usize>,
    /// The folder `file` is in when it is not the open patch's own, such as
    /// a library folder. Never saved.
    pub base: Option<Arc<Path>>,
}

/// Data in a patch that this build does not know, as the patch's own text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawData {
    /// The text, with nothing around it.
    pub text: String,
    /// The folder a file it names is in when that is not the open patch's
    /// own. Never saved.
    pub base: Option<Arc<Path>>,
}

impl SlotData {
    /// True when the slot still holds its default, which no patch writes.
    pub fn is_empty(&self) -> bool {
        matches!(self, Self::Empty)
    }

    /// The audio, when the slot holds some.
    pub fn buffer(&self) -> Option<&Arc<Buffer>> {
        match self {
            Self::Buffer(buffer) => Some(buffer),
            Self::Empty | Self::File(_) => None,
        }
    }

    /// The audio file, when its audio is not in memory.
    pub fn file(&self) -> Option<&Arc<AudioFile>> {
        match self {
            Self::File(file) => Some(file),
            Self::Empty | Self::Buffer(_) => None,
        }
    }

    /// Checks that the value fits `spec`.
    pub(crate) fn check(&self, spec: &DataSlotSpec, module: ModuleId) -> Result<(), LoomError> {
        let reason = match (self, spec.kind) {
            (Self::Empty | Self::File(_), _) => None,
            (Self::Buffer(buffer), DataKind::Buffer(limits)) => buffer.misfit(&limits),
        };
        reason.map_or(Ok(()), |reason| {
            Err(LoomError::DataDoesNotFit {
                module,
                slot: spec.name.to_string(),
                reason,
            })
        })
    }

    /// What an engine at `sample_rate` plays for this value: the audio when
    /// it is in memory at that rate, else the slot's default.
    pub(crate) fn for_engine(&self, spec: &DataSlotSpec, sample_rate: f32) -> Self {
        match (self, spec.kind) {
            (Self::Buffer(buffer), DataKind::Buffer(limits)) if buffer.plays_at(&limits, sample_rate) => self.clone(),
            _ => Self::Empty,
        }
    }
}

/// One slot of one engine instance, to change. The engine swaps the value in
/// place, so the same allocation carries the old values back.
#[derive(Debug)]
pub(crate) struct SlotSwap {
    /// The engine slot of the instance.
    pub slot: usize,
    /// The data slot's index in the module's descriptor.
    pub index: usize,
    /// The new value, then the old one.
    pub data: SlotData,
}

#[cfg(test)]
mod tests;
