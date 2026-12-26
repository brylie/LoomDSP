//! Note Variation's picture: a run of keys, and what the first draws after a
//! reset make of each.

use super::{Change, MAX_DELAY, VARIATION, VARIATION_STREAMS, Variation};
use crate::fx::time_text::time_text;
use crate::note::picture::{EXAMPLE_PITCH, EXAMPLE_VELOCITY, example};
use crate::pitch::step_pitch;
use crate::rand::seed_from;
use kudelma_core::{
    FaceDraw, FaceKind, FaceSpec, Handle, NoteBar, NotePicture, NotePlace, NoteRun, NoteWords, NotesDraw, NotesInput,
    percent_text,
};

/// How many notes the example run has.
pub const RUN: u64 = 8;

/// The shortest run, in seconds.
const SHORTEST_RUN: f64 = 0.25;

/// The fewest scale steps that the pitch axis holds each way.
const LEAST_REACH: i32 = 3;

/// The run, and what voice 1's first draws make of each of its notes. A key
/// is down for half of its slot, and a slot is at least twice Delay, so a
/// late note ends before the next key goes down. A drag holds the slots, and
/// then a note may run past its own.
pub fn variation_picture(input: &NotesInput<'_>) -> NotePicture {
    let value = |index: usize| input.value(&VARIATION.params[index], index);
    let amounts = Variation::AMOUNTS.map(value);
    let [_, delay, _, steps] = amounts;
    let latest = input.frames(f64::from(delay.min(MAX_DELAY)));
    let span = input
        .held
        .unwrap_or_else(|| input.span(input.frames(SHORTEST_RUN).max(latest * 2 * RUN)));
    let keys: Vec<NoteBar> = (0..RUN)
        .map(|n| NoteBar {
            start: span * n / RUN,
            end: Some(span * n / RUN + span / (2 * RUN)),
            pitch: EXAMPLE_PITCH,
            velocity: EXAMPLE_VELOCITY,
        })
        .collect();

    let scale = input.scale(value(Variation::SCALE) >= 0.5);
    let moved = |steps: i32| step_pitch(input.tuning, scale, f64::from(EXAMPLE_PITCH), steps) as f32;
    let seed = seed_from(value(Variation::SEED));
    let mut streams: [_; 4] = std::array::from_fn(|lane| VARIATION_STREAMS.rng(seed, 0, lane as u32));
    let notes: Vec<Option<NoteBar>> = keys
        .iter()
        .map(|key| {
            // Every key draws, whether or not it plays, as in `process`.
            let draws = streams.each_mut().map(|stream| stream.draw());
            let change = Change::new(draws, amounts, input.sample_rate);
            change.plays.then(|| NoteBar {
                start: key.start + change.delay,
                end: key.end.map(|end| end + change.delay),
                pitch: moved(change.step),
                velocity: key.velocity * change.factor,
            })
        })
        .collect();

    // As far down as up, so the pitch played is in the middle in any scale.
    let steps = (steps.round() as i32).max(LEAST_REACH);
    let reach = (moved(steps) - EXAMPLE_PITCH).max(EXAMPLE_PITCH - moved(-steps));
    NotePicture {
        handle: Some(NotePlace {
            at: latest,
            pitch: EXAMPLE_PITCH,
        }),
        notes_in: keys,
        run: Some(NoteRun {
            lowest: EXAMPLE_PITCH - reach,
            highest: EXAMPLE_PITCH + reach,
            levels: notes.iter().map(|note| note.map(|note| note.velocity)).collect(),
        }),
        steps: None,
        notes_out: notes.into_iter().flatten().collect(),
        span,
        goes_on: false,
    }
}

/// "Note Variation. Plays 60% of notes, up to 100 ms late, up to 3 scale
/// steps away. 5 of 8 example notes play.", with only what changes something.
fn variation_words(input: &NotesInput<'_>, picture: &NotePicture) -> NoteWords {
    let value = |index: usize| input.value(&VARIATION.params[index], index);
    let [chance, delay, velocity, steps] = Variation::AMOUNTS.map(value);
    let played = picture.notes_out.len();
    let all = picture.notes_in.len();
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
    let mut line = format!("Note Variation. {}.", changes.join(", "));
    if chance < 1.0 {
        line.push_str(&format!(" {played} of {all} example notes play."));
    }
    NoteWords {
        line,
        readout: example(&format!("{played} of {all} notes play")),
    }
}

/// Note Variation's face: the run, with Delay's handle at the latest place
/// where the first note may start.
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
        readout: 0,
        lifted: true,
    }),
};
