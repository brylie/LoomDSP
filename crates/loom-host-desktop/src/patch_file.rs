//! Reading patches and linked sub-patches from disk.

use crate::audio_file::{AudioCheck, LoadError, open_plain};
use crate::audio_folder::{AudioProblem, folder_of};
use loom_patch::{Library, LibraryError, Patch, PatchError};
use std::fmt;
use std::path::{Path, PathBuf};

/// A patch file that could not be read or written.
#[derive(Debug)]
pub enum PatchFileError {
    /// The file could not be read or written.
    Io {
        /// The path as the caller gave it.
        path: String,
        /// The underlying error.
        source: std::io::Error,
    },
    /// The text is not a patch this build can use.
    Patch(PatchError),
    /// The file is larger than [`MAX_PATCH_BYTES`].
    TooLarge {
        /// The path as the caller gave it.
        path: String,
    },
    /// The patch would make a file larger than [`MAX_PATCH_BYTES`], so it is not
    /// written.
    TooLargeToSave,
    /// The patch's audio files would be larger than those of one patch.
    AudioTooLarge,
    /// The patch's audio could not be written.
    Audio {
        /// The name of the audio folder.
        folder: String,
        /// Why.
        reason: AudioProblem,
    },
}

/// Largest patch file that is read, and so the largest that is saved. Audio is in
/// files of its own, so a patch is text only. About 500 clips of notes that are
/// full, at 1,024 notes each, reach it.
pub const MAX_PATCH_BYTES: u64 = 64 << 20;

/// What the player reads. It names things from a file, so no character in it is
/// hidden.
impl fmt::Display for PatchFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::Io { path, source } => format!("{path}: {source}"),
            Self::Patch(error) => error.to_string(),
            Self::TooLarge { path } => format!("{path}: the file is larger than 64 MB"),
            Self::TooLargeToSave => "its file would be larger than 64 MB".to_string(),
            Self::AudioTooLarge => "its audio files would be larger than 512 MB".to_string(),
            Self::Audio { folder, reason } => format!("could not save audio to {folder}: {reason}"),
        };
        f.write_str(&loom_patch::data::name::visible(&text))
    }
}

impl std::error::Error for PatchFileError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Patch(error) => Some(error),
            Self::TooLarge { .. } | Self::TooLargeToSave | Self::AudioTooLarge | Self::Audio { .. } => None,
        }
    }
}

impl From<PatchError> for PatchFileError {
    fn from(error: PatchError) -> Self {
        Self::Patch(error)
    }
}

/// Whether the text of a patch file is larger than one that is read.
pub fn is_too_large(text: &str) -> bool {
    text.len() as u64 > MAX_PATCH_BYTES
}

/// Reads a patch file, which must be a regular file: one that can make a reader wait,
/// as a pipe can, is refused. The audio it names is not read; each name is kept with
/// the folder it counts from.
pub fn load(path: impl AsRef<Path>) -> Result<Patch, PatchFileError> {
    use std::io::{Error, ErrorKind, Read};
    let path = path.as_ref();
    let shown = || path.display().to_string();
    let io = |source| PatchFileError::Io { path: shown(), source };
    let not_plain = || Error::new(ErrorKind::InvalidInput, LoadError::NotAllowed.to_string());
    let file = open_plain(path, true).and_then(|file| file.ok_or_else(not_plain));
    let file = file.map_err(io)?;
    let mut text = String::new();
    file.take(MAX_PATCH_BYTES + 1).read_to_string(&mut text).map_err(io)?;
    if is_too_large(&text) {
        return Err(PatchFileError::TooLarge { path: shown() });
    }
    let mut patch = Patch::from_ron(&text)?;
    if patch.has_data() {
        patch.set_data_base(&folder_of(path));
    }
    Ok(patch)
}

/// The library folder as the loader reads linked sub-patches from it
/// (`docs/design/sub-patches.md`, Linked library items). A library path is
/// relative to the folder, with `/` between its parts; one that leaves the
/// folder is treated as missing.
#[derive(Debug, Clone)]
pub struct FolderLibrary {
    /// The library folder.
    pub root: PathBuf,
}

impl FolderLibrary {
    /// The file a library path names, or `None` for a path that is not a
    /// plain relative one.
    pub fn file(&self, path: &str) -> Option<PathBuf> {
        let mut file = self.root.clone();
        for part in path.split('/') {
            if part.is_empty() || part == "." || part == ".." || part.contains(['\\', ':']) {
                return None;
            }
            file.push(part);
        }
        Some(file)
    }

    /// The library path of `file`, when it is inside the folder: its parts
    /// below the folder joined by `/`, as a definition's `library` writes it.
    pub fn path_of(&self, file: &Path) -> Option<String> {
        let relative = file.strip_prefix(&self.root).ok()?;
        let parts: Vec<String> = relative
            .components()
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .collect();
        (!parts.is_empty()).then(|| parts.join("/"))
    }
}

impl Library for FolderLibrary {
    fn read(&self, path: &str) -> Result<Patch, LibraryError> {
        let Some(file) = self.file(path) else {
            return Err(LibraryError::Missing);
        };
        match load(&file) {
            Ok(patch) => Ok(patch),
            Err(PatchFileError::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => {
                Err(LibraryError::Missing)
            }
            Err(error) => Err(LibraryError::Unreadable(error.to_string())),
        }
    }

    fn text_size(&self, path: &str) -> u64 {
        let facts = self.file(path).and_then(|file| std::fs::metadata(file).ok());
        facts.map_or(0, |facts| facts.len())
    }

    fn audio_check(&self) -> Box<loom_patch::IsWholeAudio> {
        let mut check = AudioCheck::default();
        Box::new(move |base, file| check.is_whole(base, file))
    }
}

#[cfg(test)]
mod tests;
