//! Chord (`docs/design/p2-modules.md`, Chord): one pitch in, a chord out on
//! four voices. Every expected pitch is worked out by hand, in cents above
//! middle C.

use super::*;
use kudelma_core::{input, output, param};
use kudelma_test::{Harness, Signal};

/// Frames in each render.
const FRAMES: usize = 512;

/// The pitch of `cents` above middle C.
fn at(cents: f64) -> f32 {
    kudelma_theory::tuning::pitch_of_cents(cents)
}

/// The last frame of each voice of `output`, voice 1 first.
fn last(render: &kudelma_test::Render, output: kudelma_core::OutputKey) -> [f32; 4] {
    std::array::from_fn(|voice| *render.voice_output(output, voice, 0).last().unwrap())
}

/// A harness with `settings`, each a key and its value.
fn chord(settings: &[(kudelma_core::ParamKey, f32)]) -> Harness {
    settings
        .iter()
        .fold(Harness::new(&CHORD).frames(FRAMES), |harness, &(key, value)| {
            harness.param(key, value)
        })
}

/// With no cable, the default chord is C major on C4: C4, E4, G4, with G4
/// repeated on voice 4 and its gate 0 there.
#[test]
fn the_default_is_c_major_with_a_free_fourth_voice() {
    let render = chord(&[]).check_block_sizes();
    assert_eq!(
        last(&render, output!(CHORD, "pitch")),
        [at(0.0), at(400.0), at(700.0), at(700.0)]
    );
    assert_eq!(last(&render, output!(CHORD, "gate")), [1.0, 1.0, 1.0, 0.0]);
}

/// A seventh chord passes the incoming gate on all four voices, and a
/// triad on three.
#[test]
fn the_gate_reaches_the_voices_that_hold_a_note() {
    let gate = |shape: f32| {
        let render = chord(&[(param!(CHORD, "shape"), shape)])
            .input(input!(CHORD, "gate"), Signal::constant(0.5))
            .check_block_sizes();
        last(&render, output!(CHORD, "gate"))
    };
    assert_eq!(gate(6.0), [0.5; 4], "Dominant 7");
    assert_eq!(gate(0.0), [0.5, 0.5, 0.5, 0.0], "Major");
}

/// Note and Octave give the root: A in octave 1 is A5, so A minor is A5,
/// C6, E6.
#[test]
fn note_and_octave_set_the_root() {
    let render = chord(&[
        (param!(CHORD, "note"), 9.0),
        (param!(CHORD, "octave"), 1.0),
        (param!(CHORD, "shape"), 1.0),
    ])
    .check_block_sizes();
    assert_eq!(
        last(&render, output!(CHORD, "pitch"))[..3],
        [at(2_100.0), at(2_400.0), at(2_800.0)]
    );
}

/// A root cable takes the place of Note and Octave: with D +14 cents in,
/// Note at A changes nothing.
#[test]
fn a_root_cable_replaces_note_and_octave() {
    let render = chord(&[(param!(CHORD, "note"), 9.0), (param!(CHORD, "octave"), 2.0)])
        .input(input!(CHORD, "root"), Signal::constant(at(214.0)))
        .check_block_sizes();
    let pitches = last(&render, output!(CHORD, "pitch"));
    for (got, want) in pitches[..3].iter().zip([214.0, 614.0, 914.0]) {
        assert!((f64::from(*got) * 12_000.0 - want).abs() < 1e-3, "{pitches:?}");
    }
}

/// A change of root moves every voice on the same frame, at every block
/// size: from C4 to F4 at frame 200.
#[test]
fn a_new_root_moves_every_voice_at_once() {
    let render = chord(&[])
        .input(
            input!(CHORD, "root"),
            Signal::from_fn(|frame| if frame < 200 { 0.0 } else { at(500.0) }),
        )
        .check_block_sizes();
    for voice in 0..3 {
        let pitch = render.voice_output(output!(CHORD, "pitch"), voice, 0);
        assert_ne!(pitch[199], pitch[200], "voice {voice}");
        assert_eq!(pitch[200], pitch[FRAMES - 1], "voice {voice}");
    }
}

/// A root that is not a number holds the chord: C major from a cable at C4,
/// then NaN from frame 100.
#[test]
fn a_root_that_is_not_a_number_holds_the_chord() {
    let render = chord(&[])
        .input(
            input!(CHORD, "root"),
            Signal::from_fn(|frame| if frame < 100 { 0.0 } else { f32::NAN }),
        )
        .check_block_sizes();
    let pitch = last(&render, output!(CHORD, "pitch"));
    for (got, want) in pitch[..3].iter().zip([0.0, 400.0, 700.0]) {
        assert!((f64::from(*got) * 12_000.0 - want).abs() < 1e-3, "{pitch:?}");
    }
}

/// A free voice repeats the top note, not voice 3: C major with spread 1
/// is C4, G4, E5 (the spread table), so voice 4 repeats E5, the highest,
/// with a gate of 0. Merged notes are the theory crate's
/// (`kudelma_theory::chord` tests); here only the count matters.
#[test]
fn a_free_voice_repeats_the_top_note_after_a_spread() {
    let render = chord(&[(param!(CHORD, "spread"), 1.0)]).check_block_sizes();
    assert_eq!(
        last(&render, output!(CHORD, "pitch")),
        [at(0.0), at(700.0), at(1_600.0), at(1_600.0)]
    );
    assert_eq!(last(&render, output!(CHORD, "gate")), [1.0, 1.0, 1.0, 0.0]);
}

/// The voicing settings, the shape and the drop included, change no
/// cable's width: the outputs stay four voices wide.
#[test]
fn the_outputs_are_four_voices_wide() {
    for port in CHORD.outputs {
        assert_eq!(port.channels, Channels::FixedVoices(4), "{}", port.name);
    }
    assert!(CHORD.params.iter().all(|param| !param.options.shapes_graph));
}

/// The read-out's version moves only when a word changes: a held chord
/// keeps it, a new chord moves it.
#[test]
fn the_readout_moves_only_on_a_change() {
    let mut module = ChordMaker::new();
    let tuning = Tuning::EQUAL_12;
    module.make(Made::Named(module.settings), &tuning);
    let first = module.readout_version();
    module.make(Made::Named(module.settings), &tuning);
    assert_eq!(module.readout_version(), first, "the same chord");
    let mut minor = module.settings;
    minor.shape = 1;
    module.make(Made::Named(minor), &tuning);
    assert_ne!(module.readout_version(), first, "a new chord");
    let mut words = [0; words::LEN];
    module.readout(&mut words);
    let state = keys_state(&words);
    assert_eq!(state.notes, 3);
    assert_eq!(state.pitches[..3], [at(0.0), at(300.0), at(700.0)]);
    assert_eq!(state.root, at(0.0));
}

/// 12 equal with E tuned to 410 cents.
fn e_at_410() -> Tuning {
    let classes: [f64; 12] = std::array::from_fn(|class| if class == 4 { 410.0 } else { class as f64 * 100.0 });
    Tuning::from_cents(&classes, 1_200.0).unwrap()
}

/// In an uneven tuning the read-out's root is the root that sounds: E major
/// on an E tuned to 410 cents starts at 410 cents, and R reads 410 too.
#[test]
fn the_readout_root_is_the_root_that_sounds() {
    let mut module = ChordMaker::new();
    let mut e = module.settings;
    e.note = 4;
    module.make(Made::Named(e), &e_at_410());
    let mut words = [0; words::LEN];
    module.readout(&mut words);
    let state = keys_state(&words);
    assert_eq!(state.pitches[0], at(410.0), "the chord's root");
    assert_eq!(state.root, at(410.0), "R over it");
}

/// A new tuning alone makes the chord again, as `process` calls `retune`
/// once a block: the same settings in a tuning with E at 410 cents move C
/// major's E.
#[test]
fn a_new_tuning_alone_makes_the_chord_again() {
    let mut module = ChordMaker::new();
    module.retune(&Tuning::EQUAL_12);
    module.make(Made::Named(module.settings), &Tuning::EQUAL_12);
    let before = module.readout_version();
    let tuning = e_at_410();
    module.retune(&tuning);
    module.make(Made::Named(module.settings), &tuning);
    assert_ne!(module.readout_version(), before);
    let mut words = [0; words::LEN];
    module.readout(&mut words);
    assert_eq!(keys_state(&words).pitches[..3], [at(0.0), at(410.0), at(700.0)]);
}

/// A gate that is not finite passes as 0, so every output stays finite.
#[test]
fn a_gate_that_is_not_finite_passes_as_0() {
    for gate in [f32::INFINITY, f32::NEG_INFINITY, f32::NAN] {
        let render = chord(&[]).input(input!(CHORD, "gate"), Signal::constant(gate)).render();
        assert_eq!(last(&render, output!(CHORD, "gate")), [0.0; 4], "{gate}");
    }
}

/// Reset returns to a new instance, and the state copy hands everything
/// over (module test harness).
#[test]
fn reset_and_state_copy() {
    // Long enough for the harness's non-finite check.
    let harness = chord(&[(param!(CHORD, "shape"), 7.0)])
        .frames(2_048)
        .input(input!(CHORD, "root"), Signal::from_fn(|frame| at(frame as f64)));
    harness.check_reset();
    harness.check_copy_state(FRAMES / 2);
    harness.check_non_finite_recovery();
}

/// The set values' chord, for the face's width: the parameters in the
/// descriptor's order give A minor on A5 from Note 9, Octave 1, Shape 1,
/// whatever the defaults of the rest.
#[test]
fn the_set_chord_follows_the_parameters_in_order() {
    let mut params: Vec<f32> = CHORD.params.iter().map(|param| param.default).collect();
    params[ChordMaker::NOTE] = 9.0;
    params[ChordMaker::OCTAVE] = 1.0;
    params[ChordMaker::SHAPE] = 1.0;
    let state = set_state(&params);
    assert_eq!(state.notes, 3);
    assert_eq!(state.pitches[..3], [at(2_100.0), at(2_400.0), at(2_800.0)]);
    assert_eq!(state.root, at(2_100.0));
}

/// Every Shape choice names the Chord Sequencer's shape with the same
/// notes, so the face's words name the chord it plays.
#[test]
fn each_shape_names_the_sequencers_shape() {
    for (index, named) in NAMED_SHAPES.iter().enumerate() {
        let mut settings = ChordMaker::new().settings;
        settings.shape = index;
        assert_eq!(named.theory(), Some(settings.shape()), "choice {index}");
    }
}

/// The set chord's words: A minor, first inversion, drop 2, from Note 9,
/// Shape 1, Inversion 1, and Drop 1.
#[test]
fn the_set_chord_is_named_in_the_sequencers_terms() {
    let mut params: Vec<f32> = CHORD.params.iter().map(|param| param.default).collect();
    params[ChordMaker::NOTE] = 9.0;
    params[ChordMaker::SHAPE] = 1.0;
    params[ChordMaker::INVERSION] = 1.0;
    params[ChordMaker::DROP] = 1.0;
    let (chord, drop) = named_chord(&params);
    assert_eq!(chord.root, ChordRoot::Name(NoteName::parse("A").unwrap()));
    assert_eq!(chord.shape, ChordShape::Minor);
    assert_eq!(chord.inversion, Some(1));
    assert_eq!(drop, "drop 2");
}

/// No set voicing spans more than 61 semitones, so the face never needs
/// more than six octaves (12 × 6 ≥ 61 + 11): every note, octave, shape,
/// inversion, drop, and spread, from the set values alone.
#[test]
fn no_set_voicing_needs_more_than_six_octaves() {
    let mut widest = 0.0f32;
    let mut params: Vec<f32> = CHORD.params.iter().map(|param| param.default).collect();
    for note in 0..12 {
        for octave in -4..=4 {
            for shape in 0..12 {
                for inversion in 0..4 {
                    for drop in 0..4 {
                        for spread in 0..4 {
                            params[ChordMaker::NOTE] = note as f32;
                            params[ChordMaker::OCTAVE] = octave as f32;
                            params[ChordMaker::SHAPE] = shape as f32;
                            params[ChordMaker::INVERSION] = inversion as f32;
                            params[ChordMaker::DROP] = drop as f32;
                            params[ChordMaker::SPREAD] = spread as f32;
                            let state = set_state(&params);
                            let notes = &state.pitches[..state.notes];
                            let low = notes.iter().copied().fold(f32::INFINITY, f32::min);
                            let high = notes.iter().copied().fold(f32::NEG_INFINITY, f32::max);
                            widest = widest.max((high - low) * 120.0);
                        }
                    }
                }
            }
        }
    }
    assert!(widest <= 61.0 + 1e-3, "{widest} semitones");
}

/// The root's class is found again on each frame, with no state: a glide
/// across half a semitone gives, on every frame and at every block size,
/// the chord `resolve_from_pitch` makes from that frame's root alone.
#[test]
fn a_glide_finds_the_class_on_each_frame() {
    let root = |frame: usize| at(30.0 + frame as f64 * 0.1);
    let render = chord(&[])
        .input(input!(CHORD, "root"), Signal::from_fn(root))
        .check_block_sizes();
    let lowest = render.voice_output(output!(CHORD, "pitch"), 0, 0);
    for (frame, &got) in lowest.iter().enumerate() {
        let alone = chord::resolve_from_pitch(
            root(frame),
            Shape::Intervals(intervals::ALL[0]),
            ChordMaker::new().settings.voicing(0),
            &Tuning::EQUAL_12,
        );
        assert_eq!(got, *alone.as_slice().last().unwrap(), "frame {frame}");
    }
}

/// The chord held after a root that is not a number is the module's one
/// state, and a swap hands it over: the copy plays the held chord on.
#[test]
fn the_held_chord_is_handed_over() {
    let harness = chord(&[]).input(
        input!(CHORD, "root"),
        Signal::from_fn(|frame| if frame < 100 { at(700.0) } else { f32::NAN }),
    );
    assert!(harness.check_copy_state(300));
}

/// Every shape, with every inversion, drop, and spread, on C4 and on F#4,
/// plays the notes `kudelma_theory::chord::resolve` gives for that chord,
/// the code the Chord Sequencer resolves its steps with, lowest first.
/// Above the count, `pitch` repeats the top note and `gate` is 0, so a
/// merge of equal pitches frees the voices it leaves.
#[test]
fn every_voicing_plays_the_sequencers_notes() {
    let tuning = Tuning::EQUAL_12;
    for note in [0u8, 6] {
        for shape in 0..intervals::ALL.len() {
            for inversion in 0..4u8 {
                for drop in 0..Drop::ALL.len() {
                    for spread in 0..4u8 {
                        let voicing = Voicing {
                            octave: 0,
                            inversion,
                            spread,
                            drop: Drop::ALL[drop],
                        };
                        let want = chord::resolve(
                            Root::Name { semitone: note },
                            Shape::Intervals(intervals::ALL[shape]),
                            voicing,
                            &tuning,
                            kudelma_theory::scale::Scale::CHROMATIC,
                        );
                        let mut want: Vec<f32> = want.as_slice().to_vec();
                        want.reverse();
                        let render = chord(&[
                            (param!(CHORD, "note"), f32::from(note)),
                            (param!(CHORD, "shape"), shape as f32),
                            (param!(CHORD, "inversion"), f32::from(inversion)),
                            (param!(CHORD, "drop"), drop as f32),
                            (param!(CHORD, "spread"), f32::from(spread)),
                        ])
                        .frames(4)
                        .render();
                        let case =
                            format!("note {note}, shape {shape}, inversion {inversion}, drop {drop}, spread {spread}");
                        let pitch = last(&render, output!(CHORD, "pitch"));
                        let gate = last(&render, output!(CHORD, "gate"));
                        let top = *want.last().unwrap();
                        for voice in 0..4 {
                            let (pitch_want, gate_want) = want.get(voice).map_or((top, 0.0), |&p| (p, 1.0));
                            assert_eq!(pitch[voice], pitch_want, "{case}, voice {voice}");
                            assert_eq!(gate[voice], gate_want, "{case}, voice {voice}");
                        }
                    }
                }
            }
        }
    }
}
