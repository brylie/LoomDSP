//! Reading patches and linked sub-patches from disk.

use crate::audio_file::{AudioCheck, FILES, LoadError, open_plain, size_text};
use crate::audio_folder::{AudioProblem, folder_of};
use kudelma_patch::{Library, LibraryError, Patch, PatchError};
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

impl PatchFileError {
    /// What went wrong, without the path of the file, for words that name the file
    /// already. *Why:* a full path shows the player's home folder.
    pub fn reason(&self) -> String {
        let text = match self {
            Self::Io { source, .. } => source.to_string(),
            Self::TooLarge { .. } => larger_than_most(),
            error => return error.to_string(),
        };
        kudelma_patch::data::name::visible(&text)
    }
}

/// `the file is larger than 64 MB`.
fn larger_than_most() -> String {
    format!("the file is larger than {} MB", MAX_PATCH_BYTES >> 20)
}

/// What the player reads. It names things from a file, so no character in it is
/// hidden.
impl fmt::Display for PatchFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::Io { path, source } => format!("{path}: {source}"),
            Self::Patch(error) => error.to_string(),
            Self::TooLarge { path } => format!("{path}: {}", larger_than_most()),
            Self::TooLargeToSave => format!("its file would be larger than {} MB", MAX_PATCH_BYTES >> 20),
            Self::AudioTooLarge => format!("its audio files would be larger than {}", size_text(FILES)),
            Self::Audio { folder, reason } => format!("could not save audio to {folder}: {reason}"),
        };
        f.write_str(&kudelma_patch::data::name::visible(&text))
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
    let path = path.as_ref();
    let text = read_text(path, MAX_PATCH_BYTES)?.ok_or_else(|| too_large(path))?;
    of_text(text, path)
}

/// Why the file at `path` is not read.
fn too_large(path: &Path) -> PatchFileError {
    PatchFileError::TooLarge {
        path: path.display().to_string(),
    }
}

/// Why the file at `path` could not be read.
fn io_error(path: &Path, source: std::io::Error) -> PatchFileError {
    PatchFileError::Io {
        path: path.display().to_string(),
        source,
    }
}

/// The text of the patch file at `path`, as it is there. `None` for one with more than
/// `most` bytes, which is not read. One that is larger than a patch can be is refused.
fn read_text(path: &Path, most: u64) -> Result<Option<Vec<u8>>, PatchFileError> {
    use std::io::{Error, ErrorKind, Read};
    let io = |source| io_error(path, source);
    let not_plain = || Error::new(ErrorKind::InvalidInput, LoadError::NotAllowed.to_string());
    let file = open_plain(path, true).and_then(|file| file.ok_or_else(not_plain));
    let file = file.map_err(io)?;
    let most = most.min(MAX_PATCH_BYTES);
    let fits = |size: u64| match size > MAX_PATCH_BYTES {
        true => Err(too_large(path)),
        false => Ok(size <= most),
    };
    if !fits(file.metadata().map_err(io)?.len())? {
        return Ok(None);
    }
    // It can grow meanwhile.
    let mut text = Vec::new();
    file.take(most + 1).read_to_end(&mut text).map_err(io)?;
    Ok(fits(text.len() as u64)?.then_some(text))
}

/// The patch that the file at `path` has as `text`.
fn of_text(text: Vec<u8>, path: &Path) -> Result<Patch, PatchFileError> {
    let text = String::from_utf8(text).map_err(|_| {
        // As reading it as text says it.
        let reason = "stream did not contain valid UTF-8";
        io_error(path, std::io::Error::new(std::io::ErrorKind::InvalidData, reason))
    })?;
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
        self.read_within(path, MAX_PATCH_BYTES).0
    }

    fn read_within(&self, path: &str, most: u64) -> (Result<Patch, LibraryError>, u64) {
        let Some(file) = self.file(path) else {
            return (Err(LibraryError::Missing), 0);
        };
        let error = |error| match error {
            PatchFileError::Io { source, .. } if source.kind() == std::io::ErrorKind::NotFound => LibraryError::Missing,
            error => LibraryError::Unreadable(error.reason()),
        };
        match read_text(&file, most) {
            Ok(Some(text)) => {
                let size = text.len() as u64;
                (of_text(text, &file).map_err(error), size)
            }
            Ok(None) => (Err(LibraryError::NotRead), 0),
            Err(problem) => (Err(error(problem)), 0),
        }
    }

    fn audio_check(&self) -> Box<kudelma_patch::IsWholeAudio> {
        let mut check = AudioCheck::default();
        Box::new(move |base, file| check.is_whole(base, file))
    }
}

#[cfg(test)]
mod tests;
