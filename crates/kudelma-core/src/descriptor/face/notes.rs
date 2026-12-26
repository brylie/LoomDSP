//! What a note picture is worked out from and what it holds
//! (module-faces.md, The note picture): the notes that go into a module, and
//! the notes that come out of them.
//!
//! A module works out its own picture from the functions its `process` runs,
//! so the picture is the sound. The functions run on the control thread and
//! may allocate. They count time in frames, as the modules do.

use super::{ChoicePlace, Tempo};
use crate::ParamSpec;
use crate::scale::{Scale, Tuning};

/// The spans a note picture's time axis can have, in seconds.
pub const NOTE_SPANS: [f64; 7] = [0.1, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0];

/// What a note picture face needs from its module.
#[derive(Debug, Clone, Copy)]
pub struct NotesDraw {
    /// The picture, from the module's settings and what it reads of the
    /// patch.
    pub picture: fn(&NotesInput<'_>) -> NotePicture,
    /// What the face says and writes about that picture.
    pub words: fn(&NotesInput<'_>, &NotePicture) -> NoteWords,
    /// Where each choice of a choice handle sits, for a face whose handle
    /// twins a choice, as Note Repeat's Note does.
    pub choice_place: Option<ChoicePlace>,
    /// The data slot of the module's own scale, on a module that has one.
    pub own_scale: Option<&'static str>,
    /// True to give the key a row of its own above the note, with no pitch
    /// axis, on a module that changes only how long a note lasts.
    pub rows: bool,
    /// How many words the module's read-out has, for a picture that draws
    /// what the module holds now (telemetry.md, Module read-outs). 0 for one
    /// worked out from the settings alone.
    pub readout: usize,
    /// True to lift the handle off its point, on a module whose notes can be
    /// too short to show beside it.
    pub lifted: bool,
}

/// What a note picture is worked out from: the module's settings, and what
/// it reads of the patch around it.
#[derive(Debug, Clone, Copy)]
pub struct NotesInput<'a> {
    /// The module's parameters, in the descriptor's order.
    pub params: &'a [f32],
    /// The tempo and the bar, which a note length is timed by.
    pub tempo: Tempo,
    /// The patch's tuning.
    pub tuning: &'a Tuning,
    /// The patch's active scale.
    pub patch_scale: Scale,
    /// The module's own scale, used when its `scale` setting says so.
    pub own_scale: Scale,
    /// Frames a second.
    pub sample_rate: f32,
    /// How long the time axis is while a drag holds it, in frames. A picture
    /// that spaces its notes along its span keeps them in place with it.
    pub held: Option<u64>,
    /// The module's read-out, on a module whose picture draws one. Empty
    /// before it has reported.
    pub readout: &'a [u32],
}

impl NotesInput<'_> {
    /// Parameter `index`, which `spec` describes, inside its range. A value
    /// that is not a number reads as the default.
    pub fn value(&self, spec: &ParamSpec, index: usize) -> f32 {
        let value = self.params[index];
        if value.is_finite() {
            spec.clamp(value)
        } else {
            spec.default
        }
    }

    /// The scale that steps are counted in: the module's `own` one, or the
    /// patch's.
    pub fn scale(&self, own: bool) -> Scale {
        let scale = if own { self.own_scale } else { self.patch_scale };
        scale.fit(self.tuning.count())
    }

    /// `seconds` as whole frames.
    pub fn frames(&self, seconds: f64) -> u64 {
        (seconds * f64::from(self.sample_rate)).round() as u64
    }

    /// `frames` in seconds.
    pub fn seconds(&self, frames: u64) -> f32 {
        (frames as f64 / f64::from(self.sample_rate)) as f32
    }

    /// The shortest of [`NOTE_SPANS`] that holds `frames`, in frames, or the
    /// longest one.
    pub fn span(&self, frames: u64) -> u64 {
        let spans = NOTE_SPANS.map(|seconds| self.frames(seconds));
        spans
            .into_iter()
            .find(|&span| span >= frames)
            .unwrap_or(spans[NOTE_SPANS.len() - 1])
    }

    /// Where keys that stay down for the whole picture come up, on a picture
    /// that would span `span` by itself. While a drag holds a longer axis
    /// they stay down to its end, so the picture never stops short of it.
    pub fn keys_end(&self, span: u64) -> u64 {
        self.held.map_or(span, |held| held.max(span))
    }
}

/// One note of a note picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoteBar {
    /// The frame it starts on, from 0 where the example key goes down.
    pub start: u64,
    /// The frame it ends on. `None` for a note that has no end.
    pub end: Option<u64>,
    /// Its pitch, 0.1 per octave.
    pub pitch: f32,
    /// Its velocity, 0 to 1.
    pub velocity: f32,
}

/// A run of example notes, each changed on its own: what became of each, for
/// a module that treats every note differently.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NoteRun {
    /// The pitch at the bottom of the axis.
    pub lowest: f32,
    /// The pitch at the top of the axis.
    pub highest: f32,
    /// The velocity that comes out for each note that goes in, in their
    /// order. `None` for a note that stays silent.
    pub levels: Vec<Option<f32>>,
}

/// The steps of a picture whose axis counts steps and not time.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NoteSteps {
    /// Where the line between the keys and the steps stands, on the picture's
    /// own axis.
    pub divide: u64,
    /// The step that plays now, by its place in the notes that come out.
    pub now: Option<usize>,
}

/// Where a note picture's handle stands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NotePlace {
    /// The frame it is at.
    pub at: u64,
    /// The pitch it is at.
    pub pitch: f32,
}

/// What a module does to its example notes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NotePicture {
    /// The notes that go in.
    pub notes_in: Vec<NoteBar>,
    /// The notes that come out, in the order they start.
    pub notes_out: Vec<NoteBar>,
    /// What became of each note that goes in, where they are a run.
    pub run: Option<NoteRun>,
    /// Its steps, where the axis counts steps. Its places are then parts of a
    /// step and not frames.
    pub steps: Option<NoteSteps>,
    /// Where the handle shown now stands. A module with a handle for each
    /// mode shows one at a time. `None` where the settings leave nothing to
    /// drag.
    pub handle: Option<NotePlace>,
    /// How long the time axis is, in frames.
    pub span: u64,
    /// True when more notes follow past the span for as long as the key is
    /// down.
    pub goes_on: bool,
}

/// What a note picture says.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NoteWords {
    /// Its spoken line: the module's name first, then sentences.
    pub line: String,
    /// The few words under the picture.
    pub readout: String,
}

#[cfg(test)]
mod tests;
