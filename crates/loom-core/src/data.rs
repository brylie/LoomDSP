//! Module data: the values of data slots (ADR-0032,
//! `docs/design/module-data.md`).
//!
//! Data is built on the control thread and shared by [`Arc`]. The engine
//! holds it next to each module instance, not inside it, and lends it to the
//! module through [`PortIo`](crate::PortIo). So the module never owns data
//! that it could free on the audio thread, and every copy of a module reads
//! one allocation. A changed value is swapped in at a buffer boundary and the
//! old one goes back to the control thread to be freed.

use crate::descriptor::{BufferSpec, DataKind, DataSlotSpec};
use crate::error::LoomError;
use crate::graph::ModuleId;
use std::sync::Arc;

/// The value of one data slot.
#[derive(Debug, Clone, Default)]
pub enum SlotData {
    /// The slot's default: silence for a buffer.
    #[default]
    Empty,
    /// Audio.
    Buffer(Arc<Buffer>),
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
            Self::Empty => None,
        }
    }

    /// True when both are one value in memory. Data is never compared by its
    /// contents: audio can be hundreds of megabytes.
    pub fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Empty, Self::Empty) => true,
            (Self::Buffer(a), Self::Buffer(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }

    /// Checks that the value fits `spec`, for a module whose engine runs at
    /// `sample_rate`.
    pub(crate) fn check(&self, spec: &DataSlotSpec, module: ModuleId, sample_rate: f32) -> Result<(), LoomError> {
        let refuse = |reason: &'static str| LoomError::DataDoesNotFit {
            module,
            slot: spec.name.to_string(),
            reason,
        };
        match (self, spec.kind) {
            (Self::Empty, _) => Ok(()),
            (Self::Buffer(buffer), DataKind::Buffer(limits)) => buffer.check(&limits, sample_rate).map_err(refuse),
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

/// Audio in memory, for a module to read. It never changes once it is made:
/// a new load is a new buffer.
///
/// Each channel is one slice of the same length. The samples and the slice
/// points are shared separately, so changing the slice points never copies
/// the audio.
#[derive(Debug, Clone)]
pub struct Buffer {
    samples: Arc<Samples>,
    /// Where the audio is cut into slices, in frames, in rising order.
    slices: Arc<[usize]>,
}

/// The samples of a [`Buffer`].
#[derive(Debug)]
struct Samples {
    channels: Box<[Box<[f32]>]>,
    frames: usize,
    sample_rate: f32,
}

impl Buffer {
    /// Most slice points in one buffer.
    pub const MAX_SLICES: usize = 64;

    /// A buffer of `channels`, each one channel's samples, recorded or
    /// resampled at `sample_rate`. Allocates: control thread only.
    ///
    /// # Panics
    ///
    /// Panics without one or two channels, or when their lengths differ.
    pub fn new(channels: Vec<Vec<f32>>, sample_rate: f32) -> Self {
        assert!((1..=2).contains(&channels.len()), "a buffer has one or two channels");
        let frames = channels[0].len();
        assert!(
            channels.iter().all(|channel| channel.len() == frames),
            "channels differ in length"
        );
        Self {
            samples: Arc::new(Samples {
                channels: channels.into_iter().map(Vec::into_boxed_slice).collect(),
                frames,
                sample_rate,
            }),
            slices: Arc::from([]),
        }
    }

    /// This audio with other slice points. They are kept in rising order,
    /// inside the audio, and at most [`Self::MAX_SLICES`].
    #[must_use]
    pub fn with_slices(&self, mut slices: Vec<usize>) -> Self {
        slices.sort_unstable();
        slices.dedup();
        slices.retain(|&at| at < self.samples.frames);
        slices.truncate(Self::MAX_SLICES);
        Self {
            samples: Arc::clone(&self.samples),
            slices: slices.into(),
        }
    }

    /// Frames in each channel.
    #[inline]
    pub fn frames(&self) -> usize {
        self.samples.frames
    }

    /// Channels: 1 for mono, 2 for stereo.
    #[inline]
    pub fn channels(&self) -> usize {
        self.samples.channels.len()
    }

    /// One channel's samples. A mono buffer gives its one channel for every
    /// index, so a stereo reader plays it on both sides.
    #[inline]
    pub fn channel(&self, index: usize) -> &[f32] {
        &self.samples.channels[index.min(self.samples.channels.len() - 1)]
    }

    /// The rate the audio is at, in Hz.
    #[inline]
    pub fn sample_rate(&self) -> f32 {
        self.samples.sample_rate
    }

    /// Where the audio is cut into slices, in frames.
    #[inline]
    pub fn slices(&self) -> &[usize] {
        &self.slices
    }

    /// Length in seconds.
    pub fn seconds(&self) -> f64 {
        self.samples.frames as f64 / f64::from(self.samples.sample_rate)
    }

    /// Memory the samples take, in bytes.
    pub fn bytes(&self) -> usize {
        self.samples.frames * self.samples.channels.len() * std::mem::size_of::<f32>()
    }

    /// Whether two buffers share their samples, whatever their slice points.
    pub fn same_samples(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.samples, &other.samples)
    }

    /// Why the audio does not fit a slot's limits, if it does not.
    fn check(&self, limits: &BufferSpec, sample_rate: f32) -> Result<(), &'static str> {
        if self.samples.frames == 0 {
            return Err("the audio is empty");
        }
        if self.channels() > limits.channels {
            return Err("the audio has more channels than the slot holds");
        }
        if self.samples.frames > limits.max_frames(sample_rate) {
            return Err("the audio is longer than the slot holds");
        }
        if let Some(length) = limits.frame_length
            && !self.samples.frames.is_multiple_of(length as usize)
        {
            return Err("the audio does not hold whole frames");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
