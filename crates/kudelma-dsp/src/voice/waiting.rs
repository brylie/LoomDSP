//! The notes that wait: a note whose end has come while something holds it,
//! such as a sustain pedal or Note Hold's `hold` input, keeps sounding until
//! it is let go. When it is, the waiting notes end in the order they started
//! waiting.
//!
//! Built from first principles. A held note on a keyboard instrument works
//! this way: the key is up, but the damper stays off the string until the
//! pedal comes up. The order matters only for which voice an allocator
//! frees first when several notes end on one frame.
//!
//! Fixed-size and allocation-free, so the audio thread can use it (AGENTS.md
//! hard rule 1).

use super::NoteId;

/// Up to `N` waiting notes, each with the order it started waiting in.
#[derive(Clone, Copy, Debug)]
pub struct Waiting<const N: usize> {
    /// The waiting notes, each with its place in the order.
    slots: [Option<(NoteId, u64)>; N],
    /// Counts the notes that have started waiting.
    serial: u64,
}

impl<const N: usize> Default for Waiting<N> {
    #[inline]
    fn default() -> Self {
        Self {
            slots: [None; N],
            serial: 0,
        }
    }
}

impl<const N: usize> Waiting<N> {
    /// Note `id` starts waiting, after every note that waits now. A note that
    /// already waits keeps its place. When the list is full, the note that
    /// has waited longest gives its place, and is returned so the caller ends
    /// it: a new note never waits for room.
    #[inline]
    pub fn start(&mut self, id: NoteId) -> Option<NoteId> {
        if self.is_waiting(id) {
            return None;
        }
        let mut given_up = None;
        let slot = match self.slots.iter().position(Option::is_none) {
            Some(slot) => slot,
            None => {
                let slot = self.longest_slot()?;
                given_up = self.slots[slot].map(|(id, _)| id);
                slot
            }
        };
        self.serial = self.serial.saturating_add(1);
        self.slots[slot] = Some((id, self.serial));
        given_up
    }

    /// Note `id` no longer waits: it was played again, stolen, or ended in
    /// another way. Returns whether it was waiting.
    #[inline]
    pub fn stop(&mut self, id: NoteId) -> bool {
        match self
            .slots
            .iter()
            .position(|slot| slot.is_some_and(|(held, _)| held == id))
        {
            Some(slot) => {
                self.slots[slot] = None;
                true
            }
            None => false,
        }
    }

    /// Whether note `id` waits.
    #[inline]
    pub fn is_waiting(&self, id: NoteId) -> bool {
        self.slots.iter().flatten().any(|&(held, _)| held == id)
    }

    /// Takes the note that has waited longest among those `kept` lets go of,
    /// so a caller ends them in order with `while let`. A note `kept` holds
    /// stays waiting.
    #[inline]
    pub fn next_free(&mut self, kept: impl Fn(NoteId) -> bool) -> Option<NoteId> {
        let slot = self
            .slots
            .iter()
            .enumerate()
            .filter_map(|(slot, entry)| entry.filter(|&(id, _)| !kept(id)).map(|(_, serial)| (slot, serial)))
            .min_by_key(|&(_, serial)| serial)
            .map(|(slot, _)| slot)?;
        self.slots[slot].take().map(|(id, _)| id)
    }

    /// The waiting notes, in no set order.
    #[inline]
    pub fn iter(&self) -> impl Iterator<Item = NoteId> + '_ {
        self.slots.iter().flatten().map(|&(id, _)| id)
    }

    /// Forgets every waiting note, as a new list.
    #[inline]
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// The slot of the note that has waited longest.
    fn longest_slot(&self) -> Option<usize> {
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(slot, entry)| entry.map(|(_, serial)| (slot, serial)))
            .min_by_key(|&(_, serial)| serial)
            .map(|(slot, _)| slot)
    }
}

#[cfg(test)]
mod tests;
