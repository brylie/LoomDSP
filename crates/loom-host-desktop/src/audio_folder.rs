//! The folder of audio files next to a patch (`docs/design/module-data.md`,
//! Buffer data).
//!
//! An [`AudioStore`] remembers, for one open patch, which file on disk holds
//! which audio. A save writes only what is not there yet, and never writes over
//! a file: audio that changed gets a new name with the next number. Files the
//! patch no longer uses go last, once the patch itself is written. So a save
//! that fails at any point leaves the earlier patch with its audio. See
//! `docs/learn/audio-in-patches.md`.

use crate::audio_file::{CopyError, Digest, LoadError, Stamp, check_folder, copy_same, open_named};
use crate::durable;
use crate::patch_file::PatchFileError;
use loom_core::{Buffer, Samples};
use loom_patch::data::{DataPlace, PatchData, name};
use loom_patch::{Patch, PatchModule};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs::{File, OpenOptions};
use std::hash::{BuildHasher, Hasher};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};

mod encoded;
pub use encoded::EncodedAudio;
use encoded::Holder;
pub(crate) use encoded::encode;

/// Largest file copied as it is, because it could not be read as audio.
const MAX_COPY: u64 = 512 << 20;
/// Most bytes copied as they are in one save.
const MAX_COPIES: u64 = 1 << 30;
/// Highest number a file is given. A higher one in a name is not counted from,
/// so no file a stranger put in the folder can end the numbering.
const MAX_NUMBER: u32 = 1_000_000;
/// Numbers tried when another program takes each one first.
const MAX_TRIES: usize = 100;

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

    /// The folder of the patch the file belongs to, and its name in that patch.
    fn reference(&self) -> Option<(Arc<Path>, String)> {
        let folder = self.path.parent()?;
        let reference = format!("{}/{}", folder.file_name()?.to_str()?, self.path.file_name()?.to_str()?);
        name::check(&reference).ok()?;
        Some((Arc::from(folder.parent()?), reference))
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
    /// Files that may be [`AudioStore::owned`], once a check says so. Until then
    /// nothing is cleaned up.
    unchecked: Option<BTreeMap<PathBuf, Stamp>>,
    /// Files a clean-up leaves for a later one: the undo history names them.
    kept: BTreeSet<PathBuf>,
    /// Where audio is in its encoded form, for the whole app.
    encoded: EncodedAudio,
    /// Makes every new file fail, as a full disk does.
    #[cfg(test)]
    full: bool,
}

/// Audio a save could not bring along. The patch names it as before.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftBehind {
    /// The file.
    pub path: PathBuf,
    /// Its name in the patch.
    pub file: String,
    /// Why.
    pub reason: LeftReason,
}

/// Why a file could not be brought along.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeftReason {
    /// It could not be opened.
    Unreadable(LoadError),
    /// It is larger than one copied file may be.
    TooLarge,
    /// With it, this save would copy more than it may.
    TooMuch,
    /// It is named in text whose name cannot be changed.
    Unnamed,
    /// The copy could not be written.
    Unwritten(AudioProblem),
}

impl std::fmt::Display for LeftReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unreadable(error) => error.fmt(f),
            Self::TooLarge => f.write_str("it is larger than 512 MB"),
            Self::TooMuch => f.write_str("this save would copy more than 1 GB"),
            Self::Unnamed => f.write_str("this version cannot rename it"),
            Self::Unwritten(problem) => problem.fmt(f),
        }
    }
}

impl LeftReason {
    /// Why a file of `size` bytes is not copied after `copied` others.
    fn of_size(size: u64, copied: u64) -> Option<Self> {
        if size > MAX_COPY {
            Some(Self::TooLarge)
        } else if copied.saturating_add(size) > MAX_COPIES {
            Some(Self::TooMuch)
        } else {
            None
        }
    }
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
    /// What is in the folder, once it was looked at.
    there: Option<There>,
    /// Whether this save made the folder.
    made_folder: bool,
    /// Files this save wrote.
    wrote: Vec<PathBuf>,
    copied_bytes: u64,
    report: Saved,
}

/// What an audio folder holds.
#[derive(Debug)]
struct There {
    /// The highest number to give: [`MAX_NUMBER`].
    most: u32,
    /// The number the last new file got, or the highest one found.
    last: u32,
    /// Every name, in lower case: some disks do not tell the case apart.
    names: HashSet<String>,
}

impl There {
    /// The next name for `place` that nothing has, with its number.
    fn next(&self, place: &DataPlace) -> Option<(u32, String)> {
        // Round again from 1, so that a name always is found.
        let numbers = (self.last + 1..=self.most).chain(1..=self.last);
        let mut names = numbers.map(|number| (number, name::file_of(place, number)));
        names.find(|(_, name)| !self.names.contains(&name.to_ascii_lowercase()))
    }
}

/// `folder` with its name as the disk spells it. Some disks find a folder by
/// another letter case, or by another Unicode spelling, and others do not, so a
/// patch must name it as it is. A folder that is not there, or is a link, stays as it is.
fn as_spelled(folder: &Path) -> PathBuf {
    let spelled = check_folder(folder)
        .ok()
        .and_then(|()| std::fs::canonicalize(folder).ok());
    let name = spelled.as_deref().and_then(Path::file_name).and_then(|n| n.to_str());
    match name {
        Some(name) if name::folder_is_allowed(name) => folder.with_file_name(name),
        _ => folder.to_path_buf(),
    }
}

/// `file` with its folder's name as the disk spells it.
fn file_as_spelled(file: &Path) -> PathBuf {
    match (file.parent(), file.file_name()) {
        (Some(folder), Some(name)) => as_spelled(folder).join(name),
        _ => file.to_path_buf(),
    }
}

/// The name of the audio folder of the patch at `path`.
pub fn folder_name(path: &Path) -> String {
    let file = path.file_name().map(|n| n.to_string_lossy()).unwrap_or_default();
    name::folder_of(&file)
}

/// The folder a patch file is in.
pub fn folder_of(path: &Path) -> PathBuf {
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    path.parent().map(Path::to_path_buf).unwrap_or_default()
}

impl AudioStore {
    /// Of a patch, with what the app has of audio in its encoded form.
    pub fn with_encoded(mut self, encoded: EncodedAudio) -> Self {
        self.encoded = encoded;
        self
    }

    /// Where audio is in its encoded form, for the whole app.
    pub fn encoded(&self) -> &EncodedAudio {
        &self.encoded
    }

    /// Lets go of the encoded bytes of the audio in `patch`, as it was saved to
    /// the patch's own file: its files hold them now.
    pub fn patch_saved(&self, patch: &Patch) {
        patch.clone().each_data(|_, _, entry| {
            if let PatchData::Buffer(buffer) = entry
                && buffer.saved
                && let Some(audio) = &buffer.audio
            {
                self.encoded.forget(audio.source());
            }
        });
    }

    /// Notes the files `patch` uses, as it was opened from `path`: a later save
    /// may delete them when the patch no longer does.
    pub fn opened(&mut self, patch: &Patch, path: &Path) {
        let parent = folder_of(path);
        let own = as_spelled(&parent.join(folder_name(path)));
        patch.clone().each_data(|_, _, entry| {
            let Some((file, _)) = entry.file() else { return };
            let Ok((folder, name)) = name::split(&file) else { return };
            let folder = as_spelled(&parent.join(folder));
            let path = folder.join(name);
            if folder == own
                && let Some(stamp) = Stamp::at(&path)
            {
                self.owned.insert(path, stamp);
            }
        });
    }

    /// As [`AudioStore::opened`], for a patch that a recovery copy of its own was
    /// restored in place of. A later save cleans up nothing until
    /// [`AudioStore::checked`] says what a check of that copy found. The files
    /// count as they are now, so one that changes meanwhile is never deleted.
    pub fn opened_unchecked(&mut self, patch: &Patch, path: &Path) {
        let mut found = Self::default();
        found.opened(patch, path);
        self.unchecked = Some(found.owned);
    }

    /// Ends the wait of [`AudioStore::opened_unchecked`]. Only when `whole` may
    /// the files of then be deleted.
    pub fn checked(&mut self, whole: bool) {
        for (path, stamp) in self.unchecked.take().filter(|_| whole).into_iter().flatten() {
            self.owned.entry(path).or_insert(stamp);
        }
    }

    /// Leaves `files` in place at the next saves, until this is called again.
    pub fn keep(&mut self, files: BTreeSet<PathBuf>) {
        self.kept = files.iter().map(|file| file_as_spelled(file)).collect();
    }

    /// Notes the file `buffer` was loaded from, when a patch names that file. A
    /// file that holds exactly that audio has a digest.
    pub fn loaded(&mut self, buffer: &Buffer, path: &Path, stamp: Option<Stamp>, digest: Option<Digest>) {
        let path = file_as_spelled(path);
        if let Some(digest) = digest {
            self.encoded.is_in(buffer.source(), &path, digest);
        }
        if let Some(stamp) = stamp {
            self.remember(buffer.source(), path, stamp);
        }
    }

    /// The files this store knows for `buffer`, also those that are gone or
    /// changed since.
    pub fn files_of(&self, buffer: &Buffer) -> impl Iterator<Item = PathBuf> {
        let known = self.files.get(&buffer.source_id());
        let files = known.map(|(_, files)| files.as_slice()).unwrap_or_default();
        files.iter().map(|file| file.path.clone())
    }

    /// The file that holds `buffer`: the folder of the patch it belongs to, and
    /// its name in that patch. `None` when no file does any more.
    pub fn file_of(&self, buffer: &Buffer) -> Option<(Arc<Path>, String)> {
        let (_, files) = self.files.get(&buffer.source_id())?;
        let file = files.iter().rev().find(|file| file.is_there())?;
        file.reference()
    }

    /// Names, in a copy of the patch at `path`, the file beside that patch that
    /// holds each audio. Audio in no such file gets the name and the folder
    /// of the file it was loaded from, even one that is gone since: the recovery
    /// folder may have a copy of that file.
    pub fn name_audio(&self, patch: &mut Patch, path: Option<&Path>) {
        let parent = path.map(folder_of);
        patch.each_data(|_, _, entry| {
            let PatchData::Buffer(buffer) = &*entry else { return };
            let Some(audio) = &buffer.audio else { return };
            let Some((_, files)) = self.files.get(&audio.source_id()) else {
                return;
            };
            let beside = |file: &&OnDisk| {
                let base = file.path.parent().and_then(Path::parent);
                parent.is_some() && base == parent.as_deref() && file.is_there()
            };
            if let Some((_, file)) = files.iter().rev().find(beside).and_then(OnDisk::reference) {
                entry.set_file(&file);
            } else if let Some((base, file)) = files.last().and_then(OnDisk::reference) {
                entry.set_file_in(base, &file);
            }
        });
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
    /// patch itself, between the new audio and the clean-up. For the player's
    /// own file, it returns once the patch is on the disk, as the new audio is
    /// by then: the old audio goes next.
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
        let mut own = folder_name(target);
        let folder = as_spelled(&parent.join(&own));
        if let Some(spelled) = folder.file_name().and_then(|n| n.to_str()) {
            own = spelled.to_string();
        }
        let mut saving = Saving {
            folder,
            store: self,
            own,
            purpose,
            there: None,
            made_folder: false,
            wrote: Vec::new(),
            copied_bytes: 0,
            report: Saved::default(),
        };
        let placed = saving.place_all(&mut patch);
        if purpose == Purpose::Save && !saving.wrote.is_empty() {
            durable::sync_folder(&saving.folder);
        }
        match placed.and_then(|()| write(&patch)) {
            Ok(()) => {
                // What was not written may be in the files that nothing names
                // now, and nowhere else. Audio a recovery copy could not write
                // is in none of its files, and may need the room.
                let all_written = saving.report.unwritten.is_empty() || purpose == Purpose::Recovery;
                if saving.report.left_behind.is_empty() && all_written && saving.store.unchecked.is_none() {
                    saving.clean_up(&parent, &mut patch);
                }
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

/// Whether `name` is one [`write_temp`] fills a file under.
fn is_temp(name: &str) -> bool {
    let middle = name.strip_prefix('.').and_then(|name| name.strip_suffix(".tmp"));
    middle.is_some_and(|middle| middle.len() == 16 && middle.bytes().all(|b| b.is_ascii_hexdigit()))
}

impl Saving<'_> {
    /// Gives every entry of `patch` a file in the patch's own folder.
    fn place_all(&mut self, patch: &mut Patch) -> Result<(), PatchFileError> {
        let mut result = Ok(());
        let mut placed = Vec::new();
        patch.each_data(|place, _: &PatchModule, entry| {
            if result.is_ok() {
                result = self.place(place, entry).map(|here| placed.push(here));
            }
        });
        if result.is_ok() && self.purpose == Purpose::Recovery {
            let mut placed = placed.into_iter();
            patch.each_data(|place, _, entry| {
                if placed.next() == Some(false) {
                    self.keep_apart(place, entry);
                }
            });
        }
        result
    }

    /// Renames an entry that names the song's folder, when that has the name of
    /// this one, and a file with other audio is here under the same name. The
    /// new name is one no file has: a restore says that the file is missing.
    fn keep_apart(&self, place: &DataPlace, entry: &mut PatchData) {
        let Some((file, _)) = entry.file() else { return };
        let Ok((folder, name)) = name::split(&file) else { return };
        if folder.eq_ignore_ascii_case(&self.own) && Stamp::at(&self.folder.join(name)).is_some() {
            entry.set_file(&format!("{}/{}", self.own, name::file_of(place, 0)));
        }
    }

    /// Gives one entry a file. Returns whether that is in the patch's own
    /// folder: false when the entry keeps its name, or has none.
    fn place(&mut self, place: &DataPlace, entry: &mut PatchData) -> Result<bool, PatchFileError> {
        match entry {
            PatchData::Buffer(buffer) if !buffer.saved => Ok(false),
            PatchData::Buffer(buffer) if buffer.audio.is_some() => {
                let audio = buffer.audio.clone().expect("matched above");
                let known = self
                    .store
                    .files
                    .get(&audio.source_id())
                    .map(|(_, files)| files.as_slice());
                let mut file = self.in_place(place, known.unwrap_or_default());
                if file.is_none() {
                    file = self.same_in_place(place, audio.source());
                }
                if file.is_none() && self.purpose == Purpose::Recovery {
                    file = self.in_place(place, self.copies_of(entry));
                }
                if file.is_none() {
                    file = self.write_audio(place, audio.source())?;
                }
                if file.is_none() {
                    // Not written: the same audio may be here for another place.
                    let known = self.store.files.get(&audio.source_id());
                    let known = known.map(|(_, files)| files.as_slice()).unwrap_or_default();
                    file = self.anywhere(known).or_else(|| self.anywhere(self.copies_of(entry)));
                }
                let here = file.is_some();
                let file = file.unwrap_or_else(|| {
                    // A name without a folder of its own is the song's.
                    let named = entry.file().filter(|(_, base)| base.is_none());
                    let no_file = || format!("{}/{}", self.own, name::file_of(place, 0));
                    named.map_or_else(no_file, |(file, _)| file)
                });
                if !here {
                    self.report.unwritten.push(file.clone());
                }
                entry.set_file(&file);
                Ok(here)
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

    /// The file at this place already that got another time, and still has all
    /// its bytes. It is known by its new time from here on.
    fn same_in_place(&mut self, place: &DataPlace, source: &Arc<Samples>) -> Option<String> {
        let start = format!("a-{}.", name::middle(place));
        for Holder { path, digest } in self.store.encoded.files(source) {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            if path.parent() != Some(&self.folder) || !name.starts_with(&start) || name::number_in(name).is_none() {
                continue;
            }
            let before = Stamp::at(&path);
            let Ok(mut file) = open_held(&path, &digest) else {
                continue;
            };
            let same = copy_same(&mut file, &mut io::sink(), &digest, &|| false).is_ok();
            let Some(stamp) = before.filter(|stamp| same && Stamp::at(&path) == Some(*stamp)) else {
                continue;
            };
            let reference = format!("{}/{name}", self.own);
            if let Some(owned) = self.store.owned.get_mut(&path) {
                *owned = stamp;
            }
            self.store.remember(source, path, stamp);
            return Some(reference);
        }
        None
    }

    /// The file among `known` that is in this folder, at whatever place.
    fn anywhere(&self, known: &[OnDisk]) -> Option<String> {
        let file = known.iter().rev().find(|file| {
            let name = file.path.file_name().and_then(|n| n.to_str());
            file.path.parent() == Some(&self.folder) && name.and_then(name::number_in).is_some() && file.is_there()
        })?;
        Some(format!("{}/{}", self.own, file.path.file_name()?.to_str()?))
    }

    /// The copies of the file that `entry` names in another folder, made before
    /// the audio in that file was loaded.
    fn copies_of(&self, entry: &PatchData) -> &[OnDisk] {
        let copies = || {
            let (file, base) = entry.file()?;
            let (folder, name) = name::split(&file).ok()?;
            let path = as_spelled(&base?.join(folder)).join(name);
            self.store.copies.get(&path)
        };
        copies().map(Vec::as_slice).unwrap_or_default()
    }

    /// Writes audio to a new file at `place`. `None` when a recovery copy has
    /// no room for it: the entry keeps the name of the file that holds it, or
    /// else gets a name no file has, so a restore says that it is missing.
    fn write_audio(&mut self, place: &DataPlace, source: &Arc<Samples>) -> Result<Option<String>, PatchFileError> {
        match self.new_audio(place, source) {
            Ok((reference, written, digest)) => {
                // A recovery copy can go at any time.
                if self.purpose == Purpose::Save {
                    self.store.encoded.is_in(source, &written.path, digest);
                }
                self.store.remember(source, written.path, written.stamp);
                Ok(Some(reference))
            }
            Err(_) if self.purpose == Purpose::Recovery => Ok(None),
            Err(reason) => Err(PatchFileError::Audio {
                folder: self.own.clone(),
                reason,
            }),
        }
    }

    /// Makes a new file with `source`: from the bytes in memory, or else as a copy
    /// of a file that holds it, or else encoded.
    fn new_audio(
        &mut self,
        place: &DataPlace,
        source: &Arc<Samples>,
    ) -> Result<(String, OnDisk, Digest), AudioProblem> {
        let bytes = match self.store.encoded.of(source) {
            Some(bytes) => bytes,
            None => {
                for Holder { path, digest } in self.store.encoded.files(source) {
                    let Ok(mut from) = open_held(&path, &digest) else {
                        continue;
                    };
                    let mut changed = false;
                    let copied = self.new_file(place, |to| match copy_same(&mut from, to, &digest, &|| false) {
                        Ok(()) => Ok(()),
                        Err(CopyError::Write(error)) => Err(error),
                        Err(CopyError::Changed | CopyError::Stopped) => {
                            changed = true;
                            Err(io::ErrorKind::InvalidData.into())
                        }
                    });
                    match copied {
                        Ok((reference, written)) => return Ok((reference, written, digest)),
                        Err(_) if changed => {}
                        Err(problem) => return Err(problem),
                    }
                }
                Arc::new(encode(source, &|| false).map_err(|_| AudioProblem::System(io::ErrorKind::Other))?)
            }
        };
        let (reference, written) = self.new_file(place, |file| file.write_all(&bytes))?;
        Ok((reference, written, Digest::of(&bytes)))
    }

    /// An entry with no audio in memory: [`Saving::copy_unread`], and when that
    /// cannot copy its file, a recovery copy names the one it made for another
    /// place. Returns what [`Saving::place`] does.
    fn place_unread(&mut self, place: &DataPlace, entry: &mut PatchData) -> Result<bool, PatchFileError> {
        let left = self.report.left_behind.len();
        let here = self.copy_unread(place, entry)?;
        if here || self.purpose != Purpose::Recovery {
            return Ok(here);
        }
        let Some(file) = self.anywhere(self.copies_of(entry)) else {
            return Ok(false);
        };
        if !entry.set_file(&file) {
            return Ok(false);
        }
        self.report.left_behind.truncate(left);
        Ok(true)
    }

    /// An entry with no audio in memory: its file stays where it is when that
    /// is the patch's own folder, and is copied into it as it is when not. A
    /// file that is missing, or that cannot be copied, keeps its name. Returns
    /// what [`Saving::place`] does.
    fn copy_unread(&mut self, place: &DataPlace, entry: &mut PatchData) -> Result<bool, PatchFileError> {
        let Some((file, Some(base))) = entry.file() else {
            return Ok(false);
        };
        let Ok((folder, name)) = name::split(&file) else {
            return Ok(false);
        };
        let in_folder = as_spelled(&base.join(folder));
        let path = in_folder.join(name);
        if in_folder == self.folder {
            // Named as the disk spells the folder, for a disk that cares.
            if folder != self.own {
                entry.set_file(&format!("{}/{name}", self.own));
            }
            return Ok(true);
        }
        // Only text that can take its new name is copied, or the copy would
        // belong to nothing. Tried with the longest name there can be.
        let longest = format!("{}/{}", self.own, name::file_of(place, MAX_NUMBER));
        let nameable = entry.clone().set_file(&longest);
        let known = self.store.copies.get(&path).cloned().unwrap_or_default();
        if let Some(reference) = self.in_place(place, &known).filter(|_| nameable) {
            entry.set_file(&reference);
            return Ok(true);
        }
        let mut from = match open_named(&base, &file) {
            Ok((_, from)) => from,
            Err(reason) if reason.is_missing() => return Ok(false),
            Err(reason) => {
                self.leave_behind(path, file, LeftReason::Unreadable(reason));
                return Ok(false);
            }
        };
        let size = match from.metadata() {
            Ok(facts) => facts.len(),
            Err(error) => {
                self.leave_behind(path, file, LeftReason::Unreadable(error.into()));
                return Ok(false);
            }
        };
        let unnamed = (!nameable).then_some(LeftReason::Unnamed);
        if let Some(reason) = LeftReason::of_size(size, self.copied_bytes).or(unnamed) {
            self.leave_behind(path, file, reason);
            return Ok(false);
        }
        let copied = self.new_file(place, |to| {
            io::copy(&mut Read::by_ref(&mut from).take(size), to).map(|_| ())
        });
        match copied {
            Ok((reference, written)) => {
                self.copied_bytes += size;
                self.store.copies.entry(path).or_default().push(written);
                entry.set_file(&reference);
                Ok(true)
            }
            Err(problem) => {
                self.leave_behind(path, file, LeftReason::Unwritten(problem));
                Ok(false)
            }
        }
    }

    /// Notes a file that could not be brought along.
    fn leave_behind(&mut self, path: PathBuf, file: String, reason: LeftReason) {
        self.report.left_behind.push(LeftBehind { path, file, reason });
    }

    /// Makes a new file at `place` with what `fill` writes, under a name no
    /// file in the folder has. Returns its name in the patch. It is filled under
    /// another name first, so nothing half written ever has the real one.
    fn new_file(
        &mut self,
        place: &DataPlace,
        fill: impl FnOnce(&mut File) -> io::Result<()>,
    ) -> Result<(String, OnDisk), AudioProblem> {
        #[cfg(test)]
        if self.store.full {
            return Err(io::ErrorKind::StorageFull.into());
        }
        let Self { folder, own, .. } = &*self;
        let (folder, own) = (folder.clone(), own.clone());
        let purpose = self.purpose;
        let there = self.ready_folder()?;
        let temp = write_temp(&folder, |file| {
            fill(file)?;
            if purpose == Purpose::Save {
                durable::sync(file)?;
            }
            Ok(())
        })?;
        let named = give_name(&temp, |taken| {
            there.names.extend(taken);
            let (number, file) = there.next(place).ok_or(AudioProblem::Numbers)?;
            // The names this store makes follow the rule; checked as every name is.
            let reference = format!("{own}/{file}");
            name::check(&reference).map_err(|_| AudioProblem::Name)?;
            there.last = number;
            there.names.insert(file.to_ascii_lowercase());
            Ok((folder.join(file), reference))
        });
        let (path, reference) = named.inspect_err(|_| {
            let _ = std::fs::remove_file(&temp);
        })?;
        self.wrote.push(path.clone());
        let stamp = Stamp::at(&path).ok_or(io::ErrorKind::NotFound)?;
        self.store.owned.insert(path.clone(), stamp);
        Ok((reference, OnDisk { path, stamp }))
    }

    /// Checks the patch's audio folder, or makes it, and looks at what is in it.
    fn ready_folder(&mut self) -> Result<&mut There, AudioProblem> {
        if self.there.is_none() {
            match check_folder(&self.folder) {
                Ok(()) => {}
                Err(error) if error.is_missing() => {
                    std::fs::create_dir(&self.folder).map_err(|e| e.kind())?;
                    self.made_folder = true;
                    if self.purpose == Purpose::Save
                        && let Some(parent) = self.folder.parent()
                    {
                        durable::sync_folder(parent);
                    }
                }
                Err(LoadError::System(kind)) => return Err(kind.into()),
                Err(_) => return Err(AudioProblem::NotAFolder),
            }
            let mut there = There {
                most: MAX_NUMBER,
                last: 0,
                names: HashSet::new(),
            };
            for entry in std::fs::read_dir(&self.folder).map_err(|e| e.kind())? {
                let name = entry.map_err(|e| e.kind())?.file_name();
                let lower = name.to_string_lossy().to_ascii_lowercase();
                let number = name::number_in(&lower).filter(|number| *number <= MAX_NUMBER);
                there.last = there.last.max(number.unwrap_or(0));
                there.names.insert(lower);
            }
            self.there = Some(there);
        }
        Ok(self.there.as_mut().expect("filled above"))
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
    fn clean_up(&mut self, parent: &Path, patch: &mut Patch) {
        let mut used = BTreeSet::new();
        patch.each_data(|_, _, entry| {
            let file = entry.file().map(|(file, _)| file);
            if let Some((folder, name)) = file.as_deref().and_then(|file| name::split(file).ok())
                && as_spelled(&parent.join(folder)) == self.folder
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

/// Opens a file that held audio, if it still has as many bytes: a regular file in
/// a folder, and neither is a link.
fn open_held(path: &Path, digest: &Digest) -> Result<File, LoadError> {
    let name = |path: Option<&Path>| Some(path?.file_name()?.to_str()?.to_string());
    let folder = path.parent();
    let base = folder.and_then(Path::parent).ok_or(LoadError::NotAllowed)?;
    let (Some(folder), Some(file)) = (name(folder), name(Some(path))) else {
        return Err(LoadError::NotAllowed);
    };
    let (_, file) = open_named(base, &format!("{folder}/{file}"))?;
    if file.metadata()?.len() == digest.size() {
        Ok(file)
    } else {
        Err(LoadError::NotAllowed)
    }
}

/// Writes what `fill` gives to a new file in `folder`, under a name that is in
/// nobody's way. Returns its path. It is closed by then.
fn write_temp(folder: &Path, fill: impl FnOnce(&mut File) -> io::Result<()>) -> Result<PathBuf, AudioProblem> {
    let random = std::hash::RandomState::new().build_hasher().finish();
    let temp = folder.join(format!(".{random:016x}.tmp"));
    let mut file = create_new(&temp).map_err(|e| e.kind())?;
    let result = fill(&mut file);
    drop(file);
    match result {
        Ok(()) => Ok(temp),
        Err(error) => {
            let _ = std::fs::remove_file(&temp);
            Err(error.kind().into())
        }
    }
}

/// Makes a file that is not there yet.
fn create_new(path: &Path) -> io::Result<File> {
    OpenOptions::new().write(true).create_new(true).open(path)
}

/// Gives the file `temp` the first name from `next` that nothing has. `next`
/// is told each name that turned out to be taken.
fn give_name<T>(
    temp: &Path,
    mut next: impl FnMut(Option<String>) -> Result<(PathBuf, T), AudioProblem>,
) -> Result<(PathBuf, T), AudioProblem> {
    let mut taken = None;
    for _ in 0..MAX_TRIES {
        let (path, rest) = next(taken.take())?;
        // An empty file takes the name, so the rename replaces nothing else. It
        // is closed first: some systems rename over no open file.
        match create_new(&path).map(drop) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                taken = path.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase());
                continue;
            }
            Err(error) => return Err(error.kind().into()),
        }
        return match std::fs::rename(temp, &path) {
            Ok(()) => Ok((path, rest)),
            Err(error) => {
                let _ = std::fs::remove_file(&path);
                Err(error.kind().into())
            }
        };
    }
    Err(AudioProblem::Numbers)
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
