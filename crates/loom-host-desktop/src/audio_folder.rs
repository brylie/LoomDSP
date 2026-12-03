//! The folder of audio files next to a patch (`docs/design/module-data.md`,
//! Buffer data).
//!
//! An [`AudioStore`] remembers, for one open patch, which file on disk holds
//! which audio. A save writes only what is not there yet, and never writes over
//! a file: audio that changed gets a new name with the next number. Files the
//! patch no longer uses go last, once the patch itself is written. So a save
//! that fails at any point leaves the earlier patch with its audio. See
//! `docs/learn/audio-in-patches.md`.

use crate::audio_file::{LoadError, Stamp, check_folder, open_named};
use crate::patch_file::PatchFileError;
use loom_core::{Buffer, Samples};
use loom_patch::data::{DataPlace, PatchData, name};
use loom_patch::{Patch, PatchModule};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::{File, OpenOptions};
use std::hash::{BuildHasher, Hasher};
use std::io::{self, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};

/// Largest file copied as it is, because it could not be read as audio.
const MAX_COPY: u64 = 512 << 20;
/// Most bytes copied as they are in one save.
const MAX_COPIES: u64 = 1 << 30;

/// A file this store knows, as it was then.
#[derive(Debug, Clone, PartialEq, Eq)]
struct OnDisk {
    path: PathBuf,
    stamp: Stamp,
}

impl OnDisk {
    /// Whether the file is still the one that was written or read.
    fn is_there(&self) -> bool {
        Stamp::at(&self.path) == Some(self.stamp)
    }
}

/// Which files hold the audio of one open patch.
#[derive(Debug, Default)]
pub struct AudioStore {
    /// By the audio's identity. Holding the weak handle keeps the identity
    /// from being given to other audio.
    files: HashMap<usize, (Weak<Samples>, Vec<OnDisk>)>,
    /// Copies of files that could not be read as audio, by the file copied.
    copies: HashMap<PathBuf, Vec<OnDisk>>,
    /// Files a clean-up may delete: what this store wrote, and what the patch
    /// used when it was opened.
    owned: BTreeMap<PathBuf, Stamp>,
    /// Files a clean-up leaves for a later one: the undo history names them.
    kept: BTreeSet<PathBuf>,
}

/// Audio a save could not bring along. The patch names it as before.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftBehind {
    /// The file.
    pub path: PathBuf,
    /// Its name in the patch.
    pub file: String,
    /// Why.
    pub reason: LoadError,
}

/// How a save treats a disk with no room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// The player's own file: a write that fails ends the save.
    Save,
    /// A recovery copy: what can be written is written, the rest is said.
    Recovery,
}

/// What a save did besides writing the patch.
#[derive(Debug, Default)]
pub struct Saved {
    /// Files that were there, or may be, and could not be copied.
    pub left_behind: Vec<LeftBehind>,
    /// Audio that could not be written, by its name in the patch. Only a
    /// recovery copy goes on without it.
    pub unwritten: Vec<String>,
}

/// One save, while it runs.
struct Saving<'a> {
    store: &'a mut AudioStore,
    /// The name of the patch's own audio folder.
    own: String,
    folder: PathBuf,
    purpose: Purpose,
    /// Highest number in the folder, once it was looked at.
    highest: Option<u32>,
    /// Whether this save made the folder.
    made_folder: bool,
    /// Files this save wrote.
    wrote: Vec<PathBuf>,
    copied_bytes: u64,
    report: Saved,
}

/// The name of the audio folder of the patch at `path`.
pub fn folder_name(path: &Path) -> String {
    let file = path.file_name().map(|n| n.to_string_lossy()).unwrap_or_default();
    let stem = match file.len().checked_sub(4).and_then(|at| file.split_at_checked(at)) {
        Some((stem, end)) if end.eq_ignore_ascii_case(".ron") && !stem.is_empty() => stem,
        _ => &file,
    };
    name::folder_of(stem)
}

/// The folder a patch file is in.
pub fn folder_of(path: &Path) -> PathBuf {
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    path.parent().map(Path::to_path_buf).unwrap_or_default()
}

impl AudioStore {
    /// Notes the files `patch` uses, as it was opened from `path`: a later save
    /// may delete them when the patch no longer does.
    pub fn opened(&mut self, patch: &Patch, path: &Path) {
        let parent = folder_of(path);
        let own = folder_name(path);
        patch.clone().each_data(|_, _, entry| {
            let Some((file, _)) = entry.file() else { return };
            let Ok((folder, name)) = name::split(&file) else { return };
            let path = parent.join(folder).join(name);
            if folder == own
                && let Some(stamp) = Stamp::at(&path)
            {
                self.owned.insert(path, stamp);
            }
        });
    }

    /// Leaves `files` in place at the next saves, until this is called again.
    pub fn keep(&mut self, files: BTreeSet<PathBuf>) {
        self.kept = files;
    }

    /// Notes the file `buffer` was loaded from, when a patch names that file.
    pub fn loaded(&mut self, buffer: &Buffer, path: &Path, stamp: Option<Stamp>) {
        if let Some(stamp) = stamp {
            self.remember(buffer.source(), path.to_path_buf(), stamp);
        }
    }

    /// The file that holds `buffer`: the folder of the patch it belongs to, and
    /// its name in that patch. `None` when no file does any more.
    pub fn file_of(&self, buffer: &Buffer) -> Option<(Arc<Path>, String)> {
        let (_, files) = self.files.get(&buffer.source_id())?;
        let file = files.iter().rev().find(|file| file.is_there())?;
        let folder = file.path.parent()?;
        let reference = format!("{}/{}", folder.file_name()?.to_str()?, file.path.file_name()?.to_str()?);
        name::check(&reference).ok()?;
        Some((Arc::from(folder.parent()?), reference))
    }

    /// Notes that `path` holds `source`.
    fn remember(&mut self, source: &Arc<Samples>, path: PathBuf, stamp: Stamp) {
        self.files.retain(|_, (audio, _)| audio.strong_count() > 0);
        let key = Arc::as_ptr(source).addr();
        let (_, files) = self
            .files
            .entry(key)
            .or_insert_with(|| (Arc::downgrade(source), Vec::new()));
        files.retain(|file| file.path != path);
        files.push(OnDisk { path, stamp });
    }

    /// Writes `patch` to `target` with its audio beside it. `write` writes the
    /// patch itself, between the new audio and the clean-up.
    ///
    /// # Errors
    ///
    /// When audio cannot be written (for the player's own file), or `write`
    /// fails. The folder then holds what it held before.
    pub fn save(
        &mut self,
        mut patch: Patch,
        target: &Path,
        purpose: Purpose,
        write: impl FnOnce(&Patch) -> Result<(), PatchFileError>,
    ) -> Result<Saved, PatchFileError> {
        let parent = folder_of(target);
        let own = folder_name(target);
        let mut saving = Saving {
            folder: parent.join(&own),
            store: self,
            own,
            purpose,
            highest: None,
            made_folder: false,
            wrote: Vec::new(),
            copied_bytes: 0,
            report: Saved::default(),
        };
        let placed = saving.place_all(&mut patch);
        match placed.and_then(|()| write(&patch)) {
            Ok(()) => {
                saving.clean_up(&mut patch);
                Ok(saving.report)
            }
            Err(error) => {
                saving.take_back();
                Err(error)
            }
        }
    }
}

/// Deletes the audio files of the patch at `target`, and then its audio folder
/// if it is empty. For a folder that is the app's own, as a recovery folder
/// is: every file with a name this app makes goes, and so does what a write that
/// was cut off left. Nothing else does.
pub fn delete_all(target: &Path) -> io::Result<()> {
    let folder = folder_of(target).join(folder_name(target));
    match check_folder(&folder) {
        Err(error) if error.is_missing() => return Ok(()),
        Err(LoadError::System(kind)) => return Err(kind.into()),
        Err(_) => return Ok(()),
        Ok(()) => {}
    }
    for entry in std::fs::read_dir(&folder)? {
        let path = entry?.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        if (name::number_in(name).is_some() || is_temp(name)) && Stamp::at(&path).is_some() {
            std::fs::remove_file(&path)?;
        }
    }
    let _ = std::fs::remove_dir(&folder);
    Ok(())
}

/// Whether `name` is one [`write_new`] fills a file under.
fn is_temp(name: &str) -> bool {
    let middle = name.strip_prefix('.').and_then(|name| name.strip_suffix(".tmp"));
    middle.is_some_and(|middle| middle.len() == 16 && middle.bytes().all(|b| b.is_ascii_hexdigit()))
}

impl Saving<'_> {
    /// Gives every entry of `patch` a file in the patch's own folder.
    fn place_all(&mut self, patch: &mut Patch) -> Result<(), PatchFileError> {
        let mut result = Ok(());
        patch.each_data(|place, _: &PatchModule, entry| {
            if result.is_ok() {
                result = self.place(place, entry);
            }
        });
        result
    }

    /// Gives one entry a file.
    fn place(&mut self, place: &DataPlace, entry: &mut PatchData) -> Result<(), PatchFileError> {
        match entry {
            PatchData::Buffer(buffer) if !buffer.saved => Ok(()),
            PatchData::Buffer(buffer) if buffer.audio.is_some() => {
                let audio = buffer.audio.clone().expect("matched above");
                let known = self
                    .store
                    .files
                    .get(&audio.source_id())
                    .map(|(_, files)| files.as_slice());
                let file = match self.in_place(place, known.unwrap_or_default()) {
                    Some(file) => Some(file),
                    None => self.write_audio(place, audio.source())?,
                };
                // Audio a recovery copy had no room for keeps no name.
                entry.set_file(file.as_deref().unwrap_or_default());
                Ok(())
            }
            _ => self.place_unread(place, entry),
        }
    }

    /// The file among `known` that is at this place already.
    fn in_place(&self, place: &DataPlace, known: &[OnDisk]) -> Option<String> {
        let start = format!("a-{}.", name::middle(place));
        let file = known.iter().rev().find(|file| {
            let name = file.path.file_name().and_then(|n| n.to_str());
            file.path.parent() == Some(&self.folder)
                && name.is_some_and(|n| n.starts_with(&start) && name::number_in(n).is_some())
                && file.is_there()
        })?;
        Some(format!("{}/{}", self.own, file.path.file_name()?.to_str()?))
    }

    /// Writes audio to a new file at `place`.
    fn write_audio(&mut self, place: &DataPlace, source: &Arc<Samples>) -> Result<Option<String>, PatchFileError> {
        match self.new_file(place, |file| write_wav(file, source)) {
            Ok((reference, written)) => {
                self.store.remember(source, written.path, written.stamp);
                Ok(Some(reference))
            }
            Err(_) if self.purpose == Purpose::Recovery => {
                let reference = format!("{}/{}", self.own, name::file_of(place, 0));
                self.report.unwritten.push(reference);
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }

    /// An entry with no audio in memory: its file stays where it is when that
    /// is the patch's own folder, and is copied into it as it is when not. A
    /// file that is missing, or that cannot be copied, keeps its name.
    fn place_unread(&mut self, place: &DataPlace, entry: &mut PatchData) -> Result<(), PatchFileError> {
        let Some((file, base)) = entry.file() else {
            return Ok(());
        };
        let Some(base) = base else { return Ok(()) };
        let Ok((folder, name)) = name::split(&file) else {
            return Ok(());
        };
        let path = base.join(folder).join(name);
        if path.parent() == Some(&self.folder) {
            return Ok(());
        }
        let known = self.store.copies.get(&path).cloned().unwrap_or_default();
        if let Some(reference) = self.in_place(place, &known) {
            entry.set_file(&reference);
            return Ok(());
        }
        let mut from = match open_named(&base, &file) {
            Ok((_, from)) => from,
            Err(reason) if reason.is_missing() => return Ok(()),
            Err(reason) => {
                self.leave_behind(path, file, reason);
                return Ok(());
            }
        };
        let size = from.metadata().map(|facts| facts.len()).unwrap_or(u64::MAX);
        // Only text whose name can be changed is copied, or the copy would
        // belong to nothing.
        if size > MAX_COPY || self.copied_bytes.saturating_add(size) > MAX_COPIES || !entry.clone().set_file(&file) {
            self.leave_behind(path, file, LoadError::Memory);
            return Ok(());
        }
        let copied = self.new_file(place, |to| {
            let mut to = BufWriter::new(to);
            io::copy(&mut Read::by_ref(&mut from).take(size), &mut to)?;
            to.flush()
        });
        match copied {
            Ok((reference, written)) => {
                self.copied_bytes += size;
                self.store.copies.entry(path).or_default().push(written);
                entry.set_file(&reference);
            }
            Err(_) => self.leave_behind(path, file, LoadError::System(io::ErrorKind::Other)),
        }
        Ok(())
    }

    /// Notes a file that could not be brought along.
    fn leave_behind(&mut self, path: PathBuf, file: String, reason: LoadError) {
        self.report.left_behind.push(LeftBehind { path, file, reason });
    }

    /// Makes a new file at `place` with what `fill` writes, under a name no
    /// file in the folder has. Returns its name in the patch.
    fn new_file(
        &mut self,
        place: &DataPlace,
        fill: impl FnOnce(&mut File) -> io::Result<()>,
    ) -> Result<(String, OnDisk), PatchFileError> {
        self.ready_folder()?;
        let problem = |reason: AudioProblem| PatchFileError::Audio {
            folder: self.own.clone(),
            reason,
        };
        let failed = |error: io::Error| problem(error.kind().into());
        let number = self.highest.unwrap_or(0).checked_add(1);
        let number = number.ok_or_else(|| problem(AudioProblem::Numbers))?;
        let file = name::file_of(place, number);
        let reference = format!("{}/{file}", self.own);
        // The names this store makes follow the rule; checked as every name is.
        name::check(&reference).map_err(|_| problem(AudioProblem::Name))?;
        let path = self.folder.join(&file);
        write_new(&path, fill).map_err(failed)?;
        self.highest = Some(number);
        self.wrote.push(path.clone());
        let stamp = Stamp::at(&path).ok_or_else(|| failed(io::ErrorKind::NotFound.into()))?;
        self.store.owned.insert(path.clone(), stamp);
        Ok((reference, OnDisk { path, stamp }))
    }

    /// Checks the patch's audio folder, or makes it, and finds the highest
    /// number in it.
    fn ready_folder(&mut self) -> Result<(), PatchFileError> {
        if self.highest.is_some() {
            return Ok(());
        }
        let problem = |reason: AudioProblem| PatchFileError::Audio {
            folder: self.own.clone(),
            reason,
        };
        match check_folder(&self.folder) {
            Ok(()) => {}
            Err(error) if error.is_missing() => {
                std::fs::create_dir(&self.folder).map_err(|e| problem(e.kind().into()))?;
                self.made_folder = true;
            }
            Err(LoadError::System(kind)) => return Err(problem(kind.into())),
            Err(_) => return Err(problem(AudioProblem::NotAFolder)),
        }
        let mut highest = 0;
        for entry in std::fs::read_dir(&self.folder).map_err(|e| problem(e.kind().into()))? {
            let entry = entry.map_err(|e| problem(e.kind().into()))?;
            let lower = entry.file_name().to_string_lossy().to_ascii_lowercase();
            highest = highest.max(name::number_in(&lower).unwrap_or(0));
        }
        self.highest = Some(highest);
        Ok(())
    }

    /// Takes back what a save that failed wrote.
    fn take_back(&mut self) {
        let wrote: BTreeSet<&PathBuf> = self.wrote.iter().collect();
        for (_, files) in self.store.files.values_mut() {
            files.retain(|file| !wrote.contains(&file.path));
        }
        for files in self.store.copies.values_mut() {
            files.retain(|file| !wrote.contains(&file.path));
        }
        for path in &self.wrote {
            self.store.owned.remove(path);
            let _ = std::fs::remove_file(path);
        }
        if self.made_folder {
            // Goes only when it is empty.
            let _ = std::fs::remove_dir(&self.folder);
        }
    }

    /// Deletes the files in the patch's own folder that `patch`, as written, no
    /// longer uses.
    fn clean_up(&mut self, patch: &mut Patch) {
        let mut used = BTreeSet::new();
        patch.each_data(|_, _, entry| {
            let file = entry.file().map(|(file, _)| file);
            if let Some((folder, name)) = file.as_deref().and_then(|file| name::split(file).ok())
                && folder == self.own
            {
                used.insert(name.to_ascii_lowercase());
            }
        });
        let here = |path: &&PathBuf| path.parent() == Some(&self.folder);
        let kept = self.store.kept.iter().filter(here);
        let kept = kept.filter_map(|path| path.file_name()?.to_str());
        used.extend(kept.map(str::to_ascii_lowercase));
        delete_owned(&mut self.store.owned, &self.folder, |name| {
            !used.contains(&name.to_ascii_lowercase())
        });
    }
}

/// Deletes the files in `folder` that are in `owned`, have a name this app
/// makes, are as they were, and that `unused` picks. Only regular files,
/// directly in a folder that is no link. The folder goes when it is empty.
fn delete_owned(owned: &mut BTreeMap<PathBuf, Stamp>, folder: &Path, unused: impl Fn(&str) -> bool) {
    if check_folder(folder).is_err() {
        return;
    }
    let mut deleted = false;
    owned.retain(|path, stamp| {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        if path.parent() != Some(folder) || name::number_in(name).is_none() || !unused(name) {
            return true;
        }
        // A file that changed since is the player's now.
        if Stamp::at(path) == Some(*stamp) {
            deleted |= std::fs::remove_file(path).is_ok();
        }
        false
    });
    if deleted {
        let _ = std::fs::remove_dir(folder);
    }
}

/// Writes a file that is not there yet. It is filled under another name first,
/// so nothing half written ever has the real one.
fn write_new(path: &Path, fill: impl FnOnce(&mut File) -> io::Result<()>) -> io::Result<()> {
    let random = std::hash::RandomState::new().build_hasher().finish();
    let temp = path.with_file_name(format!(".{random:016x}.tmp"));
    let new = |path: &Path| OpenOptions::new().write(true).create_new(true).open(path);
    let mut file = new(&temp)?;
    // The empty file keeps the name, so the rename replaces nothing else.
    let mut reserved = false;
    let result = fill(&mut file)
        .and_then(|()| file.flush())
        .and_then(|()| new(path))
        .and_then(|_| {
            reserved = true;
            std::fs::rename(&temp, path)
        });
    drop(file);
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
        if reserved {
            let _ = std::fs::remove_file(path);
        }
    }
    result
}

/// Writes audio as 32-bit float WAV at its own rate.
fn write_wav(file: &mut File, source: &Samples) -> io::Result<()> {
    let spec = hound::WavSpec {
        channels: source.channels() as u16,
        sample_rate: source.sample_rate() as u32,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let other = |error: hound::Error| match error {
        hound::Error::IoError(error) => error,
        error => io::Error::other(error),
    };
    let mut wav = hound::WavWriter::new(BufWriter::new(file), spec).map_err(other)?;
    for frame in 0..source.frames() {
        for channel in 0..source.channels() {
            wav.write_sample(source.channel(channel)[frame]).map_err(other)?;
        }
    }
    wav.finalize().map_err(other)
}

/// Why audio could not be saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioProblem {
    /// There is something else, or a link, where the folder should be.
    NotAFolder,
    /// Every number is taken.
    Numbers,
    /// The file name is not allowed.
    Name,
    /// The system's reason.
    System(io::ErrorKind),
}

impl From<io::ErrorKind> for AudioProblem {
    fn from(kind: io::ErrorKind) -> Self {
        Self::System(kind)
    }
}

impl std::fmt::Display for AudioProblem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::NotAFolder => "something that is not a folder has its name",
            Self::Numbers => "its file numbers are used up",
            Self::Name => "its name is not allowed",
            Self::System(io::ErrorKind::StorageFull) => "the disk is full",
            Self::System(io::ErrorKind::PermissionDenied) => "you do not have permission to write there",
            Self::System(_) => "the system could not write there",
        })
    }
}

#[cfg(test)]
mod tests;
