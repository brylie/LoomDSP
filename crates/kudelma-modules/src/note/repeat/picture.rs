//! Note Repeat's picture: one key, its note, and the copies.

use super::{CopyStarts, Pattern, REPEAT, Repeat, Settings, roll_start};
use crate::clock::{NOTE_LENGTHS, rate_index, rate_seconds};
use crate::fx::time_text::time_text;
use crate::note::picture::{EXAMPLE_KEY, EXAMPLE_PITCH, EXAMPLE_VELOCITY};
use kudelma_core::{
    FaceDraw, FaceKind, FaceSpec, Handle, NoteBar, NotePicture, NotePlace, NoteWords, NotesDraw, NotesInput, Tempo,
    percent_text,
};
use kudelma_dsp::voice::{Note, NoteId};

/// How many gaps Roll's span holds.
const ROLL_GAPS: f64 = 4.0;

/// The most copies Roll draws. More than this many touch each other on any
/// face, so past it the picture takes every second one, or third, and looks
/// the same. Only a drag that holds a long axis gets there.
const MOST_COPIES: f64 = 128.0;

/// The note and its copies. Echo and Bounce play every repeat after a short
/// key. Roll plays while the key is down, so its key stays down for the whole
/// span, and its copies go on.
pub fn repeat_picture(input: &NotesInput<'_>) -> NotePicture {
    let value = |index: usize| input.value(&REPEAT.params[index], index);
    let pattern = Pattern::from_value(value(Repeat::PATTERN));
    let scale = input.scale(value(Repeat::SCALE) >= 0.5);
    let settings = Settings::new(value, input.tempo, input.sample_rate, scale);
    let note = Note {
        id: NoteId(0),
        pitch: EXAMPLE_PITCH,
        velocity: EXAMPLE_VELOCITY,
        pressure: 0.0,
        timbre: 0.0,
    };
    let bar = |note: Note, start: u64, length: u64| NoteBar {
        start,
        end: Some(start + length),
        pitch: note.pitch,
        velocity: note.velocity,
    };
    let copy = |number: u64, fades: bool| Repeat::copy_of(input.tuning, note, 0, number, &settings, fades);
    // Roll's first copy starts where Echo's does.
    let handle = Some(NotePlace {
        at: roll_start(settings.gap, 1),
        pitch: copy(1, true).pitch,
    });
    if pattern == Pattern::Roll {
        let span = input.span((settings.gap * ROLL_GAPS).round() as u64);
        let end = input.keys_end(span);
        let every = (end as f64 / settings.gap / MOST_COPIES).ceil().max(1.0) as u64;
        let copies = (0..)
            .map(|place| 1 + place * every)
            .map(|number| (number, roll_start(settings.gap, number)))
            .take_while(|&(_, start)| start < end)
            .map(|(number, start)| bar(copy(number, false), start, settings.length));
        return NotePicture {
            handle,
            notes_in: vec![bar(note, 0, end)],
            notes_out: std::iter::once(bar(note, 0, settings.length)).chain(copies).collect(),
            run: None,
            steps: None,
            span,
            goes_on: true,
        };
    }
    let key = input.frames(EXAMPLE_KEY);
    let mut notes_out = vec![bar(note, 0, key)];
    let starts = CopyStarts::new(settings.gap, pattern, value(Repeat::RATIO));
    for (number, start) in (1..=value(Repeat::REPEATS) as u64).zip(starts) {
        notes_out.push(bar(copy(number, true), start, settings.length));
    }
    let last = notes_out.iter().filter_map(|note| note.end).max().unwrap_or(key);
    NotePicture {
        handle,
        notes_in: vec![bar(note, 0, key)],
        notes_out,
        run: None,
        steps: None,
        span: input.span(last),
        goes_on: false,
    }
}

/// "Note Repeat, Echo. 4 repeats, 250 ms apart, each at 70% of the one
/// before.", and how far each repeat moves along the scale.
fn repeat_words(input: &NotesInput<'_>, picture: &NotePicture) -> NoteWords {
    let value = |index: usize| input.value(&REPEAT.params[index], index);
    let pattern = Pattern::from_value(value(Repeat::PATTERN));
    let gap = if value(Repeat::TIME_MODE) >= 0.5 {
        NOTE_LENGTHS[rate_index(value(Repeat::NOTE))].to_string()
    } else {
        time_text(value(Repeat::TIME))
    };
    let choice = REPEAT.params[Repeat::PATTERN]
        .choice_name(value(Repeat::PATTERN))
        .unwrap_or_default();
    let repeats = match value(Repeat::REPEATS) as u32 {
        1 => "1 repeat".to_string(),
        count => format!("{count} repeats"),
    };
    let fade = percent_text(value(Repeat::VELOCITY));
    let rule = match pattern {
        Pattern::Echo => format!("{repeats}, {gap} apart, each at {fade} of the one before."),
        Pattern::Roll => format!("Repeats every {gap} while the key is held."),
        Pattern::Bounce => format!(
            "{repeats}, the first after {gap}, each gap {} times the last, each at {fade} of the one before.",
            kudelma_core::number_text(value(Repeat::RATIO)),
        ),
    };
    let steps = value(Repeat::SCALE_STEPS) as i32;
    let mut line = format!("Note Repeat, {choice}. {rule}");
    if steps != 0 {
        let unit = if steps.abs() == 1 { "step" } else { "steps" };
        let way = if steps > 0 { "up" } else { "down" };
        line.push_str(&format!(" Each moves {} scale {unit} {way}.", steps.abs()));
    }
    // The bars' heights show the velocity until they are crowded, so the
    // readout always says it.
    let velocity = |note: Option<&NoteBar>| percent_text(note.map_or(EXAMPLE_VELOCITY, |note| note.velocity));
    let (first, last) = (velocity(picture.notes_out.first()), velocity(picture.notes_out.last()));
    let readout = if pattern == Pattern::Roll {
        "Example: while the key is held".to_string()
    } else if first == last {
        format!("Example: velocity {first}")
    } else {
        format!("Example: velocity {first} down to {last}")
    };
    NoteWords { line, readout }
}

/// Where Note's choice `index` starts the first copy: its own length at the
/// tempo, in seconds.
fn note_place(_: &[f32], tempo: Tempo, index: usize) -> f64 {
    rate_seconds(index.min(NOTE_LENGTHS.len() - 1), tempo.bpm, tempo.quarters_per_bar)
}

/// Note Repeat's face: its note and the copies, and Time or Note at the
/// start of the first copy.
pub(super) static REPEAT_FACE: FaceSpec = FaceSpec {
    kind: FaceKind::Notes,
    handles: &[Handle::along("time"), Handle::along("note")],
    reads: &[],
    mode: Some("pattern"),
    draws: FaceDraw::Notes(NotesDraw {
        picture: repeat_picture,
        words: repeat_words,
        choice_place: Some(note_place),
        own_scale: Some("scale"),
        rows: false,
        readout: 0,
        lifted: true,
    }),
};
