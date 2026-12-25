//! Note Hold's picture: one key, and how long its note lasts.

use super::{HOLD, Hold, LengthMode, scaled_length, set_length};
use crate::clock::{NOTE_LENGTHS, rate_index, rate_seconds};
use crate::fx::time_text::time_text;
use crate::note::picture::{EXAMPLE_KEY, EXAMPLE_PITCH, EXAMPLE_VELOCITY, example};
use kudelma_core::{
    FaceDraw, FaceKind, FaceSpec, Handle, NoteBar, NotePicture, NotePlace, NoteWords, NotesDraw, NotesInput, Tempo,
};

/// One key and its note. With Latch on the note has no end, since it sounds
/// until the next key.
pub fn hold_picture(input: &NotesInput<'_>) -> NotePicture {
    let value = |index: usize| input.value(&HOLD.params[index], index);
    let mode = LengthMode::from_value(value(Hold::LENGTH_MODE));
    let key = input.frames(EXAMPLE_KEY);
    let factor = if mode == LengthMode::Scaled {
        f64::from(value(Hold::FACTOR))
    } else {
        1.0
    };
    let length = set_length(
        mode,
        value(Hold::LENGTH),
        value(Hold::NOTE),
        input.tempo,
        input.sample_rate,
    )
    .unwrap_or_else(|| scaled_length(key, factor));
    let bar = |end: Option<u64>| NoteBar {
        start: 0,
        end,
        pitch: EXAMPLE_PITCH,
        velocity: EXAMPLE_VELOCITY,
    };
    let latched = value(Hold::LATCH) >= 0.5;
    NotePicture {
        // The end of the note is where the setting puts it, so there is
        // nothing to drag where the key or the next key ends it.
        handle: (!latched && mode != LengthMode::FromInput).then_some(NotePlace {
            at: length,
            pitch: EXAMPLE_PITCH,
        }),
        notes_in: vec![bar(Some(key))],
        notes_out: vec![bar((!latched).then_some(length))],
        run: None,
        steps: None,
        // Longer than the key, so its name has room after it.
        span: input.span(length.max(key + 1)),
        goes_on: false,
    }
}

/// "Note Hold, Scaled. Each note lasts 3 times its key.", and with Latch on
/// that a note lasts until the next key.
fn hold_words(input: &NotesInput<'_>, picture: &NotePicture) -> NoteWords {
    let value = |index: usize| input.value(&HOLD.params[index], index);
    let mode = LengthMode::from_value(value(Hold::LENGTH_MODE));
    let lasts = match mode {
        LengthMode::FromInput => "as long as its key".to_string(),
        LengthMode::Seconds => time_text(value(Hold::LENGTH)),
        LengthMode::Notes => NOTE_LENGTHS[rate_index(value(Hold::NOTE))].to_string(),
        LengthMode::Scaled => format!("{} times its key", kudelma_core::number_text(value(Hold::FACTOR))),
    };
    let choice = HOLD.params[Hold::LENGTH_MODE]
        .choice_name(value(Hold::LENGTH_MODE))
        .unwrap_or_default();
    let latched = value(Hold::LATCH) >= 0.5;
    let line = if latched {
        format!("Note Hold, {choice}. Latched: each note lasts until the next key.")
    } else {
        format!("Note Hold, {choice}. Each note lasts {lasts}.")
    };
    let length = picture.notes_out[0].end.unwrap_or_default();
    let readout = if latched {
        "Latched".to_string()
    } else if mode == LengthMode::FromInput {
        "As played".to_string()
    } else {
        let key = time_text(EXAMPLE_KEY as f32);
        example(&format!("{key} in, {} out", time_text(input.seconds(length))))
    };
    NoteWords { line, readout }
}

/// Where Note's choice `index` ends the note: its own length at the tempo,
/// in seconds.
fn note_place(_: &[f32], tempo: Tempo, index: usize) -> f64 {
    rate_seconds(index.min(NOTE_LENGTHS.len() - 1), tempo.bpm, tempo.quarters_per_bar)
}

/// Note Hold's face: its key over its note, and the setting of the mode at
/// the note's end.
pub(super) static HOLD_FACE: FaceSpec = FaceSpec {
    kind: FaceKind::Notes,
    handles: &[Handle::along("length"), Handle::along("note"), Handle::along("factor")],
    reads: &[],
    mode: Some("length_mode"),
    draws: FaceDraw::Notes(NotesDraw {
        picture: hold_picture,
        words: hold_words,
        choice_place: Some(note_place),
        own_scale: None,
        rows: true,
        readout: 0,
        lifted: true,
    }),
};
