//! Audio as the bytes of its file (`docs/design/module-data.md`, Saving).
//!
//! Audio that a player loads is encoded once, off the UI thread. The bytes stay
//! beside the audio until a save of the patch has written them, or the audio is
//! gone. Files that hold exactly the audio are noted too, with their digests, so
//! a save may copy one. One store has both for the whole app: for the patch, the
//! undo history, the last copy, and the thread that writes recovery copies.
//! Control and worker threads only.

use crate::audio_file::{Digest, LoadError};
use kudelma_codecs::flac::{Format, Writer};
use kudelma_core::{Buffer, Samples};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

#[cfg(test)]
mod tests;

/// Frames given to the encoder at once. A stop is asked for between two of these.
pub(super) const CHUNK_FRAMES: usize = 16_384;

/// A file that held exactly some audio, when this app read or wrote it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Holder {
    /// The file.
    pub path: PathBuf,
    /// The digest of it then.
    pub digest: Digest,
}

/// The bytes of a file, with the digest that was worked out as they were made.
#[derive(Debug, PartialEq, Eq)]
pub struct Encoded {
    bytes: Vec<u8>,
    digest: Digest,
}

impl Encoded {
    /// The digest of the bytes.
    pub(super) fn digest(&self) -> Digest {
        self.digest
    }
}

impl From<Vec<u8>> for Encoded {
    fn from(bytes: Vec<u8>) -> Self {
        Self {
            digest: Digest::of(&bytes),
            bytes,
        }
    }
}

impl std::ops::Deref for Encoded {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        &self.bytes
    }
}

/// Where audio in memory is in its encoded form.
#[derive(Debug)]
struct Entry {
    /// Holding the weak handle keeps the identity from being given to other
    /// audio.
    audio: Weak<Samples>,
    /// The bytes that no save of a patch has written yet.
    bytes: Option<Arc<Encoded>>,
    /// The files, the newest last.
    files: Vec<Holder>,
}

/// By the audio's identity.
type Held = HashMap<usize, Entry>;

/// The encoded form of audio in memory: the bytes that no save of a patch has
/// written yet, and the files that hold it. A copy of it is the same store. With
/// how often what it holds changed.
#[derive(Debug, Clone, Default)]
pub struct EncodedAudio(Arc<Mutex<Held>>, Arc<AtomicU64>);

impl EncodedAudio {
    /// What is held. A panic elsewhere leaves it whole: each change is one call.
    fn held(&self) -> MutexGuard<'_, Held> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Keeps `bytes`, the file of `source`.
    pub fn put(&self, source: &Arc<Samples>, bytes: Arc<Encoded>) {
        Self::entry(&mut self.held(), source).bytes = Some(bytes);
        self.changed();
    }

    /// How often what it holds changed: a number that goes up with each change, also
    /// one that another copy or thread made.
    pub fn changes(&self) -> u64 {
        self.1.load(Ordering::Relaxed)
    }

    /// Notes a change.
    fn changed(&self) {
        self.1.fetch_add(1, Ordering::Relaxed);
    }

    /// Notes that the file at `path`, with this digest, holds exactly `source`.
    pub(super) fn is_in(&self, source: &Arc<Samples>, path: &Path, digest: Digest) {
        let mut held = self.held();
        let files = &mut Self::entry(&mut held, source).files;
        files.retain(|file| file.path != path);
        files.push(Holder {
            path: path.to_path_buf(),
            digest,
        });
        drop(held);
        self.changed();
    }

    /// The entry of `source` in `held`, made when there is none.
    fn entry<'a>(held: &'a mut Held, source: &Arc<Samples>) -> &'a mut Entry {
        held.entry(Arc::as_ptr(source).addr()).or_insert_with(|| Entry {
            audio: Arc::downgrade(source),
            bytes: None,
            files: Vec::new(),
        })
    }

    /// The files that held `source`, the newest first.
    pub(super) fn files(&self, source: &Arc<Samples>) -> Vec<Holder> {
        let held = self.held();
        let entry = held.get(&Arc::as_ptr(source).addr());
        entry.map_or_else(Vec::new, |entry| entry.files.iter().rev().cloned().collect())
    }

    /// The bytes of `source`, when they are held.
    pub fn of(&self, source: &Arc<Samples>) -> Option<Arc<Encoded>> {
        let held = self.held();
        held.get(&Arc::as_ptr(source).addr())?.bytes.clone()
    }

    /// How many bytes are held for `buffer`.
    pub fn size_of(&self, buffer: &Buffer) -> usize {
        let held = self.held();
        let entry = held.get(&buffer.source_id());
        entry
            .and_then(|entry| entry.bytes.as_ref())
            .map_or(0, |bytes| bytes.len())
    }

    /// Lets the bytes of `source` go: a save wrote them.
    pub(super) fn forget(&self, source: &Arc<Samples>) {
        if let Some(entry) = self.held().get_mut(&Arc::as_ptr(source).addr()) {
            entry.bytes = None;
        }
        self.changed();
    }

    /// Lets what is held of audio that is gone go.
    pub fn tidy(&self) {
        let mut held = self.held();
        let before = held.len();
        held.retain(|_, entry| entry.audio.strong_count() > 0);
        let gone = held.len() != before;
        drop(held);
        if gone {
            self.changed();
        }
    }
}

/// Audio as the bytes of a FLAC file at its own rate (ADR-0063): 16 bits when
/// that holds every sample, and 24 when not. `stop` is asked between two chunks
/// whether to give up.
///
/// # Errors
///
/// [`LoadError::Stopped`], [`LoadError::Memory`], and [`LoadError::Failed`] for
/// audio that FLAC cannot hold.
pub(crate) fn encode(source: &Samples, stop: &dyn Fn() -> bool) -> Result<Encoded, LoadError> {
    encode_at_most(source, stop, u64::MAX)
}

/// [`encode`], which gives up as soon as the file is larger than `ceiling` bytes. So a
/// file that has no room in its patch is not encoded whole.
///
/// # Errors
///
/// Those of [`encode`], and [`LoadError::TooLarge`] past `ceiling`.
pub(crate) fn encode_at_most(source: &Samples, stop: &dyn Fn() -> bool, ceiling: u64) -> Result<Encoded, LoadError> {
    let too_large = LoadError::TooLarge {
        encoded: None,
        room: ceiling,
    };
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
    // Audio that gets no smaller takes this much, and a little more.
    let most = source.frames() * channels.len() * usize::from(format.bits / 8);
    Vec::<u8>::new()
        .try_reserve_exact(most)
        .map_err(|_| LoadError::Memory)?;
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
        if writer.written() as u64 > ceiling {
            return Err(too_large);
        }
    }
    let bytes = writer.finish().map_err(|_| LoadError::Failed)?;
    if bytes.len() as u64 > ceiling {
        return Err(too_large);
    }
    Ok(bytes.into())
}
