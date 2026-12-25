//! Bowed String against its specification.

use super::*;
use crate::acoustic::bowing::{
    BOW_LENGTH, INSTRUMENT, POSITION, SPEED, TECHNIQUE, WEIGHT, instrument_of, shape, technique_of, words,
};
use crate::acoustic::playing::{self, RATE, bend, held, play, play_as, size};
use kudelma_core::{BodyShape, BodyWords};
use kudelma_dsp::bowed::{Instrument, Settings, Technique};

/// The module with these parameters set.
fn make(params: &[(usize, f32)]) -> Box<dyn Module> {
    playing::make(&BOWED_STRING, params)
}

/// One note at middle C, held for `held_for` of `frames` samples.
fn bowed(module: &mut dyn Module, held_for: usize, frames: usize) -> Vec<f32> {
    let (middle_c, still) = (vec![0.0; frames], vec![0.0; frames]);
    play(
        module,
        512,
        &[&middle_c, &held(held_for, frames), &vec![1.0; frames], &still],
        3,
    )
}

/// The sound, the bow, and the turns of `inputs`.
fn all_outputs(module: &mut dyn Module, inputs: &[&[f32]]) -> [Vec<f32>; 3] {
    let frames = inputs[0].len();
    let mut out: [Vec<f32>; 3] = core::array::from_fn(|_| vec![0.0; frames]);
    for start in (0..frames).step_by(512) {
        let end = (start + 512).min(frames);
        let parts: Vec<&[f32]> = inputs.iter().map(|input| &input[start..end]).collect();
        let mut outs: Vec<&mut [f32]> = out.iter_mut().map(|out| &mut out[start..end]).collect();
        kudelma_core::testing::run(module, RATE, &parts, &[true; 4], &mut outs, &[]);
    }
    out
}

/// What the face reads: the swing, how long it lasts, and the bow.
fn read(module: &dyn Module) -> [f32; 3] {
    let mut values = [9.0; 3];
    module.displays(&mut values);
    values
}

/// The defaults are the algorithm's usual playing.
#[test]
fn the_defaults_are_the_usual_playing() {
    let default = |i: usize| BOWED_STRING.params[i].default;
    let usual = Settings::usual(Instrument::Viola);
    assert_eq!(instrument_of(default(INSTRUMENT)), usual.instrument);
    assert_eq!(technique_of(default(TECHNIQUE)), usual.technique);
    let ours = [SPEED, WEIGHT, POSITION, bowing::BODY, bowing::MUTE, bowing::HAIR].map(default);
    assert_eq!(
        ours,
        [
            usual.speed,
            usual.weight,
            usual.place,
            usual.body,
            usual.mute,
            usual.hair
        ]
    );
    assert_eq!(default(BOW_LENGTH) >= 0.5, usual.turns);
}

/// Each control is where the shared code looks for it, and both lists have every
/// choice of the algorithm.
#[test]
fn the_lists_name_every_choice() {
    for (index, name) in [
        (INSTRUMENT, "instrument"),
        (TECHNIQUE, "technique"),
        (SPEED, "speed"),
        (WEIGHT, "weight"),
        (POSITION, "position"),
        (BOW_LENGTH, "bow_length"),
        (bowing::BODY, "body"),
        (bowing::MUTE, "mute"),
        (bowing::HAIR, "hair"),
    ] {
        assert_eq!(BOWED_STRING.params[index].name, name);
    }
    assert_eq!(
        BOWED_STRING.params[INSTRUMENT].options.choices.len(),
        Instrument::ALL.len()
    );
    assert_eq!(
        BOWED_STRING.params[TECHNIQUE].options.choices.len(),
        Technique::ALL.len()
    );
}

/// Every instrument plays from a gate alone, with every technique.
#[test]
fn a_gate_alone_plays_every_technique() {
    for instrument in 0..Instrument::ALL.len() {
        for technique in 0..Technique::ALL.len() {
            let mut module = make(&[(INSTRUMENT, instrument as f32), (TECHNIQUE, technique as f32)]);
            let sound = bowed(&mut *module, 24_000, 24_000);
            assert!(size(&sound) > 0.005, "{instrument} {technique}: {}", size(&sound));
            assert!(sound.iter().all(|x| x.abs() < 1.0), "{instrument} {technique}");
        }
    }
}

/// An arm that swings plays with no gate, and one that is still does not.
#[test]
fn an_arm_alone_plays() {
    let frames = 48_000;
    let (low, up) = (vec![0.0; frames], vec![1.0; frames]);
    let swung: Vec<f32> = (0..frames)
        .map(|i| 0.8 * (std::f32::consts::TAU * 0.5 * i as f32 / RATE).sin())
        .collect();
    let moving = play(&mut *make(&[]), 512, &[&low, &low, &up, &swung], 3);
    assert!(size(&moving) > 0.01, "{}", size(&moving));
    let still = play(&mut *make(&[]), 512, &[&low, &low, &up, &up], 3);
    assert_eq!(size(&still), 0.0);
}

/// Bow goes from 0 to 1 and back, and Turn fires once at each end, for one sample.
#[test]
fn the_bow_turns_once_at_each_end() {
    let frames = 10 * 48_000;
    let (low, up) = (vec![0.0; frames], vec![1.0; frames]);
    let [_, bow, turn] = all_outputs(&mut *make(&[]), &[&low, &up, &up, &low]);
    assert!(bow.iter().all(|x| (0.0..=1.0).contains(x)));
    let turns: Vec<usize> = (0..frames).filter(|&i| turn[i] > 0.0).collect();
    assert!(turn.iter().all(|&x| x == 0.0 || x == 1.0));
    // A bow at 0.2 m/s lasts about 3 s, so there are three ends in 10 s.
    assert_eq!(turns.len(), 3, "{turns:?}");
    let at: Vec<f32> = turns.iter().map(|&i| bow[i]).collect();
    assert!(at[0] > 0.95 && at[1] < 0.05 && at[2] > 0.95, "{at:?}");
}

/// An endless bow never turns, and starts again at 0.
#[test]
fn an_endless_bow_never_turns() {
    let frames = 5 * 48_000;
    let (low, up) = (vec![0.0; frames], vec![1.0; frames]);
    let [_, bow, turn] = all_outputs(&mut *make(&[(BOW_LENGTH, 0.0)]), &[&low, &up, &up, &low]);
    assert!(turn.iter().all(|&x| x == 0.0));
    assert_eq!(bow.windows(2).filter(|x| x[1] < x[0]).count(), 1);
}

/// A change of Technique during a note is not heard in that note.
#[test]
fn a_note_keeps_its_technique() {
    let frames = 24_000;
    let (low, up) = (vec![0.0; frames], vec![1.0; frames]);
    let play_with = |change: bool| {
        let mut module = make(&[]);
        let first = play(&mut *module, 512, &[&low, &up, &up, &low], 3);
        if change {
            module.set_param(TECHNIQUE, 5.0);
        }
        let rest = play(&mut *module, 512, &[&low, &up, &up, &low], 3);
        [first, rest].concat()
    };
    assert_eq!(play_with(false), play_with(true));
}

/// A slower velocity is a slower bow, which is softer and lasts longer, and it is
/// followed while the note is held.
#[test]
fn velocity_is_the_speed_of_the_bow() {
    let frames = 48_000;
    let (low, up) = (vec![0.0; frames], vec![1.0; frames]);
    let falls: Vec<f32> = (0..frames).map(|i| if i < frames / 2 { 1.0 } else { 0.3 }).collect();
    let [full, full_bow, _] = all_outputs(&mut *make(&[]), &[&low, &up, &up, &low]);
    let [soft, soft_bow, _] = all_outputs(&mut *make(&[]), &[&low, &up, &falls, &low]);
    let late = frames * 3 / 4;
    assert!(size(&soft[late..]) < 0.9 * size(&full[late..]));
    assert!(soft_bow[frames - 1] < 0.8 * full_bow[frames - 1]);
}

/// Every control moved as far as it goes while a note sounds steps no harder than
/// the string itself does, before the move or once it has settled at its new place.
#[test]
fn a_moved_control_makes_no_click() {
    let frames = 24_000;
    let (low, up) = (vec![0.0; frames], vec![1.0; frames]);
    let inputs: [&[f32]; 4] = [&low, &up, &up, &low];
    for index in [SPEED, WEIGHT, POSITION, bowing::BODY, bowing::MUTE, bowing::HAIR] {
        let spec = &BOWED_STRING.params[index];
        for to in [spec.min, spec.max] {
            let mut module = make(&[]);
            let before = bend(&play(&mut *module, 512, &inputs, 3));
            module.set_param(index, to);
            let after = play(&mut *module, 64, &inputs, 3);
            let (moved, settled) = after.split_at(4800);
            let usual = before.max(bend(settled));
            assert!(
                bend(moved) < 1.5 * usual,
                "{} to {to}: {} {usual}",
                spec.name,
                bend(moved)
            );
        }
    }
}

/// The same sound for any block size, and from a reset.
#[test]
fn any_block_size_and_a_reset_sound_the_same() {
    let frames = 12_000;
    let (low, up) = (vec![0.0; frames], vec![0.9; frames]);
    let gate = held(8000, frames);
    let arm: Vec<f32> = (0..frames).map(|i| i as f32 / frames as f32).collect();
    let inputs: [&[f32]; 4] = [&low, &gate, &up, &arm];
    let mut module = make(&[]);
    let whole = play(&mut *module, 512, &inputs, 3);
    module.reset();
    assert_eq!(whole, play(&mut *module, 512, &inputs, 3));
    for block in [1, 37] {
        assert_eq!(whole, play(&mut *make(&[]), block, &inputs, 3), "{block}");
    }
}

/// A copy that takes over plays on as the first would have.
#[test]
fn a_swap_goes_on() {
    let frames = 9600;
    let (low, up) = (vec![0.0; frames], vec![1.0; frames]);
    let inputs: [&[f32]; 4] = [&low, &up, &up, &low];
    let mut first = make(&[(INSTRUMENT, 2.0)]);
    play(&mut *first, 512, &inputs, 3);
    let mut second = make(&[(INSTRUMENT, 2.0)]);
    assert!(second.copy_state_from(&*first));
    assert_eq!(play(&mut *first, 512, &inputs, 3), play(&mut *second, 512, &inputs, 3));
}

/// The seed picks the noise of the hair and how the hand drifts. With no hair
/// and a still hand it changes nothing.
#[test]
fn the_seed_picks_the_noise() {
    let with = |seed: f32, hair: f32, vibrato: f32| {
        bowed(
            &mut *make(&[
                (BowedString::SEED, seed),
                (bowing::HAIR, hair),
                (BowedString::VIBRATO, vibrato),
            ]),
            9600,
            9600,
        )
    };
    assert_ne!(with(1.0, 0.4, 0.0), with(2.0, 0.4, 0.0));
    assert_eq!(with(1.0, 0.4, 12.0), with(1.0, 0.4, 12.0));
    assert_ne!(with(1.0, 0.0, 12.0), with(2.0, 0.0, 12.0));
    assert_eq!(with(1.0, 0.0, 0.0), with(2.0, 0.0, 0.0));
}

/// An input that is no number leaves a finite sound.
#[test]
fn a_bad_input_stays_finite() {
    let frames = 4800;
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1e30] {
        let sound = play(
            &mut *make(&[]),
            512,
            &[
                &vec![bad; frames],
                &vec![1.0; frames],
                &vec![bad; frames],
                &vec![bad; frames],
            ],
            3,
        );
        assert!(sound.iter().all(|x| x.is_finite()), "{bad}");
    }
}

/// The face reads a swing, the time that a bow lasts, and how much of it is used.
#[test]
fn the_face_reads_the_bow() {
    let mut module = make(&[]);
    assert_eq!(read(&*module)[0], 0.0);
    bowed(&mut *module, 48_000, 48_000);
    let [swing, lasts, used] = read(&*module);
    assert!((0.1..=1.0).contains(&swing), "{swing}");
    assert!((lasts - Instrument::Viola.bow_for(0.2)).abs() < 0.01, "{lasts}");
    assert!((0.2..0.5).contains(&used), "{used}");
    let mut plucked = make(&[(TECHNIQUE, 8.0)]);
    bowed(&mut *plucked, 4800, 4800);
    assert_eq!(read(&*plucked)[1], Instrument::Viola.rings_for());
}

/// The corner says what a player most needs to know, and a plucked string has no
/// bow.
#[test]
fn the_corner_says_what_matters() {
    let mut params = PARAMS.map(|spec| spec.default);
    assert_eq!(words(&params), BodyWords::Time("Bow"));
    params[BOW_LENGTH] = 0.0;
    assert_eq!(words(&params), BodyWords::Says("Endless"));
    params[WEIGHT] = 1.2;
    assert_eq!(words(&params), BodyWords::Says("Growls"));
    params[SPEED] = 0.0;
    assert_eq!(words(&params), BodyWords::Says("Still"));
    assert!(matches!(
        shape(&params, 1),
        BodyShape::Bowed {
            bows: 1,
            weight: 120,
            turns: false
        }
    ));
    params[TECHNIQUE] = 8.0;
    assert_eq!(words(&params), BodyWords::Time("Rings"));
    assert!(matches!(shape(&params, 1), BodyShape::Bowed { bows: 0, .. }));
}

/// What the descriptions say a pluck does not use changes nothing in its sound, and
/// what they do not say does.
#[test]
fn a_pluck_uses_what_its_controls_say() {
    let with = |index: usize, value: f32| bowed(&mut *make(&[(TECHNIQUE, 8.0), (index, value)]), 9600, 12_000);
    let usual = with(TECHNIQUE, 8.0);
    for (index, spec) in PLAYER.iter().enumerate().skip(SPEED) {
        let unused = spec.description.contains("Not used when plucked.");
        for value in [spec.min, spec.max] {
            if value != spec.default {
                assert_eq!(with(index, value) == usual, unused, "{} at {value}", spec.name);
            }
        }
    }
}

/// A second voice has noise in the hair of its own, from the same Seed.
#[test]
fn each_voice_has_its_own_noise() {
    let frames = 4800;
    let (low, up) = (vec![0.0; frames], vec![1.0; frames]);
    let inputs: [&[f32]; 4] = [&low, &up, &up, &low];
    let voice = |voice| play_as(voice, &mut *make(&[]), &inputs, 3);
    assert_eq!(voice(1), voice(1));
    assert_ne!(voice(1), voice(2));
}

/// A Seed that changes at every sample picks new noise once in each note, and with the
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
        let mut last = 1;
        let mut times = 0;
        for i in 0..frames {
            module.set_param(BowedString::SEED, (i % 60_000 + 2) as f32);
            let inputs: [&[f32]; 4] = [&low[i..=i], &gate[i..=i], &up[i..=i], &arm[i..=i]];
            let _ = play(&mut *module, 1, &inputs, 3);
            let active = module.as_any().downcast_ref::<BowedString>().unwrap().active;
            times += usize::from(active != last);
            last = active;
        }
        times
    };
    assert_eq!(taken(&notes, &low), 4, "four notes");
    // Four turns, and the start.
    assert_eq!(taken(&low, &arm), 5, "an arm that turns four times");
    assert_eq!(taken(&low, &low), 0, "nothing plays");
}
