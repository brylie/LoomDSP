//! The gates of a Gate Shaper that wait for their start.

use std::num::NonZeroU32;

/// The most gates that can wait at once. One gate takes 16 bytes.
pub(super) const CAPACITY: usize = 512;

/// A gate that has not started yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Gate {
    /// The frame it starts on.
    pub start: u64,
    /// How many samples it lasts. `None` while the input's gate is still high.
    pub length: Option<NonZeroU32>,
}

/// The gates that wait, in the order they start. Gates that start on the same
/// frame keep the order they came in.
///
/// They are held in a ring in an array, so adding one allocates nothing, and
/// taking the first moves nothing. Adding one after the rest, as a steady delay
/// does, moves nothing either. Adding one among the rest moves those before it
/// or those after it, whichever are fewer, so at most half the array.
#[derive(Clone)]
pub(super) struct Waiting {
    gates: [Gate; CAPACITY],
    first: usize,
    count: usize,
    /// Where in the array the gate with no length is. An input must fall before
    /// it rises again, so this is the newest gate, and nothing is added (so
    /// nothing moves) until it has its length.
    open: Option<usize>,
}

impl Waiting {
    /// An empty queue.
    pub fn new() -> Self {
        Self {
            gates: [Gate { start: 0, length: None }; CAPACITY],
            first: 0,
            count: 0,
            open: None,
        }
    }

    /// Where the gate at `place` in the order is in the array.
    fn at(&self, place: usize) -> usize {
        (self.first + place) % CAPACITY
    }

    /// The place of a new gate in the order: after every gate that starts with
    /// it or before it.
    fn place_of(&self, gate: Gate) -> usize {
        let (mut from, mut to) = (0, self.count);
        while from < to {
            let middle = (from + to) / 2;
            if self.gates[self.at(middle)].start <= gate.start {
                from = middle + 1;
            } else {
                to = middle;
            }
        }
        from
    }

    /// Adds a gate in its place. When the queue is full, the gate that would
    /// start last is dropped, and that can be this one.
    pub fn add(&mut self, gate: Gate) {
        self.open = None;
        let place = self.place_of(gate);
        if self.count == CAPACITY {
            if place == CAPACITY {
                return;
            }
            self.count -= 1;
        }
        if place < self.count / 2 {
            self.first = self.at(CAPACITY - 1);
            for before in 0..place {
                let (to, from) = (self.at(before), self.at(before + 1));
                self.gates[to] = self.gates[from];
            }
        } else {
            for after in (place..self.count).rev() {
                let (to, from) = (self.at(after + 1), self.at(after));
                self.gates[to] = self.gates[from];
            }
        }
        let here = self.at(place);
        self.gates[here] = gate;
        self.count += 1;
        self.open = gate.length.is_none().then_some(here);
    }

    /// Takes the first gate, if its start has come.
    pub fn due(&mut self, now: u64) -> Option<Gate> {
        let gate = self.gates[self.first];
        if self.count == 0 || gate.start > now {
            return None;
        }
        // A gate that starts before its length is known leaves the queue open.
        if self.open == Some(self.first) {
            self.open = None;
        }
        self.first = self.at(1);
        self.count -= 1;
        Some(gate)
    }

    /// Gives the gate whose length is not known its length. Nothing happens
    /// when there is none: it has started, or it has been dropped.
    pub fn close(&mut self, length: NonZeroU32) {
        if let Some(open) = self.open.take() {
            self.gates[open].length = Some(length);
        }
    }

    /// Drops every gate.
    pub fn clear(&mut self) {
        self.count = 0;
        self.open = None;
    }
}

#[cfg(test)]
mod tests;
