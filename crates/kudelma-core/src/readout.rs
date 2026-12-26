//! Module read-outs: a fixed block of words a module publishes for its face,
//! such as Melody Chain's learned notes and moves. Spec: `docs/design/telemetry.md`,
//! Module read-outs.
//!
//! A triple buffer, as ADR-0001 decides for large telemetry where only the
//! latest value matters. Three buffers of atomic words and one atomic index:
//! the engine owns one buffer (the back), the reader owns one (the front),
//! and the third is the middle, handed over by swapping the index. The two
//! sides never hold the same buffer, so a reader never sees half of one
//! write and half of another, and neither side waits. The words are atomics,
//! so nothing here needs `unsafe`.

use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};

/// The most words a read-out may have: 4 KB, so a store of three buffers
/// stays small beside a module's own state.
pub const MAX_READOUT: usize = 1024;

/// Set in the shared index when the middle buffer holds a write the reader
/// has not taken yet.
const FRESH: u8 = 0b100;

/// Which of the three buffers an index names: its low two bits.
const WHICH: u8 = 0b011;

/// One module's read-out store. Made on the control thread with the module;
/// the engine writes it and the controller reads it through the same `Arc`.
#[derive(Debug)]
pub struct ReadoutStore {
    /// Three buffers of the same length, one after another.
    words: Box<[AtomicU32]>,
    /// The length of one buffer.
    len: usize,
    /// The middle buffer's number, with [`FRESH`] when it holds a new write.
    middle: AtomicU8,
    /// The engine's buffer. Only the engine reads and writes it.
    back: AtomicU8,
    /// The reader's buffer. Only the reader reads and writes it.
    front: AtomicU8,
    /// How many times the engine wrote, wrapping round.
    writes: AtomicU32,
}

impl ReadoutStore {
    /// A store of `len` words in each buffer, all 0. Allocates, so it is
    /// made on the control thread. `len` is clamped to [`MAX_READOUT`].
    pub fn new(len: usize) -> Self {
        let len = len.min(MAX_READOUT);
        Self {
            words: (0..len * 3).map(|_| AtomicU32::new(0)).collect(),
            len,
            middle: AtomicU8::new(1),
            back: AtomicU8::new(0),
            front: AtomicU8::new(2),
            writes: AtomicU32::new(0),
        }
    }

    /// The number of words in one buffer.
    pub fn len(&self) -> usize {
        self.len
    }

    /// True when it holds no words.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The words of buffer `which`.
    fn buffer(&self, which: u8) -> &[AtomicU32] {
        let start = usize::from(which & WHICH) * self.len;
        &self.words[start..start + self.len]
    }

    /// Engine side: writes `values` into the back buffer, then hands it
    /// over as the middle one. Words past `values` are set to 0, and values
    /// past the store's length are dropped. Never waits and never
    /// allocates. Only one thread may call it.
    pub fn publish(&self, values: &[u32]) {
        let back = self.back.load(Ordering::Relaxed);
        for (i, word) in self.buffer(back).iter().enumerate() {
            word.store(values.get(i).copied().unwrap_or(0), Ordering::Relaxed);
        }
        // Release: the words above are seen by a reader that takes this
        // buffer with Acquire.
        let old = self.middle.swap(back | FRESH, Ordering::AcqRel);
        self.back.store(old & WHICH, Ordering::Relaxed);
        // After the hand-over, so a thread that sees the new count finds
        // the new words (Acquire in `writes`).
        self.writes.fetch_add(1, Ordering::Release);
    }

    /// How many times the engine has written, wrapping round. Any thread may
    /// call it, and it takes nothing from the reader, so a watcher can tell
    /// that there is something new to read (telemetry.md, Module read-outs).
    pub fn writes(&self) -> u32 {
        self.writes.load(Ordering::Acquire)
    }

    /// Reader side: takes the newest write if there is one, and returns
    /// true when it did. Never waits. Only one thread may call it.
    pub fn update(&self) -> bool {
        if self.middle.load(Ordering::Relaxed) & FRESH == 0 {
            return false;
        }
        let front = self.front.load(Ordering::Relaxed);
        // Acquire: pairs with `publish`'s Release, so the words are there.
        let new = self.middle.swap(front, Ordering::AcqRel);
        self.front.store(new & WHICH, Ordering::Relaxed);
        true
    }

    /// Reader side: copies the reader's buffer, the write last taken by
    /// [`ReadoutStore::update`], into `out`. Words past the store's length
    /// are left as they are.
    pub fn read(&self, out: &mut [u32]) {
        let front = self.front.load(Ordering::Relaxed);
        for (slot, word) in out.iter_mut().zip(self.buffer(front)) {
            *slot = word.load(Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests;
