//! Audio as the bytes of its file (`docs/design/module-data.md`, Saving).
//!
//! Audio that a player loads is encoded once, off the UI thread. The bytes stay
//! beside the audio until a save of the patch has written them, or the audio is
//! gone. One store holds them for the whole app: for the patch, the undo history,
//! the last copy, and the thread that writes recovery copies. Control and worker
//! threads only.

use crate::audio_file::LoadError;
use loom_codecs::flac::{Format, Writer};
use loom_core::{Buffer, Samples};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

#[cfg(test)]
mod tests;

/// Frames given to the encoder at once. A stop is asked for between two of these.
pub(super) const CHUNK_FRAMES: usize = 16_384;

/// The encoded bytes of audio in memory, by the audio's identity. Holding the
/// weak handle keeps the identity from being given to other audio.
type Held = HashMap<usize, (Weak<Samples>, Arc<Vec<u8>>)>;

/// The bytes of audio that no save of a patch has written yet. A copy of it is
/// the same store.
#[derive(Debug, Clone, Default)]
pub struct EncodedAudio(Arc<Mutex<Held>>);

impl EncodedAudio {
    /// What is held. A panic elsewhere leaves it whole: each change is one call.
    fn held(&self) -> MutexGuard<'_, Held> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Keeps `bytes`, the file of `source`.
    pub fn put(&self, source: &Arc<Samples>, bytes: Arc<Vec<u8>>) {
        let entry = (Arc::downgrade(source), bytes);
        self.held().insert(Arc::as_ptr(source).addr(), entry);
    }

    /// The bytes of `source`, when they are held.
    pub fn of(&self, source: &Arc<Samples>) -> Option<Arc<Vec<u8>>> {
        let held = self.held();
        let (_, bytes) = held.get(&Arc::as_ptr(source).addr())?;
        Some(Arc::clone(bytes))
    }

    /// How many bytes are held for `buffer`.
    pub fn size_of(&self, buffer: &Buffer) -> usize {
        let held = self.held();
        held.get(&buffer.source_id()).map_or(0, |(_, bytes)| bytes.len())
    }

    /// Lets the bytes of `source` go: a save wrote them.
    pub(super) fn forget(&self, source: &Arc<Samples>) {
        self.held().remove(&Arc::as_ptr(source).addr());
    }

    /// Lets the bytes of audio that is gone go.
    pub fn tidy(&self) {
        self.held().retain(|_, (source, _)| source.strong_count() > 0);
    }
}

/// Audio as the bytes of a FLAC file at its own rate (ADR-0063): 16 bits when
/// that holds every sample, and 24 when not. `stop` is asked between two chunks
/// whether to give up.
///
/// # Errors
///
/// [`LoadError::Stopped`], and [`LoadError::Failed`] for audio that FLAC cannot
/// hold.
pub(crate) fn encode(source: &Samples, stop: &dyn Fn() -> bool) -> Result<Vec<u8>, LoadError> {
    let scale = source.scale();
    let steps = |sample: &f32| scale.to_steps(*sample);
    let channels: Vec<&[f32]> = (0..source.channels()).map(|index| source.channel(index)).collect();
    let spare = channels
        .iter()
        .copied()
        .flatten()
        .all(|sample| steps(sample) % 256 == 0);
    let format = Format {
        sample_rate: source.sample_rate() as u32,
        channels: channels.len() as u8,
        bits: if spare { 16 } else { 24 },
    };
    let shift = 24 - format.bits;
    let mut writer = Writer::new(format).map_err(|_| LoadError::Failed)?;
    for start in (0..source.frames()).step_by(CHUNK_FRAMES) {
        if stop() {
            return Err(LoadError::Stopped);
        }
        let end = (start + CHUNK_FRAMES).min(source.frames());
        let chunk: Vec<Vec<i32>> = channels
            .iter()
            .map(|channel| {
                channel[start..end]
                    .iter()
                    .map(|sample| steps(sample) >> shift)
                    .collect()
            })
            .collect();
        let chunk: Vec<&[i32]> = chunk.iter().map(Vec::as_slice).collect();
        writer.write(&chunk).map_err(|_| LoadError::Failed)?;
    }
    writer.finish().map_err(|_| LoadError::Failed)
}
