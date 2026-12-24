//! Folders for tests.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How long a drop keeps trying to remove the folder.
const REMOVE_FOR: Duration = Duration::from_secs(5);

/// A fresh folder under the system temp folder, deleted when dropped.
///
/// Every test that needs a folder makes it with this guard. `tempfile` gives the
/// folder a unique name and removes it on drop, even when the test panics, so no
/// test leaves a folder behind. Hold the guard for the whole test: a temporary
/// such as `args(&TempDir::new("x"))` removes the folder at the end of that
/// statement.
///
/// Only the tests of `kudelma-analysis` use `tempfile` themselves. This crate
/// depends on `kudelma-analysis`, and a dependency back would be a cycle.
#[derive(Debug)]
pub struct TempDir(
    /// The folder's path.
    pub PathBuf,
    tempfile::TempDir,
);

impl TempDir {
    /// An empty folder whose name starts with `kudelma-{label}-`.
    #[track_caller]
    pub fn new(label: &str) -> Self {
        let dir = tempfile::Builder::new()
            .prefix(&format!("kudelma-{label}-"))
            .tempdir()
            .unwrap_or_else(|error| panic!("cannot make a folder for `{label}`: {error}"));
        Self(dir.path().to_path_buf(), dir)
    }

    /// The folder's path.
    pub fn path(&self) -> &Path {
        &self.0
    }
}

/// Lets a guard stand where a `&Path` is wanted: `dir.join(..)`, `&dir`.
impl std::ops::Deref for TempDir {
    type Target = Path;

    fn deref(&self) -> &Path {
        self.path()
    }
}

impl AsRef<Path> for TempDir {
    fn as_ref(&self) -> &Path {
        self.path()
    }
}

/// Removes the folder before `tempfile` tries, retrying for a short while.
/// A test that drops an app to stand for a crash leaves its recovery writer
/// thread finishing one last write, and a file it adds while the folder is
/// being removed makes that removal fail. The writer never makes the folder
/// again, so a retry after it stops removes everything.
impl Drop for TempDir {
    fn drop(&mut self) {
        let path = self.1.path();
        let deadline = Instant::now() + REMOVE_FOR;
        while fs::remove_dir_all(path).is_err() && path.exists() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

#[cfg(test)]
mod tests;
