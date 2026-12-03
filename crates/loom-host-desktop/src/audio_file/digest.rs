//! A digest of all the bytes of a file, worked out as they go by
//! (`docs/design/module-data.md`, The same file). It notices a change, and
//! nothing more: it never says that two files are the same audio, or who made
//! one.

use super::LoadError;
use loom_codecs::md5::Md5;
use std::cell::RefCell;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};

#[cfg(test)]
mod tests;

/// Bytes read at once.
const CHUNK: usize = 1 << 16;
/// The largest file that is digested. The audio of one load takes no more memory
/// than this, and FLAC takes less.
const MOST: u64 = 512 << 20;

/// The MD5 of all the bytes of a file (RFC 1321), and how many there are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Digest {
    md5: [u8; 16],
    size: u64,
}

impl Digest {
    /// Of `bytes`.
    pub(crate) fn of(bytes: &[u8]) -> Self {
        let mut md5 = Md5::default();
        md5.update(bytes);
        Self {
            md5: md5.finish(),
            size: bytes.len() as u64,
        }
    }

    /// How many bytes the file has.
    pub(crate) fn size(&self) -> u64 {
        self.size
    }
}

/// Why a file was not copied.
#[derive(Debug)]
pub(crate) enum CopyError {
    /// It could not be read, or does not have the bytes it had.
    Changed,
    /// The copy could not be written.
    Write(io::Error),
    /// The caller asked to stop.
    Stopped,
}

/// Writes all the bytes of `from` to `to`, and checks on the way that they are
/// those of `digest`. Reads no more than one byte past them. When it fails, what
/// was written so far is the caller's to delete.
pub(crate) fn copy_same(
    from: &mut impl Read,
    to: &mut impl Write,
    digest: &Digest,
    stop: &dyn Fn() -> bool,
) -> Result<(), CopyError> {
    let mut md5 = Md5::default();
    let mut size = 0;
    let mut from = from.take(digest.size.saturating_add(1));
    let mut chunk = vec![0; CHUNK];
    loop {
        if stop() {
            return Err(CopyError::Stopped);
        }
        let count = match from.read(&mut chunk) {
            Ok(0) => break,
            Ok(count) => count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => return Err(CopyError::Changed),
        };
        md5.update(&chunk[..count]);
        size += count as u64;
        to.write_all(&chunk[..count]).map_err(CopyError::Write)?;
    }
    let found = Digest {
        md5: md5.finish(),
        size,
    };
    if found == *digest {
        Ok(())
    } else {
        Err(CopyError::Changed)
    }
}

/// What was read of a file so far.
#[derive(Debug, Default)]
struct Progress {
    md5: Md5,
    /// How far the digest is.
    upto: u64,
    /// Whether bytes were passed over, so that there is no digest.
    gap: bool,
}

/// The digest of a file that a reader goes through, from the start, and perhaps
/// from the start again.
#[derive(Debug, Default)]
pub(super) struct Digesting(RefCell<Progress>);

impl Digesting {
    /// A source that reads `file` from its start, and digests what it reads.
    pub(super) fn tap<'a>(&'a self, file: &'a File) -> Tap<'a> {
        Tap {
            file,
            at: 0,
            digesting: self,
        }
    }

    /// The digest of all of `file`, which has `size` bytes: reads what is left of
    /// it. `None` when there is none: bytes were passed over, the file is larger
    /// than [`MOST`], it has another size by now, or it cannot be read.
    pub(super) fn finish(self, file: &File, size: u64, stop: &dyn Fn() -> bool) -> Result<Option<Digest>, LoadError> {
        if size > MOST {
            return Ok(None);
        }
        let at = self.0.borrow().upto;
        let mut tap = self.tap(file);
        if tap.seek(SeekFrom::Start(at)).is_err() {
            return Ok(None);
        }
        let mut chunk = vec![0; CHUNK];
        loop {
            if stop() {
                return Err(LoadError::Stopped);
            }
            match tap.read(&mut chunk) {
                Ok(0) => break,
                // A file that grows is read no further.
                Ok(_) if tap.at > size => break,
                Ok(_) => {}
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => return Ok(None),
            }
        }
        let Progress { md5, upto, gap } = self.0.into_inner();
        Ok((!gap && upto == size).then(|| Digest {
            md5: md5.finish(),
            size,
        }))
    }
}

/// See [`Digesting::tap`].
#[derive(Debug)]
pub(super) struct Tap<'a> {
    file: &'a File,
    at: u64,
    digesting: &'a Digesting,
}

impl Read for Tap<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let count = self.file.read(buffer)?;
        let mut done = self.digesting.0.borrow_mut();
        let end = self.at + count as u64;
        done.gap |= count > 0 && self.at > done.upto;
        if end > done.upto && !done.gap {
            let new = usize::try_from(end - done.upto).unwrap_or(count).min(count);
            done.md5.update(&buffer[count - new..count]);
            done.upto = end;
        }
        self.at = end;
        Ok(count)
    }
}

impl Seek for Tap<'_> {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.at = self.file.seek(to)?;
        Ok(self.at)
    }
}
