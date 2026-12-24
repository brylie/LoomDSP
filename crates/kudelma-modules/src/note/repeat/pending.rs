//! Note repeat's fixed list of future starts and ends (note effects, Rules
//! for sources, rule 3).

use kudelma_dsp::voice::{Note, NoteId};

/// How many future starts and ends the list holds (note effects, Note
/// repeat).
pub(crate) const PENDING: usize = 256;

/// One future event: a copy that starts, or a note that ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Event {
    /// The frame it is due on.
    pub due: u64,
    /// True for a start, false for an end.
    pub start: bool,
    /// The note: all of it for a start, its id for an end.
    pub note: Note,
    /// A start's length in frames, at least 1.
    pub length: u64,
}

/// What [`Pending::add`] did with an event.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Added {
    /// The event waits in the list.
    Waits,
    /// The list was full, and the event was the start due last: it never
    /// plays.
    Dropped,
    /// The list was full of ends, so this end, the one due last, is taken
    /// now: its note ends on this frame.
    EndNow(Event),
}

/// The future events, in a fixed array sorted from the one due last to the
/// one due first, so the next due is taken from the end. On one frame, ends
/// come before starts, and events of one kind in the order they were added.
#[derive(Clone, Debug)]
pub(crate) struct Pending {
    events: [(u64, Event); PENDING],
    len: usize,
    /// Counts the events added, for the order of equal times.
    serial: u64,
}

impl Pending {
    /// An empty list.
    pub(crate) fn new(empty: Note) -> Self {
        let event = Event {
            due: 0,
            start: false,
            note: empty,
            length: 0,
        };
        Self {
            events: [(0, event); PENDING],
            len: 0,
            serial: 0,
        }
    }

    /// How many events wait.
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.len
    }

    /// The order of `event` added as number `serial`: smaller is sooner.
    fn key(event: &Event, serial: u64) -> (u64, bool, u64) {
        (event.due, event.start, serial)
    }

    /// Adds `event`. When the list is full, the start due last is dropped,
    /// which may be `event` itself. When it holds only ends and one more
    /// comes, the end due last, which may be `event` itself, is given back to
    /// be taken now, so no note is left without its end.
    pub(crate) fn add(&mut self, event: Event) -> Added {
        let mut added = Added::Waits;
        self.serial += 1;
        let key = Self::key(&event, self.serial);
        if self.len == PENDING {
            // The start due last is the first start from the front.
            let last_start = self.events[..self.len].iter().position(|(_, e)| e.start);
            match last_start {
                Some(place) if !(event.start && key > Self::key(&self.events[place].1, self.events[place].0)) => {
                    self.events.copy_within(place + 1..self.len, place);
                    self.len -= 1;
                }
                Some(_) => return Added::Dropped,
                None if event.start => return Added::Dropped,
                None => {
                    if key > Self::key(&self.events[0].1, self.events[0].0) {
                        return Added::EndNow(event);
                    }
                    added = Added::EndNow(self.events[0].1);
                    self.events.copy_within(1..self.len, 0);
                    self.len -= 1;
                }
            }
        }
        // The place: after every event due later than this one.
        let place = self.events[..self.len].partition_point(|(serial, e)| Self::key(e, *serial) > key);
        self.events.copy_within(place..self.len, place + 1);
        self.events[place] = (self.serial, event);
        self.len += 1;
        added
    }

    /// Takes the next event due at or before `now`.
    pub(crate) fn due(&mut self, now: u64) -> Option<Event> {
        let (_, event) = *self.events[..self.len].last()?;
        if event.due > now {
            return None;
        }
        self.len -= 1;
        Some(event)
    }

    /// Takes out the end of note `id`, if one waits, so a note ended early
    /// frees its place in the list. Starts stay.
    pub(crate) fn remove_end(&mut self, id: NoteId) {
        let mut kept = 0;
        for place in 0..self.len {
            let entry = self.events[place];
            if entry.1.start || entry.1.note.id != id {
                self.events[kept] = entry;
                kept += 1;
            }
        }
        self.len = kept;
    }

    /// Forgets every event.
    pub(crate) fn clear(&mut self) {
        self.len = 0;
    }
}
