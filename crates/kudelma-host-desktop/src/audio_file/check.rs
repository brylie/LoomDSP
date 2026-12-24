//! Whether the audio files that a patch names are whole
//! (`docs/design/module-data.md`, Whole files).

use super::decode::{Formats, Reader, Stoppable};
use super::{Amounts, FileFacts, Limit, Limits, LoadError, Seen, Stamp, check_claim, guarded, open_named};
use std::collections::HashMap;
use std::io::{BufReader, Read, Seek};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

/// What was found of the files of a check, by folder and name: for a whole file,
/// its stamp and what it said of itself as it was read.
type Found = HashMap<(PathBuf, String), Option<(Stamp, FileFacts)>>;

/// Which audio files a check found whole, and what they were then. The check fills
/// it in as it goes, and another thread can read it meanwhile. A clone is the same
/// list.
#[derive(Debug, Clone, Default)]
pub struct WholeAudio(Arc<Mutex<Found>>);

impl WholeAudio {
    /// What the check found of the file `reference` names in `base`. `None` when
    /// it did not see it.
    pub fn get(&self, base: &Path, reference: &str) -> Option<bool> {
        self.found(base, reference).map(|stamp| stamp.is_some())
    }

    /// Whether the check found the file `reference` names in `base` whole, and it is
    /// there as it was then. This reads what the disk says of the file, and none of
    /// its audio.
    pub fn is_whole_still(&self, base: &Path, reference: &str) -> bool {
        let Some(Some((then, _))) = self.found(base, reference) else {
            return false;
        };
        let now = open_named(base, reference).and_then(|(_, file)| Ok(file.metadata()?));
        now.is_ok_and(|now| Stamp::of(&now) == Some(then))
    }

    /// Whether the file `reference` names in `base` [is whole still](Self::is_whole_still),
    /// and the check read in it what the look `seen` found. A file swapped between the
    /// look and the check is not whole, as what opens is loaded against the look.
    pub fn is_whole_as(&self, base: &Path, reference: &str, seen: Seen) -> bool {
        let Some(Some((_, facts))) = self.found(base, reference) else {
            return false;
        };
        seen == Seen::Audio(facts) && self.is_whole_still(base, reference)
    }

    /// What was noted of a file.
    fn found(&self, base: &Path, reference: &str) -> Option<Option<(Stamp, FileFacts)>> {
        let name = (base.to_path_buf(), reference.to_string());
        let found = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        found.get(&name).copied()
    }

    /// Notes what was found: what a whole file was as it was read.
    fn note(&self, base: &Path, reference: &str, whole: Option<(Stamp, FileFacts)>) {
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
    /// What may still be read.
    room: Amounts,
    /// What was found.
    found: WholeAudio,
    /// Asked between two blocks whether to give up.
    stop: Stop,
}

impl std::fmt::Debug for AudioCheck {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self { room, found, .. } = self;
        f.debug_struct("AudioCheck")
            .field("room", room)
            .field("found", found)
            .finish_non_exhaustive()
    }
}

impl Default for AudioCheck {
    fn default() -> Self {
        Self {
            room: Limits::PATCH.room(),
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
        let mut stamp = None;
        let whole = self.guarded_check(reference, |check| {
            let (_, file) = open_named(base, reference)?;
            let facts = file.metadata()?;
            stamp = Stamp::of(&facts);
            check.read_all(BufReader::new(file), facts.len())
        });
        let whole = stamp.zip(whole);
        self.found.note(base, reference, whole);
        whole.is_some()
    }

    /// What `work` finds of the file `what`: what it says of itself when it is whole.
    /// A panic in it is a no.
    fn guarded_check(
        &mut self,
        what: &str,
        work: impl FnOnce(&mut Self) -> Result<FileFacts, LoadError>,
    ) -> Option<FileFacts> {
        guarded(what, || work(self)).ok()
    }

    /// Reads all of `source`, which has `size` bytes, if there is room for it, and
    /// gives what it says of itself.
    fn read_all<R: Read + Seek>(&mut self, source: R, size: u64) -> Result<FileFacts, LoadError> {
        let room = &mut self.room;
        let no_room = |limit| move || LoadError::NoRoom(limit);
        room.files = room.files.checked_sub(size).ok_or_else(no_room(Limit::Files))?;
        let stop: &dyn Fn() -> bool = &*self.stop;
        let mut reader = Reader::open(Stoppable { source, stop }, Formats::InPatch)?;
        let facts = reader.facts();
        check_claim(&facts, size)?;
        let frames = facts.frames.ok_or(LoadError::NoLength)?;
        let memory = frames.saturating_mul((facts.channels * size_of::<f32>()) as u64);
        room.originals = room.originals.checked_sub(memory).ok_or_else(no_room(Limit::Memory))?;
        reader.count(frames, stop)?;
        reader.finish()?;
        FileFacts::of(&facts, size).ok_or(LoadError::NoLength)
    }
}

#[cfg(test)]
mod tests;
