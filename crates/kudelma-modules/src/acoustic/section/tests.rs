//! String Section against its specification.

use super::*;
use crate::acoustic::bowing::{BOW_LENGTH, INSTRUMENT, TECHNIQUE, WEIGHT};
use crate::acoustic::playing::{self, bend, play, play_as, size};
use kudelma_core::BodyShape;
use kudelma_dsp::bowed::Instrument;
use kudelma_dsp::bowed::section::{MOST, Settings as Usual};

/// The module with these parameters set.
fn make(params: &[(usize, f32)]) -> Box<dyn Module> {
    playing::make(&STRING_SECTION, params)
}

/// A held note at middle C, for `frames` samples.
fn bowed(module: &mut dyn Module, frames: usize) -> Vec<f32> {
    let (low, up) = (vec![0.0; frames], vec![1.0; frames]);
    play(module, 512, &[&low, &up, &up, &low], 1)
}

/// The defaults are the algorithm's usual section, and the list has no more players
/// than it can hold.
#[test]
fn the_defaults_are_the_usual_section() {
    let default = |i: usize| STRING_SECTION.params[i].default;
    let usual = Usual::usual(Instrument::Viola);
    assert_eq!(usize::from(count_of(default(StringSection::PLAYERS))), usual.players);
    assert_eq!(default(StringSection::DIFFERENCE), usual.difference);
    assert_eq!(default(StringSection::VIBRATO), usual.vibrato);
    assert_eq!(default(StringSection::WANDER), usual.wander);
    assert_eq!(default(StringSection::LEAN), usual.lean);
    let spec = &STRING_SECTION.params[StringSection::PLAYERS];
    for (index, count) in (0u32..).zip(COUNTS) {
        assert_eq!(spec.choice_name(index as f32), Some(count.to_string().as_str()));
        assert!(usize::from(count) <= MOST);
    }
}

/// The player's controls are the ones of Bowed String, at the same places. Only the
/// bow differs: a section's has no end, as its players turn theirs apart.
#[test]
fn each_player_has_the_controls_of_one() {
    let one = &super::super::BOWED_STRING;
    for (ours, its) in STRING_SECTION.params.iter().zip(one.params).take(CONTROLS) {
        assert_eq!(ours.name, its.name);
        if ours.name == "bow_length" {
            assert_eq!(ours.choice_name(ours.default), Some("Endless"));
            assert_eq!(its.choice_name(its.default), Some("Turns"));
        } else {
            assert_eq!(ours.default, its.default, "{}", ours.name);
        }
    }
    let names = |d: &ModuleDescriptor| d.inputs.iter().map(|port| port.name).collect::<Vec<_>>();
    assert_eq!(names(&STRING_SECTION), names(one));
}

/// Every instrument and every number of players sounds, and stays in range.
#[test]
fn every_section_plays() {
    for instrument in 0..Instrument::ALL.len() {
        for players in 0..COUNTS.len() {
            let sound = bowed(
                &mut *make(&[
                    (INSTRUMENT, instrument as f32),
                    (StringSection::PLAYERS, players as f32),
                ]),
                9600,
            );
            assert!(size(&sound) > 0.003, "{instrument} {players}: {}", size(&sound));
            assert!(sound.iter().all(|x| x.abs() < 1.0), "{instrument} {players}");
        }
    }
}

/// An arm that swings plays with no gate.
#[test]
fn an_arm_alone_plays() {
    let frames = 48_000;
    let (low, up) = (vec![0.0; frames], vec![1.0; frames]);
    let swung: Vec<f32> = (0..frames)
        .map(|i| 0.8 * (std::f32::consts::TAU * 0.5 * i as f32 / playing::RATE).sin())
        .collect();
    let moving = play(&mut *make(&[]), 512, &[&low, &low, &up, &swung], 1);
    assert!(size(&moving) > 0.01, "{}", size(&moving));
}

/// Players who join or leave, or differ more, make no click.
#[test]
fn a_moved_control_makes_no_click() {
    let usual = bend(&bowed(&mut *make(&[]), 24_000));
    for index in [
        StringSection::PLAYERS,
        StringSection::DIFFERENCE,
        StringSection::VIBRATO,
    ] {
        let spec = &STRING_SECTION.params[index];
        for to in [spec.min, spec.max] {
            let mut module = make(&[]);
            bowed(&mut *module, 24_000);
            module.set_param(index, to);
            let moved = bowed(&mut *module, 4800);
            assert!(
                bend(&moved) < 3.0 * usual,
                "{} to {to}: {} {usual}",
                spec.name,
                bend(&moved)
            );
        }
    }
}

/// The same sound for any block size, from a reset, and from a copy.
#[test]
fn any_block_size_a_reset_and_a_copy_sound_the_same() {
    let frames = 6000;
    let (low, up) = (vec![0.0; frames], vec![0.9; frames]);
    let inputs: [&[f32]; 4] = [&low, &up, &up, &low];
    let mut module = make(&[]);
    let whole = play(&mut *module, 512, &inputs, 1);
    let mut copy = make(&[]);
    assert!(copy.copy_state_from(&*module));
    assert_eq!(play(&mut *module, 512, &inputs, 1), play(&mut *copy, 512, &inputs, 1));
    module.reset();
    assert_eq!(whole, play(&mut *module, 512, &inputs, 1));
    for block in [1, 37] {
        assert_eq!(whole, play(&mut *make(&[]), block, &inputs, 1), "{block}");
    }
}

/// The seed picks the players.
#[test]
fn the_seed_picks_the_players() {
    let with = |seed: f32| bowed(&mut *make(&[(StringSection::SEED, seed)]), 4800);
    assert_ne!(with(1.0), with(2.0));
    assert_eq!(with(2.0), with(2.0));
}

/// An input that is no number leaves a finite sound.
#[test]
fn a_bad_input_stays_finite() {
    let frames = 2400;
    for bad in [f32::NAN, f32::INFINITY, 1e30] {
        let (wrong, up) = (vec![bad; frames], vec![1.0; frames]);
        let sound = play(&mut *make(&[]), 512, &[&wrong, &up, &wrong, &wrong], 1);
        assert!(sound.iter().all(|x| x.is_finite()), "{bad}");
    }
}

/// The face has a bow for each player, says how many there are, and reads the first
/// player's.
#[test]
fn the_face_has_a_bow_for_each_player() {
    let mut params = PARAMS.map(|spec| spec.default);
    let FaceDraw::Body { shape, .. } = FACE.draws else {
        panic!("not a body");
    };
    assert!(matches!(shape(&params), BodyShape::Section { bows: 8, .. }));
    assert_eq!(words(&params), BodyWords::Counts(8, "players"));
    // Whether the bows turn or not, it says how many play.
    params[BOW_LENGTH] = 1.0 - params[BOW_LENGTH];
    assert_eq!(words(&params), BodyWords::Counts(8, "players"));
    params[WEIGHT] = 1.5;
    assert_eq!(words(&params), BodyWords::Says("Growls"));
    params[TECHNIQUE] = 8.0;
    assert_eq!(words(&params), BodyWords::Time("Rings"));
    assert!(matches!(shape(&params), BodyShape::Section { bows: 0, .. }));
    let mut module = make(&[]);
    bowed(&mut *module, 24_000);
    let mut values = [0.0; 3];
    module.displays(&mut values);
    assert!(values[0] > 0.1 && values[2] > 0.05, "{values:?}");
}

/// A second voice has players of its own, from the same Seed.
#[test]
fn each_voice_has_its_own_players() {
    let frames = 4800;
    let (low, up) = (vec![0.0; frames], vec![1.0; frames]);
    let inputs: [&[f32]; 4] = [&low, &up, &up, &low];
    let voice = |voice| play_as(voice, &mut *make(&[]), &inputs, 1);
    assert_eq!(voice(1), voice(1));
    assert_ne!(voice(1), voice(2));
}

/// A Seed that changes at every sample picks new players once in each note, and with the
/// arm alone once in each of its strokes.
#[test]
fn a_moving_seed_is_taken_once_a_stroke() {
    let frames = 48_000;
    let (low, up) = (vec![0.0; frames], vec![1.0; frames]);
    let notes: Vec<f32> = (0..frames).map(|i| f32::from(u8::from(i % 12_000 < 9600))).collect();
    let arm: Vec<f32> = (0..frames)
        .map(|i| (std::f32::consts::TAU * 2.0 * i as f32 / playing::RATE).sin())
        .collect();
    let taken = |gate: &[f32], arm: &[f32]| {
        let mut module = make(&[]);
        let mut last = 0;
        let mut times = 0;
        for i in 0..frames {
            module.set_param(StringSection::SEED, (i % 60_000 + 2) as f32);
            let inputs: [&[f32]; 4] = [&low[i..=i], &gate[i..=i], &up[i..=i], &arm[i..=i]];
            let _ = play(&mut *module, 1, &inputs, 1);
            let active = module.as_any().downcast_ref::<StringSection>().unwrap().active;
            times += usize::from(active != last);
            last = active;
        }
        times
    };
    assert_eq!(taken(&notes, &low), 4, "four notes");
    // Four turns, the start, and the section as it is made.
    assert_eq!(taken(&low, &arm), 6, "an arm that turns four times");
    assert_eq!(taken(&low, &low), 1, "nothing plays");
}

/// A quick Legato run, eight notes a second, handed round eight voices as Note
/// input hands them out: each copy hears a note once a second, so at Lean 100% each
/// leans, and at Lean 0 every note starts as the bow alone starts it (bowed-string.md,
/// rule 20).
#[test]
fn a_run_over_eight_voices() {
    const NOTES: usize = 24;
    let frames = ((NOTES as f32 / 8.0 + 0.5) * playing::RATE) as usize;
    let start = |n: usize| (n as f32 / 8.0 * playing::RATE) as usize;
    let held = (0.11 * playing::RATE) as usize;
    let window = (0.01 * playing::RATE) as usize;
    let early = (0.03 * playing::RATE) as usize;
    // How far each note is below its own loudest, 30 ms in, in decibels.
    let below = |lean: f32| -> Vec<f32> {
        let mut gaps = Vec::new();
        for voice in 0..8 {
            let mut module = make(&[(TECHNIQUE, 1.0), (StringSection::LEAN, lean)]);
            let mine: Vec<usize> = (voice..NOTES).step_by(8).collect();
            let gate: Vec<f32> = (0..frames)
                .map(|i| f32::from(u8::from(mine.iter().any(|&n| i >= start(n) && i < start(n) + held))))
                .collect();
            let low = vec![0.0; frames];
            let up = vec![1.0; frames];
            let sound = play(module.as_mut(), 512, &[&low, &gate, &up, &low], 1);
            for &n in &mine {
                let at = start(n);
                let loudest = (at..at + held - window)
                    .map(|i| size(&sound[i..i + window]))
                    .fold(0.0, f32::max);
                gaps.push(20.0 * (loudest / size(&sound[at + early..at + early + window])).log10());
            }
        }
        gaps
    };
    let leaning = below(1.0);
    let upright = below(0.0);
    for (n, (lean, still)) in leaning.iter().zip(&upright).enumerate() {
        // A viola from rest is still rising 30 ms in: 9 to 16 dB below its loudest.
        assert!(*still < 18.0, "note {n} at Lean 0 is {still} dB below its loudest");
        // Leaning, each voice is further below: 17 to 30 dB.
        assert!(
            *lean > still + 4.0,
            "note {n} at Lean 1: {lean} dB, at Lean 0: {still} dB"
        );
    }
}

/// The face's rows name the choices of Instrument, each once, from the
/// highest lowest note to the lowest (bowed-string.md, Face).
#[test]
fn the_faces_rows_are_the_instruments() {
    let choices = STRING_SECTION.params[bowing::INSTRUMENT].options.choices;
    assert_eq!(ROWS.len(), choices.len());
    for (row, &choice) in ROWS.iter().enumerate() {
        assert_eq!(ROW_NAMES[row], choices[choice], "row {row}");
    }
    let mut seen = ROWS.to_vec();
    seen.sort_unstable();
    assert_eq!(seen, (0..choices.len()).collect::<Vec<_>>());
}

/// The chosen row follows Instrument, and the bows its players.
#[test]
fn the_face_draws_the_instrument_in_use() {
    let mut params: Vec<f32> = STRING_SECTION.params.iter().map(|spec| spec.default).collect();
    for (row, &choice) in ROWS.iter().enumerate() {
        params[bowing::INSTRUMENT] = choice as f32;
        let BodyShape::Section { chosen, bows, .. } = shape(&params) else {
            panic!("a section");
        };
        assert_eq!(usize::from(chosen), row);
        assert_eq!(bows, count_of(params[StringSection::PLAYERS]));
    }
}
