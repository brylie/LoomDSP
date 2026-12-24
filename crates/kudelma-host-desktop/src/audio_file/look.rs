//! A look at the audio files that a patch names, before it opens
//! (`docs/design/module-data.md`, The look).
//!
//! A patch can come from anyone, and a small file can state hours of audio. So
//! each file is opened once, its size is taken, and the first 42 bytes are read,
//! which say what it holds. Nothing is decoded.

use super::decode::{Facts, is_rate};
use super::{LoadError, Stamp, check_claim, guarded, open_named};
use kudelma_codecs::flac::Header;
use kudelma_core::AudioFile;
use kudelma_patch::Patch;
use std::collections::{BTreeMap, HashMap};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

/// What a file says about itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileFacts {
    /// Bytes of the file.
    pub size: u64,
    /// Its sample rate, in Hz.
    pub rate: u32,
    /// 1 or 2.
    pub channels: u8,
    /// Bits of a sample.
    pub bits: u8,
    /// How many frames it holds.
    pub frames: u64,
}

impl FileFacts {
    /// As the reader of a file has them.
    pub(super) fn as_facts(self) -> Facts {
        Facts {
            channels: self.channels.into(),
            sample_rate: self.rate,
            bits: self.bits,
            is_float: false,
            frames: Some(self.frames),
            is_claim: true,
        }
    }

    /// Of an open file of `size` bytes that was read so far.
    pub(super) fn of(facts: &Facts, size: u64) -> Option<Self> {
        Some(Self {
            size,
            rate: facts.sample_rate,
            channels: u8::try_from(facts.channels).ok()?,
            bits: facts.bits,
            frames: facts.frames?,
        })
    }

    /// Reads the start of a file of `size` bytes, and nothing more.
    pub(super) fn read_start(source: impl Read, size: u64) -> Result<Self, LoadError> {
        let header = Header::read(source)?;
        let facts = Self {
            size,
            rate: header.sample_rate,
            channels: header.channels,
            bits: header.bits,
            frames: header.frames.ok_or(LoadError::NoLength)?,
        };
        if !is_rate(facts.rate) {
            return Err(LoadError::Rate);
        }
        if facts.frames == 0 {
            return Err(LoadError::Empty);
        }
        check_claim(&facts.as_facts(), size)?;
        Ok(facts)
    }
}

/// What a look found of one file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seen {
    /// Audio that this build reads.
    Audio(FileFacts),
    /// A file that is missing, or that cannot be read. It stays silent.
    Not {
        /// Bytes of the file. 0 for one that could not be opened.
        size: u64,
        /// Why.
        why: LoadError,
    },
}

impl Seen {
    /// No file.
    pub const MISSING: Self = Self::Not {
        size: 0,
        why: LoadError::System(std::io::ErrorKind::NotFound),
    };

    /// Bytes of the file.
    pub fn size(&self) -> u64 {
        match self {
            Self::Audio(facts) => facts.size,
            Self::Not { size, .. } => *size,
        }
    }

    /// The file `reference` names in `base`, with its stamp as it was opened.
    fn of(base: &Path, reference: &str) -> (Self, Option<Stamp>) {
        let (mut size, mut stamp) = (0, None);
        let facts = guarded(reference, || {
            let (_, file) = open_named(base, reference)?;
            let metadata = file.metadata()?;
            (size, stamp) = (metadata.len(), Stamp::of(&metadata));
            FileFacts::read_start(&file, size)
        });
        let seen = facts.map_or_else(|why| Self::Not { size, why }, Self::Audio);
        (seen, stamp)
    }
}

/// What a look found, by file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Looks {
    /// What each file holds.
    seen: HashMap<PathBuf, Seen>,
    /// The size and time of each file the look opened, as it opened it.
    stamps: HashMap<PathBuf, Stamp>,
}

impl Looks {
    /// Of the file `reference` names in `base`. One that was not looked at is
    /// missing.
    pub fn get(&self, base: &Path, reference: &str) -> Seen {
        let seen = self.seen.get(&base.join(reference));
        seen.copied().unwrap_or(Seen::MISSING)
    }

    /// The size and time of the file `reference` names in `base`, as the look opened
    /// it. `None` when the look did not open it.
    pub fn stamp(&self, base: &Path, reference: &str) -> Option<Stamp> {
        self.stamps.get(&base.join(reference)).copied()
    }

    /// Of `file`.
    pub fn of(&self, file: &AudioFile) -> Seen {
        let base = file.base.as_deref();
        base.map_or(Seen::MISSING, |base| self.get(base, &file.file))
    }

    /// Notes a file that the app has read or written.
    pub fn note(&mut self, path: PathBuf, facts: FileFacts) {
        self.seen.insert(path, Seen::Audio(facts));
    }

    /// Notes that the file at `path` is also at `other`.
    pub fn alias(&mut self, path: &Path, other: &Path) {
        if let Some(&seen) = self.seen.get(path) {
            self.seen.insert(other.to_path_buf(), seen);
        }
    }

    /// Takes what `other` found too.
    pub fn add(&mut self, other: &Self) {
        self.seen
            .extend(other.seen.iter().map(|(path, seen)| (path.clone(), *seen)));
    }

    /// Whether nothing was looked at.
    pub fn is_empty(&self) -> bool {
        self.seen.is_empty()
    }
}

/// The audio files that a look opens, by the folder of the patch or the library
/// item that names them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Named(BTreeMap<PathBuf, Vec<String>>);

impl Named {
    /// Adds those that `patch` names.
    pub fn add(&mut self, patch: &Patch) {
        if !patch.has_data() {
            return;
        }
        patch.clone().each_data(|_, _, entry| {
            let Some((file, Some(base))) = entry.file() else { return };
            let files = self.0.entry(base.to_path_buf()).or_default();
            files.push(file);
        });
        for files in self.0.values_mut() {
            files.sort();
            files.dedup();
        }
    }

    /// How many of those `other` names this does not.
    pub fn not_in(&self, other: &Self) -> u64 {
        let not_in = |(base, files): (&PathBuf, &Vec<String>)| {
            let here = self.0.get(base);
            let is_here = |file: &&String| here.is_some_and(|here| here.binary_search(file).is_ok());
            files.iter().filter(|file| !is_here(file)).count() as u64
        };
        other.0.iter().map(not_in).sum()
    }

    /// Adds those that `other` names.
    pub fn take(&mut self, other: Self) {
        for (base, files) in other.0 {
            let here = self.0.entry(base).or_default();
            here.extend(files);
            here.sort();
            here.dedup();
        }
    }

    /// How many there are.
    pub fn len(&self) -> u64 {
        self.0.values().map(|files| files.len() as u64).sum()
    }

    /// Whether there is none.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The folders that a look reads, in its order.
    pub fn folders(&self) -> impl Iterator<Item = &Path> {
        self.0.keys().map(PathBuf::as_path)
    }

    /// Opens each file once, and reads its start. `reading` follows the folder it
    /// is in. `stop` is asked between two files whether to give up: then what was
    /// not looked at is missing.
    pub fn look(&self, reading: &Reading, stop: &dyn Fn() -> bool) -> Looks {
        let mut looks = Looks::default();
        for (base, files) in &self.0 {
            reading.enter(base);
            for file in files {
                if stop() {
                    return looks;
                }
                let (seen, stamp) = Seen::of(base, file);
                let path = base.join(file);
                if let Some(stamp) = stamp {
                    looks.stamps.insert(path.clone(), stamp);
                }
                looks.seen.insert(path, seen);
            }
        }
        looks
    }
}

/// The folder that a look reads now. A clone follows the same look.
#[derive(Debug, Clone, Default)]
pub struct Reading(Arc<Mutex<Option<PathBuf>>>);

impl Reading {
    /// Of a look at these files, which has not started.
    pub fn of(named: &Named) -> Self {
        let reading = Self::default();
        if let Some(first) = named.folders().next() {
            reading.enter(first);
        }
        reading
    }

    /// The look goes on in `folder`.
    pub fn enter(&self, folder: &Path) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(folder.to_path_buf());
    }

    /// Whether it reads in `folder`.
    pub fn is_in(&self, folder: &Path) -> bool {
        let now = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        now.as_deref() == Some(folder)
    }
}

#[cfg(test)]
mod tests;
