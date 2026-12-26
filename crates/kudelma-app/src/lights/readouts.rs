//! Watches the read-outs of the faces on screen, on the light thread, and
//! says when the app should read one (telemetry.md, Module read-outs). The
//! thread compares how often the engine wrote each store. It never takes
//! the words: only the app reads those.

use super::FADE;
use crate::motion::STEP;
use kudelma_core::ReadoutStore;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

/// One module on screen whose face draws its read-out.
#[derive(Debug, Clone)]
pub struct Entry {
    /// The module.
    pub module: u32,
    /// Its store.
    pub store: Arc<ReadoutStore>,
    /// True while motion is reduced.
    pub reduced: bool,
}

impl PartialEq for Entry {
    /// The same module, with the same store: its words are not compared,
    /// since they move all the time.
    fn eq(&self, other: &Self) -> bool {
        self.module == other.module && self.reduced == other.reduced && Arc::ptr_eq(&self.store, &other.store)
    }
}

/// Why the app should look at a read-out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wake {
    /// It is new on screen: what it says happened before, so nothing in it
    /// is a new note.
    New,
    /// The engine wrote it since the last wake.
    Moved,
    /// Nothing changed for as long as a momentary mark shows, so any such
    /// mark goes. A still patch sends the app nothing else.
    Settled,
}

/// What the thread keeps for one module.
#[derive(Debug)]
struct Kept {
    /// The store it counted: another one starts again.
    store: Arc<ReadoutStore>,
    /// How often the engine had written it at the last wake.
    writes: u32,
    /// When that wake was.
    at: Instant,
    /// True after [`Wake::Moved`], until [`Wake::Settled`].
    open: bool,
}

/// Which read-outs the app has seen, by module. Pure, with the time passed
/// in, so a test can step it.
#[derive(Debug, Default)]
pub struct Readouts {
    kept: HashMap<u32, Kept>,
}

/// A wake to send, with the count of writes it stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Due {
    /// The module.
    pub module: u32,
    /// Why.
    pub wake: Wake,
    /// The count of writes it saw.
    writes: u32,
}

impl Readouts {
    /// The wakes due at `now` for the modules on the list. While motion is
    /// reduced a module moves at most every [`STEP`], and the last change
    /// waits for the next step rather than being lost.
    ///
    /// A module that left the list is forgotten here, on every pass and not
    /// only when something is sent, so it is new when it comes back. Else a
    /// module that comes back after a still time would show old notes as new.
    pub fn due(&mut self, list: &[Entry], now: Instant) -> Vec<Due> {
        self.kept
            .retain(|module, _| list.iter().any(|entry| entry.module == *module));
        list.iter()
            .filter_map(|entry| {
                let writes = entry.store.writes();
                let kept = self.kept.get(&entry.module);
                let wake = match kept.filter(|kept| Arc::ptr_eq(&kept.store, &entry.store)) {
                    None => Wake::New,
                    Some(kept) => {
                        let since = now.saturating_duration_since(kept.at);
                        let hold = if entry.reduced { STEP } else { FADE };
                        let moved = kept.writes != writes;
                        if moved && (!entry.reduced || since >= STEP) {
                            Wake::Moved
                        } else if !moved && kept.open && since >= hold {
                            Wake::Settled
                        } else {
                            return None;
                        }
                    }
                };
                Some(Due {
                    module: entry.module,
                    wake,
                    writes,
                })
            })
            .collect()
    }

    /// `due` reached the app at `now`.
    pub fn sent(&mut self, list: &[Entry], due: &[Due], now: Instant) {
        for due in due {
            let Some(entry) = list.iter().find(|entry| entry.module == due.module) else {
                continue;
            };
            let kept = Kept {
                store: Arc::clone(&entry.store),
                writes: due.writes,
                at: now,
                open: due.wake == Wake::Moved,
            };
            self.kept.insert(due.module, kept);
        }
    }
}

#[cfg(test)]
mod tests;
