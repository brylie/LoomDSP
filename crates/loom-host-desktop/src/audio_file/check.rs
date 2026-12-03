//! Whether the audio files that a patch names are whole
//! (`docs/design/module-data.md`, Whole files).

use super::decode::{Formats, Reader, Stoppable};
use super::{LoadError, MAX_BYTES, Room, check_claim, guarded, open_named};
use std::collections::HashMap;
use std::io::{BufReader, Read, Seek};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

/// Which audio files a check found whole, by folder and name. The check fills it
/// in as it goes, and another thread can read it meanwhile. A clone is the same
/// list.
#[derive(Debug, Clone, Default)]
pub struct WholeAudio(Arc<Mutex<HashMap<(PathBuf, String), bool>>>);

impl WholeAudio {
    /// What the check found of the file `reference` names in `base`. `None` when
    /// it did not see it.
    pub fn get(&self, base: &Path, reference: &str) -> Option<bool> {
        let name = (base.to_path_buf(), reference.to_string());
        let found = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        found.get(&name).copied()
    }

    /// Notes what was found.
    fn note(&self, base: &Path, reference: &str, whole: bool) {
        let name = (base.to_path_buf(), reference.to_string());
        let mut found = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        found.insert(name, whole);
    }

    /// A list of its own with what was found so far.
    pub fn so_far(&self) -> Self {
        let found = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        Self(Arc::new(Mutex::new(found.clone())))
    }
}

/// Asked now and then whether a check gives up.
type Stop = Box<dyn Fn() -> bool + Send>;

/// Reads the files of one patch, or of all the library items one patch links,
/// to see that they are whole.
///
/// All of a file is read, as only its end tells that it is whole. A patch can
/// come from anyone, and a small file can state hours. So all files together
/// have the room of one patch, each is read once, and one that states more than
/// is left is not read.
pub struct AudioCheck {
    /// The audio that may still be read.
    room: Room,
    /// The bytes of files that may still be read.
    bytes: u64,
    /// What was found.
    found: WholeAudio,
    /// Asked between two blocks whether to give up.
    stop: Stop,
}

impl std::fmt::Debug for AudioCheck {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self { room, bytes, found, .. } = self;
        f.debug_struct("AudioCheck")
            .field("room", room)
            .field("bytes", bytes)
            .field("found", found)
            .finish_non_exhaustive()
    }
}

impl Default for AudioCheck {
    fn default() -> Self {
        Self {
            room: Room::ALL,
            bytes: MAX_BYTES as u64,
            found: WholeAudio::default(),
            stop: Box::new(|| false),
        }
    }
}

impl AudioCheck {
    /// A check that fills in `found`, and asks `stop` between two blocks whether
    /// to give up. A file it gave up on is not whole.
    pub fn filling(found: WholeAudio, stop: impl Fn() -> bool + Send + 'static) -> Self {
        Self {
            found,
            stop: Box::new(stop),
            ..Self::default()
        }
    }

    /// Whether the file `reference` names in `base` is whole audio that this
    /// build reads and a patch has room for.
    pub fn is_whole(&mut self, base: &Path, reference: &str) -> bool {
        if let Some(known) = self.found.get(base, reference) {
            return known;
        }
        let whole = self.guarded_check(reference, |check| {
            let (_, file) = open_named(base, reference)?;
            let size = file.metadata()?.len();
            check.read_all(BufReader::new(file), size)
        });
        self.found.note(base, reference, whole);
        whole
    }

    /// Whether `work` finds the file `what` whole. A panic in it is a no.
    fn guarded_check(&mut self, what: &str, work: impl FnOnce(&mut Self) -> Result<(), LoadError>) -> bool {
        guarded(what, || work(self)).is_ok()
    }

    /// Reads all of `source`, which has `size` bytes, if there is room for it.
    fn read_all<R: Read + Seek>(&mut self, source: R, size: u64) -> Result<(), LoadError> {
        self.bytes = self.bytes.checked_sub(size).ok_or(LoadError::MemoryFull)?;
        let stop: &dyn Fn() -> bool = &*self.stop;
        let mut reader = Reader::open(Stoppable { source, stop }, Formats::InPatch)?;
        let facts = reader.facts();
        check_claim(&facts, size)?;
        let frames = facts.frames.ok_or(LoadError::NoLength)?;
        let seconds = frames as f64 / f64::from(facts.sample_rate);
        if !self.room.fits_seconds(seconds) {
            return Err(LoadError::PatchFull);
        }
        let memory = frames.saturating_mul((facts.channels * size_of::<f32>()) as u64);
        let memory = usize::try_from(memory).unwrap_or(usize::MAX);
        self.room.bytes = self.room.bytes.checked_sub(memory).ok_or(LoadError::MemoryFull)?;
        self.room.seconds -= seconds;
        reader.count(frames, stop)?;
        reader.finish()
    }
}

#[cfg(test)]
mod tests;
