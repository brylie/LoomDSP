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
    /// Where it starts, in beats: where it ends when the clip plays backward.
    start: f64,
    /// Where it ends, in beats.
    end: f64,
    /// Whether a jump that is being made has found it on both sides.
    held: bool,
}

impl Sounding {
    /// A place in the list that no note is in.
    const NONE: Self = Self {
        index: 0,
        pitch: 0.0,
        start: 0.0,
        end: 0.0,
        held: false,
    };

    /// Whether it is over at `position`, for a player that moves `way`.
    fn is_over(&self, position: f64, way: Way) -> bool {
        match way {
            Way::Forward => self.end <= position,
            Way::Backward => self.start >= position,
        }
    }
}

/// The way a player moves along the clip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    /// Notes start at their start.
    Forward,
    /// Notes start at their end.
    Backward,
}

/// Where a player is.
#[derive(Debug, Clone, Copy)]
enum Place {
    /// No frame was played yet.
    New,
    /// The frame before was here, and the player came this way: what starts
    /// here was played.
    After(f64, Way),
    /// The player jumped here: the notes around this place sound, and what
    /// starts here is not played yet.
    At(f64),
}

/// Plays a clip in a loop: it says which notes start and end on each frame, by
/// the rules of `docs/design/module-data.md`, Notes. It allocates only when it is
/// made or cloned, so a module that holds one and copies its state on the audio
/// thread copies it with [`Clone::clone_from`], and does not derive `Clone`.
///
/// It plays forward and backward. Backward is the mirror of forward: a note
/// starts at its end and ends at its start.
///
/// A note that sounds keeps the start and the end it got when it started, also
/// when the clip or the length of the loop changes. It ends there, or earlier
/// when the player jumps or has to make room. So no note is left on, unless
/// [`NotePlayer::reset`] forgets it.
#[derive(Debug)]
pub struct NotePlayer {
    /// The notes that sound, in the order of their numbers, then empty places.
    sounding: Box<[Sounding]>,
    /// How many notes sound.
    count: usize,
    place: Place,
    /// Going to a position between these two does nothing, as long as the clip
    /// and the loop are those of `checked`.
    quiet: [f64; 2],
    /// The mark of the clip and the length of the loop that `quiet` is for.
    checked: (u64, f64),
}

/// No quiet stretch: every step looks through the clip.
const NOT_QUIET: [f64; 2] = [f64::INFINITY, f64::NEG_INFINITY];

impl NotePlayer {
    /// The shortest loop that plays, in beats.
    pub const SHORTEST_LOOP: f64 = 1.0e-6;

    /// A player that has played no frame.
    pub fn new() -> Self {
        Self {
            sounding: vec![Sounding::NONE; Notes::MAX_NOTES].into(),
            count: 0,
            place: Place::New,
            quiet: NOT_QUIET,
            checked: (0, 0.0),
        }
    }

    /// Forgets where the clip was, and the notes that sound, with no ends: the
    /// module must have silenced its outputs itself.
    pub fn reset(&mut self) {
        self.count = 0;
        self.place = Place::New;
        self.quiet = NOT_QUIET;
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
            self.quiet = NOT_QUIET;
        }
        Playing {
            player: self,
            clip,
            length,
        }
    }

    /// Where in the list the note of `pitch` is, if one sounds.
    fn find(&self, pitch: f32) -> Option<usize> {
        self.sounding[..self.count].iter().position(|note| note.pitch == pitch)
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
        (self.quiet, self.checked) = (other.quiet, other.checked);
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
    /// goes on from. It ends the notes that sound and starts each note that
    /// `position` is inside, for what is left of it, and calls `event` for each.
    /// A pitch that is held on both sides sounds on, with no event.
    /// `origin` is where the first loop that plays begins, and not the place of
    /// the jump. A note that started before it is from a loop that was never
    /// played, and stays silent: so a note that is held over the loop point does
    /// not sound at the first beginning.
    ///
    /// The next [`Playing::go_to`], on this frame or a later one, starts the notes
    /// from exactly `position` on. So when play starts at a beat between two
    /// frames, jump to the beat, then go to the frame's position. Work out the
    /// beat of a note as the player does, as the number of the loop times the
    /// loop's length plus the note's start: rounded another way, it can fall just
    /// after the start, as 2.1 does after 3 loops of 0.7 beats. A position that is
    /// not finite is ignored. `event` gives back whether a note that starts plays.
    pub fn jump_to(&mut self, position: f64, origin: f64, mut event: impl FnMut(NoteEvent) -> bool) {
        if !position.is_finite() {
            return;
        }
        for place in 0..self.player.count {
            self.player.sounding[place].held = false;
        }
        // First the pitches that sound on, so the ends come before the starts.
        for index in 0..self.clip.notes().len() {
            if let Some(note) = self.around(index, position, origin) {
                self.hold(note);
            }
        }
        self.end_if(|note| !note.held, &mut event);
        for (index, &note) in self.clip.notes().iter().enumerate() {
            let Some(inside) = self.around(index, position, origin) else {
                continue;
            };
            if !self.hold(inside) && event(NoteEvent::Start { index, note }) {
                self.player.insert(inside);
            }
        }
        self.player.place = Place::At(position);
        self.player.quiet = NOT_QUIET;
    }

    /// Ends every note that sounds, and calls `event` for each. The player then
    /// is as one that has played no frame.
    pub fn stop(&mut self, mut event: impl FnMut(NoteEvent) -> bool) {
        self.end_if(|_| true, &mut event);
        self.player.place = Place::New;
        self.player.quiet = NOT_QUIET;
    }

    /// Ends the notes that are over at `position`, and starts none: the next
    /// [`Playing::go_to`] starts those on the way too. For a module that waits
    /// before it starts a loop.
    pub fn end_to(&mut self, position: f64, mut event: impl FnMut(NoteEvent) -> bool) {
        let way = match self.player.place {
            Place::After(before, _) | Place::At(before) if position < before => Way::Backward,
            _ => Way::Forward,
        };
        self.end_if(|note| note.is_over(position, way), &mut event);
    }

    /// Goes on to `position`, in beats from the start of the first loop, and
    /// calls `event` with each event of that frame, in order: ends of notes that
    /// started on an earlier frame, starts, then ends of notes that started on
    /// this one. Each note on the way starts once, however far it is. A position
    /// before the last one plays the clip backward: a note starts at its end and
    /// ends at its start. A position that is not finite is ignored. The first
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
        let way = match before {
            Place::After(before, _) if position == before => return,
            Place::After(before, _) | Place::At(before) if position < before => Way::Backward,
            _ => Way::Forward,
        };
        self.player.place = Place::After(position, way);
        let [low, high] = self.player.quiet;
        if low < position && position < high {
            return;
        }
        self.end_if(|note| note.is_over(position, way), &mut event);
        for (index, &note) in self.clip.notes().iter().enumerate() {
            let Some((start, end)) = self.struck(&note, before, position, way) else {
                continue;
            };
            let pitch = note.pitch;
            if let Some(Sounding { index, pitch, .. }) = self.make_room(pitch, way) {
                event(NoteEvent::End { index, pitch });
            }
            if !event(NoteEvent::Start { index, note }) {
                continue;
            }
            self.begin(Sounding {
                index,
                pitch,
                start,
                end,
                held: false,
            });
        }
        self.end_if(|note| note.is_over(position, way), &mut event);
        self.player.quiet = self.quiet_around(position);
    }

    /// The number of the last loop in which `at` is at or before `position`.
    /// The times themselves decide, not a rounded division.
    fn last_loop(&self, position: f64, at: impl Fn(f64) -> f64) -> f64 {
        let number = ((position - at(0.0)) / self.length).floor();
        if at(number) > position {
            number - 1.0
        } else if at(number + 1.0) <= position {
            number + 1.0
        } else {
            number
        }
    }

    /// The number of the first loop in which `at` is at or after `position`.
    fn first_loop(&self, position: f64, at: impl Fn(f64) -> f64) -> f64 {
        let number = self.last_loop(position, &at);
        if at(number) == position { number } else { number + 1.0 }
    }

    /// When `note` starts in loop `number`.
    fn start_at(&self, note: &Note, number: f64) -> f64 {
        start_at(number, self.length, note)
    }

    /// When the `note` that starts in loop `number` ends.
    fn end_at(&self, note: &Note, number: f64) -> f64 {
        let length = f64::from(note.length);
        if length < self.length {
            self.start_at(note, number) + length
        } else {
            // Its own next start, so it is struck again in each loop.
            self.start_at(note, number + 1.0)
        }
    }

    /// Whether the loop holds `note`.
    fn holds(&self, note: &Note) -> bool {
        f64::from(note.start) < self.length
    }

    /// Note `index` where `position` is inside it, past its start and before its
    /// end, if it started at `origin` or later.
    fn around(&self, index: usize, position: f64, origin: f64) -> Option<Sounding> {
        let note = self.clip.notes().get(index).filter(|note| self.holds(note))?;
        let number = self.last_loop(position, |number| self.start_at(note, number));
        let (start, end) = (self.start_at(note, number), self.end_at(note, number));
        (origin <= start && start < position && position < end).then_some(Sounding {
            index,
            pitch: note.pitch,
            start,
            end,
            held: true,
        })
    }

    /// Hands the voice of a pitch that sounds to `note`, which has the same one.
    /// Of two notes around a place, the one that started last has it. False when
    /// the pitch does not sound.
    fn hold(&mut self, note: Sounding) -> bool {
        let Some(place) = self.player.find(note.pitch) else {
            return false;
        };
        let other = self.player.sounding[place];
        if !other.held || note.start > other.start {
            self.player.remove(place);
            self.player.insert(note);
        }
        true
    }

    /// Where `note` starts and ends when it is struck on the way from `before` to
    /// `position`. `None` when it is not.
    fn struck(&self, note: &Note, before: Place, position: f64, way: Way) -> Option<(f64, f64)> {
        if !self.holds(note) {
            return None;
        }
        // Where the player turns, it can stand on the edge of a note that it just
        // left, and goes back into it. A note with no length has no inside.
        let turned = |came: Way| came != way && note.length > 0.0;
        let (number, is_new) = match way {
            Way::Forward => {
                let number = self.last_loop(position, |number| self.start_at(note, number));
                let start = self.start_at(note, number);
                let is_new = match before {
                    Place::New => start == position,
                    Place::After(before, came) => start > before || (start == before && turned(came)),
                    Place::At(from) => start >= from,
                };
                (number, is_new && start <= position)
            }
            Way::Backward => {
                let number = self.first_loop(position, |number| self.end_at(note, number));
                let end = self.end_at(note, number);
                let is_new = match before {
                    Place::New => false,
                    Place::After(before, came) => end < before || (end == before && turned(came)),
                    Place::At(from) => end <= from,
                };
                (number, is_new && end >= position)
            }
        };
        // A position so far on that its loop has no exact number plays nothing.
        (is_new && number.is_finite()).then(|| (self.start_at(note, number), self.end_at(note, number)))
    }

    /// Ends the notes that sound and that `over` picks, in the order of their
    /// numbers.
    fn end_if(&mut self, over: impl Fn(&Sounding) -> bool, event: &mut impl FnMut(NoteEvent) -> bool) {
        let mut kept = 0;
        for place in 0..self.player.count {
            let note = self.player.sounding[place];
            if over(&note) {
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
    fn make_room(&mut self, pitch: f32, way: Way) -> Option<Sounding> {
        let player = &mut *self.player;
        if player.count < player.sounding.len() || player.find(pitch).is_some() {
            return None;
        }
        let ends = player.sounding.iter().enumerate();
        let (place, _) = ends.min_by(|(_, a), (_, b)| match way {
            Way::Forward => a.end.total_cmp(&b.end),
            Way::Backward => b.start.total_cmp(&a.start),
        })?;
        Some(player.remove(place))
    }

    /// Adds a note that starts, which there is room for. A note that sounds with
    /// the same pitch is the same voice, so its end does nothing from now on.
    fn begin(&mut self, note: Sounding) {
        if let Some(place) = self.player.find(note.pitch) {
            self.player.remove(place);
        }
        self.player.insert(note);
    }

    /// The nearest edges of notes on each side of `position`: between them, a
    /// step either way has no event. Every edge counts, also one where a step does
    /// nothing now, because another note took the voice: past it, a step back the
    /// other way would strike the note. On an edge, both are `position`.
    fn quiet_around(&self, position: f64) -> [f64; 2] {
        let sounding = &self.player.sounding[..self.player.count];
        let mut low = sounding.iter().map(|note| note.start).fold(f64::NEG_INFINITY, f64::max);
        let mut high = sounding.iter().map(|note| note.end).fold(f64::INFINITY, f64::min);
        for note in self.clip.notes().iter().filter(|note| self.holds(note)) {
            let start = |number| self.start_at(note, number);
            let end = |number| self.end_at(note, number);
            low = low
                .max(start(self.last_loop(position, start)))
                .max(end(self.last_loop(position, end)));
            high = high
                .min(start(self.first_loop(position, start)))
                .min(end(self.first_loop(position, end)));
        }
        [low, high]
    }
}

/// When `note` starts in loop `number`.
fn start_at(number: f64, length: f64, note: &Note) -> f64 {
    number * length + f64::from(note.start)
}

#[cfg(test)]
mod tests;
