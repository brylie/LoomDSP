//! Stutter's face: the slice it caught, on the slice form of the time trace
//! (`docs/design/module-faces.md`, The slice form).

use super::{BufferRepeat, LONGEST, SPLICE_SECONDS};
use crate::clock::{rate_beats, rate_index};
use kudelma_core::{FaceDraw, FaceKind, FaceSpec, Handle, SliceDraw, Tempo};

/// The display value that is 1 while the picture moves.
pub(super) const MOVING: &str = "picture_moves";

/// How long a slice is asked to be, in seconds, before any limit: Length,
/// or the note at the tempo. The sound and the face both take it from here.
#[inline]
pub(super) fn asked_seconds(notes: bool, length: f32, note: f32, tempo: Tempo) -> f32 {
    if notes {
        let beats = rate_beats(rate_index(note), tempo.quarters_per_bar);
        (beats * (60.0 / tempo.bpm)) as f32
    } else {
        length
    }
}

/// How long the next slice will be, in seconds, two splices to 4 s
/// (buffer-repeat.md, rule 1).
pub(super) fn slice_seconds(params: &[f32], tempo: Tempo) -> f32 {
    let notes = params[BufferRepeat::TIME_MODE] >= 0.5;
    let asked = asked_seconds(notes, params[BufferRepeat::LENGTH], params[BufferRepeat::NOTE], tempo);
    asked.clamp(2.0 * SPLICE_SECONDS, LONGEST)
}

/// Which way the slice goes round.
fn direction(params: &[f32]) -> &'static str {
    if params[BufferRepeat::REVERSE] >= 0.5 {
        "Repeats backwards."
    } else {
        "Repeats forwards."
    }
}

/// The face: its handle is the end of the bracket, Length in Seconds and
/// Note length in Notes.
pub(super) static STUTTER_FACE: FaceSpec = FaceSpec {
    kind: FaceKind::Slice,
    handles: &[Handle::along("length"), Handle::along("note")],
    reads: &[MOVING],
    mode: None,
    draws: FaceDraw::Slice(SliceDraw {
        seconds: slice_seconds,
        spoken: direction,
        moving: MOVING,
    }),
};
