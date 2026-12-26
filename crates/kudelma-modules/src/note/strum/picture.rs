//! Strum's picture: the example chord struck at once, and its notes spread
//! by Time in the order of Direction.

use super::{Direction, STRUM, STRUM_STREAMS, Strum, order_chord, start_delay};
use crate::fx::time_text::time_text;
use crate::note::picture::{EXAMPLE_CHORD, EXAMPLE_VELOCITY, example};
use crate::rand::seed_from;
use kudelma_core::{
    FaceDraw, FaceKind, FaceSpec, Handle, NoteBar, NotePicture, NotePlace, NoteWords, NotesDraw, NotesInput,
};

/// The first chord after a reset: Alternate goes up, and Random takes its
/// first order from Seed. The keys stay down for the whole span, which holds
/// one Time for each note, so the last note has room to sound.
pub fn strum_picture(input: &NotesInput<'_>) -> NotePicture {
    let value = |index: usize| STRUM.params[index].clamp(input.params[index]);
    let time = value(Strum::TIME);
    let direction = Direction::from_value(value(Strum::DIRECTION));
    let mut rng = STRUM_STREAMS.rng(seed_from(value(Strum::SEED)), 0, 0);
    let mut chord: [usize; EXAMPLE_CHORD.len()] = std::array::from_fn(|note| note);
    order_chord(
        &mut chord,
        |note| EXAMPLE_CHORD[note],
        direction == Direction::Down,
        (direction == Direction::Random).then_some(&mut rng),
    );
    let span = input.span(start_delay(time, chord.len(), input.sample_rate));
    let end = input.keys_end(span);
    let bar = |note: usize, start: u64| NoteBar {
        start,
        end: Some(end),
        pitch: EXAMPLE_CHORD[note],
        velocity: EXAMPLE_VELOCITY,
    };
    NotePicture {
        handle: Some(NotePlace {
            at: start_delay(time, 1, input.sample_rate),
            pitch: EXAMPLE_CHORD[chord[1]],
        }),
        notes_in: (0..chord.len()).map(|note| bar(note, 0)).collect(),
        notes_out: chord
            .iter()
            .enumerate()
            .map(|(place, &note)| bar(note, start_delay(time, place, input.sample_rate)))
            .collect(),
        run: None,
        steps: None,
        span,
        goes_on: false,
    }
}

/// "Strum, Up. 30 ms between notes.", and in Random that the order comes from
/// the seed.
fn strum_words(input: &NotesInput<'_>, picture: &NotePicture) -> NoteWords {
    let value = |index: usize| input.value(&STRUM.params[index], index);
    let direction = STRUM.params[Strum::DIRECTION]
        .choice_name(value(Strum::DIRECTION))
        .unwrap_or_default();
    let time = time_text(value(Strum::TIME));
    let mut line = format!("Strum, {direction}. {time} between notes.");
    if Direction::from_value(value(Strum::DIRECTION)) == Direction::Random {
        line.push_str(" Random, seeded.");
    }
    NoteWords {
        line,
        readout: example(&format!("{} notes", picture.notes_out.len())),
    }
}

/// Strum's face: its example chord, and Time at the start of the second
/// note.
pub(super) static STRUM_FACE: FaceSpec = FaceSpec {
    kind: FaceKind::Notes,
    handles: &[Handle::along("time")],
    reads: &[],
    mode: Some("direction"),
    draws: FaceDraw::Notes(NotesDraw {
        picture: strum_picture,
        words: strum_words,
        choice_place: None,
        own_scale: None,
        rows: false,
        readout: 0,
        lifted: false,
    }),
};
