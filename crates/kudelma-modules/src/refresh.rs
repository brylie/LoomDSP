//! When a module whose picture moves publishes its read-out again
//! (`docs/design/telemetry.md`, Module read-outs). A read-out that changed
//! at every frame would be copied after every block, though the app reads
//! it about 30 times a second.

/// How many times a second a moving read-out is published at most: twice
/// the rate the app reads it, so a read never finds one older than a frame
/// of the picture.
const PER_SECOND: f32 = 60.0;

/// Counts the frames of a moving read-out, and changes its version once in
/// each 60th of a second while something moves. It counts frames, not
/// blocks, so the versions are the same at any block size.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Refresh {
    /// The frames between two versions.
    every: u32,
    /// The frames since the last version.
    since: u32,
    /// What [`kudelma_core::Module::readout_version`] gives.
    version: u32,
    /// True when the last version still showed something that moved.
    moved: bool,
}

impl Refresh {
    /// A refresh at `sample_rate` frames a second.
    pub(crate) fn new(sample_rate: f32) -> Self {
        Self {
            every: ((sample_rate / PER_SECOND) as u32).max(1),
            since: 0,
            version: 0,
            moved: false,
        }
    }

    /// The version now.
    pub(crate) fn version(&self) -> u32 {
        self.version
    }

    /// True while the last version showed something that moved.
    pub(crate) fn moving(&self) -> bool {
        self.moved
    }

    /// Counts one frame. `moving` is asked only when a version is due, so
    /// it may look at the whole state. The first due frame after a move
    /// ends gives one more version, so the picture shows the rest.
    #[inline]
    pub(crate) fn tick(&mut self, moving: impl FnOnce() -> bool) {
        self.since += 1;
        if self.since < self.every {
            return;
        }
        self.since = 0;
        let moving = moving();
        if moving || self.moved {
            self.version = self.version.wrapping_add(1);
        }
        self.moved = moving;
    }

    /// Changes the version now, as after a reset.
    pub(crate) fn touch(&mut self) {
        self.version = self.version.wrapping_add(1);
    }
}

#[cfg(test)]
mod tests;
