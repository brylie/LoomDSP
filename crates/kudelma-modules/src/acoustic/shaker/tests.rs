//! Shaker against its specification.

use super::*;
use crate::acoustic::playing::{self, RATE, brightness, held, play, play_as, size};

/// The module with these parameters set.
fn make(params: &[(usize, f32)]) -> Box<dyn Module> {
    playing::make(&SHAKER, params)
}

/// `frames` samples of one stroke by the gate, held for half of them, with the hand
/// still.
fn stroke(module: &mut dyn Module, velocity: f32, frames: usize) -> Vec<f32> {
    let still = vec![0.0; frames];
    play(
        module,
        512,
        &[&still, &held(frames / 2, frames), &vec![velocity; frames]],
        1,
    )
}

/// `frames` samples of a hand that swings `hz` times a second, with no gate.
fn swung(module: &mut dyn Module, hz: f32, frames: usize) -> Vec<f32> {
    let hand: Vec<f32> = (0..frames)
        .map(|i| 0.5 * (std::f32::consts::TAU * hz * i as f32 / RATE).sin())
        .collect();
    play(module, 512, &[&hand, &vec![0.0; frames], &vec![1.0; frames]], 1)
}

/// What the face reads: the energy, how long it lasts, and the hand.
fn read(module: &dyn Module) -> [f32; 3] {
    let mut values = [9.0; 3];
    module.displays(&mut values);
    values
}

/// The defaults are the algorithm's usual playing, on every instrument.
#[test]
fn the_defaults_are_the_usual_playing() {
    let default = |i: usize| SHAKER.params[i].default;
    for instrument in Instrument::ALL {
        let usual = Settings::usual(instrument);
        assert_eq!(instrument.beads_at(default(Shaker::BEADS)), usual.beads);
        assert_eq!(default(Shaker::SETTLING), usual.settling);
        assert_eq!(default(Shaker::SIZE), usual.size);
        assert_eq!(default(Shaker::RING), usual.ring);
        assert_eq!(default(Shaker::HARDNESS), usual.hardness);
    }
}

/// The list has every instrument of the algorithm, in its order.
#[test]
fn the_list_names_every_instrument() {
    let spec = &SHAKER.params[Shaker::INSTRUMENT];
    assert_eq!(spec.max as usize + 1, Instrument::ALL.len());
    for (index, instrument) in (0u32..).zip(Instrument::ALL) {
        assert_eq!(instrument_of(index as f32), instrument);
    }
}

/// A swinging Motion plays every instrument with no gate, faster is louder, and a
/// still hand is silent wherever it is.
#[test]
fn motion_alone_plays() {
    for index in 0..Instrument::ALL.len() {
        let with = || make(&[(Shaker::INSTRUMENT, index as f32)]);
        let slow = size(&swung(&mut *with(), 1.5, 48_000));
        let fast = size(&swung(&mut *with(), 5.0, 48_000));
        assert!(fast > 1.5 * slow && fast > 0.01, "{index}: {slow}, then {fast}");
        let (still, none) = (vec![0.7; 4800], vec![0.0; 4800]);
        let silent = play(&mut *with(), 512, &[&still, &none, &none], 1);
        assert!(silent.iter().all(|x| *x == 0.0), "{index}");
    }
}

/// A gate alone plays every instrument, louder when it is harder, and no velocity
/// is silent.
#[test]
fn a_gate_alone_plays() {
    for index in 0..Instrument::ALL.len() {
        let with = |velocity| {
            let mut module = make(&[(Shaker::INSTRUMENT, index as f32)]);
            size(&stroke(&mut *module, velocity, 9600))
        };
        assert!(with(1.0) > 1.5 * with(0.4) && with(0.4) > 0.0, "{index}");
        assert_eq!(with(0.0), 0.0, "{index}");
    }
}

/// Motion and Gate add up: together they are louder than either.
#[test]
fn motion_and_gate_add_up() {
    let frames = 24_000;
    let hand: Vec<f32> = (0..frames)
        .map(|i| 0.1 * (std::f32::consts::TAU * 4.0 * i as f32 / RATE).sin())
        .collect();
    let still = vec![0.0; frames];
    let gate: Vec<f32> = (0..frames).map(|i| f32::from(u8::from(i % 6000 < 3000))).collect();
    let soft = vec![0.2; frames];
    let with = |hand: &[f32], gate: &[f32]| size(&play(&mut *make(&[]), 512, &[hand, gate, &soft], 1));
    let both = with(&hand, &gate);
    assert!(both > 1.1 * with(&hand, &still) && both > 1.1 * with(&still, &gate));
}

/// Each seed and each side has hits of its own, and the same ones on each run.
#[test]
fn each_seed_has_its_own_hits() {
    let with = |seed| make(&[(Shaker::SEED, seed)]);
    let mut first = with(1.0);
    let sound = stroke(&mut *first, 1.0, 4800);
    assert_ne!(sound, stroke(&mut *with(2.0), 1.0, 4800));
    first.reset();
    assert_eq!(sound, stroke(&mut *first, 1.0, 4800));
    assert_ne!(word(1, 0), word(1, 1));
}

/// The same playing gives the same samples in any block size, with every control
/// on its way.
#[test]
fn any_block_size_plays_the_same() {
    let frames = 9600;
    let hand: Vec<f32> = (0..frames).map(|i| (i as f32 * 0.002).sin()).collect();
    let gate: Vec<f32> = (0..frames).map(|i| f32::from(u8::from(i % 1500 < 700))).collect();
    let velocity = vec![0.8; frames];
    for index in 0..Instrument::ALL.len() {
        let with = |block| {
            let mut module = make(&[(Shaker::INSTRUMENT, index as f32)]);
            for gliding in GLIDING {
                module.set_param(gliding, SHAKER.params[gliding].max);
            }
            play(&mut *module, block, &[&hand, &gate, &velocity], 1)
        };
        let whole = with(512);
        assert_eq!(whole, with(1), "{index}");
        assert_eq!(whole, with(77), "{index}");
    }
}

/// Another copy that takes over the state goes on with the same samples.
#[test]
fn a_copy_goes_on_with_the_hits() {
    for index in [1, 2] {
        let mut first = make(&[(Shaker::INSTRUMENT, index as f32), (Shaker::SEED, 9.0)]);
        let _ = swung(&mut *first, 4.0, 5000);
        let mut second = make(&[]);
        assert!(second.copy_state_from(&*first));
        assert_eq!(swung(&mut *first, 4.0, 4800), swung(&mut *second, 4.0, 4800));
    }
}

/// Inputs that are no numbers leave the sound finite, the hand stays where it was,
/// and the next good stroke plays.
#[test]
fn bad_inputs_do_not_stay() {
    for index in 0..Instrument::ALL.len() {
        let mut module = make(&[(Shaker::INSTRUMENT, index as f32)]);
        let bad = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::NAN];
        let sound = play(&mut *module, 4, &[&bad, &[0.0, 1.0, 0.0, 1.0], &bad], 1);
        assert!(sound.iter().all(|x| *x == 0.0), "{index}: {sound:?}");
        let _ = swung(&mut *module, 0.0, 512);
        let after = stroke(&mut *module, 1.0, 4800);
        assert!(after.iter().all(|x| x.is_finite()) && size(&after) > 1e-3, "{index}");
    }
}

/// The lights: the hand in the middle and no energy at rest, then energy that
/// settles. The time follows the control that sets it.
#[test]
fn the_displays_tell_the_playing() {
    let mut maracas = make(&[(Shaker::SETTLING, 2.0)]);
    let _ = swung(&mut *maracas, 0.0, 512);
    let [swing, lasts, hand] = read(&*maracas);
    assert_eq!([swing, hand], [0.0, 0.5]);
    assert!((lasts - Instrument::Maracas.settles_for(2.0)).abs() < 1e-6);
    let _ = play(
        &mut *maracas,
        512,
        &[&vec![0.0; 1024], &held(1024, 1024), &vec![1.0; 1024]],
        1,
    );
    assert!((0.2..=1.0).contains(&read(&*maracas)[0]), "{:?}", read(&*maracas));
}

/// The face draws more beads for more Beads, and a larger shell for more
/// Size: evenly, from 55% of the largest at the lowest.
#[test]
fn the_face_draws_the_controls() {
    let at = |changes: &[(usize, f32)]| {
        let mut params: Vec<f32> = SHAKER.params.iter().map(|p| p.default).collect();
        for &(index, value) in changes {
            params[index] = value;
        }
        shape(&params)
    };
    for (beads, drawn) in [(0.0, 8), (0.5, 24), (1.0, 40)] {
        assert_eq!(
            at(&[(Shaker::BEADS, beads)]),
            BodyShape::Shell { beads: drawn, size: 73 }
        );
    }
    for (size, drawn) in [(0.6, 55), (1.0, 73), (1.6, 100)] {
        let BodyShape::Shell { size: shown, .. } = at(&[(Shaker::SIZE, size)]) else {
            panic!("a shell");
        };
        assert_eq!(shown, drawn, "Size {size}");
    }
}

/// A second voice has hits of its own, from the same Seed.
#[test]
fn each_voice_has_its_own_hits() {
    let frames = 4800;
    let (still, up) = (vec![0.0; frames], vec![1.0; frames]);
    let inputs: [&[f32]; 3] = [&still, &up, &up];
    let voice = |voice| play_as(voice, &mut *make(&[]), &inputs, 1);
    assert_eq!(voice(1), voice(1));
    assert_ne!(voice(1), voice(2));
}

/// Hardness goes from dull to bright on every instrument, with the usual one in the
/// middle, and changes how loud it is by little.
#[test]
fn hardness_is_brightness() {
    for instrument in 0..Instrument::ALL.len() {
        let with = |hardness| {
            let mut module = make(&[(Shaker::INSTRUMENT, instrument as f32), (Shaker::HARDNESS, hardness)]);
            stroke(&mut *module, 1.0, 24_000)
        };
        let [soft, usual, hard] = [0.0, 0.5, 1.0].map(with);
        let bright = [&soft, &usual, &hard].map(|sound| brightness(sound));
        assert!(
            1.02 * bright[0] < bright[1] && 1.02 * bright[1] < bright[2],
            "{instrument}: {bright:?}"
        );
        for sound in [&soft, &hard] {
            let louder = size(sound) / size(&usual);
            assert!((0.7..1.42).contains(&louder), "{instrument}: {louder}");
        }
    }
}

/// Motion, Gate and Velocity each have a finite playing range. After a
/// very large input the grains still land. The whole stroke, including
/// the return, must equal one played at the ends of those ranges.
#[test]
fn the_shaker_settles_like_an_ordinary_throw_after_huge_inputs() {
    use kudelma_core::{TransportSettings, input, output, param};
    use kudelma_test::{EXTREME_FLIP, EXTREME_FRAMES, EXTREME_RENDER, EXTREME_SETTLE, EXTREME_START, Harness, Signal};

    let end = EXTREME_START + EXTREME_FRAMES;
    let input = |rest, first, second| {
        Signal::from_fn(move |i| {
            if (EXTREME_START..EXTREME_FLIP).contains(&i) {
                first
            } else if (EXTREME_FLIP..end).contains(&i) {
                second
            } else {
                rest
            }
        })
    };
    let shaker = Instrument::ALL.iter().position(|&i| i == Instrument::Shaker).unwrap() as f32;
    let stroke = |running, a: f32, b: f32, extreme| {
        let positive = |v: f32| if extreme { v } else { v.max(0.0) };
        Harness::new(&SHAKER)
            .frames(EXTREME_RENDER)
            .transport(TransportSettings {
                running,
                ..TransportSettings::default()
            })
            .param(param!(SHAKER, "instrument"), shaker)
            .input(input!(SHAKER, "motion"), input(0.0, a, b))
            .input(input!(SHAKER, "gate"), input(0.0, positive(a), positive(b)))
            .input(input!(SHAKER, "velocity"), input(1.0, positive(a), positive(b)))
            .render()
    };
    let out = output!(SHAKER, "out");
    for running in [false, true] {
        for (a, b) in [(1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
            let large = stroke(running, a * f32::MAX, b * f32::MAX, true);
            let ordinary = stroke(running, a, b, false);
            let samples = ordinary.output(out);
            assert_eq!(large.output(out), samples);
            let later = &samples[end + EXTREME_SETTLE..];
            // The stroke outlasts the recovery window, then comes to rest.
            assert!(later.iter().any(|v| v.abs() > 0.001));
            assert!(samples[EXTREME_RENDER - 480..].iter().all(|v| v.abs() < 0.001));
        }
    }
}
