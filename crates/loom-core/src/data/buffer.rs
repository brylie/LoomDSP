//! Audio in memory. Why it keeps its original: `docs/learn/audio-in-patches.md`.

use crate::descriptor::BufferSpec;
use loom_dsp::resample::Resampler;
use std::sync::Arc;

/// Audio as it was loaded, at its own sample rate: one or two channels of the
/// same length. Every sample is finite and at most [`Samples::LIMIT`], so a
/// module can read it without a check.
pub struct Samples {
    channels: Box<[Box<[f32]>]>,
    frames: usize,
    sample_rate: f32,
}

/// Names the audio by its size: the samples themselves can be a gigabyte.
impl std::fmt::Debug for Samples {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Samples")
            .field("channels", &self.channels.len())
            .field("frames", &self.frames)
            .field("sample_rate", &self.sample_rate)
            .finish()
    }
}

/// What [`Samples::new`] changed to make audio safe to play.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Cleaned {
    /// Samples that were not a number or were infinite. They are silent now.
    pub silenced: usize,
    /// Samples past [`Samples::LIMIT`], held at it.
    pub limited: usize,
}

impl Samples {
    /// The largest sample kept, either way: 60 dB over full scale, far above
    /// any real audio. A larger one times a gain can pass what a filter's
    /// memory holds, and the filter then stays broken.
    pub const LIMIT: f32 = 1000.0;

    /// Smaller than any sound. It becomes 0, so no filter meets a denormal.
    const SMALLEST: f32 = 1e-30;

    /// Audio of `channels` at `sample_rate`, made safe to play. Allocates:
    /// control thread only.
    ///
    /// # Panics
    ///
    /// Panics without one or two channels, or when their lengths differ.
    pub fn new(channels: Vec<Vec<f32>>, sample_rate: f32) -> (Self, Cleaned) {
        assert!((1..=2).contains(&channels.len()), "audio has one or two channels");
        let frames = channels[0].len();
        assert!(
            channels.iter().all(|channel| channel.len() == frames),
            "channels differ in length"
        );
        let mut cleaned = Cleaned::default();
        let channels = channels
            .into_iter()
            .map(|mut channel| {
                cleaned.clean(&mut channel);
                channel.into_boxed_slice()
            })
            .collect();
        let samples = Self {
            channels,
            frames,
            sample_rate,
        };
        (samples, cleaned)
    }

    /// Frames in each channel.
    pub fn frames(&self) -> usize {
        self.frames
    }

    /// Channels: 1 for mono, 2 for stereo.
    pub fn channels(&self) -> usize {
        self.channels.len()
    }

    /// One channel. A mono file gives its one channel for every index.
    #[inline]
    pub fn channel(&self, index: usize) -> &[f32] {
        &self.channels[index.min(self.channels.len() - 1)]
    }

    /// The sample rate in Hz.
    pub fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    /// Length in seconds.
    pub fn seconds(&self) -> f64 {
        self.frames as f64 / f64::from(self.sample_rate)
    }

    /// Memory the samples take, in bytes.
    pub fn bytes(&self) -> usize {
        self.frames * self.channels.len() * size_of::<f32>()
    }
}

impl Cleaned {
    /// Makes `samples` safe to play, and counts what that changed.
    pub fn clean(&mut self, samples: &mut [f32]) {
        for sample in samples {
            if !sample.is_finite() {
                *sample = 0.0;
                self.silenced += 1;
            } else if sample.abs() > Samples::LIMIT {
                *sample = sample.clamp(-Samples::LIMIT, Samples::LIMIT);
                self.limited += 1;
            } else if sample.abs() < Samples::SMALLEST {
                *sample = 0.0;
            }
        }
    }
}

/// Why audio could not be converted to the engine's sample rate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConvertError {
    /// The caller asked to stop.
    Stopped,
    /// There is not enough memory.
    Memory,
}

/// Audio for a module to read, at the engine's sample rate. It never changes
/// once it is made: a new load is a new buffer.
///
/// The audio as it was loaded is kept beside it and shared, so a save loses
/// nothing and a new sample rate starts from the original. At the same rate
/// both are one allocation. Slice points are kept apart, so changing them never
/// copies audio.
#[derive(Debug, Clone)]
pub struct Buffer {
    /// As it was loaded, at its own rate.
    source: Arc<Samples>,
    /// What the engine reads.
    played: Arc<Samples>,
    /// Where the audio is cut into slices, in frames of `source`, rising.
    source_slices: Arc<[usize]>,
    /// The same points in frames of `played`.
    slices: Arc<[usize]>,
}

/// Two buffers are equal when they share their audio and have the same slice
/// points. Audio is never compared sample by sample: it can be hundreds of
/// megabytes.
impl PartialEq for Buffer {
    fn eq(&self, other: &Self) -> bool {
        self.same_source(other) && Arc::ptr_eq(&self.played, &other.played) && self.source_slices == other.source_slices
    }
}

impl Buffer {
    /// Most slice points in one buffer.
    pub const MAX_SLICES: usize = 64;

    /// Frames converted between two looks at whether to stop.
    const CHUNK: usize = 16_384;

    /// A buffer of audio that already is at the engine's rate. Allocates:
    /// control thread only.
    ///
    /// # Panics
    ///
    /// As [`Samples::new`].
    pub fn new(channels: Vec<Vec<f32>>, sample_rate: f32) -> Self {
        let source = Arc::new(Samples::new(channels, sample_rate).0);
        Self::of(Arc::clone(&source), source)
    }

    /// `source` for a slot with these limits in an engine at `sample_rate`,
    /// cut to the slot's longest length, and to whole frames in a slot with a
    /// frame length. Such a slot is never resampled: its frames are shapes, not
    /// sound at a pitch. Audio that is not empty stays at least one frame. Slow
    /// for long audio, so `stop` is asked now and then whether to give up.
    ///
    /// # Errors
    ///
    /// Stopped, or out of memory.
    pub fn convert(
        source: Arc<Samples>,
        limits: &BufferSpec,
        sample_rate: f32,
        stop: &dyn Fn() -> bool,
    ) -> Result<Self, ConvertError> {
        let source = Self::cut(source, limits)?;
        if limits.frame_length.is_some() || source.sample_rate == sample_rate {
            return Ok(Self::of(Arc::clone(&source), source));
        }
        let resampler = Resampler::new(f64::from(source.sample_rate), f64::from(sample_rate));
        let frames = resampler
            .output_frames(source.frames)
            .max(usize::from(source.frames > 0))
            .min(limits.max_frames(sample_rate));
        let mut channels = Vec::with_capacity(source.channels());
        for index in 0..source.channels() {
            let mut channel = Vec::new();
            channel.try_reserve_exact(frames).map_err(|_| ConvertError::Memory)?;
            channel.resize(frames, 0.0);
            for (n, chunk) in channel.chunks_mut(Self::CHUNK).enumerate() {
                if stop() {
                    return Err(ConvertError::Stopped);
                }
                resampler.process(source.channel(index), n * Self::CHUNK, chunk);
            }
            channels.push(channel);
        }
        // The filter can ring a little past the limit.
        let played = Arc::new(Samples::new(channels, sample_rate).0);
        Ok(Self::of(source, played))
    }

    /// The part of `source` that a slot with these limits holds. The same
    /// audio when that is all of it.
    fn cut(source: Arc<Samples>, limits: &BufferSpec) -> Result<Arc<Samples>, ConvertError> {
        let mut frames = source.frames.min(limits.max_frames(source.sample_rate));
        if let Some(length) = limits.frame_length {
            frames -= frames % length as usize;
        }
        if frames == source.frames {
            return Ok(source);
        }
        let mut channels = Vec::with_capacity(source.channels());
        for channel in &source.channels {
            let mut kept = Vec::new();
            kept.try_reserve_exact(frames).map_err(|_| ConvertError::Memory)?;
            kept.extend_from_slice(&channel[..frames]);
            channels.push(kept);
        }
        Ok(Arc::new(Samples::new(channels, source.sample_rate).0))
    }

    /// `source`, played as `played`, with no slice points.
    fn of(source: Arc<Samples>, played: Arc<Samples>) -> Self {
        Self {
            source,
            played,
            source_slices: Arc::from([]),
            slices: Arc::from([]),
        }
    }

    /// This audio with other slice points, in frames of [`Buffer::source`].
    /// They are kept in rising order, inside the audio, and at most
    /// [`Self::MAX_SLICES`].
    #[must_use]
    pub fn with_slices(&self, mut slices: Vec<usize>) -> Self {
        slices.sort_unstable();
        slices.dedup();
        slices.retain(|&at| at < self.source.frames);
        slices.truncate(Self::MAX_SLICES);
        let scale = f64::from(self.played.sample_rate) / f64::from(self.source.sample_rate);
        let played = if Arc::ptr_eq(&self.source, &self.played) {
            slices.clone()
        } else {
            let last = self.played.frames.saturating_sub(1);
            slices
                .iter()
                .map(|&at| ((at as f64 * scale).round() as usize).min(last))
                .collect()
        };
        Self {
            source_slices: slices.into(),
            slices: played.into(),
            ..self.clone()
        }
    }

    /// The audio as it was loaded, at its own rate: what a save writes.
    pub fn source(&self) -> &Arc<Samples> {
        &self.source
    }

    /// The slice points in frames of [`Self::source`].
    pub fn source_slices(&self) -> &[usize] {
        &self.source_slices
    }

    /// Frames in each channel.
    #[inline]
    pub fn frames(&self) -> usize {
        self.played.frames
    }

    /// Channels: 1 for mono, 2 for stereo.
    #[inline]
    pub fn channels(&self) -> usize {
        self.played.channels.len()
    }

    /// One channel's samples. A mono buffer gives its one channel for every
    /// index, so a stereo reader plays it on both sides.
    #[inline]
    pub fn channel(&self, index: usize) -> &[f32] {
        self.played.channel(index)
    }

    /// The rate the audio is at, in Hz.
    #[inline]
    pub fn sample_rate(&self) -> f32 {
        self.played.sample_rate
    }

    /// Where the audio is cut into slices, in frames.
    #[inline]
    pub fn slices(&self) -> &[usize] {
        &self.slices
    }

    /// Length in seconds.
    pub fn seconds(&self) -> f64 {
        self.played.seconds()
    }

    /// Memory the audio takes, in bytes: as loaded, and as played when that
    /// is another allocation.
    pub fn bytes(&self) -> usize {
        let played = if Arc::ptr_eq(&self.source, &self.played) {
            0
        } else {
            self.played.bytes()
        };
        self.source.bytes() + played
    }

    /// Each block of memory the audio takes, by a number no other block has
    /// while this one exists, with its size in bytes.
    pub fn blocks(&self) -> impl Iterator<Item = (usize, usize)> {
        let shared = Arc::ptr_eq(&self.source, &self.played);
        [Some(&self.source), (!shared).then_some(&self.played)]
            .into_iter()
            .flatten()
            .map(|samples| (Arc::as_ptr(samples).addr(), samples.bytes()))
    }

    /// Whether two buffers are the same load, whatever rate each is played
    /// at and whatever their slice points.
    pub fn same_source(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.source, &other.source)
    }

    /// A number that is the same for two buffers of the same load, for as
    /// long as one of them exists.
    pub fn source_id(&self) -> usize {
        Arc::as_ptr(&self.source).addr()
    }

    /// Why the audio does not fit a slot's limits, if it does not. The
    /// engine's rate is not one of them: audio at another rate is silent until
    /// it is converted ([`Self::plays_at`]).
    pub fn misfit(&self, limits: &BufferSpec) -> Option<&'static str> {
        if self.played.frames == 0 {
            return Some("the audio is empty");
        }
        if self.channels() > limits.channels {
            return Some("the audio has more channels than the slot holds");
        }
        if self.played.frames > limits.max_frames(self.played.sample_rate) {
            return Some("the audio is longer than the slot holds");
        }
        if let Some(length) = limits.frame_length
            && !self.played.frames.is_multiple_of(length as usize)
        {
            return Some("the audio does not hold whole frames");
        }
        None
    }

    /// Whether an engine at `sample_rate` can read this audio as it is: the
    /// rates are the same, or the slot holds frames, which have no pitch.
    pub fn plays_at(&self, limits: &BufferSpec, sample_rate: f32) -> bool {
        limits.frame_length.is_some() || self.played.sample_rate == sample_rate
    }
}

#[cfg(test)]
mod tests;
