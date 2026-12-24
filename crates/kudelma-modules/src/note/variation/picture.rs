//! Note Variation's picture: one key, the box of places where its note may
//! land, and the first note after a reset.

use super::{Change, MAX_DELAY, VARIATION, VARIATION_STREAMS, Variation};
use crate::fx::time_text::time_text;
use crate::note::picture::{EXAMPLE_KEY, EXAMPLE_PITCH, EXAMPLE_VELOCITY, example};
use crate::pitch::step_pitch;
use crate::rand::seed_from;
use kudelma_core::{
    FaceDraw, FaceKind, FaceSpec, Handle, NoteBar, NoteBox, NotePicture, NotePlace, NoteWords, NotesDraw, NotesInput,
    percent_text,
};

/// The box, and the note that voice 1's first draws give. The note is drawn
/// whether or not Chance lets it play, since Chance has no mark.
pub fn variation_picture(input: &NotesInput<'_>) -> NotePicture {
    let value = |index: usize| input.value(&VARIATION.params[index], index);
    let amounts = Variation::AMOUNTS.map(value);
    let [_, delay, _, steps] = amounts;
    let seed = seed_from(value(Variation::SEED));
    let draws = std::array::from_fn(|lane| VARIATION_STREAMS.rng(seed, 0, lane as u32).draw());
    let change = Change::new(draws, amounts, input.sample_rate);
    let scale = input.scale(value(Variation::SCALE) >= 0.5);
    let moved = |steps: i32| step_pitch(input.tuning, scale, f64::from(EXAMPLE_PITCH), steps) as f32;
    let key = input.frames(EXAMPLE_KEY);
    let latest = input.frames(f64::from(delay.min(MAX_DELAY)));
    let steps = steps.round() as i32;
    NotePicture {
        handle: Some(NotePlace {
            at: latest,
            pitch: EXAMPLE_PITCH,
        }),
        notes_in: vec![NoteBar {
            start: 0,
            end: Some(key),
            pitch: EXAMPLE_PITCH,
            velocity: EXAMPLE_VELOCITY,
        }],
        notes_out: vec![NoteBar {
            start: change.delay,
            end: Some(key + change.delay),
            pitch: moved(change.step),
            velocity: EXAMPLE_VELOCITY * change.factor,
        }],
        landing: Some(NoteBox {
            latest,
            lowest: moved(-steps),
            highest: moved(steps),
        }),
        span: input.span(key + latest),
        goes_on: false,
    }
}

/// "Note Variation. Plays 80% of notes, up to 100 ms late, up to 2 scale
/// steps away.", with only what changes something.
fn variation_words(input: &NotesInput<'_>, _: &NotePicture) -> NoteWords {
    let value = |index: usize| input.value(&VARIATION.params[index], index);
    let [chance, delay, velocity, steps] = Variation::AMOUNTS.map(value);
    let mut changes = vec![if chance >= 1.0 {
        "Plays every note".to_string()
    } else {
        format!("Plays {} of notes", percent_text(chance))
    }];
    if delay > 0.0 {
        changes.push(format!("up to {} late", time_text(delay)));
    }
    if velocity > 0.0 {
        changes.push(format!("up to {} softer", percent_text(velocity)));
    }
    if steps > 0.0 {
        let unit = if steps == 1.0 { "step" } else { "steps" };
        changes.push(format!("up to {steps} scale {unit} away"));
    }
    NoteWords {
        line: format!("Note Variation. {}.", changes.join(", ")),
        readout: example(&if delay > 0.0 || steps > 0.0 {
            "lands in the box".to_string()
        } else if velocity > 0.0 {
            format!("up to {} softer", percent_text(velocity))
        } else {
            "lands as played".to_string()
        }),
    }
}

/// Note Variation's face: the box where a note may land, and Delay at its
/// right edge.
pub(super) static VARIATION_FACE: FaceSpec = FaceSpec {
    kind: FaceKind::Notes,
    handles: &[Handle::along("delay")],
    reads: &[],
    mode: None,
    draws: FaceDraw::Notes(NotesDraw {
        picture: variation_picture,
        words: variation_words,
        choice_place: None,
        own_scale: Some("scale"),
        rows: false,
    }),
};
