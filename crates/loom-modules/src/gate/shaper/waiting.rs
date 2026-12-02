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
/// does, moves nothing either.
#[derive(Clone)]
pub(super) struct Waiting {
    gates: [Gate; CAPACITY],
    first: usize,
    count: usize,
}

impl Waiting {
    /// An empty queue.
    pub fn new() -> Self {
        Self {
            gates: [Gate { start: 0, length: None }; CAPACITY],
            first: 0,
            count: 0,
        }
    }

    /// Where the gate at `place` in the order is in the array.
    fn at(&self, place: usize) -> usize {
        (self.first + place) % CAPACITY
    }

    /// Adds a gate in its place. When the queue is full, the gate that would
    /// start last is dropped, and that can be this one.
    pub fn add(&mut self, gate: Gate) {
        if self.count == CAPACITY {
            if gate.start >= self.gates[self.at(CAPACITY - 1)].start {
                return;
            }
            self.count -= 1;
        }
        let mut place = self.count;
        while place > 0 {
            let before = self.gates[self.at(place - 1)];
            if before.start <= gate.start {
                break;
            }
            let here = self.at(place);
            self.gates[here] = before;
            place -= 1;
        }
        let here = self.at(place);
        self.gates[here] = gate;
        self.count += 1;
    }

    /// Takes the first gate, if its start has come.
    pub fn due(&mut self, now: u64) -> Option<Gate> {
        let gate = self.gates[self.first];
        if self.count == 0 || gate.start > now {
            return None;
        }
        self.first = self.at(1);
        self.count -= 1;
        Some(gate)
    }

    /// Gives the gate whose length is not known its length. There is at most
    /// one, and none when it has been dropped.
    pub fn close(&mut self, length: NonZeroU32) {
        // It is the newest, so it is most often near the end.
        for place in (0..self.count).rev() {
            let here = self.at(place);
            if self.gates[here].length.is_none() {
                self.gates[here].length = Some(length);
                return;
            }
        }
    }

    /// Drops every gate.
    pub fn clear(&mut self) {
        self.count = 0;
    }
}

#[cfg(test)]
mod tests;
