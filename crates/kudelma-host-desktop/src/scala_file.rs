//! Reading Scala tuning files (`.scl`) for import into a tuning slot
//! (`docs/design/scale-and-tuning.md`, Import). The text is read by
//! `kudelma_theory::scala`; this opens the file with care, as audio is opened:
//! only a regular file, never a pipe or a device, and never more of it than a
//! tuning file can be. Control thread only.

use crate::audio_file::open_plain;
use kudelma_theory::scala::{self, ScalaError, ScalaFile, ScalaReason};
use std::io::{self, Read};
use std::path::Path;

/// The largest Scala file read, in bytes. A file of 64 notes is under 4 KB,
/// so a larger one is another kind of file, such as a sound picked by
/// mistake, and is never read whole.
pub const MAX_SCALA_BYTES: u64 = 64 * 1024;

/// Why a Scala file was not read into a tuning.
#[derive(Debug, Clone, PartialEq)]
pub enum ScalaReadError {
    /// The file could not be opened or read.
    Unreadable(io::ErrorKind),
    /// Not a regular file, larger than [`MAX_SCALA_BYTES`], or not text.
    NotScala,
    /// The text breaks a rule, named with its line.
    Refused(ScalaError),
}

/// Reads the Scala file at `path`, which the player picked, into a tuning.
///
/// # Errors
///
/// [`ScalaReadError`]: a file that cannot be read, one that is not a Scala
/// file, or one whose text breaks a rule.
pub fn read_scala(path: &Path) -> Result<ScalaFile, ScalaReadError> {
    // A folder is not a Scala file. Asked before opening, as some systems
    // (Windows) refuse to open a folder at all, which would read as a file
    // that cannot be read.
    if std::fs::metadata(path).is_ok_and(|meta| meta.is_dir()) {
        return Err(ScalaReadError::NotScala);
    }
    let file = open_plain(path, true)
        .map_err(|error| ScalaReadError::Unreadable(error.kind()))?
        .ok_or(ScalaReadError::NotScala)?;
    let mut bytes = Vec::new();
    file.take(MAX_SCALA_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| ScalaReadError::Unreadable(error.kind()))?;
    if bytes.len() as u64 > MAX_SCALA_BYTES {
        return Err(ScalaReadError::NotScala);
    }
    let text = scala::decode(&bytes).map_err(|_| ScalaReadError::NotScala)?;
    scala::parse(&text).map_err(|error| match error.reason {
        ScalaReason::NotText => ScalaReadError::NotScala,
        _ => ScalaReadError::Refused(error),
    })
}

#[cfg(test)]
mod tests;
