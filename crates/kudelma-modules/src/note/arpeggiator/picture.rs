//! The Arpeggiator's picture: the keys that are down beside the page of
//! eight steps they play (module-faces.md, The note picture). With no key
//! down it is worked out here from the module's own pattern, for an example
//! chord. With keys down it is what the module itself reports.

use super::{ARPEGGIATOR, ARPEGGIATOR_STREAMS, Arpeggiator, Key, Pattern, STEPS, order_keys, pattern_note};
use crate::note::picture::{EXAMPLE_PLAYED, EXAMPLE_VELOCITY, example};
use crate::rand::seed_from;
use kudelma_core::{
    FaceDraw, FaceKind, FaceSpec, Handle, NoteBar, NotePicture, NotePlace, NoteSteps, NoteWords, NotesDraw, NotesInput,
};
use kudelma_dsp::voice::MAX_VOICES;
use kudelma_theory::snap::CENTS_PER_PITCH;

/// How long a step is in the picture. Its axis counts steps and not time, so
/// this is only a number that a gate length divides finely.
const STEP: u64 = 1_000;
/// Where the held keys end, the dividing line stands, and the first step
/// starts. The keys' part is about a sixth of the picture.
const KEYS_END: u64 = 1_050;
const DIVIDE: u64 = 1_275;
const FIRST: u64 = 1_500;

/// How many keys the example has.
const EXAMPLE_KEYS: usize = EXAMPLE_PLAYED.len();

/// Where each part of the read-out sits, in words (telemetry.md, Module
/// read-outs). The module writes them and [`Report::read`] reads them, so the
/// two never disagree. A note is two words: its pitch, then its velocity.
pub(super) mod words {
    use super::{MAX_VOICES, STEPS};
    /// How many keys are down.
    pub const HELD: usize = 0;
    /// The step that plays, counted from 1 on the page. 0 for none.
    pub const NOW: usize = 1;
    /// Which page of a long pattern it is, counted from 1. 0 when it is none
    /// of them.
    pub const PAGE: usize = 2;
    /// How many pages a long pattern has. 0 for one that fits a page.
    pub const PAGES: usize = 3;
    /// How many steps the page has.
    pub const SHOWN: usize = 4;
    /// The pattern that plays, by its choice's number. An assignment can make
    /// it another one than is set.
    pub const PATTERN: usize = 5;
    /// How many octaves it plays over, which an assignment can change too.
    pub const OCTAVES: usize = 6;
    /// The keys, in the order the pattern takes them.
    pub const KEYS: usize = 7;
    /// The steps of the page.
    pub const NOTES: usize = KEYS + 2 * MAX_VOICES;
    /// The read-out's length.
    pub const LEN: usize = NOTES + 2 * STEPS;
}

/// What the module plays: a pitch and a velocity.
type Sounds = (f32, f32);

/// The keys and the page of steps that the picture draws.
struct Report {
    /// The pattern that plays, by its choice's number, and its octaves.
    pattern: f32,
    octaves: usize,
    keys: Vec<Sounds>,
    steps: Vec<Sounds>,
    /// The step that plays, from 0.
    now: Option<usize>,
    /// Which page it is of how many, for a pattern longer than one page.
    page: Option<(usize, usize)>,
}

impl Report {
    /// What the module reports, or `None` while no key is down or before it
    /// has reported anything.
    fn read(words: &[u32]) -> Option<Self> {
        let held = (*words.get(words::HELD)? as usize).min(MAX_VOICES);
        if held == 0 || words.len() < words::LEN {
            return None;
        }
        let notes = |from: usize, count: usize| {
            words[from..from + 2 * count]
                .as_chunks()
                .0
                .iter()
                .map(|&[pitch, velocity]| (f32::from_bits(pitch), f32::from_bits(velocity)))
                .collect()
        };
        let shown = (words[words::SHOWN] as usize).clamp(1, STEPS);
        let page = (words[words::PAGE] as usize, words[words::PAGES] as usize);
        Some(Self {
            pattern: words[words::PATTERN] as f32,
            octaves: words[words::OCTAVES] as usize,
            keys: notes(words::KEYS, held),
            steps: notes(words::NOTES, shown),
            page: Some(page).filter(|&(page, pages)| page > 0 && pages > 1),
            now: (words[words::NOW] as usize).checked_sub(1).filter(|&now| now < shown),
        })
    }

    /// The example chord and its first eight steps after a reset.
    fn example(input: &NotesInput<'_>) -> Self {
        let value = |index: usize| input.value(&ARPEGGIATOR.params[index], index);
        let stored = value(Arpeggiator::PATTERN);
        let pattern = Pattern::from_value(stored);
        let octaves = value(Arpeggiator::OCTAVES) as usize;
        let period = (input.tuning.period_cents() / CENTS_PER_PITCH) as f32;
        let mut keys: [Key; EXAMPLE_KEYS] = std::array::from_fn(|key| Key {
            pitch: EXAMPLE_PLAYED[key],
            velocity: EXAMPLE_VELOCITY,
            order: key as u64,
        });
        order_keys(&mut keys, pattern);
        let mut rng = ARPEGGIATOR_STREAMS.rng(seed_from(value(Arpeggiator::SEED)), 0, 0);
        Self {
            pattern: stored,
            octaves,
            keys: keys.iter().map(|key| (key.pitch, key.velocity)).collect(),
            steps: (0..STEPS as u64)
                .filter_map(|count| pattern_note(&keys, pattern, octaves, period, count, &mut rng))
                .collect(),
            now: None,
            page: pattern
                .paged_cycle(EXAMPLE_KEYS * octaves)
                .map(|cycle| (1, cycle.div_ceil(STEPS as u64) as usize)),
        }
    }

    /// The module's report, or the example while no key is down.
    fn of(input: &NotesInput<'_>) -> Self {
        Self::read(input.readout).unwrap_or_else(|| Self::example(input))
    }
}

/// The keys stacked at the left, then one bar a step, as long as Gate length
/// lets a note last.
pub fn arpeggiator_picture(input: &NotesInput<'_>) -> NotePicture {
    let report = Report::of(input);
    let gate = input.value(&ARPEGGIATOR.params[Arpeggiator::GATE_LENGTH], Arpeggiator::GATE_LENGTH);
    let length = (f64::from(gate) * STEP as f64).round() as u64;
    let bar = |(pitch, velocity): Sounds, start: u64, end: u64| NoteBar {
        start,
        end: Some(end),
        pitch,
        velocity,
    };
    NotePicture {
        handle: report.steps.first().map(|&(pitch, _)| NotePlace {
            at: FIRST + length,
            pitch,
        }),
        notes_in: report.keys.iter().map(|&key| bar(key, 0, KEYS_END)).collect(),
        notes_out: (0_u64..)
            .zip(&report.steps)
            .map(|(step, &note)| {
                let start = FIRST + step * STEP;
                bar(note, start, start + length)
            })
            .collect(),
        run: None,
        steps: Some(NoteSteps {
            divide: DIVIDE,
            now: report.now,
        }),
        span: FIRST + STEPS as u64 * STEP,
        goes_on: false,
    }
}

/// `count` of `thing`, "1 step" or "6 steps".
fn many(count: usize, thing: &str) -> String {
    let end = if count == 1 { "" } else { "s" };
    format!("{count} {thing}{end}")
}

/// The name of the note nearest `pitch`, as "C4" or "D#5".
fn name(pitch: f32) -> String {
    crate::midi::note_name(60 + (pitch * 120.0).round() as i32)
}

/// "Arpeggiator, Up. 2 octaves, 6 steps. Gate length 50%.", and while keys are
/// down which they are and what plays: "Held: C4, E4, G4. Plays E4." The
/// pattern and the octaves are then the ones that play, as the steps are.
fn arpeggiator_words(input: &NotesInput<'_>, picture: &NotePicture) -> NoteWords {
    let report = Report::of(input);
    let pattern = Pattern::from_value(report.pattern);
    let choice = ARPEGGIATOR.params[Arpeggiator::PATTERN]
        .choice_name(report.pattern)
        .unwrap_or_default();
    let octaves = report.octaves;
    let keys = picture.notes_in.len();
    let steps = pattern.cycle(keys * octaves);
    let gate = input.value(&ARPEGGIATOR.params[Arpeggiator::GATE_LENGTH], Arpeggiator::GATE_LENGTH);
    let gate = (gate * 100.0).round();
    let mut line = format!(
        "Arpeggiator, {choice}. {}, {}. Gate length {gate}%.",
        many(octaves, "octave"),
        many(steps, "step")
    );
    if pattern == Pattern::Random {
        line.push_str(" Random, seeded.");
    }
    // "Page" starts the readout only without "Example:" in front of it.
    let playing = Report::read(input.readout).is_some();
    let page_word = if playing { "Page" } else { "page" };
    let shown = match report.page {
        Some((page, pages)) => format!("{page_word} {page} of {pages}"),
        None => format!("{} shown", many(picture.notes_out.len(), "step")),
    };
    // The example and the module's own report are told apart as the picture
    // tells them.
    if !playing {
        return NoteWords {
            line,
            readout: example(&shown),
        };
    }
    let names: Vec<String> = picture.notes_in.iter().map(|key| name(key.pitch)).collect();
    line.push_str(&format!(" Held: {}.", names.join(", ")));
    let now = picture.steps.and_then(|steps| picture.notes_out.get(steps.now?));
    if let Some(note) = now {
        line.push_str(&format!(" Plays {}.", name(note.pitch)));
    }
    NoteWords { line, readout: shown }
}

/// The Arpeggiator's face: the keys and what they play, and Gate length at
/// the end of the first step.
pub(super) static ARPEGGIATOR_FACE: FaceSpec = FaceSpec {
    kind: FaceKind::Notes,
    handles: &[Handle::along("gate_length")],
    // The count that says the read-out moved.
    reads: &["changes"],
    mode: Some("pattern"),
    draws: FaceDraw::Notes(NotesDraw {
        picture: arpeggiator_picture,
        words: arpeggiator_words,
        choice_place: None,
        own_scale: None,
        rows: false,
        readout: words::LEN,
        lifted: true,
    }),
};
