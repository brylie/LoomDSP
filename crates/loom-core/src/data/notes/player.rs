//! Which notes of a clip start and end on each frame. Why in this order:
//! `docs/learn/notes-and-chords.md`.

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

/// Where a player is.
#[derive(Debug, Clone, Copy)]
enum Place {
    /// No frame was played yet.
    New,
    /// The frame before was here: what starts here was played.
    After(f64),
    /// The player jumped here: what starts here is not played yet.
    At(f64),
}

/// Plays a clip in a loop: it says which notes start and end on each frame, by
/// the rules of `docs/design/module-data.md`, Notes. It allocates only when it is
/// made or cloned, so a module that holds one and copies its state on the audio
/// thread copies it with [`Clone::clone_from`], and does not derive `Clone`.
///
/// A note that sounds keeps the end it got when it started, also when the clip
/// or the length of the loop changes. It ends then, or earlier when the player
/// jumps, goes back, or has to make room. So no note is left on, unless
/// [`NotePlayer::reset`] forgets it.
#[derive(Debug)]
pub struct NotePlayer {
    /// The notes that sound, in the order of their numbers, then empty places.
    sounding: Box<[Sounding]>,
    /// How many notes sound.
    count: usize,
    place: Place,
    /// Going on to a position before this one does nothing, as long as the clip
    /// and the loop are those of `checked`.
    next: f64,
    /// The mark of the clip and the length of the loop that `next` is for.
    checked: (u64, f64),
}

impl NotePlayer {
    /// The shortest loop that plays, in beats.
    pub const SHORTEST_LOOP: f64 = 1.0e-6;

    /// A player that has played no frame.
    pub fn new() -> Self {
        Self {
            sounding: vec![Sounding::NONE; Notes::MAX_NOTES].into(),
            count: 0,
            place: Place::New,
            next: f64::NEG_INFINITY,
            checked: (0, 0.0),
        }
    }

    /// Forgets where the clip was, and the notes that sound, with no ends: the
    /// module must have silenced its outputs itself.
    pub fn reset(&mut self) {
        self.count = 0;
        self.place = Place::New;
        self.next = f64::NEG_INFINITY;
    }

    /// Plays `clip` with a loop of `length` beats, for a block or a frame. A loop
    /// shorter than [`NotePlayer::SHORTEST_LOOP`], or with no end, plays no new
    /// notes. The player looks through the clip only when the clip or the length
    /// is another one, and on frames that have events.
    pub fn with<'a>(&'a mut self, clip: &'a Notes, length: f64) -> Playing<'a> {
        let length = if length >= Self::SHORTEST_LOOP && length.is_finite() {
            length
        } else {
            0.0
        };
        let checked = (clip.mark.0, length);
        if self.checked != checked {
            self.checked = checked;
            self.next = f64::NEG_INFINITY;
        }
        Playing {
            player: self,
            clip,
            length,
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
        (self.count, self.place) = (other.count, other.place);
        (self.next, self.checked) = (other.next, other.checked);
    }
}

/// A [`NotePlayer`] with the clip it plays in a block.
#[derive(Debug)]
pub struct Playing<'a> {
    player: &'a mut NotePlayer,
    clip: &'a Notes,
    /// The length of the loop, in beats. 0 for none.
    length: f64,
}

impl Playing<'_> {
    /// Goes to `position`, in beats from the start of the first loop, where play
    /// goes on from: it ends every note that sounds, and calls `event` for each.
    /// The next [`Playing::go_to`], on this frame or a later one, starts the notes
    /// from exactly `position` on. So when play starts at a beat between two
    /// frames, jump to the beat, then go to the frame's position. Work out the
    /// beat of a note as the player does, as the number of the loop times the
    /// loop's length plus the note's start: rounded another way, it can fall just
    /// after the start, as 2.1 does after 3 loops of 0.7 beats. A position that is
    /// not finite is ignored. What `event` gives back is not used.
    pub fn jump_to(&mut self, position: f64, mut event: impl FnMut(NoteEvent) -> bool) {
        if !position.is_finite() {
            return;
        }
        self.end(f64::INFINITY, &mut event);
        self.player.place = Place::At(position);
        self.player.next = f64::NEG_INFINITY;
    }

    /// Goes on to `position`, in beats from the start of the first loop, and
    /// calls `event` with each event of that frame, in order: ends of notes that
    /// started on an earlier frame, starts, then ends of notes that started on
    /// this one. Each note on the way starts once, however far it is. A position
    /// before the last one ends every note that sounds and starts none, and the
    /// player goes on from there. One that is not finite is ignored. The first
    /// frame of a player that did not jump starts only notes right there.
    ///
    /// `event` gives back whether a note that starts plays, such as by its
    /// chance. One that does not changes nothing. For an end, what it gives back
    /// is not used. When [`Notes::MAX_NOTES`] notes sound, the one that would end
    /// first ends before another is offered.
    pub fn go_to(&mut self, position: f64, mut event: impl FnMut(NoteEvent) -> bool) {
        if !position.is_finite() {
            return;
        }
        let before = self.player.place;
        self.player.place = Place::After(position);
        match before {
            Place::After(before) if position == before => return,
            Place::After(before) | Place::At(before) if position < before => {
                self.end(f64::INFINITY, &mut event);
                self.player.next = f64::NEG_INFINITY;
                return;
            }
            _ if position < self.player.next => return,
            _ => {}
        }
        self.end(position, &mut event);
        for (index, &note) in self.clip.notes().iter().enumerate() {
            let Some(number) = self.start_of(&note, before, position) else {
                continue;
            };
            let pitch = note.pitch;
            if let Some(Sounding { index, pitch, .. }) = self.make_room(pitch) {
                event(NoteEvent::End { index, pitch });
            }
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
            self.begin(Sounding { index, pitch, end });
        }
        self.end(position, &mut event);
        self.player.next = self.next_after(position);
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

    /// The loop in which `note` starts on the way from `before` to `position`.
    /// `None` when it does not start.
    fn start_of(&self, note: &Note, before: Place, position: f64) -> Option<f64> {
        if !self.holds(note) {
            return None;
        }
        let number = self.loop_of(note, position);
        let start = start_at(number, self.length, note);
        let is_new = match before {
            Place::New => start == position,
            Place::After(before) => start > before,
            Place::At(from) => start >= from,
        };
        // A position so far on that its loop has no exact number plays nothing.
        (number >= 0.0 && is_new && start <= position).then_some(number)
    }

    /// The ends at `position` of notes that sound, in the order of their numbers.
    fn end(&mut self, position: f64, event: &mut impl FnMut(NoteEvent) -> bool) {
        let mut kept = 0;
        for place in 0..self.player.count {
            let note = self.player.sounding[place];
            if note.end <= position {
                let Sounding { index, pitch, .. } = note;
                event(NoteEvent::End { index, pitch });
            } else {
                self.player.sounding[kept] = note;
                kept += 1;
            }
        }
        self.player.count = kept;
    }

    /// Takes the note that would end first out of a full list, when a note of
    /// `pitch` needs a place of its own. Notes of clips that were swapped out can
    /// be in the list too, so it can be full.
    fn make_room(&mut self, pitch: f32) -> Option<Sounding> {
        let player = &mut *self.player;
        if player.count < player.sounding.len() || player.sounding.iter().any(|other| other.pitch == pitch) {
            return None;
        }
        let ends = player.sounding.iter().enumerate();
        let (place, _) = ends.min_by(|(_, a), (_, b)| a.end.total_cmp(&b.end))?;
        Some(player.remove(place))
    }

    /// Adds a note that starts, which there is room for. A note that sounds with
    /// the same pitch is the same voice, so its end does nothing from now on.
    fn begin(&mut self, note: Sounding) {
        let player = &mut *self.player;
        let same = player.sounding[..player.count]
            .iter()
            .position(|other| other.pitch == note.pitch);
        if let Some(place) = same {
            player.remove(place);
        }
        player.insert(note);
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
