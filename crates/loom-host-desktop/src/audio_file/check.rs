//! Whether the audio files that a patch names are whole
//! (`docs/design/module-data.md`, Whole files).

use super::decode::{Formats, Reader};
use super::{LoadError, MAX_BYTES, Room, check_claim, guarded, open_named};
use std::collections::HashMap;
use std::io::{BufReader, Read, Seek};
use std::path::{Path, PathBuf};

/// Reads the files of one patch, or of all the library items one patch links,
/// to see that they are whole.
///
/// All of a file is read, as only its end tells that it is whole. A patch can
/// come from anyone, and a small file can state hours. So all files together
/// have the room of one patch, each is read once, and one that states more than
/// is left is not read.
#[derive(Debug)]
pub struct AudioCheck {
    /// The audio that may still be read.
    room: Room,
    /// The bytes of files that may still be read.
    bytes: u64,
    /// What was found, by folder and name.
    known: HashMap<(PathBuf, String), bool>,
}

impl Default for AudioCheck {
    fn default() -> Self {
        Self {
            room: Room::ALL,
            bytes: MAX_BYTES as u64,
            known: HashMap::new(),
        }
    }
}

impl AudioCheck {
    /// Whether the file `reference` names in `base` is whole audio that this
    /// build reads and a patch has room for.
    pub fn is_whole(&mut self, base: &Path, reference: &str) -> bool {
        let name = (base.to_path_buf(), reference.to_string());
        if let Some(&known) = self.known.get(&name) {
            return known;
        }
        let whole = self.guarded_check(reference, |check| {
            let (_, file) = open_named(base, reference)?;
            let size = file.metadata()?.len();
            check.read_all(BufReader::new(file), size)
        });
        self.known.insert(name, whole);
        whole
    }

    /// Whether `work` finds the file `what` whole. A panic in it is a no.
    fn guarded_check(&mut self, what: &str, work: impl FnOnce(&mut Self) -> Result<(), LoadError>) -> bool {
        guarded(what, || work(self)).is_ok()
    }

    /// Reads all of `source`, which has `size` bytes, if there is room for it.
    fn read_all<R: Read + Seek>(&mut self, source: R, size: u64) -> Result<(), LoadError> {
        self.bytes = self.bytes.checked_sub(size).ok_or(LoadError::MemoryFull)?;
        let mut reader = Reader::open(source, Formats::InPatch)?;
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
        reader.count(frames, &|| false)?;
        reader.finish()
    }
}

#[cfg(test)]
mod tests;
