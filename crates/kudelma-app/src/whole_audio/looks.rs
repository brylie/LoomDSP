//! Which looks at audio files run (module-data.md, The look).
//!
//! One look runs in a folder at a time, and at most four in all. A look that does
//! not end, as on a disk that does not answer, keeps its place among the four, but
//! only the folder where it hangs is closed.

use kudelma_host_desktop::audio_file::{Named, Reading};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Most looks that run at a time.
const MOST: usize = 4;

/// What becomes of a look that is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Turn {
    /// It starts.
    Now,
    /// Another one is first.
    Later,
    /// Only looks that were dropped are in its way, and may never end. The newest of
    /// them.
    Behind(u64),
    /// Too many have not ended, or one hangs where this one would read.
    Never,
}

/// What is known of a look that runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    /// Something waits for it.
    Wanted,
    /// Nothing does. It stops within one file.
    Dropped,
    /// Its time was over.
    Hangs,
}

/// A look that runs.
#[derive(Debug)]
struct Look {
    id: u64,
    /// The folder whose turn it has: that of the patch, item, or part.
    folder: PathBuf,
    /// The folder it reads now.
    reading: Reading,
    stop: Arc<AtomicBool>,
    state: State,
}

/// What a look needs to run.
pub(super) struct Started {
    pub(super) id: u64,
    pub(super) reading: Reading,
    pub(super) stop: Arc<AtomicBool>,
}

/// The looks that have not ended.
#[derive(Debug, Default)]
pub(super) struct Looks {
    running: Vec<Look>,
    started: u64,
}

impl Looks {
    /// Whether a look at `named` may start, with the turn of `folder`. An open does not
    /// wait for other folders. Items and parts do, while one of those looks goes on.
    pub(super) fn turn(&self, folder: &Path, named: &Named, is_open: bool) -> Turn {
        let mut hanging = self.running.iter().filter(|look| look.state == State::Hangs);
        if hanging.any(|look| named.folders().any(|folder| look.reading.is_in(folder))) {
            return Turn::Never;
        }
        let goes_on = |look: &&Look| look.state != State::Hangs;
        let wait_for = |look: &Look| match look.state {
            State::Dropped => Turn::Behind(look.id),
            State::Wanted | State::Hangs => Turn::Later,
        };
        if let Some(first) = self.running.iter().filter(goes_on).find(|look| look.folder == folder) {
            return wait_for(first);
        }
        if self.running.len() < MOST {
            return Turn::Now;
        }
        if is_open {
            return Turn::Never;
        }
        // They are in the order in which they started.
        let go_on = || self.running.iter().filter(goes_on).map(wait_for);
        let wanted = go_on().find(|&turn| turn == Turn::Later);
        wanted.or(go_on().next_back()).unwrap_or(Turn::Never)
    }

    /// Notes a look that starts at `named`, with the turn of `folder`.
    pub(super) fn start(&mut self, folder: &Path, named: &Named) -> Started {
        self.started += 1;
        let started = Started {
            id: self.started,
            reading: Reading::of(named),
            stop: Arc::default(),
        };
        self.running.push(Look {
            id: started.id,
            folder: folder.to_path_buf(),
            reading: started.reading.clone(),
            stop: Arc::clone(&started.stop),
            state: State::Wanted,
        });
        started
    }

    /// The look `id` ended.
    pub(super) fn ended(&mut self, id: u64) {
        self.running.retain(|look| look.id != id);
    }

    /// Nothing waits for the look `id` any more.
    pub(super) fn drop(&mut self, id: u64) {
        self.set(State::Dropped, |look| look.id == id);
    }

    /// The time of the look `id` is over.
    pub(super) fn time_over(&mut self, id: u64) {
        self.set(State::Hangs, |look| look.id == id);
    }

    /// The time of an open that waited for the turn of `folder` is over: what was
    /// dropped there did not stop.
    pub(super) fn waited_for(&mut self, folder: &Path) {
        self.set(State::Hangs, |look| {
            look.folder == folder && look.state == State::Dropped
        });
    }

    /// The time of an item or a part of `folder` that was [`Turn::Behind`] is over: the
    /// dropped looks in its way did not stop.
    pub(super) fn waited_behind(&mut self, folder: &Path) {
        if self
            .running
            .iter()
            .any(|look| look.folder == folder && look.state == State::Dropped)
        {
            self.waited_for(folder);
        } else {
            self.set(State::Hangs, |look| look.state == State::Dropped);
        }
    }

    /// Stops the looks that `are_it`, which are `state` then.
    fn set(&mut self, state: State, are_it: impl Fn(&Look) -> bool) {
        for look in self.running.iter_mut().filter(|look| are_it(look)) {
            look.stop.store(true, Ordering::Relaxed);
            look.state = state;
        }
    }
}

/// What tests ask about the looks that run.
#[cfg(test)]
impl Looks {
    /// How many run.
    pub(super) fn count(&self) -> usize {
        self.running.len()
    }

    /// The one that started last.
    pub(super) fn newest(&self) -> Option<u64> {
        self.running.last().map(|look| look.id)
    }

    /// Whether the look `id` runs.
    pub(super) fn runs(&self, id: u64) -> bool {
        self.running.iter().any(|look| look.id == id)
    }

    /// What tells the look `id` to stop.
    pub(super) fn stop(&self, id: u64) -> Option<Arc<AtomicBool>> {
        let look = self.running.iter().find(|look| look.id == id);
        look.map(|look| Arc::clone(&look.stop))
    }
}

#[cfg(test)]
mod tests;
