//! Which notes of a clip start and end on each frame.

use super::{Note, Notes};

/// What happens on a frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NoteEvent {
    /// A note starts.
    Start {
        /// Its number in the clip.
        index: usize,
        /// The note.
        note: Note,
    },
    /// A note ends.
    End {
        /// The number it had in the clip when it started.
        index: usize,
        /// The pitch it started with.
        pitch: f32,
    },
}

/// A note that started and has not ended.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Sounding {
    /// Its number in the clip.
    index: usize,
    /// Its pitch. No two notes that sound have the same one.
    pitch: f32,
    /// When it ends, in beats.
    end: f64,
}

impl Sounding {
    /// A place in the list that no note is in.
    const NONE: Self = Self {
        index: 0,
        pitch: 0.0,
        end: 0.0,
    };
}

/// Plays a clip in a loop: it says which notes start and end on each frame, by
/// the rules of `docs/design/module-data.md`, Notes. It allocates only when it is
/// made.
///
/// A note that sounds keeps the end it got when it started, also when the clip
/// or the length of the loop changes. So no note is left on.
#[derive(Debug, PartialEq)]
pub struct NotePlayer {
    /// The notes that sound, in the order of their numbers, then empty places.
    sounding: Box<[Sounding]>,
    /// How many notes sound.
    count: usize,
    /// The position of the frame before, in beats, once there is one.
    position: Option<f64>,
}

impl NotePlayer {
    /// A player at the start of a clip.
    pub fn new() -> Self {
        Self {
            sounding: vec![Sounding::NONE; Notes::MAX_NOTES].into(),
            count: 0,
            position: None,
        }
    }

    /// Forgets the notes that sound, with no ends, and where the clip was.
    pub fn reset(&mut self) {
        self.count = 0;
        self.position = None;
    }

    /// Plays `clip` with a loop of `length` beats. A loop with no length plays
    /// no new notes. Borrow the player once for each block: that looks through
    /// the clip, and the frames with no event then cost little.
    pub fn with<'a>(&'a mut self, clip: &'a Notes, length: f64) -> Playing<'a> {
        Playing {
            next: f64::NEG_INFINITY,
            length: if length > 0.0 && length.is_finite() {
                length
            } else {
                0.0
            },
            player: self,
            clip,
        }
    }

    /// Takes the note at `place` in the list out of it.
    fn remove(&mut self, place: usize) -> Sounding {
        let removed = self.sounding[place];
        self.sounding.copy_within(place + 1..self.count, place);
        self.count -= 1;
        removed
    }

    /// Puts `note` into the list, after the ones with its number or a lower one.
    fn insert(&mut self, note: Sounding) {
        let place = self.sounding[..self.count].partition_point(|other| other.index <= note.index);
        self.sounding.copy_within(place..self.count, place + 1);
        self.sounding[place] = note;
        self.count += 1;
    }
}

impl Default for NotePlayer {
    fn default() -> Self {
        Self::new()
    }
}

impl Clone for NotePlayer {
    fn clone(&self) -> Self {
        let mut copy = Self::new();
        copy.clone_from(self);
        copy
    }

    /// Copies the state, with no allocation.
    fn clone_from(&mut self, other: &Self) {
        self.sounding.copy_from_slice(&other.sounding);
        (self.count, self.position) = (other.count, other.position);
    }
}

/// A [`NotePlayer`] with the clip it plays in a block.
#[derive(Debug)]
pub struct Playing<'a> {
    player: &'a mut NotePlayer,
    clip: &'a Notes,
    /// The length of the loop, in beats. 0 for none.
    length: f64,
    /// Nothing happens before this position.
    next: f64,
}

impl Playing<'_> {
    /// Goes on to `position`, in beats from the start of the first loop, and
    /// calls `event` with each event of that frame, in order: ends of notes that
    /// started on an earlier frame, starts, then ends of notes that started on
    /// this one. A position that is before the last one gives no events.
    ///
    /// `event` gives back whether a note that starts plays, such as by its
    /// chance. One that does not changes nothing. For an end, what it gives back
    /// is not used.
    pub fn go_to(&mut self, position: f64, mut event: impl FnMut(NoteEvent) -> bool) {
        let before = self.player.position;
        if before.is_some_and(|before| position <= before) || position.is_nan() {
            return;
        }
        self.player.position = Some(position);
        if position < self.next {
            return;
        }
        self.end(position, &mut event);
        for (index, &note) in self.clip.notes().iter().enumerate() {
            let Some(number) = self.start_of(&note, before, position) else {
                continue;
            };
            if !event(NoteEvent::Start { index, note }) {
                continue;
            }
            let length = f64::from(note.length);
            let end = if length < self.length {
                start_at(number, self.length, &note) + length
            } else {
                // Its own next start, so it is struck again in each loop.
                start_at(number + 1.0, self.length, &note)
            };
            let pitch = note.pitch;
            if let Some(Sounding { index, pitch, .. }) = self.begin(Sounding { index, pitch, end }) {
                event(NoteEvent::End { index, pitch });
            }
        }
        self.end(position, &mut event);
        self.next = self.next_after(position);
    }

    /// Which loop the last start of `note` at or before `position` is in: below
    /// 0 for none. The start times themselves decide, not a rounded division.
    fn loop_of(&self, note: &Note, position: f64) -> f64 {
        let mut number = ((position - f64::from(note.start)) / self.length).floor();
        if start_at(number, self.length, note) > position {
            number -= 1.0;
        } else if start_at(number + 1.0, self.length, note) <= position {
            number += 1.0;
        }
        number
    }

    /// Whether the loop holds `note`.
    fn holds(&self, note: &Note) -> bool {
        f64::from(note.start) < self.length
    }

    /// The loop in which `note` starts after `before`, and at `position` at the
    /// latest. `None` when it does not start. On the first frame, only at `position` itself.
    fn start_of(&self, note: &Note, before: Option<f64>, position: f64) -> Option<f64> {
        if !self.holds(note) {
            return None;
        }
        let number = self.loop_of(note, position);
        let start = start_at(number, self.length, note);
        let is_new = before.map_or(start == position, |before| start > before);
        (number >= 0.0 && is_new).then_some(number)
    }

    /// The ends at `position` of notes that sound, in the order of their numbers.
    fn end(&mut self, position: f64, event: &mut impl FnMut(NoteEvent) -> bool) {
        let mut place = 0;
        while place < self.player.count {
            if self.player.sounding[place].end > position {
                place += 1;
                continue;
            }
            let Sounding { index, pitch, .. } = self.player.remove(place);
            event(NoteEvent::End { index, pitch });
        }
    }

    /// Adds a note that starts. A note that sounds with the same pitch is the
    /// same voice, so its end does nothing from now on. Gives back a note that
    /// has to end to make room: notes of clips that were swapped out can be in
    /// the list too.
    fn begin(&mut self, note: Sounding) -> Option<Sounding> {
        let player = &mut *self.player;
        let same = player.sounding[..player.count]
            .iter()
            .position(|other| other.pitch == note.pitch);
        if let Some(place) = same {
            player.remove(place);
        }
        let full = player.count == player.sounding.len();
        let removed = full.then(|| player.remove(0));
        player.insert(note);
        removed
    }

    /// The first position after `position` where something happens.
    fn next_after(&self, position: f64) -> f64 {
        let ends = self.player.sounding[..self.player.count].iter().map(|note| note.end);
        let starts = self.clip.notes().iter().filter(|note| self.holds(note));
        let starts = starts.map(|note| {
            let number = self.loop_of(note, position).max(-1.0);
            start_at(number + 1.0, self.length, note)
        });
        ends.chain(starts).fold(f64::INFINITY, f64::min)
    }
}

/// When `note` starts in loop `number`.
fn start_at(number: f64, length: f64, note: &Note) -> f64 {
    number * length + f64::from(note.start)
}

#[cfg(test)]
mod tests;
