//! What a patch opens from (`docs/design/module-data.md`, Before a patch opens).
//!
//! The steps are in `loom_host_desktop::opening`. Here are the ways in: where a
//! patch comes from, and what it is read into.

use crate::whole_audio::{LIMIT, check_now};
use crate::{Source, files, layout, recovery};
use loom_core::Registry;
use loom_host_desktop::opening::{Consent, Decision, Opening, ReadPatch, Refused};
use loom_patch::{Library, Patch};
use std::path::Path;
use std::sync::Arc;

/// What a session starts with. A patch, wherever it is from, is an [`Opening`].
pub(crate) enum Start {
    /// An empty patch.
    Empty,
    /// A generated patch (`--generate`).
    Generated(layout::Generate),
    /// A patch, and what its file was when it was read.
    Opening(Box<Opening>, Option<recovery::Stamp>),
}

/// What a [`Source`] was read into.
pub(crate) enum Read {
    /// There is nothing to look at.
    Ready(Start),
    /// A patch, whose audio is looked at.
    Patch(Box<ReadFile>),
}

impl Source<'_> {
    /// Reads it. A patch from a file follows `library`.
    pub(crate) fn read(self, library: &dyn Library, test_modules: bool) -> Result<Read, String> {
        let of_patch = |patch| Read::Patch(Box::new(ReadFile::patch(patch)));
        Ok(match self {
            Self::Empty => Read::Ready(Start::Empty),
            Self::Generated(generate) => Read::Ready(Start::Generated(generate)),
            Self::File(path) => Read::Patch(Box::new(ReadFile::of(path, library)?)),
            Self::Recovered(patch) => of_patch(*patch),
            Self::Module(view) => view.patch(test_modules)?.map_or(Read::Ready(Start::Empty), of_patch),
        })
    }
}

/// A patch that was read, and what its file was before.
#[derive(Debug, Clone)]
pub(crate) struct ReadFile {
    pub(crate) patch: ReadPatch,
    pub(crate) stamp: Option<recovery::Stamp>,
}

impl ReadFile {
    /// Reads the file at `path`, and what it links in `library`.
    pub(crate) fn of(path: &Path, library: &dyn Library) -> Result<Self, String> {
        // Before reading, so a later change is detected.
        let stamp = recovery::Stamp::of(path);
        let patch = ReadPatch::file(path, Some(library)).map_err(|error| error.to_string())?;
        Ok(Self { patch, stamp })
    }

    /// A patch of no file, which follows no library.
    pub(crate) fn patch(patch: Patch) -> Self {
        Self {
            patch: ReadPatch::patch(patch),
            stamp: None,
        }
    }

    /// Whether the patch, or an item it links, names audio files.
    pub(crate) fn names_audio(&self) -> bool {
        !self.patch.named().is_empty()
    }

    /// The name of its file, as the player reads it.
    pub(crate) fn name(&self) -> String {
        files::display_name(self.patch.path())
    }

    /// Looks at its audio and checks it here and now, however long that takes, with
    /// nobody to ask.
    pub(crate) fn open_now(self, registry: &Arc<Registry>, rate: f32, consent: Consent) -> Result<Start, Refused> {
        let opening = self.patch.look_now().open_now(registry, rate, consent)?;
        Ok(Start::Opening(opening, self.stamp))
    }

    /// Looks at its audio and checks it here and now, for at most as long as a window
    /// would wait, with nobody to ask.
    pub(crate) fn open_soon(self, registry: &Arc<Registry>, rate: f32, consent: Consent) -> Result<Start, Refused> {
        let looked = self.patch.look_within(LIMIT).map_err(Refused::Look)?;
        let opening = looked.open(registry, rate, consent, |opening| check_now(opening, registry))?;
        Ok(Start::Opening(opening, self.stamp))
    }

    /// Looks at its audio and checks it here and now, for at most as long as a window
    /// would wait, unless a question comes first.
    pub(crate) fn decide_soon(self, registry: &Arc<Registry>, rate: f32) -> Result<Decision, Refused> {
        let looked = self.patch.look_within(LIMIT).map_err(Refused::Look)?;
        let decided = match looked.decide(registry, rate, None).map_err(Refused::Limit)? {
            Decision::Open(opening) if opening.needs_check() => {
                let whole = check_now(&opening, registry);
                opening.again(registry, rate, Some(whole)).map_err(Refused::Limit)?
            }
            decided => decided,
        };
        Ok(decided)
    }
}

#[cfg(test)]
mod tests;
