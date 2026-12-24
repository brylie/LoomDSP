//! The folder of audio files next to a patch (`docs/design/module-data.md`,
//! Buffer data).
//!
//! An [`AudioStore`] remembers, for one open patch, which file on disk holds
//! which audio. A save writes only what is not there yet, and never writes over
//! a file: audio that changed gets a new name with the next number. Files the
//! patch no longer uses go last, once the patch itself is written. So a save
//! that fails at any point leaves the earlier patch with its audio. See
//! `docs/learn/audio-in-patches.md`.

use crate::audio_file::{
    self, Count, Digest, FILES, Limits, LoadError, Looks, Place, PlaceAudio, Sound, Stamp, check_folder, most_encoded,
    open_named,
};
use crate::durable;
use crate::patch_file::PatchFileError;
use kudelma_core::{Buffer, BufferSpec, Builtin, Controller, Registry, Samples};
use kudelma_patch::data::{DataPlace, PatchData, name};
use kudelma_patch::{Hierarchy, Layout, Patch, PatchModule};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs::{File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};

mod encoded;
use encoded::Holder;
#[cfg(test)]
pub(crate) use encoded::encode;
pub(crate) use encoded::encode_at_most;
pub use encoded::{Encoded, EncodedAudio};
mod work;
use work::{Copied, Cut, Folder, Made, Planned, Task, Temp, Unread};
pub use work::{Ready, Work, WorkError};

// The app cannot reach these two limits today: a file that cannot be read as audio
// counts its whole size against the limit of files, so a patch within its limits
// never copies more. They stay as a safety net.
/// Largest file copied as it is, because it could not be read as audio.
const MAX_COPY: u64 = FILES;
/// Most bytes copied as they are in one save.
const MAX_COPIES: u64 = FILES;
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
    /// The file that a place of the patch names, by the place. A place whose audio
    /// was changed since has another sound, and none of its files is this one.
    named: HashMap<DataPlace, PathBuf>,
    /// What was seen of the audio files that the patch names, and of those that the
    /// app has written.
    pub looks: Looks,
    /// How much audio the patch may hold.
    pub limits: Limits,
    /// How often the store may have learned more of a file's size.
    learned: u64,
    /// Makes every new file fail.
    #[cfg(test)]
    fault: Option<AudioProblem>,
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
            Self::TooLarge => write!(f, "it is larger than {}", audio_file::size_text(MAX_COPY)),
            Self::TooMuch => write!(
                f,
                "this save would copy more than {}",
                audio_file::size_text(MAX_COPIES)
            ),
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
    /// Files in the patch's own folder that another program changed, so that the
    /// patch has its audio in new files: the names of both.
    pub changed: Vec<(String, String)>,
    /// Files that were gone from the patch's own folder, and were written again.
    pub missing: Vec<String>,
}

/// What a save of the player's own file still needs.
#[derive(Debug)]
pub enum Plan {
    /// Nothing: [`AudioStore::save_ready`] can go on.
    Ready(Ready),
    /// Audio files that are not made yet.
    Work(Work),
}

/// One save, while it runs.
struct Saving<'a> {
    store: &'a mut AudioStore,
    /// The name of the patch's own audio folder.
    own: String,
    folder: Folder,
    purpose: Purpose,
    /// What is in the folder, once it was looked at.
    there: Option<There>,
    /// Files this save wrote.
    wrote: Vec<PathBuf>,
    copied_bytes: u64,
    /// The files in the folder that hold the audio of places, for a save.
    placed: Vec<(DataPlace, PathBuf)>,
    /// Bytes of the files with audio that a recovery copy has so far.
    files: u64,
    /// Files that were made for this save before.
    ready: Ready,
    /// Set to find out what there is to make, and to write nothing: the files
    /// that are not made yet.
    plan: Option<Planned>,
    report: Saved,
}

/// Work that is not stopped.
fn never() -> bool {
    false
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

    /// Notes the files `patch` uses, as it was opened from `path`, as they are now:
    /// a later save may delete them when the patch no longer does.
    pub fn opened(&mut self, patch: &Patch, path: &Path) {
        self.own_files(patch, path, |_, _, path| Stamp::at(path));
    }

    /// Notes the files `patch` uses, as it was opened from `path`, as the store's
    /// look found them. A file that is not as the look found it now is left out: it
    /// was replaced after the look, as while a question was open, so it is not this
    /// app's to delete.
    pub fn opened_as_looked(&mut self, patch: &Patch, path: &Path) {
        let looks = std::mem::take(&mut self.looks);
        self.own_files(patch, path, |base, file, path| {
            let then = looks.stamp(base?, file)?;
            (Stamp::at(path) == Some(then)).then_some(then)
        });
        self.looks = looks;
    }

    /// Notes the files in the patch's own folder that `patch` uses, as it was opened
    /// from `path`, each with the stamp `stamp` gives it from the folder its patch
    /// names it in, its name there, and its path. One with no stamp is not noted.
    fn own_files(&mut self, patch: &Patch, path: &Path, stamp: impl Fn(Option<&Path>, &str, &Path) -> Option<Stamp>) {
        let parent = folder_of(path);
        let own = as_spelled(&parent.join(folder_name(path)));
        patch.clone().each_data(|_, _, entry| {
            let Some((file, base)) = entry.file() else { return };
            let Ok((folder, name)) = name::split(&file) else { return };
            let folder = as_spelled(&parent.join(folder));
            let path = folder.join(name);
            if folder == own
                && let Some(stamp) = stamp(base.as_deref(), &file, &path)
            {
                self.owned.insert(path, stamp);
            }
        });
    }

    /// The patch that `before` [opened](AudioStore::opened) is the one that a recovery
    /// copy was restored in place of. A later save cleans up nothing until
    /// [`AudioStore::checked`] says what a check of that copy found. The files count as
    /// they were then, so one that changes meanwhile is never deleted.
    pub fn opened_unchecked(&mut self, before: Self) {
        self.unchecked = Some(before.owned);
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
        self.learned += 1;
        let as_named = path;
        let path = file_as_spelled(path);
        if let Some(digest) = digest {
            self.encoded.is_in(buffer.source(), &path, digest);
            if let Some(facts) = digest.facts() {
                self.looks.note(path.clone(), facts);
            }
        }
        // Undo names the file as the disk spells it.
        self.looks.alias(as_named, &path);
        if let Some(stamp) = stamp {
            self.remember(buffer.source(), path, stamp);
        }
    }

    /// Notes that the patch names the file at `path` at `place`, when that file is
    /// known for `buffer`.
    pub fn at_place(&mut self, place: DataPlace, buffer: &Buffer, path: &Path) {
        let path = file_as_spelled(path);
        if self.named.get(&place) != Some(&path) && self.on_disk(buffer, &path).is_some() {
            self.named.insert(place, path);
            self.learned += 1;
        }
    }

    /// A number that goes up whenever the store may know more of the size of a
    /// file: the sizes [`AudioStore::size_at`] gives, from a load, a save, or an
    /// encoding. Reads nothing. `looks`, which the app may add to, is not counted:
    /// it adds only with the patch's own change.
    pub fn learned(&self) -> u64 {
        self.learned.wrapping_add(self.encoded.changes())
    }

    /// The file at `path`, when it is known for `buffer`.
    fn on_disk(&self, buffer: &Buffer, path: &Path) -> Option<&OnDisk> {
        let (_, files) = self.files.get(&buffer.source_id())?;
        files.iter().find(|file| file.path == path)
    }

    /// How many bytes the file of `buffer` at `place` has, or will have when the
    /// patch is saved (module-data.md, One count). Reads nothing.
    pub fn size_at(&self, place: &DataPlace, buffer: &Buffer) -> u64 {
        let named = self.named.get(place);
        let named = named.and_then(|path| self.on_disk(buffer, path));
        named.map_or_else(|| self.size_of(buffer), |file| file.stamp.size())
    }

    /// [`AudioStore::size_at`], at a place that names no file with the audio.
    pub fn size_of(&self, buffer: &Buffer) -> u64 {
        match self.encoded.size_of(buffer) {
            0 => {
                let same = self.encoded.files(buffer.source());
                same.first()
                    .map_or_else(|| most_encoded(buffer), |file| file.digest.size())
            }
            bytes => bytes as u64,
        }
    }

    /// The audio at `place` of a patch, for an engine at `rate`. `limits` are those
    /// of the slot, when this build knows it. `None` when it has no audio.
    pub fn place(&self, place: &DataPlace, entry: &PatchData, limits: Option<&BufferSpec>, rate: f32) -> Option<Place> {
        if let PatchData::Buffer(buffer) = entry
            && let Some(audio) = &buffer.audio
            && let Some(limits) = limits
        {
            return Some(self.place_of(place, audio, limits, buffer.saved, rate));
        }
        let (file, base) = entry.file()?;
        // One that this build does not play keeps its size.
        let base = base.unwrap_or_else(|| Path::new("").into());
        let frame_length = match entry {
            PatchData::Buffer(buffer) => buffer.frame_length,
            _ => None,
        };
        Some(self.place_of_file(place, &base, (&file, frame_length), limits, rate))
    }

    /// The audio `buffer` in memory at `place`.
    pub fn place_of(&self, place: &DataPlace, buffer: &Buffer, limits: &BufferSpec, saved: bool, rate: f32) -> Place {
        let file = if saved { self.size_at(place, buffer) } else { 0 };
        Place {
            place: place.clone(),
            sound: Sound::Memory(buffer.source_id()),
            audio: PlaceAudio::of_buffer(buffer, file, limits, rate),
            plays: buffer.plays_at(limits, rate),
        }
    }

    /// The audio at `place` that is in the file `reference` names in `base`, with
    /// the frame length the patch states for it.
    pub fn place_of_file(
        &self,
        place: &DataPlace,
        base: &Path,
        (reference, frame_length): (&str, Option<u32>),
        limits: Option<&BufferSpec>,
        rate: f32,
    ) -> Place {
        Place {
            place: place.clone(),
            sound: Sound::File(base.join(reference)),
            audio: PlaceAudio::of_file(&self.looks.get(base, reference), frame_length, limits, rate),
            plays: false,
        }
    }

    /// All the places of `patch` with audio, and the built-in tables it plays
    /// ([`Tables`]).
    pub fn places(&self, mut patch: Patch, registry: &Registry, rate: f32) -> Vec<Place> {
        let mut places = Vec::new();
        let mut tables = Tables::default();
        let modules = patch
            .modules
            .iter()
            .chain(patch.subpatches.values().flat_map(|sub| &sub.modules));
        for module in modules {
            tables.of_kind(registry, &module.kind);
        }
        if patch.has_data() {
            patch.each_data(|place, module, entry| {
                let kind = place.held.as_deref().unwrap_or(&module.kind);
                let limits = audio_limits(registry, kind, &place.slot);
                tables.of_entry(entry, limits);
                places.extend(self.place(place, entry, limits, rate));
            });
        }
        places.extend(tables.places());
        places
    }

    /// The audio that the modules and the definitions of `patch` add to a patch. They
    /// have no place in it yet, and so no files of their own there. With a place for
    /// each built-in table they play, which counts once in a patch however many play
    /// it (`docs/design/wavetables.md`, rule 27).
    pub fn places_added(&self, mut patch: Patch, registry: &Registry, rate: f32) -> Vec<Place> {
        let mut places = Vec::new();
        let mut tables = Tables::default();
        let modules = patch
            .modules
            .iter()
            .chain(patch.subpatches.values().flat_map(|sub| &sub.modules));
        for module in modules {
            tables.of_kind(registry, &module.kind);
        }
        patch.each_data(|place, module, entry| {
            let kind = place.held.as_deref().unwrap_or(&module.kind);
            let limits = audio_limits(registry, kind, &place.slot);
            tables.of_entry(entry, limits);
            places.extend(self.place_added(entry, limits, rate));
        });
        places.extend(tables.places());
        places
    }

    /// The audio of one entry that is added to a patch, as [`Self::places_added`] has it.
    pub fn place_added(&self, entry: &PatchData, limits: Option<&BufferSpec>, rate: f32) -> Option<Place> {
        let nowhere = DataPlace {
            definition: Some(String::new()),
            module: 0,
            held: None,
            slot: String::new(),
        };
        self.place(&nowhere, entry, limits, rate)
    }

    /// The audio of `patch`, counted for an engine at `rate`.
    pub fn count(&self, patch: Patch, registry: &Registry, rate: f32) -> Count {
        Count::of(self.places(patch, registry, rate), &self.limits)
    }

    /// The files that are known for `buffer`, also those that are gone or changed
    /// since. They are those of this store, and those that the app has read or
    /// written with exactly that audio, also for a patch that was open before.
    pub fn files_of(&self, buffer: &Buffer) -> impl Iterator<Item = PathBuf> {
        let known = self.files.get(&buffer.source_id());
        let files = known.map(|(_, files)| files.as_slice()).unwrap_or_default();
        let holders = self.encoded.files(buffer.source()).into_iter().map(|file| file.path);
        files.iter().map(|file| file.path.clone()).chain(holders)
    }

    /// Loads all the audio that the patch in `controller` names, and waits for it: for
    /// a tool with no window. What has no room at the engine's rate stays silent.
    /// Returns what to tell the user.
    pub fn load_all(&self, controller: &mut Controller, hierarchy: &Hierarchy) -> Vec<String> {
        let graph = controller.graph();
        let patch = hierarchy.unflatten(graph, |_| Layout::default());
        let count = self.count(patch, controller.registry(), controller.config().sample_rate);
        let mut silent = HashSet::new();
        for (id, node) in graph.nodes() {
            for (index, spec) in node.descriptor.data.iter().enumerate() {
                let place = hierarchy.data_place(id, spec.name);
                if place.is_some_and(|place| count.silent.contains(&place)) {
                    silent.insert((id, index));
                }
            }
        }
        audio_file::load_all(controller, &self.looks, &|id, index| silent.contains(&(id, index)))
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
        self.learned += 1;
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
        patch: Patch,
        target: &Path,
        purpose: Purpose,
        write: impl FnOnce(&Patch) -> Result<(), PatchFileError>,
    ) -> Result<Saved, PatchFileError> {
        self.save_with(patch, target, purpose, Ready::default(), write)
    }

    /// As [`AudioStore::save`], for the player's own file, with the audio files
    /// that were made for it. A file that is not `ready` is made now.
    ///
    /// # Errors
    ///
    /// As [`AudioStore::save`]. What was made is deleted.
    pub fn save_ready(
        &mut self,
        patch: Patch,
        target: &Path,
        ready: Ready,
        write: impl FnOnce(&Patch) -> Result<(), PatchFileError>,
    ) -> Result<Saved, PatchFileError> {
        self.save_with(patch, target, Purpose::Save, ready, write)
    }

    /// What a save of `patch` to `target`, as the player's own file, has to make
    /// besides what is `ready`. Reads and writes no audio.
    pub fn plan(&mut self, mut patch: Patch, target: &Path, ready: Ready) -> Plan {
        let mut saving = self.saving(target, Purpose::Save, ready);
        saving.plan = Some(Planned::default());
        // Nothing is written, so nothing fails.
        let _ = saving.place_all(&mut patch);
        let Saving {
            folder,
            own,
            ready,
            plan,
            store,
            ..
        } = saving;
        match plan {
            Some(planned) if !planned.tasks.is_empty() => {
                Plan::Work(Work::new(folder, own, store.encoded.clone(), planned, ready))
            }
            _ => Plan::Ready(ready),
        }
    }

    /// Learns which files hold which audio from `other`. It may clean up none of
    /// those files.
    pub fn learn(&mut self, other: &Self) {
        self.learned += 1;
        for (audio, files) in other.files.values() {
            let Some(audio) = audio.upgrade() else { continue };
            for file in files {
                let known = self.files.get(&Arc::as_ptr(&audio).addr());
                if known.is_none_or(|(_, known)| known.iter().all(|own| own.path != file.path)) {
                    self.remember(&audio, file.path.clone(), file.stamp);
                }
            }
        }
        for (path, copies) in &other.copies {
            let known = self.copies.entry(path.clone()).or_default();
            let new = copies.iter().filter(|copy| !known.contains(copy));
            let new: Vec<OnDisk> = new.cloned().collect();
            known.extend(new);
        }
    }

    /// A save to `target`, as it starts.
    fn saving(&mut self, target: &Path, purpose: Purpose, ready: Ready) -> Saving<'_> {
        // What a save names and writes changes what is known of files.
        self.learned += 1;
        let parent = folder_of(target);
        let mut own = folder_name(target);
        let folder = as_spelled(&parent.join(&own));
        if let Some(spelled) = folder.file_name().and_then(|n| n.to_str()) {
            own = spelled.to_string();
        }
        let folder = Folder::new(folder, purpose == Purpose::Save);
        #[cfg(test)]
        let folder = folder.failing(self.fault);
        Saving {
            folder,
            store: self,
            own,
            purpose,
            there: None,
            wrote: Vec::new(),
            copied_bytes: 0,
            placed: Vec::new(),
            files: 0,
            ready,
            plan: None,
            report: Saved::default(),
        }
    }

    /// [`AudioStore::save`], with the audio files that were made before.
    fn save_with(
        &mut self,
        mut patch: Patch,
        target: &Path,
        purpose: Purpose,
        ready: Ready,
        write: impl FnOnce(&Patch) -> Result<(), PatchFileError>,
    ) -> Result<Saved, PatchFileError> {
        let mut saving = self.saving(target, purpose, ready);
        let placed = saving
            .place_all(&mut patch)
            .and_then(|()| saving.check_size(&mut patch));
        if purpose == Purpose::Save && !saving.wrote.is_empty() {
            durable::sync_folder(saving.folder.path());
        }
        match placed.and_then(|()| write(&patch)) {
            Ok(()) => {
                // What was not written may be in the files that nothing names
                // now, and nowhere else. Audio a recovery copy could not write
                // is in none of its files, and may need the room.
                let all_written = saving.report.unwritten.is_empty() || purpose == Purpose::Recovery;
                if saving.report.left_behind.is_empty() && all_written && saving.store.unchecked.is_none() {
                    saving.clean_up(&folder_of(target), &mut patch);
                }
                saving.folder.settle(&mut saving.ready);
                for (place, path) in std::mem::take(&mut saving.placed) {
                    saving.store.named.insert(place, path);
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

/// Whether `name` is one that a file is filled under.
fn is_temp(name: &str) -> bool {
    let middle = name.strip_prefix('.').and_then(|name| name.strip_suffix(".tmp"));
    middle.is_some_and(|middle| middle.len() == 16 && middle.bytes().all(|b| b.is_ascii_hexdigit()))
}

impl Saving<'_> {
    /// Gives every entry of `patch` a file in the patch's own folder.
    fn place_all(&mut self, patch: &mut Patch) -> Result<(), PatchFileError> {
        let mut result = Ok(());
        let mut placed = Vec::new();
        if self.purpose == Purpose::Recovery {
            // Files that are not in memory go along in any case. The audio in memory
            // has the room that they leave.
            patch.each_data(|_, _, entry| {
                if !matches!(entry, PatchData::Buffer(buffer) if buffer.audio.is_some()) {
                    self.files = self.files.saturating_add(self.named_size(entry));
                }
            });
        }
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
        if folder.eq_ignore_ascii_case(&self.own) && Stamp::at(&self.folder.path().join(name)).is_some() {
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
                if file.is_none() && self.plan.is_some() {
                    self.plan_audio(place, audio.source());
                    return Ok(true);
                }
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
                file = file.filter(|file| match name::split(file) {
                    Ok((_, name)) => {
                        let path = self.folder.path().join(name);
                        // A copy made before for a recovery copy is known as a copy only.
                        let copy = || self.copies_of(entry).iter().find(|copy| copy.path == path);
                        let size = self.store.on_disk(&audio, &path).or_else(copy);
                        let has_room = self.take_room(size.map_or(0, |file| file.stamp.size()));
                        if has_room && self.purpose == Purpose::Save {
                            self.placed.push((place.clone(), path));
                        }
                        has_room
                    }
                    Err(_) => true,
                });
                let here = file.is_some();
                let file = file.unwrap_or_else(|| {
                    // A name without a folder of its own is the song's.
                    let named = entry.file().filter(|(_, base)| base.is_none());
                    let named = named.filter(|(file, _)| self.take_room(self.song_size(&audio, file)));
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

    /// Counts a file of `size` bytes. False when a recovery copy has no room for it:
    /// the copy does without what a patch cannot have.
    fn take_room(&mut self, size: u64) -> bool {
        let files = self.files.saturating_add(size);
        let has_room = self.purpose == Purpose::Save || files <= self.store.limits.files;
        if has_room {
            self.files = files;
        }
        has_room
    }

    /// How many bytes the file has that `entry` names, when it is there.
    fn named_size(&self, entry: &PatchData) -> u64 {
        let size = || {
            let (file, base) = entry.file()?;
            let path = match base {
                Some(base) => base.join(file),
                None => self.folder.path().parent()?.join(file),
            };
            Some(Stamp::at(&path)?.size())
        };
        size().unwrap_or_default()
    }

    /// How many bytes the file `file` of the song has, which a recovery copy names for
    /// `audio`.
    fn song_size(&self, audio: &Buffer, file: &str) -> u64 {
        let holders = self.store.encoded.files(audio.source());
        let known = holders.iter().find(|holder| holder.path.ends_with(file));
        known.map_or_else(|| self.store.size_of(audio), |holder| holder.digest.size())
    }

    /// The file among `known` that is at this place already.
    fn in_place(&self, place: &DataPlace, known: &[OnDisk]) -> Option<String> {
        let start = format!("a-{}.", name::middle(place));
        let file = known.iter().rev().find(|file| {
            let name = file.path.file_name().and_then(|n| n.to_str());
            file.path.parent() == Some(self.folder.path())
                && name.is_some_and(|n| n.starts_with(&start) && name::number_in(n).is_some())
                && file.is_there()
        })?;
        Some(format!("{}/{}", self.own, file.path.file_name()?.to_str()?))
    }

    /// The file among `known` that this patch had at this place, and that is gone
    /// or another one by now.
    fn lost_in_place(&self, place: &DataPlace, source: &Arc<Samples>) -> Option<PathBuf> {
        let start = format!("a-{}.", name::middle(place));
        let (_, known) = self.store.files.get(&Arc::as_ptr(source).addr())?;
        let file = known.iter().rev().find(|file| {
            let name = file.path.file_name().and_then(|n| n.to_str());
            file.path.parent() == Some(self.folder.path())
                && name.is_some_and(|n| n.starts_with(&start))
                // What a clean-up deleted is not lost.
                && self.store.owned.contains_key(&file.path)
        })?;
        (!file.is_there()).then(|| file.path.clone())
    }

    /// Notes what there is to make for audio at `place`, when it is not ready.
    fn plan_audio(&mut self, place: &DataPlace, source: &Arc<Samples>) {
        let middle = name::middle(place);
        if self.ready.has_audio(&middle, source) {
            return;
        }
        // Its load ended during the work: the copy of its file may do.
        let holders = self.store.encoded.files(source);
        let known = self.store.files.get(&Arc::as_ptr(source).addr());
        let known = known.map(|(_, files)| files.as_slice()).unwrap_or_default();
        let from = known
            .iter()
            .map(|file| &file.path)
            .chain(holders.iter().map(|file| &file.path));
        let from = from.collect();
        let was_copied = self.ready.copy_as_audio(&middle, &from, source, &holders);
        if self.ready.has_audio(&middle, source) {
            return;
        }
        let holders = self.holders_in_place(place, source);
        if let Some(planned) = &mut self.plan {
            planned.counts |= !was_copied;
            planned.tasks.push(Task::Audio {
                place: middle,
                source: Arc::clone(source),
                holders,
            });
        }
    }

    /// The files at this place that held `source`, whatever time they have now.
    fn holders_in_place(&self, place: &DataPlace, source: &Arc<Samples>) -> Vec<Holder> {
        let start = format!("a-{}.", name::middle(place));
        let mut holders = self.store.encoded.files(source);
        holders.retain(|Holder { path, .. }| {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            path.parent() == Some(self.folder.path()) && name.starts_with(&start) && name::number_in(name).is_some()
        });
        holders
    }

    /// The file at this place already that got another time, and still has all
    /// its bytes. It is known by its new time from here on.
    fn same_in_place(&mut self, place: &DataPlace, source: &Arc<Samples>) -> Option<String> {
        let middle = name::middle(place);
        let (path, stamp) = match self.ready.take_audio(&middle, source) {
            Some(Made::Same(path, stamp)) if Stamp::at(&path) == Some(stamp) => (path, stamp),
            Some(made) => {
                self.ready.put_audio(&middle, source, made);
                return None;
            }
            None => work::same_file(&self.holders_in_place(place, source), &never)?,
        };
        let reference = format!("{}/{}", self.own, path.file_name()?.to_str()?);
        if let Some(owned) = self.store.owned.get_mut(&path) {
            *owned = stamp;
        }
        self.store.remember(source, path, stamp);
        Some(reference)
    }

    /// The file among `known` that is in this folder, at whatever place.
    fn anywhere(&self, known: &[OnDisk]) -> Option<String> {
        let file = known.iter().rev().find(|file| {
            let name = file.path.file_name().and_then(|n| n.to_str());
            file.path.parent() == Some(self.folder.path())
                && name.and_then(name::number_in).is_some()
                && file.is_there()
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
        let lost = self.lost_in_place(place, source);
        match self.new_audio(place, source) {
            Ok((reference, written, digest)) => {
                // A recovery copy can go at any time.
                if self.purpose == Purpose::Save {
                    self.store.encoded.is_in(source, &written.path, digest);
                    if let Some(facts) = digest.facts() {
                        self.store.looks.note(written.path.clone(), facts);
                    }
                    if let Some(lost) = lost {
                        self.note_lost(&lost, &written.path);
                    }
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

    /// Notes that the file `lost` did not have its audio any more, so that it is in
    /// the file `new`.
    fn note_lost(&mut self, lost: &Path, new: &Path) {
        let name = |path: &Path| path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        // Looked at again: a file with the old name may be the new one.
        if lost != new && std::fs::symlink_metadata(lost).is_ok() {
            self.report.changed.push((name(lost), name(new)));
        } else {
            self.report.missing.push(name(lost));
        }
    }

    /// Makes a new file with `source`, unless it is ready.
    fn new_audio(
        &mut self,
        place: &DataPlace,
        source: &Arc<Samples>,
    ) -> Result<(String, OnDisk, Digest), AudioProblem> {
        let (temp, digest) = match self.ready.take_audio(&name::middle(place), source) {
            Some(Made::New(temp, digest)) => (temp, digest),
            _ => work::make_audio(&self.folder, &self.store.encoded, source, &never).map_err(|cut| match cut {
                Cut::Problem(problem) => problem,
                Cut::Stopped => io::ErrorKind::Interrupted.into(),
            })?,
        };
        // As `take_room`, which counts it once it is written.
        let files = self.files.saturating_add(digest.size());
        if self.purpose == Purpose::Recovery && files > self.store.limits.files {
            return Err(AudioProblem::TooMuch);
        }
        let (reference, written) = self.name_file(place, temp)?;
        Ok((reference, written, digest))
    }

    /// Checks that the files of `patch`, as it will be written, are not more than a
    /// patch has: audio that had to be encoded again can take more than it did
    /// before. What is saved must open again.
    fn check_size(&mut self, patch: &mut Patch) -> Result<(), PatchFileError> {
        let most = self.store.limits.files;
        if self.purpose == Purpose::Recovery || self.plan.is_some() || self.wrote.is_empty() {
            return Ok(());
        }
        let mut files = 0_u64;
        patch.each_data(|_, _, entry| {
            let Some((file, base)) = entry.file() else { return };
            let Ok((folder, name)) = name::split(&file) else { return };
            let path = self.folder.path().join(name);
            let known = match entry {
                PatchData::Buffer(buffer) => buffer.audio.as_ref(),
                _ => None,
            };
            let own = self.store.owned.get(&path).filter(|_| folder == self.own);
            let size = match (own, base) {
                (Some(stamp), _) => stamp.size(),
                // A store that never looked at it, as a save to the library, measures it.
                (None, Some(base)) => match self.store.looks.get(&base, &file) {
                    audio_file::Seen::Not { size: 0, .. } => open_named(&base, &file)
                        .and_then(|(_, opened)| Ok(opened.metadata()?.len()))
                        .unwrap_or(0),
                    seen => seen.size(),
                },
                // After a restore, not all of its files are owned.
                (None, None) => known.and_then(|audio| self.store.on_disk(audio, &path)).map_or_else(
                    || Stamp::at(&path).map_or(0, |stamp| stamp.size()),
                    |file| file.stamp.size(),
                ),
            };
            files = files.saturating_add(size);
        });
        if files > most {
            return Err(PatchFileError::AudioTooLarge);
        }
        Ok(())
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
        if in_folder == self.folder.path() {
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
        let middle = name::middle(place);
        let unread = Unread {
            base,
            file,
            path,
            nameable,
        };
        if let Some(planned) = &mut self.plan {
            if !self.ready.has_copy(&middle, &unread.path) {
                planned.counts = true;
                planned.tasks.push(Task::Copy { place: middle, unread });
            }
            return Ok(true);
        }
        let copied = match self.ready.take_copy(&middle, &unread.path) {
            Some(copied) => copied,
            // Not stopped, so there is an answer.
            None => work::make_copy(&self.folder, &unread, self.copied_bytes, &never).unwrap_or(Copied::Missing),
        };
        let Unread { file, path, .. } = unread;
        match copied {
            Copied::Missing => Ok(false),
            Copied::Left(reason) => {
                self.leave_behind(path, file, reason);
                Ok(false)
            }
            Copied::New(temp, digest) => match self.name_file(place, temp) {
                Ok((reference, written)) => {
                    self.copied_bytes += digest.size();
                    self.store.copies.entry(path).or_default().push(written);
                    entry.set_file(&reference);
                    Ok(true)
                }
                Err(problem) => {
                    self.leave_behind(path, file, LeftReason::Unwritten(problem));
                    Ok(false)
                }
            },
        }
    }

    /// Notes a file that could not be brought along.
    fn leave_behind(&mut self, path: PathBuf, file: String, reason: LeftReason) {
        self.report.left_behind.push(LeftBehind { path, file, reason });
    }

    /// Gives the file `temp` a name for `place` that no file in the folder has.
    /// Returns its name in the patch. It was filled under another name first, so
    /// nothing half written ever has the real one.
    fn name_file(&mut self, place: &DataPlace, temp: Temp) -> Result<(String, OnDisk), AudioProblem> {
        let folder = self.folder.path().to_path_buf();
        let own = self.own.clone();
        let there = self.look()?;
        let (path, reference) = give_name(temp.path(), |taken| {
            there.names.extend(taken);
            let (number, file) = there.next(place).ok_or(AudioProblem::Numbers)?;
            // The names this store makes follow the rule; checked as every name is.
            let reference = format!("{own}/{file}");
            name::check(&reference).map_err(|_| AudioProblem::Name)?;
            there.last = number;
            there.names.insert(file.to_ascii_lowercase());
            Ok((folder.join(file), reference))
        })?;
        self.wrote.push(path.clone());
        let stamp = Stamp::at(&path).ok_or(io::ErrorKind::NotFound)?;
        self.store.owned.insert(path.clone(), stamp);
        Ok((reference, OnDisk { path, stamp }))
    }

    /// What is in the patch's audio folder, which is there by now.
    fn look(&mut self) -> Result<&mut There, AudioProblem> {
        if self.there.is_none() {
            match check_folder(self.folder.path()) {
                Ok(()) => {}
                Err(LoadError::System(kind)) => return Err(kind.into()),
                Err(_) => return Err(AudioProblem::NotAFolder),
            }
            let mut there = There {
                most: MAX_NUMBER,
                last: 0,
                names: HashSet::new(),
            };
            for entry in std::fs::read_dir(self.folder.path()).map_err(|e| e.kind())? {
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
    }

    /// Deletes the files in the patch's own folder that `patch`, as written, no
    /// longer uses.
    fn clean_up(&mut self, parent: &Path, patch: &mut Patch) {
        let mut used = BTreeSet::new();
        patch.each_data(|_, _, entry| {
            let file = entry.file().map(|(file, _)| file);
            if let Some((folder, name)) = file.as_deref().and_then(|file| name::split(file).ok())
                && as_spelled(&parent.join(folder)) == self.folder.path()
            {
                used.insert(name.to_ascii_lowercase());
            }
        });
        let here = |path: &&PathBuf| path.parent() == Some(self.folder.path());
        let kept = self.store.kept.iter().filter(here);
        let kept = kept.filter_map(|path| path.file_name()?.to_str());
        used.extend(kept.map(str::to_ascii_lowercase));
        delete_owned(&mut self.store.owned, self.folder.path(), |name| {
            !used.contains(&name.to_ascii_lowercase())
        });
    }
}

/// The limits of the data slot `slot` of a module of this `kind`, when it is one for
/// audio that this build knows.
#[expect(
    clippy::disallowed_methods,
    reason = "edge: a saved kind and data slot name (ADR-0080)"
)]
pub fn audio_limits(registry: &Registry, kind: &str, slot: &str) -> Option<&'static BufferSpec> {
    let known = registry.resolve(kind).ok()?;
    known.data.get(known.data_index(slot)?)?.buffer()
}

/// The built-in tables a patch plays, each counted once (`docs/design/wavetables.md`,
/// rule 27). Basic counts once the patch has any wavetable slot, as an empty one
/// plays it.
#[derive(Debug, Default)]
pub struct Tables(Vec<Builtin>);

impl Tables {
    /// Notes a module of `kind`: Basic, when it has a wavetable slot.
    #[expect(clippy::disallowed_methods, reason = "edge: a saved kind (ADR-0080)")]
    pub fn of_kind(&mut self, registry: &Registry, kind: &str) {
        let Ok(known) = registry.resolve(kind) else { return };
        if known
            .data
            .iter()
            .any(|slot| slot.buffer().is_some_and(|limits| limits.wavetable))
        {
            self.add(Builtin::Basic);
        }
    }

    /// Notes an entry in a slot with `limits`: Basic for any wavetable slot, and
    /// the table that it names.
    pub fn of_entry(&mut self, entry: &PatchData, limits: Option<&BufferSpec>) {
        if !limits.is_some_and(|limits| limits.wavetable) {
            return;
        }
        self.add(Builtin::Basic);
        if let PatchData::Builtin { table, .. } = entry {
            self.add(*table);
        }
    }

    /// Notes `table`, which some wavetable slot plays.
    pub fn add(&mut self, table: Builtin) {
        if !self.0.contains(&table) {
            self.0.push(table);
        }
    }

    /// A place for each table. They are no place of the patch: each has a place
    /// of its own, which no slot has, so that taking a slot's place out of a count
    /// never takes a table that other slots play.
    pub fn places(&self) -> impl Iterator<Item = Place> + '_ {
        self.0.iter().map(|&table| Place {
            place: DataPlace {
                definition: None,
                module: u32::MAX,
                held: None,
                slot: format!("builtin:{}", table.id()),
            },
            sound: Sound::Builtin(table),
            audio: PlaceAudio::of_builtin(table),
            plays: true,
        })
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
    /// The system gave no more memory.
    Memory,
    /// The file could not be made: FLAC cannot hold the audio, or a bug.
    Failed,
    /// A patch cannot have that many bytes of audio files.
    TooMuch,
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
            Self::Memory => "there is not enough memory",
            Self::Failed => "Kudelma could not make the file",
            Self::TooMuch => "the patch has too much audio",
            Self::System(io::ErrorKind::StorageFull) => "the disk is full",
            Self::System(io::ErrorKind::PermissionDenied) => "you do not have permission to write there",
            Self::System(_) => "the system could not write there",
        })
    }
}

#[cfg(test)]
mod tests;
