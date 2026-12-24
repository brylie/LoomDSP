//! The note effects' pictures against the modules: every picture is the
//! notes the engine plays for its example (`docs/design/note-effects.md`).
//! Every harness test runs at block sizes 1, 77, and 512.

use crate::common::{NoteOutputs, note_outputs, played};
use kudelma_core::scale::{Scale, ScaleSet, Tuning};
use kudelma_core::{
    InputKey, ModuleDescriptor, NOTE_SPANS, NoteBar, NotePicture, NotesInput, ParamKey, ScaleTables, Tempo,
    TransportSettings, input, param,
};
use kudelma_modules::note::picture::{EXAMPLE_CHORD, hold_picture, repeat_picture, strum_picture, variation_picture};
use kudelma_modules::note::{HOLD, REPEAT, STRUM, VARIATION};
use kudelma_test::{Harness, Signal};

/// The harness's sample rate.
const RATE: f32 = 48_000.0;

/// The frame the example keys go down on.
const RISE: usize = 100;

/// The classes of C major, the patch's scale in every case.
const MAJOR: [usize; 7] = [0, 2, 4, 5, 7, 9, 11];

/// A tempo that is not the default, so a picture that ignores it shows.
const BPM: f64 = 90.0;

/// One module under test: what draws it, its note ports, and how many of its
/// output voices to read.
struct Subject {
    module: &'static ModuleDescriptor,
    draw: fn(&NotesInput<'_>) -> NotePicture,
    gate: InputKey,
    pitch: InputKey,
    velocity: InputKey,
    outputs: NoteOutputs,
    voices: usize,
}

/// The [`Subject`] of module `$module`.
macro_rules! subject {
    ($module:path, $draw:expr, $voices:expr) => {
        Subject {
            module: &$module,
            draw: $draw,
            gate: input!($module, "gate"),
            pitch: input!($module, "pitch"),
            velocity: input!($module, "velocity"),
            outputs: note_outputs!($module),
            voices: $voices,
        }
    };
}

/// Settings of `$module`, by name.
macro_rules! set {
    ($module:path $(, $name:literal = $value:expr)*) => {
        &[$((param!($module, $name), $value)),*]
    };
}

impl Subject {
    /// The picture with `set` over the defaults.
    fn picture(&self, set: &[(ParamKey, f32)]) -> NotePicture {
        let mut params: Vec<f32> = self.module.params.iter().map(|spec| spec.default).collect();
        for (key, value) in set {
            params[key.index()] = *value;
        }
        (self.draw)(&NotesInput {
            params: &params,
            tempo: Tempo {
                bpm: BPM,
                quarters_per_bar: 4.0,
            },
            tuning: &Tuning::EQUAL_12,
            patch_scale: Scale::from_classes(0, &MAJOR),
            // What an own scale is until it is edited: every class.
            own_scale: Scale::from_classes(0, &std::array::from_fn::<usize, 12, _>(|class| class)),
            sample_rate: RATE,
        })
    }

    /// The notes the engine plays when its keys are the notes that go in to
    /// `picture`, as bars counted from the keys' rise. A note that still
    /// sounds when the render stops has no end.
    fn engine(&self, set: &[(ParamKey, f32)], picture: &NotePicture) -> Vec<NoteBar> {
        let last = picture.notes_out.iter().filter_map(|note| note.end).max().unwrap_or(0);
        let frames = RISE + last.max(picture.span) as usize + 100;
        let mut harness = Harness::new(self.module)
            .frames(frames)
            .transport(TransportSettings {
                tempo: BPM,
                ..TransportSettings::default()
            })
            .scale_tables(ScaleTables {
                tuning: Tuning::EQUAL_12,
                scales: ScaleSet::new(&[Scale::from_classes(0, &MAJOR)]).unwrap(),
            });
        for (key, value) in set {
            harness = harness.param(*key, *value);
        }
        let gate = |key: &NoteBar| {
            let off = RISE + key.end.unwrap() as usize;
            Signal::from_fn(move |f| if (RISE..off).contains(&f) { 1.0 } else { 0.0 })
        };
        let harness = match picture.notes_in.as_slice() {
            // One key goes in on a plain cable: Note Variation reads one voice.
            [key] => harness
                .input(self.gate, gate(key))
                .input(self.pitch, Signal::constant(key.pitch))
                .input(self.velocity, Signal::constant(key.velocity)),
            keys => harness
                .bundle_input(self.gate, keys.iter().map(gate).collect())
                .bundle_input(self.pitch, keys.iter().map(|key| Signal::constant(key.pitch)).collect())
                .bundle_input(
                    self.velocity,
                    keys.iter().map(|key| Signal::constant(key.velocity)).collect(),
                ),
        };
        played(&harness.check_block_sizes(), self.voices, self.outputs)
            .iter()
            .map(|note| NoteBar {
                start: (note.start - RISE) as u64,
                end: (note.end < frames).then(|| (note.end - RISE) as u64),
                pitch: note.pitch,
                velocity: note.velocity,
            })
            .collect()
    }

    /// Checks that the picture with `set` is what the engine plays, note for
    /// note, and gives it back.
    #[track_caller]
    fn check(&self, set: &[(ParamKey, f32)]) -> NotePicture {
        let picture = self.picture(set);
        let mut bars = picture.notes_out.clone();
        bars.sort_by(|a, b| a.start.cmp(&b.start).then(a.pitch.total_cmp(&b.pitch)));
        assert_eq!(bars, self.engine(set, &picture));
        picture
    }
}

/// Strum, read over its default voices.
const STRUM_PICTURE: Subject = subject!(STRUM, strum_picture, 8);
/// Note Hold, read over its default voices.
const HOLD_PICTURE: Subject = subject!(HOLD, hold_picture, 8);
/// Note Repeat, read over its default voices.
const REPEAT_PICTURE: Subject = subject!(REPEAT, repeat_picture, 8);
/// Note Variation, one voice of it.
const VARIATION_PICTURE: Subject = subject!(VARIATION, variation_picture, 1);

/// `seconds` in frames.
fn frames(seconds: f64) -> u64 {
    (seconds * f64::from(RATE)).round() as u64
}

/// Strum's picture is what it plays, in each direction, for a Time that does
/// not fall on whole samples, for a Time of 0, and for three seeds.
#[test]
fn strums_picture_is_what_it_plays() {
    for direction in [0.0, 1.0, 2.0, 3.0] {
        STRUM_PICTURE.check(set!(STRUM, "direction" = direction, "time" = 0.0123));
    }
    STRUM_PICTURE.check(set!(STRUM, "time" = 0.0));
    let orders: Vec<Vec<f32>> = [1.0, 2.0, 3.0]
        .map(|seed| {
            let picture = STRUM_PICTURE.check(set!(STRUM, "direction" = 3.0, "seed" = seed));
            picture.notes_out.iter().map(|note| note.pitch).collect()
        })
        .to_vec();
    assert!(orders.iter().any(|order| *order != orders[0]), "Seed changes the order");
}

/// Strum's span holds one Time per note, and its keys stay down for all of
/// it.
#[test]
fn strums_span_holds_every_note() {
    for (time, seconds) in [(0.0, NOTE_SPANS[0]), (0.03, NOTE_SPANS[1]), (0.25, NOTE_SPANS[3])] {
        let picture = STRUM_PICTURE.picture(set!(STRUM, "time" = time));
        assert_eq!(picture.span, frames(seconds), "time {time}");
        assert_eq!(picture.notes_in.len(), EXAMPLE_CHORD.len());
        assert!(picture.notes_in.iter().all(|key| key.end == Some(picture.span)));
    }
}

/// Note Hold's picture is what it plays in each Length mode, at the tempo of
/// the patch, and with Latch on the note has no end.
#[test]
fn holds_picture_is_what_it_plays() {
    HOLD_PICTURE.check(set!(HOLD));
    HOLD_PICTURE.check(set!(HOLD, "length_mode" = 1.0, "length" = 0.0321));
    HOLD_PICTURE.check(set!(HOLD, "length_mode" = 1.0, "length" = 0.4));
    let notes = HOLD_PICTURE.check(set!(HOLD, "length_mode" = 2.0));
    assert_eq!(notes.notes_out[0].end, Some(frames(60.0 / BPM)), "a quarter note");
    HOLD_PICTURE.check(set!(HOLD, "length_mode" = 3.0, "factor" = 2.71));
    let latched = HOLD_PICTURE.check(set!(HOLD, "latch" = 1.0));
    assert_eq!(latched.notes_out[0].end, None);
}

/// Note Repeat's picture is what it plays in each pattern: the gaps, the
/// fade, the steps along the patch's scale and its own, the length of the
/// copies, and a gap set by the tempo.
#[test]
fn repeats_picture_is_what_it_plays() {
    REPEAT_PICTURE.check(set!(REPEAT));
    REPEAT_PICTURE.check(set!(
        REPEAT,
        "repeats" = 6.0,
        "time" = 0.0777,
        "scale_steps" = 2.0,
        "velocity" = 0.81
    ));
    REPEAT_PICTURE.check(set!(REPEAT, "scale_steps" = -3.0, "scale" = 1.0, "gate_length" = 0.3));
    REPEAT_PICTURE.check(set!(REPEAT, "time_mode" = 1.0, "repeats" = 2.0));
    REPEAT_PICTURE.check(set!(REPEAT, "pattern" = 2.0, "ratio" = 0.8, "scale_steps" = 1.0));
    REPEAT_PICTURE.check(set!(REPEAT, "pattern" = 2.0, "ratio" = 1.5, "time" = 0.05));
    // Every repeat, each copy lasting until the next one starts.
    REPEAT_PICTURE.check(set!(REPEAT, "repeats" = 16.0, "time" = 0.02, "gate_length" = 1.0));
    let roll = REPEAT_PICTURE.check(set!(REPEAT, "pattern" = 1.0, "time" = 0.0613, "scale_steps" = 1.0));
    assert!(roll.goes_on);
    assert_eq!(
        roll.notes_in[0].end,
        Some(roll.span),
        "Roll plays while the key is down"
    );
}

/// Note Variation's picture is the first note it plays after a reset, for
/// several seeds, and with its own scale.
#[test]
fn variations_picture_is_what_it_plays() {
    for seed in [1.0, 2.0, 3.0, 4.0] {
        for scale in [0.0, 1.0] {
            let picture = VARIATION_PICTURE.check(set!(
                VARIATION,
                "chance" = 1.0,
                "delay" = 0.2,
                "velocity" = 0.6,
                "scale_steps" = 5.0,
                "scale" = scale,
                "seed" = seed
            ));
            let landing = picture.landing.unwrap();
            let note = picture.notes_out[0];
            assert!(note.start <= landing.latest);
            assert!((landing.lowest..=landing.highest).contains(&note.pitch));
        }
    }
}

/// Note Variation's box is as wide as Delay and as high as Scale steps both
/// ways, in the scale it follows: 7 steps of C major are an octave.
#[test]
fn variations_box_is_delay_wide_and_scale_steps_high() {
    let landing = VARIATION_PICTURE
        .picture(set!(VARIATION, "delay" = 0.2, "scale_steps" = 7.0))
        .landing
        .unwrap();
    assert_eq!(landing.latest, frames(0.2));
    assert!((landing.lowest + 0.1).abs() < 1e-6, "{}", landing.lowest);
    assert!((landing.highest - 0.1).abs() < 1e-6, "{}", landing.highest);
}

/// Chance changes nothing in Note Variation's picture: it has no mark, and
/// the note is drawn even where Chance would drop it.
#[test]
fn chance_leaves_variations_picture_alone() {
    let picture = |chance: f32| VARIATION_PICTURE.picture(set!(VARIATION, "chance" = chance));
    assert_eq!(picture(0.0), picture(1.0));
}

/// Every setting that a picture draws changes it.
#[test]
fn a_setting_that_is_drawn_changes_the_picture() {
    let strum = |set: &[(ParamKey, f32)]| STRUM_PICTURE.picture(set);
    assert_ne!(strum(set!(STRUM)), strum(set!(STRUM, "time" = 0.031)));
    assert_ne!(strum(set!(STRUM)), strum(set!(STRUM, "direction" = 1.0)));
    let repeat = |set: &[(ParamKey, f32)]| REPEAT_PICTURE.picture(set);
    assert_ne!(repeat(set!(REPEAT)), repeat(set!(REPEAT, "velocity" = 0.71)));
    assert_ne!(repeat(set!(REPEAT)), repeat(set!(REPEAT, "gate_length" = 0.51)));
}
