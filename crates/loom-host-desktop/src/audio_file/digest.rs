//! A digest of all the bytes of a file, worked out as they go by
//! (`docs/design/module-data.md`, The same file). It notices a change, and
//! nothing more: it never says that two files are the same audio, or who made
//! one.

use super::{FILES, FileFacts, LoadError};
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
const MOST: u64 = FILES;

/// Bytes at the start of a file that say what a FLAC file holds.
const START: usize = 42;

/// The first bytes of a file, as they go by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Start {
    bytes: [u8; START],
    count: usize,
}

impl Default for Start {
    fn default() -> Self {
        Self {
            bytes: [0; START],
            count: 0,
        }
    }
}

impl Start {
    /// Takes the next bytes.
    fn update(&mut self, bytes: &[u8]) {
        let new = bytes.len().min(START - self.count);
        self.bytes[self.count..self.count + new].copy_from_slice(&bytes[..new]);
        self.count += new;
    }
}

/// The MD5 of all the bytes of a file (RFC 1321), how many there are, and the
/// first of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Digest {
    md5: [u8; 16],
    size: u64,
    start: Start,
}

impl Digest {
    /// Of `bytes`.
    pub(crate) fn of(bytes: &[u8]) -> Self {
        let mut sum = Summing::default();
        sum.update(bytes);
        sum.finish()
    }

    /// How many bytes the file has.
    pub(crate) fn size(&self) -> u64 {
        self.size
    }

    /// What the file says about itself, when it is audio that a patch can have.
    pub(crate) fn facts(&self) -> Option<FileFacts> {
        FileFacts::read_start(&self.start.bytes[..self.start.count], self.size).ok()
    }
}

/// A [`Digest`] while the bytes go by.
#[derive(Debug, Default)]
pub(crate) struct Summing {
    md5: Md5,
    size: u64,
    start: Start,
}

impl Summing {
    /// Takes the next bytes.
    pub(crate) fn update(&mut self, bytes: &[u8]) {
        self.md5.update(bytes);
        self.start.update(bytes);
        self.size += bytes.len() as u64;
    }

    /// The digest of all of them.
    pub(crate) fn finish(self) -> Digest {
        Digest {
            md5: self.md5.finish(),
            size: self.size,
            start: self.start,
        }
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
    let mut sum = Summing::default();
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
        sum.update(&chunk[..count]);
        to.write_all(&chunk[..count]).map_err(CopyError::Write)?;
    }
    if sum.finish() == *digest {
        Ok(())
    } else {
        Err(CopyError::Changed)
    }
}

/// What was read of a file so far.
#[derive(Debug, Default)]
struct Progress {
    md5: Md5,
    start: Start,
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
        // MOST is the limit of a patch's files, as no file of a patch can be larger.
        // When that limit is made smaller, a file larger than it gets no digest here,
        // and its audio is counted by its estimate instead.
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
        let Progress { md5, start, upto, gap } = self.0.into_inner();
        Ok((!gap && upto == size).then(|| Digest {
            md5: md5.finish(),
            size,
            start,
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
            done.start.update(&buffer[count - new..count]);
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
