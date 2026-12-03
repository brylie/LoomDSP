//! Making sure that what was written is on the disk, so that a power cut
//! cannot take it (`docs/learn/audio-in-patches.md`).

use std::fs::File;
use std::io;
use std::path::Path;

/// Waits until everything written to `file` is on the disk. Some disks, as
/// network ones, cannot be asked for that: then this does nothing.
///
/// # Errors
///
/// When the disk could not write it, as when it is full.
pub fn sync(file: &File) -> io::Result<()> {
    file.sync_all()
        .or_else(|error| if is_unsupported(&error) { Ok(()) } else { Err(error) })
}

/// Waits until the names in `folder` are on the disk, where the system can.
/// Without this, a power cut may take a rename back.
pub fn sync_folder(folder: &Path) {
    if cfg!(unix)
        && let Ok(folder) = File::open(folder)
    {
        let _ = folder.sync_all();
    }
}

/// Whether the system said that this disk has no such call.
fn is_unsupported(error: &io::Error) -> bool {
    #[cfg(unix)]
    if let Some(code) = error.raw_os_error()
        && [
            libc::ENOTSUP,
            libc::EOPNOTSUPP,
            libc::EINVAL,
            libc::ENOTTY,
            libc::ENOSYS,
        ]
        .contains(&code)
    {
        return true;
    }
    error.kind() == io::ErrorKind::Unsupported
}

#[cfg(test)]
mod tests;
