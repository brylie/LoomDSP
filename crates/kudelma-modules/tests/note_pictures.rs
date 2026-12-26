//! The note effects' pictures against the modules: every picture is the
//! notes the engine plays for its example (`docs/design/note-effects.md`).
//! Every harness test runs at block sizes 1, 77, and 512.

use crate::common::{NoteOutputs, note_outputs, played};
use kudelma_core::scale::{Scale, ScaleSet, Tuning};
use kudelma_core::{
    InputKey, ModuleDescriptor, NOTE_SPANS, NoteBar, NotePicture, NotesInput, ParamKey, ScaleTables, Tempo,
    TransportSettings, input, output, param,
};
use kudelma_modules::midi::NOTE_IN;
use kudelma_modules::note::picture::{
    EXAMPLE_CHORD, EXAMPLE_PLAYED, arpeggiator_picture, hold_picture, repeat_picture, strum_picture, variation_picture,
};
use kudelma_modules::note::{ARPEGGIATOR, HOLD, REPEAT, STRUM, VARIATION};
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
        self.picture_of(set, &[])
    }

    /// The picture with `set` over the defaults, of a module that reports
    /// `readout`.
    fn picture_of(&self, set: &[(ParamKey, f32)], readout: &[u32]) -> NotePicture {
        self.with_input(set, readout, self.draw)
    }

    /// What `read` makes of the picture's input, with `set` over the
    /// defaults, of a module that reports `readout`.
    fn with_input<T>(&self, set: &[(ParamKey, f32)], readout: &[u32], read: impl Fn(&NotesInput<'_>) -> T) -> T {
        let mut params: Vec<f32> = self.module.params.iter().map(|spec| spec.default).collect();
        for (key, value) in set {
            params[key.index()] = *value;
        }
        read(&NotesInput {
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
            held: None,
            readout,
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
        let down = |key: &NoteBar| RISE + key.start as usize..RISE + key.end.unwrap() as usize;
        let gate = |key: &NoteBar| {
            let down = down(key);
            Signal::from_fn(move |f| if down.contains(&f) { 1.0 } else { 0.0 })
        };
        let run: Vec<_> = picture.notes_in.iter().map(down).collect();
        let harness = match picture.notes_in.as_slice() {
            // One key after another on a plain cable: Note Variation reads
            // one voice, and its keys share a pitch and a velocity.
            [key, ..] if self.voices == 1 => harness
                .input(
                    self.gate,
                    Signal::from_fn(move |f| {
                        if run.iter().any(|down| down.contains(&f)) {
                            1.0
                        } else {
                            0.0
                        }
                    }),
                )
                .input(self.pitch, Signal::constant(key.pitch))
                .input(self.velocity, Signal::constant(key.velocity)),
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

/// The Arpeggiator, one voice of it.
const ARPEGGIATOR_PICTURE: Subject = subject!(ARPEGGIATOR, arpeggiator_picture, 1);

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
        "repeat_velocity" = 0.81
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

/// Note Variation's picture is the first eight notes it plays after a reset,
/// for several seeds, with its own scale, and at both ends of Chance and
/// Delay.
#[test]
fn variations_picture_is_what_it_plays() {
    VARIATION_PICTURE.check(set!(VARIATION));
    VARIATION_PICTURE.check(set!(VARIATION, "delay" = 0.25));
    let silent = VARIATION_PICTURE.check(set!(VARIATION, "chance" = 0.0));
    assert!(silent.notes_out.is_empty());
    for seed in [1.0, 2.0, 3.0, 4.0] {
        for scale in [0.0, 1.0] {
            let picture = VARIATION_PICTURE.check(set!(
                VARIATION,
                "chance" = 0.6,
                "delay" = 0.1,
                "velocity" = 0.8,
                "scale_steps" = 3.0,
                "scale" = scale,
                "seed" = seed
            ));
            let run = picture.run.unwrap();
            assert_eq!(picture.notes_in.len(), 8);
            let levels: Vec<f32> = run.levels.iter().flatten().copied().collect();
            let velocities: Vec<f32> = picture.notes_out.iter().map(|note| note.velocity).collect();
            assert_eq!(levels, velocities);
            for note in &picture.notes_out {
                assert!((run.lowest..=run.highest).contains(&note.pitch));
            }
        }
    }
}

/// The run is the shortest whose slots are at least twice Delay, and its
/// pitch axis holds three scale steps each way, or as many as Scale steps
/// has: 7 steps of C major are an octave.
#[test]
fn variations_run_has_room_for_every_change() {
    for (delay, seconds) in [(0.0, 0.25), (0.01, 0.25), (0.1, 2.0), (0.25, 5.0)] {
        let picture = VARIATION_PICTURE.picture(set!(VARIATION, "delay" = delay));
        assert_eq!(picture.span, frames(seconds), "delay {delay}");
        assert_eq!(picture.handle.unwrap().at, frames(f64::from(delay)));
    }
    for (steps, reach) in [(0.0, 5.0 / 120.0), (2.0, 5.0 / 120.0), (7.0, 0.1)] {
        let run = VARIATION_PICTURE
            .picture(set!(VARIATION, "scale_steps" = steps))
            .run
            .unwrap();
        assert!((run.lowest + reach).abs() < 1e-6, "{steps} steps: {}", run.lowest);
        assert!((run.highest - reach).abs() < 1e-6, "{steps} steps: {}", run.highest);
    }
}

/// Every control of Note Variation changes its picture, and with nothing
/// varied another Seed changes nothing, as in the sound.
#[test]
fn every_control_shows_in_variations_picture() {
    let picture = |set: &[(ParamKey, f32)]| VARIATION_PICTURE.picture(set);
    let rest = picture(set!(VARIATION, "velocity" = 0.0));
    assert_eq!(rest, picture(set!(VARIATION, "velocity" = 0.0, "seed" = 2.0)));
    let rest = picture(set!(VARIATION));
    assert_ne!(rest, picture(set!(VARIATION, "seed" = 2.0)));
    assert_ne!(rest, picture(set!(VARIATION, "chance" = 0.5)));
    assert_ne!(rest, picture(set!(VARIATION, "delay" = 0.01)));
    assert_ne!(rest, picture(set!(VARIATION, "velocity" = 0.5)));
    assert_ne!(rest, picture(set!(VARIATION, "scale_steps" = 1.0)));
    assert_ne!(
        picture(set!(VARIATION, "chance" = 0.5)),
        picture(set!(VARIATION, "chance" = 0.5, "seed" = 2.0))
    );
}

/// Every setting that a picture draws changes it.
#[test]
fn a_setting_that_is_drawn_changes_the_picture() {
    let strum = |set: &[(ParamKey, f32)]| STRUM_PICTURE.picture(set);
    assert_ne!(strum(set!(STRUM)), strum(set!(STRUM, "time" = 0.031)));
    assert_ne!(strum(set!(STRUM)), strum(set!(STRUM, "direction" = 1.0)));
    let repeat = |set: &[(ParamKey, f32)]| REPEAT_PICTURE.picture(set);
    assert_ne!(repeat(set!(REPEAT)), repeat(set!(REPEAT, "repeat_velocity" = 0.71)));
    assert_ne!(repeat(set!(REPEAT)), repeat(set!(REPEAT, "gate_length" = 0.51)));
}

/// How many keys the Arpeggiator's example holds.
const EXAMPLE_KEYS: usize = EXAMPLE_PLAYED.len();

/// In the example, As played goes low, high, middle, and every other pattern
/// that sorts its notes is as it would be for any order of the keys. So no
/// two patterns look the same.
#[test]
fn every_pattern_has_its_own_example() {
    let order = |pattern: f32| -> Vec<i32> {
        let picture = ARPEGGIATOR_PICTURE.picture(&[(param!(ARPEGGIATOR, "pattern"), pattern)]);
        let pitch = |bar: &NoteBar| (bar.pitch * 120.0).round() as i32;
        picture.notes_out.iter().map(pitch).collect()
    };
    let orders = [0.0, 1.0, 2.0, 3.0, 4.0].map(order);
    assert_eq!(orders[0], [0, 4, 7, 0, 4, 7, 0, 4], "Up");
    assert_eq!(orders[1], [7, 4, 0, 7, 4, 0, 7, 4], "Down");
    assert_eq!(orders[2], [0, 4, 7, 4, 0, 4, 7, 4], "Up and down");
    assert_eq!(orders[3], [0, 7, 4, 0, 7, 4, 0, 7], "As played");
    for (at, order) in orders.iter().enumerate() {
        assert!(!orders[..at].contains(order), "pattern {at}: {order:?}");
    }
}

/// The Arpeggiator's picture is the first eight steps it plays after a
/// reset, in each pattern, over one and four octaves, for two seeds, and at
/// the ends of Gate length. Its axis counts steps, so a step of the engine is
/// measured in steps too.
#[test]
fn arpeggiators_picture_is_what_it_plays() {
    // At 90 beats a minute a sixteenth is 8,000 frames.
    let step = 8_000;
    for pattern in [0.0, 1.0, 2.0, 3.0, 4.0] {
        for (octaves, seed, gate) in [(1.0, 1.0, 0.5), (4.0, 1.0, 0.05), (4.0, 2.0, 1.0)] {
            let set = set!(
                ARPEGGIATOR,
                "pattern" = pattern,
                "octaves" = octaves,
                "seed" = seed,
                "gate_length" = gate,
                // Retrigger, so notes that last to the next step stay apart.
                "mode" = 3.0
            );
            let picture = ARPEGGIATOR_PICTURE.picture(set);
            assert_eq!(picture.notes_in.len(), EXAMPLE_KEYS);
            assert_eq!(picture.notes_out.len(), 8);
            let mut harness = Harness::new(&ARPEGGIATOR)
                .frames(8 * step)
                .transport(TransportSettings {
                    tempo: BPM,
                    ..TransportSettings::default()
                })
                .bundle_input(
                    ARPEGGIATOR_PICTURE.pitch,
                    EXAMPLE_PLAYED.iter().map(|&pitch| Signal::constant(pitch)).collect(),
                )
                .bundle_input(
                    ARPEGGIATOR_PICTURE.gate,
                    (0..EXAMPLE_KEYS).map(|_| Signal::constant(1.0)).collect(),
                )
                .bundle_input(
                    ARPEGGIATOR_PICTURE.velocity,
                    (0..EXAMPLE_KEYS).map(|_| Signal::constant(1.0)).collect(),
                );
            for &(key, value) in set {
                harness = harness.param(key, value);
            }
            let notes = played(&harness.check_block_sizes(), 1, ARPEGGIATOR_PICTURE.outputs);
            assert_eq!(notes.len(), 8, "pattern {pattern}: {notes:?}");
            let first = picture.notes_out[0].start;
            let length = picture.notes_out[1].start - first;
            for (place, (bar, note)) in picture.notes_out.iter().zip(&notes).enumerate() {
                assert_eq!(bar.start, first + place as u64 * length);
                // Retrigger leaves one low frame before a note that follows
                // a full step.
                assert!(note.start.abs_diff(place * step) <= 1, "{notes:?}");
                assert_eq!((bar.pitch, bar.velocity), (note.pitch, note.velocity), "step {place}");
                let sounds = (note.end - place * step) as f64 / step as f64;
                let drawn = (bar.end.unwrap() - bar.start) as f64 / length as f64;
                assert!((sounds - drawn).abs() < 1e-3, "{sounds} is not {drawn}");
            }
        }
    }
}

/// An Arpeggiator in a running engine, played from the keyboard.
struct Played {
    parts: kudelma_core::EngineParts,
    arpeggiator: kudelma_core::ModuleId,
    pitch: kudelma_core::ProbeId,
    set: &'static [(ParamKey, f32)],
}

impl Played {
    /// The Arpeggiator with `set` over its defaults, and no key down.
    fn new(set: &'static [(ParamKey, f32)]) -> Self {
        let mut parts = kudelma_core::create_engine(
            kudelma_modules::registry(),
            kudelma_core::EngineConfig::with_sample_rate(RATE),
        );
        let c = &mut parts.controller;
        let keys = c.add_module(&NOTE_IN).unwrap();
        c.set(keys, param!(NOTE_IN, "voices"), 4.0).unwrap();
        let arpeggiator = c.add_module(&ARPEGGIATOR).unwrap();
        for &(key, value) in set {
            c.set(arpeggiator, key, value).unwrap();
        }
        for (from, to) in [
            (output!(NOTE_IN, "pitch"), ARPEGGIATOR_PICTURE.pitch),
            (output!(NOTE_IN, "gate"), ARPEGGIATOR_PICTURE.gate),
            (output!(NOTE_IN, "velocity"), ARPEGGIATOR_PICTURE.velocity),
        ] {
            c.connect_ports(keys, from, arpeggiator, to).unwrap();
        }
        // Heard, so the engine runs it.
        let gate = c.output(arpeggiator, output!(ARPEGGIATOR, "gate")).unwrap();
        c.add_probe(gate, kudelma_core::ProbeKind::MeterAndScope).unwrap();
        let pitch = c.output(arpeggiator, ARPEGGIATOR_PICTURE.outputs.pitch).unwrap();
        let pitch = c.add_probe(pitch, kudelma_core::ProbeKind::Scope).unwrap();
        c.set_running(true).unwrap();
        c.commit().unwrap();
        Self {
            parts,
            arpeggiator,
            pitch,
            set,
        }
    }

    /// Presses each of `keys`, or lets it go.
    fn press(&mut self, keys: &[u8], down: bool) {
        for &key in keys {
            let event = if down {
                kudelma_core::MidiEvent::note_on(0, 0, key, 127)
            } else {
                kudelma_core::MidiEvent::note_off(0, 0, key)
            };
            self.parts.midi.send(event);
        }
    }

    /// Plays half a step: a sixteenth is 6,000 frames at the default 120
    /// beats a minute.
    fn half_step(&mut self) {
        let (mut left, mut right) = ([0.0; 3_000], [0.0; 3_000]);
        self.parts.engine.process(&mut left, &mut right);
    }

    /// The pitch the module sent last, in semitones from C4, since the last
    /// call.
    fn sent(&mut self) -> i32 {
        let chunks = self.parts.telemetry.scope();
        let last = chunks.filter(|chunk| chunk.probe == self.pitch).last().unwrap();
        (last.samples().last().unwrap() * 120.0).round() as i32
    }

    /// What the module reports now.
    fn report(&self) -> Vec<u32> {
        let mut words = vec![0; ARPEGGIATOR.readout_words()];
        self.parts.controller.readout(self.arpeggiator, &mut words);
        words
    }

    /// The picture of that report.
    fn picture(&self) -> NotePicture {
        ARPEGGIATOR_PICTURE.picture_of(self.set, &self.report())
    }
}

/// While keys are down the Arpeggiator reports them and the page of steps
/// they play. The steps that played are the notes that sounded, the page
/// turns after eight, and a new chord starts a page of its own. In Legato at
/// a full gate length, where the gate never falls, every step still counts
/// as a change.
#[test]
fn the_arpeggiator_reports_what_it_plays() {
    let mut played = Played::new(set!(ARPEGGIATOR, "gate_length" = 1.0));
    let changes = kudelma_core::display_index!(ARPEGGIATOR, "changes");
    let semitones =
        |bars: &[NoteBar]| -> Vec<i32> { bars.iter().map(|bar| (bar.pitch * 120.0).round() as i32).collect() };

    played.half_step();
    let example = played.picture();
    assert_eq!(
        semitones(&example.notes_in),
        [0, 4, 7],
        "with no key down it is the example"
    );
    assert_eq!(example.steps.unwrap().now, None);

    played.press(&[60, 65, 69], true);
    let mut steps: Vec<usize> = Vec::new();
    let mut counts = Vec::new();
    for _ in 0..24 {
        played.half_step();
        let picture = played.picture();
        assert_eq!(semitones(&picture.notes_in), [0, 5, 9]);
        let Some(step) = picture.steps.unwrap().now else {
            continue;
        };
        if steps.last() != Some(&step) {
            steps.push(step);
            counts.push(played.parts.controller.display(played.arpeggiator, changes).unwrap());
        }
        // Up, so the pattern is the chord over and over.
        let notes = semitones(&picture.notes_out);
        assert_eq!(notes[step], [0, 5, 9][(steps.len() - 1) % 3], "{notes:?} at {step}");
    }
    assert!(
        steps.starts_with(&[0, 1, 2, 3, 4, 5, 6, 7, 0]),
        "the page turns: {steps:?}"
    );
    assert!(counts.windows(2).all(|pair| pair[0] != pair[1]), "{counts:?}");

    played.press(&[60, 65, 69], false);
    played.half_step();
    assert_eq!(played.picture().steps.unwrap().now, None, "the keys are up");
    played.press(&[62], true);
    played.half_step();
    played.half_step();
    let next = played.picture();
    assert_eq!(semitones(&next.notes_in), [2]);
    assert_eq!(semitones(&next.notes_out), [2; 8], "no note of the old chord is left");
    assert_eq!(next.steps.unwrap().now, Some(0), "a new chord starts a page");
}

/// As played keeps the order in which the player pressed the keys: the page
/// drawn is the notes that the module then sends.
#[test]
fn as_played_draws_the_order_of_the_keys() {
    let mut played = Played::new(set!(ARPEGGIATOR, "pattern" = 3.0));
    for key in [69, 62, 65] {
        played.press(&[key], true);
        played.half_step();
    }
    // To the start of the next page, with every key down.
    let mut before = None;
    let page = loop {
        played.half_step();
        let picture = played.picture();
        let now = picture.steps.unwrap().now;
        if now == Some(0) && before == Some(7) {
            break picture;
        }
        before = now;
    };
    let drawn: Vec<i32> = page
        .notes_out
        .iter()
        .map(|bar| (bar.pitch * 120.0).round() as i32)
        .collect();
    let mut sent = vec![played.sent()];
    for _ in 1..8 {
        played.half_step();
        played.half_step();
        sent.push(played.sent());
    }
    assert_eq!(sent, drawn);
    assert!(sent.windows(3).any(|notes| notes == [9, 2, 5]), "{sent:?}");
}

/// While an assignment moves Pattern and Octaves, the words name the ones
/// that play, as the steps do, and not the ones that are set.
#[test]
fn the_words_name_the_pattern_that_plays() {
    let kudelma_core::FaceDraw::Notes(draw) = ARPEGGIATOR.face().unwrap().1.draws else {
        panic!("it draws notes");
    };
    let mut played = Played::new(set!(ARPEGGIATOR, "pattern" = 1.0, "octaves" = 2.0));
    played.press(&[60, 64, 67], true);
    played.half_step();
    let line = |report: &[u32]| {
        ARPEGGIATOR_PICTURE.with_input(set!(ARPEGGIATOR), report, |input| {
            (draw.words)(input, &(draw.picture)(input)).line
        })
    };
    let playing = line(&played.report());
    assert!(
        playing.starts_with("Arpeggiator, Down. 2 octaves, 6 steps."),
        "{playing}"
    );
    let rest = line(&[]);
    assert!(rest.starts_with("Arpeggiator, Up. 1 octave, 3 steps."), "{rest}");
}

/// A pattern of more than eight steps says which page it shows, and its last
/// page ends with it: C4, E4 and G4 up and down over two octaves are ten
/// steps, so eight and then two.
#[test]
fn a_long_pattern_is_shown_in_pages() {
    let kudelma_core::FaceDraw::Notes(draw) = ARPEGGIATOR.face().unwrap().1.draws else {
        panic!("it draws notes");
    };
    let mut played = Played::new(set!(ARPEGGIATOR, "pattern" = 2.0, "octaves" = 2.0));
    played.press(&[60, 64, 67], true);
    let mut pages: Vec<(String, usize)> = Vec::new();
    for _ in 0..24 {
        played.half_step();
        let page = ARPEGGIATOR_PICTURE.with_input(played.set, &played.report(), |input| {
            let picture = (draw.picture)(input);
            ((draw.words)(input, &picture).readout, picture.notes_out.len())
        });
        if pages.last() != Some(&page) {
            pages.push(page);
        }
    }
    let expected = [("Page 1 of 2", 8), ("Page 2 of 2", 2), ("Page 1 of 2", 8)];
    assert_eq!(pages, expected.map(|(words, steps)| (words.to_string(), steps)));
}

/// In the example, the page comes after "Example:" and has no capital: C4, E4
/// and G4 up and down over four octaves are 22 steps, so three pages.
#[test]
fn the_example_names_its_page_without_a_capital() {
    let kudelma_core::FaceDraw::Notes(draw) = ARPEGGIATOR.face().unwrap().1.draws else {
        panic!("it draws notes");
    };
    let set = set!(ARPEGGIATOR, "pattern" = 2.0, "octaves" = 4.0);
    let readout = ARPEGGIATOR_PICTURE.with_input(set, &[], |input| (draw.words)(input, &(draw.picture)(input)).readout);
    assert_eq!(readout, "Example: page 1 of 3");
}
