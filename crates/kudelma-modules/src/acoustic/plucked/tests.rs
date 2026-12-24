//! Plucked String against its specification.

use super::*;
use crate::acoustic::playing::{self, bend, brightness, held, play, size};

/// The module with these parameters set.
fn make(params: &[(usize, f32)]) -> Box<dyn Module> {
    playing::make(&PLUCKED_STRING, params)
}

/// One note at middle C, held for `key` of `frames` samples.
fn pluck(string: &mut dyn Module, velocity: f32, key: usize, frames: usize) -> Vec<f32> {
    let (pitch, velocity) = (vec![0.0; frames], vec![velocity; frames]);
    play(string, 512, &[&pitch, &held(key, frames), &velocity], 1)
}

/// `frames` samples with nothing played.
fn rest(string: &mut dyn Module, frames: usize) -> Vec<f32> {
    let still = vec![0.0; frames];
    play(string, 512, &[&still, &still, &still], 1)
}

/// The defaults are the algorithm's usual playing, on every instrument.
#[test]
fn the_defaults_are_the_usual_playing() {
    let default = |i: usize| PLUCKED_STRING.params[i].default;
    for instrument in Instrument::ALL {
        let usual = Settings::usual(instrument, 440.0);
        let near = |a: f32, b: f32| (a - b).abs() < 1e-6;
        assert!(near(instrument.hardness_at(default(Strings::HARDNESS)), usual.hardness));
        assert!(near(instrument.place_at(default(Strings::POSITION)), usual.place));
        assert_eq!(default(Strings::RING), usual.ring);
        assert_eq!(default(Strings::DAMP), usual.damp);
        assert_eq!(default(Strings::BODY), usual.body);
        assert_eq!(technique_of(default(Strings::TECHNIQUE)), usual.technique);
    }
}

/// Every choice of a list is one of the algorithm's, in its order.
#[test]
fn the_lists_name_every_choice() {
    let last = |i: usize| PLUCKED_STRING.params[i].max as usize + 1;
    assert_eq!(last(Strings::INSTRUMENT), Instrument::ALL.len());
    assert_eq!(last(Strings::TECHNIQUE), Technique::ALL.len());
    assert_eq!(instrument_of(5.0), Instrument::Kora);
    assert_eq!(technique_of(1.0), Technique::Harmonic);
}

/// A string rings out with Let ring on, and stops at the gate's end with it
/// off, on every instrument.
#[test]
fn let_ring_decides_at_the_end_of_the_gate() {
    for instrument in 0..6 {
        let with = |let_ring| {
            let mut string = make(&[(Strings::INSTRUMENT, instrument as f32), (Strings::LET_RING, let_ring)]);
            size(&pluck(&mut *string, 1.0, 4800, 24_000)[19_200..])
        };
        let (on, off) = (with(1.0), with(0.0));
        assert!(on > 1e-3, "{instrument}: {on}");
        assert!(off < 0.05 * on, "{instrument}: {off} of {on}");
    }
}

/// Velocity makes a note louder and brighter, and no velocity makes none.
#[test]
fn velocity_is_loudness_and_brightness() {
    let with = |velocity| pluck(&mut *make(&[]), velocity, 2400, 9600);
    let (hard, soft) = (with(1.0), with(0.3));
    assert!(size(&hard) > 2.0 * size(&soft) && size(&soft) > 0.0);
    assert!(brightness(&hard) > 1.05 * brightness(&soft));
    assert_eq!(size(&with(0.0)), 0.0);
}

/// A pitch that moves while the string rings is followed, which is a bend.
#[test]
fn pitch_is_followed_while_it_rings() {
    let frames = 48_000;
    let moved: Vec<f32> = (0..frames).map(|i| if i < 12_000 { 0.0 } else { 0.1 }).collect();
    let sound = play(
        &mut *make(&[]),
        512,
        &[&moved, &held(frames, frames), &vec![1.0; frames]],
        1,
    );
    let whole = f64::from(playing::RATE);
    let hz = |part: &[f32], near: f64| {
        kudelma_analysis::tone::pitch(part, whole, near * 0.8, near * 1.2)
            .unwrap()
            .hz
    };
    let middle = f64::from(pitch::to_hz(0.0));
    let cents = |found: f64, wanted: f64| 1200.0 * (found / wanted).log2().abs();
    assert!(cents(hz(&sound[2400..12_000], middle), middle) < 5.0);
    assert!(cents(hz(&sound[14_400..28_800], 2.0 * middle), 2.0 * middle) < 5.0);
}

/// Harmonic sounds an octave above the note.
#[test]
fn a_harmonic_sounds_an_octave_up() {
    for instrument in 0..6 {
        let mut string = make(&[(Strings::INSTRUMENT, instrument as f32), (Strings::TECHNIQUE, 1.0)]);
        let sound = pluck(&mut *string, 1.0, 24_000, 24_000);
        let found = kudelma_analysis::tone::pitch(&sound[4800..], f64::from(playing::RATE), 100.0, 1000.0).unwrap();
        let octave = 2.0 * f64::from(pitch::to_hz(0.0));
        let cents = 1200.0 * (found.hz / octave).log2();
        assert!(cents.abs() < 5.0, "{instrument}: {cents}");
    }
}

/// The controls that wait for a pluck change nothing on a string that rings
/// (plucked-string.md, rule 2).
#[test]
fn some_controls_wait_for_the_pluck() {
    for (index, value) in [
        (Strings::INSTRUMENT, 4.0),
        (Strings::TECHNIQUE, 1.0),
        (Strings::HARDNESS, 1.0),
        (Strings::POSITION, 0.0),
        (Strings::BODY, 0.0),
    ] {
        let (mut same, mut other) = (make(&[]), make(&[]));
        let _ = pluck(&mut *same, 1.0, 2400, 4800);
        let _ = pluck(&mut *other, 1.0, 2400, 4800);
        other.set_param(index, value);
        assert_eq!(rest(&mut *same, 4800), rest(&mut *other, 4800), "{index}");
        assert_ne!(
            pluck(&mut *same, 1.0, 2400, 4800),
            pluck(&mut *other, 1.0, 2400, 4800),
            "{index}"
        );
    }
}

/// Ring and Damp make no click when they jump while the string rings.
#[test]
fn a_jump_makes_no_click() {
    for instrument in 0..6 {
        for index in [Strings::RING, Strings::DAMP] {
            let spec = &PLUCKED_STRING.params[index];
            for (from, to) in [(spec.min, spec.max), (spec.max, spec.min)] {
                let jumps = |moves: bool| {
                    let mut string = make(&[(Strings::INSTRUMENT, instrument as f32), (index, from)]);
                    let _ = pluck(&mut *string, 1.0, 2400, 4800);
                    if moves {
                        string.set_param(index, to);
                    }
                    bend(&rest(&mut *string, 4800))
                };
                let (still, moved) = (jumps(false), jumps(true));
                assert!(
                    moved < 1.5 * still + 1e-3,
                    "{instrument} {} {from}: {moved}, not {still}",
                    spec.name
                );
            }
        }
    }
}

/// The same notes give the same samples in any block size and on any run.
#[test]
fn any_block_size_plays_the_same() {
    let frames = 9600;
    let gate: Vec<f32> = (0..frames).map(|i| f32::from(u8::from(i % 1500 < 700))).collect();
    let pitch: Vec<f32> = (0..frames).map(|i| (i / 400) as f32 * 0.01).collect();
    let velocity = vec![0.8; frames];
    for instrument in 0..6 {
        let with = |block| {
            let mut string = make(&[(Strings::INSTRUMENT, instrument as f32), (Strings::LET_RING, 0.0)]);
            play(&mut *string, block, &[&pitch, &gate, &velocity], 1)
        };
        let whole = with(512);
        assert_eq!(whole, with(1));
        assert_eq!(whole, with(77));
    }
}

/// Another copy that takes over the state goes on with the same samples, and one
/// made for another sample rate takes nothing.
#[test]
fn a_copy_goes_on_with_the_note() {
    let mut first = make(&[(Strings::INSTRUMENT, 4.0)]);
    let _ = pluck(&mut *first, 1.0, 2400, 4800);
    let mut second = make(&[]);
    assert!(second.copy_state_from(&*first));
    assert_eq!(rest(&mut *first, 4800), rest(&mut *second, 4800));
    let mut slow = Strings::new(&ModuleConfig {
        sample_rate: 44_100.0,
        max_block: 512,
    });
    assert!(!slow.copy_state_from(&*first));
}

/// Inputs that are no numbers leave the sound finite, and the next good note
/// plays.
#[test]
fn bad_inputs_do_not_stay() {
    let mut string = make(&[]);
    let bad = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::NAN];
    let sound = play(&mut *string, 4, &[&bad, &[0.0, 1.0, 0.0, 1.0], &bad], 1);
    assert!(sound.iter().all(|x| x.is_finite()));
    let _ = rest(&mut *string, 512);
    let after = pluck(&mut *string, 1.0, 2400, 4800);
    assert!(after.iter().all(|x| x.is_finite()) && size(&after) > 1e-3);
}

/// The lights: at rest no swing and the chosen instrument's ring time, then a
/// swing that falls.
#[test]
fn the_displays_tell_the_note() {
    let mut string = make(&[(Strings::RING, 2.0), (Strings::INSTRUMENT, 2.0)]);
    let read = |string: &dyn Module| {
        let mut values = [9.0; 2];
        string.displays(&mut values);
        values
    };
    let _ = rest(&mut *string, 512);
    let [swing, rings] = read(&*string);
    assert_eq!(swing, 0.0);
    let real = Instrument::Harp.rings_for(pitch::to_hz(0.0));
    assert!((rings - 2.0 * real).abs() < 1e-2, "{rings}");
    let _ = pluck(&mut *string, 1.0, 2400, 2400);
    let [early, _] = read(&*string);
    assert!((0.05..=1.0).contains(&early), "{early}");
    let _ = rest(&mut *string, 48_000);
    assert!(read(&*string)[0] < early);
}

/// The ring time that the face tells counts the hand on the string.
#[test]
fn the_ring_time_counts_damp() {
    let told = |damp| {
        let mut string = make(&[(Strings::DAMP, damp)]);
        let _ = rest(&mut *string, 4800);
        let mut values = [0.0; 2];
        string.displays(&mut values);
        values[1]
    };
    assert!(told(1.0) < 0.1 * told(0.0), "{} {}", told(1.0), told(0.0));
}

/// After a reset the module plays as a new one does.
#[test]
fn a_reset_forgets_the_note() {
    let frames = 4800;
    let (high, up) = (vec![0.2; frames], vec![1.0; frames]);
    let mut string = make(&[]);
    let _ = play(&mut *string, 512, &[&high, &up, &up], 1);
    string.reset();
    assert_eq!(
        pluck(&mut *string, 1.0, 2400, frames),
        pluck(&mut *make(&[]), 1.0, 2400, frames)
    );
}
