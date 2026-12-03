//! Making the audio files of a save (`docs/design/module-data.md`, A save that
//! waits).
//!
//! Files are filled under temporary names in the patch's audio folder, and get
//! their real ones only as the patch is written. So a worker can make them
//! while the player goes on editing: [`Work`] is what there is to make, and
//! [`Ready`] is what was made. Both delete what they made when they are dropped.

use super::encoded::{EncodedAudio, Holder, encode};
use super::{AudioProblem, LeftReason, create_new, open_held};
use crate::audio_file::{CopyError, Digest, LoadError, Stamp, check_folder, copy_same, open_named};
use crate::durable;
use crate::patch_file::PatchFileError;
use loom_core::Samples;
use std::cell::Cell;
use std::collections::HashMap;
use std::fs::File;
use std::hash::{BuildHasher, Hasher};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Bytes written at once. A stop is asked for between two of these.
const BLOCK: usize = 1 << 16;

/// Why no file was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Cut {
    /// The caller asked to stop.
    Stopped,
    /// It did not work.
    Problem(AudioProblem),
}

impl From<AudioProblem> for Cut {
    fn from(problem: AudioProblem) -> Self {
        Self::Problem(problem)
    }
}

/// A file under a temporary name. It is deleted when this is dropped.
#[derive(Debug)]
pub(super) struct Temp(PathBuf);

impl Temp {
    /// Where it is.
    pub(super) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        // Not there any more once it was renamed.
        let _ = std::fs::remove_file(&self.0);
    }
}

/// The audio folder of a patch, where temporary files go.
#[derive(Debug)]
pub(super) struct Folder {
    path: PathBuf,
    /// Whether a file has to be on the disk before it counts.
    durable: bool,
    /// Whether the folder was made here.
    made: Cell<bool>,
    /// Makes every new file fail.
    #[cfg(test)]
    fault: Option<AudioProblem>,
}

impl Folder {
    /// The folder at `path`, which may not be there yet.
    pub(super) fn new(path: PathBuf, durable: bool) -> Self {
        Self {
            path,
            durable,
            made: Cell::new(false),
            #[cfg(test)]
            fault: None,
        }
    }

    /// As it is, with every new file failing for `fault`.
    #[cfg(test)]
    pub(super) fn failing(mut self, fault: Option<AudioProblem>) -> Self {
        self.fault = fault;
        self
    }

    /// Where it is.
    pub(super) fn path(&self) -> &Path {
        &self.path
    }

    /// Whether it was made here.
    pub(super) fn was_made(&self) -> bool {
        self.made.get()
    }

    /// Checks the folder, or makes it.
    fn ready(&self) -> Result<(), AudioProblem> {
        match check_folder(&self.path) {
            Ok(()) => Ok(()),
            Err(error) if error.is_missing() => {
                std::fs::create_dir(&self.path).map_err(|e| e.kind())?;
                self.made.set(true);
                if self.durable
                    && let Some(parent) = self.path.parent()
                {
                    durable::sync_folder(parent);
                }
                Ok(())
            }
            Err(LoadError::System(kind)) => Err(kind.into()),
            Err(_) => Err(AudioProblem::NotAFolder),
        }
    }

    /// Writes what `fill` gives to a new file, under a name that is in nobody's
    /// way. It is closed by then.
    pub(super) fn temp(&self, fill: impl FnOnce(&mut File) -> io::Result<()>) -> Result<Temp, AudioProblem> {
        #[cfg(test)]
        if let Some(fault) = self.fault {
            return Err(fault);
        }
        self.ready()?;
        let random = std::hash::RandomState::new().build_hasher().finish();
        let path = self.path.join(format!(".{random:016x}.tmp"));
        let mut file = create_new(&path).map_err(|e| e.kind())?;
        // Goes with every error from here on.
        let temp = Temp(path);
        let filled = fill(&mut file).and_then(|()| if self.durable { durable::sync(&file) } else { Ok(()) });
        drop(file);
        filled.map_err(|e| e.kind())?;
        Ok(temp)
    }
}

/// Deletes the folder at `path`, which was made for files that go. It stays when
/// something else is in it.
fn remove_made(path: &Path) {
    let _ = std::fs::remove_dir(path);
}

/// The first file of `holders` that still has all its bytes, though it got another
/// time, with that time.
pub(super) fn same_file(holders: &[Holder], stop: &dyn Fn() -> bool) -> Option<(PathBuf, Stamp)> {
    holders.iter().find_map(|Holder { path, digest }| {
        let before = Stamp::at(path)?;
        let mut file = open_held(path, digest).ok()?;
        copy_same(&mut file, &mut io::sink(), digest, stop).ok()?;
        (Stamp::at(path) == Some(before)).then(|| (path.clone(), before))
    })
}

/// Makes a file of `source`: from the bytes in memory, or else as a copy of a
/// file that holds it, or else encoded.
pub(super) fn make_audio(
    folder: &Folder,
    encoded: &EncodedAudio,
    source: &Arc<Samples>,
    stop: &dyn Fn() -> bool,
) -> Result<(Temp, Digest), Cut> {
    let bytes = match encoded.of(source) {
        Some(bytes) => bytes,
        None => {
            for Holder { path, digest } in encoded.files(source) {
                let Ok(mut from) = open_held(&path, &digest) else {
                    continue;
                };
                let mut error = None;
                let copied = folder.temp(|to| {
                    copy_same(&mut from, to, &digest, stop).map_err(|why| match why {
                        CopyError::Write(reason) => reason,
                        other => {
                            error = Some(other);
                            io::ErrorKind::InvalidData.into()
                        }
                    })
                });
                match (copied, error) {
                    (Ok(temp), _) => return Ok((temp, digest)),
                    (Err(_), Some(CopyError::Stopped)) => return Err(Cut::Stopped),
                    (Err(_), Some(_)) => {}
                    (Err(problem), None) => return Err(problem.into()),
                }
            }
            #[cfg(test)]
            if folder.fault == Some(AudioProblem::Memory) {
                return Err(AudioProblem::Memory.into());
            }
            Arc::new(encode(source, stop).map_err(|error| match error {
                LoadError::Stopped => Cut::Stopped,
                LoadError::Memory => AudioProblem::Memory.into(),
                _ => AudioProblem::System(io::ErrorKind::Other).into(),
            })?)
        }
    };
    let temp = folder.temp(|file| {
        for block in bytes.chunks(BLOCK) {
            go_on(stop)?;
            file.write_all(block)?;
        }
        Ok(())
    });
    match temp {
        Ok(temp) => Ok((temp, Digest::of(&bytes))),
        Err(_) if stop() => Err(Cut::Stopped),
        Err(problem) => Err(problem.into()),
    }
}

/// An error when the caller asks to stop.
fn go_on(stop: &dyn Fn() -> bool) -> io::Result<()> {
    if stop() {
        Err(io::ErrorKind::Interrupted.into())
    } else {
        Ok(())
    }
}

/// A file that could not be read as audio, and is to be brought along as it is.
#[derive(Debug, Clone)]
pub(super) struct Unread {
    /// The folder of the patch it belongs to.
    pub base: Arc<Path>,
    /// Its name in that patch.
    pub file: String,
    /// Where it is.
    pub path: PathBuf,
    /// Whether the patch can name a copy of it.
    pub nameable: bool,
}

/// What became of an [`Unread`] file.
#[derive(Debug)]
pub(super) enum Copied {
    /// A copy, of so many bytes.
    New(Temp, u64),
    /// There is no such file.
    Missing,
    /// It stays behind.
    Left(LeftReason),
}

/// Copies `unread` as it is, after `copied` other bytes in the same save. `None`
/// when the caller asks to stop.
pub(super) fn make_copy(folder: &Folder, unread: &Unread, copied: u64, stop: &dyn Fn() -> bool) -> Option<Copied> {
    let from = match open_named(&unread.base, &unread.file) {
        Ok((_, from)) => from,
        Err(reason) if reason.is_missing() => return Some(Copied::Missing),
        Err(reason) => return Some(Copied::Left(LeftReason::Unreadable(reason))),
    };
    let size = match from.metadata() {
        Ok(facts) => facts.len(),
        Err(error) => return Some(Copied::Left(LeftReason::Unreadable(error.into()))),
    };
    let unnamed = (!unread.nameable).then_some(LeftReason::Unnamed);
    if let Some(reason) = LeftReason::of_size(size, copied).or(unnamed) {
        return Some(Copied::Left(reason));
    }
    let temp = folder.temp(|to| {
        let mut from = from.take(size);
        let mut block = vec![0; BLOCK];
        loop {
            go_on(stop)?;
            match from.read(&mut block) {
                Ok(0) => return Ok(()),
                Ok(count) => to.write_all(&block[..count])?,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) => return Err(error),
            }
        }
    });
    match temp {
        Ok(temp) => Some(Copied::New(temp, size)),
        Err(_) if stop() => None,
        Err(problem) => Some(Copied::Left(LeftReason::Unwritten(problem))),
    }
}

/// One file to make.
#[derive(Debug)]
pub(super) enum Task {
    /// For the audio at a place, unless one of `holders` is there and holds it.
    Audio {
        /// The place, as its file names say it.
        place: String,
        source: Arc<Samples>,
        holders: Vec<Holder>,
    },
    /// For a file that could not be read, at a place.
    Copy { place: String, unread: Unread },
}

/// What was made for audio at a place.
#[derive(Debug)]
pub(super) enum Made {
    /// A new file.
    New(Temp, Digest),
    /// The file there is the same: it only got this time.
    Same(PathBuf, Stamp),
}

/// The audio files that were made for a save. They have temporary names, and are
/// deleted when this is dropped, with the folder if it was made for them.
#[derive(Debug, Default)]
pub struct Ready {
    /// The folder that was made.
    made: Option<PathBuf>,
    /// By the place and the audio's identity. Holding the audio keeps the identity
    /// from being given to other audio.
    audio: HashMap<(String, usize), (Arc<Samples>, Made)>,
    /// By the place and the file copied.
    copies: HashMap<(String, PathBuf), Copied>,
    /// How many bytes were copied as they are.
    copied_bytes: u64,
}

impl Ready {
    /// Where something for `source` at `place` is kept.
    fn key(place: &str, source: &Arc<Samples>) -> (String, usize) {
        (place.to_string(), Arc::as_ptr(source).addr())
    }

    /// Whether there is something for `source` at `place` that can be used.
    pub(super) fn has_audio(&self, place: &str, source: &Arc<Samples>) -> bool {
        match self.audio.get(&Self::key(place, source)) {
            Some((_, Made::New(..))) => true,
            Some((_, Made::Same(path, stamp))) => Stamp::at(path) == Some(*stamp),
            None => false,
        }
    }

    /// Takes what there is for `source` at `place`.
    pub(super) fn take_audio(&mut self, place: &str, source: &Arc<Samples>) -> Option<Made> {
        self.audio.remove(&Self::key(place, source)).map(|(_, made)| made)
    }

    /// Puts back what was taken for `source` at `place`.
    pub(super) fn put_audio(&mut self, place: &str, source: &Arc<Samples>, made: Made) {
        self.audio.insert(Self::key(place, source), (Arc::clone(source), made));
    }

    /// Whether the file at `path` was looked at for `place`.
    pub(super) fn has_copy(&self, place: &str, path: &Path) -> bool {
        self.copies.contains_key(&(place.to_string(), path.to_path_buf()))
    }

    /// Takes what became of the file at `path` for `place`.
    pub(super) fn take_copy(&mut self, place: &str, path: &Path) -> Option<Copied> {
        self.copies.remove(&(place.to_string(), path.to_path_buf()))
    }
}

impl Drop for Ready {
    fn drop(&mut self) {
        self.audio.clear();
        self.copies.clear();
        if let Some(folder) = &self.made {
            remove_made(folder);
        }
    }
}

/// The audio files that a save still has to make. Can run on a worker thread.
#[derive(Debug)]
pub struct Work {
    folder: Folder,
    /// The folder's name.
    own: String,
    encoded: EncodedAudio,
    tasks: Vec<Task>,
    ready: Ready,
}

/// Why the files of a save were not made. None of them is left.
#[derive(Debug)]
pub enum WorkError {
    /// The caller asked to stop.
    Stopped,
    /// Audio could not be written.
    Failed(PatchFileError),
}

impl Work {
    /// Makes `tasks`, beside what is `ready`.
    pub(super) fn new(folder: Folder, own: String, encoded: EncodedAudio, tasks: Vec<Task>, ready: Ready) -> Self {
        Self {
            folder,
            own,
            encoded,
            tasks,
            ready,
        }
    }

    /// The name of the patch's audio folder.
    pub fn folder_name(&self) -> &str {
        &self.own
    }

    /// Makes the files, one after the other. `stop` is asked between two blocks
    /// whether to give up.
    ///
    /// # Errors
    ///
    /// [`WorkError`]. What was made is deleted.
    pub fn run(self, stop: &dyn Fn() -> bool) -> Result<Ready, WorkError> {
        let Self {
            folder,
            own,
            encoded,
            tasks,
            mut ready,
        } = self;
        for task in tasks {
            let done = if stop() {
                Err(Cut::Stopped)
            } else {
                ready.make(&folder, &encoded, task, stop)
            };
            // As soon as there is one, so that it goes with `ready`.
            if folder.was_made() {
                ready.made = Some(folder.path.clone());
            }
            done.map_err(|cut| match cut {
                Cut::Stopped => WorkError::Stopped,
                Cut::Problem(reason) => WorkError::Failed(PatchFileError::Audio {
                    folder: own.clone(),
                    reason,
                }),
            })?;
        }
        Ok(ready)
    }
}

impl Ready {
    /// Makes the file of one task.
    fn make(
        &mut self,
        folder: &Folder,
        encoded: &EncodedAudio,
        task: Task,
        stop: &dyn Fn() -> bool,
    ) -> Result<(), Cut> {
        match task {
            Task::Audio { place, source, holders } => {
                let made = match same_file(&holders, stop) {
                    Some((path, stamp)) => Made::Same(path, stamp),
                    None if stop() => return Err(Cut::Stopped),
                    None => {
                        let (temp, digest) = make_audio(folder, encoded, &source, stop)?;
                        Made::New(temp, digest)
                    }
                };
                self.audio.insert(Self::key(&place, &source), (source, made));
            }
            Task::Copy { place, unread } => {
                let copied = make_copy(folder, &unread, self.copied_bytes, stop).ok_or(Cut::Stopped)?;
                if let Copied::New(_, size) = &copied {
                    self.copied_bytes += size;
                }
                self.copies.insert((place, unread.path), copied);
            }
        }
        Ok(())
    }
}
