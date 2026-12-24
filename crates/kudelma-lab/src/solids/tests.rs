//! What each bar and bell must do, apart from what the lab's report measures.

use super::*;
use crate::instrument::find;
use crate::player::Player;
use crate::scene::Scene;
use kudelma_analysis::tone;

const RATE: f32 = 48_000.0;

/// `id` plays `hz` for `length` seconds, and is heard for `seconds`. `set`
/// names controls and their values, with a percentage as a share of 1.
fn played(id: &str, hz: f32, velocity: f32, [length, seconds]: [f64; 2], set: &[(&str, f32)]) -> Vec<f32> {
    let index = find(id).unwrap();
    let mut scene = Scene::of_one_note(index, hz, length, seconds);
    scene.notes[0].velocity = velocity;
    for (name, value) in set {
        let controls = crate::instrument::catalogue()[index].controls;
        let k = controls.iter().position(|control| control.id == *name).unwrap();
        scene.controls[k] = if controls[k].unit == "%" { 100.0 * value } else { *value };
    }
    Player::of_scene(scene, RATE).play(seconds)
}

/// How high one partial stands in `sound`, in decibels.
fn partial(sound: &[f32], hz: f32) -> f64 {
    let window = tone::harmonic_window(f64::from(RATE), f64::from(hz));
    let sound = &sound[..window.max(9600).min(sound.len())];
    tone::harmonics(sound, f64::from(RATE), f64::from(hz), 1)[0]
}

/// How high one frequency stands in a whole sound, in decibels, with a Hann
/// window.
fn single(sound: &[f32], hz: f32) -> f64 {
    let turn = std::f64::consts::TAU * f64::from(hz) / f64::from(RATE);
    let count = sound.len() as f64;
    let (mut re, mut im) = (0.0, 0.0);
    for (i, x) in sound.iter().enumerate() {
        let window = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / count).cos();
        let (sin, cos) = (turn * i as f64).sin_cos();
        re += window * f64::from(*x) * cos;
        im += window * f64::from(*x) * sin;
    }
    20.0 * (4.0 * re.hypot(im) / count).max(1e-12).log10()
}

/// The mean frequency of the first fifth of a second.
fn bright(sound: &[f32]) -> f64 {
    let mut reader = tone::Spectrum::new(8192);
    let mut levels = vec![0.0; reader.bins()];
    reader.read(&sound[..8192], &mut levels);
    tone::brightness(&levels, f64::from(RATE)).unwrap()
}

/// The size of a part of a sound, from one time to another.
fn size(sound: &[f32], from: f32, to: f32) -> f32 {
    let part = &sound[(from * RATE) as usize..(to * RATE) as usize];
    (part.iter().map(|x| x * x).sum::<f32>() / part.len() as f32).sqrt()
}

/// Every partial of the six kinds with no pairs rings where its table says.
#[test]
fn partials_ring_where_the_tables_say() {
    for (id, kind, hz) in [
        ("marimba", Solid::Marimba, 130.81),
        ("xylophone", Solid::Xylophone, 349.23),
        ("vibraphone", Solid::Vibraphone, 174.61),
        ("glockenspiel", Solid::Glockenspiel, 783.99),
        ("celesta", Solid::Celesta, 261.63),
        ("kalimba", Solid::Kalimba, 196.0),
    ] {
        let hard = [("hardness", 1.0)];
        let sound = played(id, hz, 1.0, [0.5, 0.5], &hard);
        for (ratio, _) in kind.partials(hz) {
            let at = hz * ratio;
            let found = tone::partial_near(&sound[..9600], f64::from(RATE), f64::from(at), 60.0).unwrap();
            let off = tone::cents(found, f64::from(at));
            assert!(off.abs() < 8.0, "{id}: {at} Hz is {off} cents off");
        }
    }
}

/// Each partial of a bell or a bowl rings as a pair: one mode where its table
/// says, and one just above, where the beats put it. Both are set from the pitch
/// the note is tuned to, as the strongest partial carries it.
#[test]
fn pairs_ring_on_both_modes() {
    for (id, kind, hz) in [
        ("tubular-bells", Solid::TubularBells, 523.25),
        ("singing-bowl", Solid::SingingBowl, 220.0),
    ] {
        // Two beats a second need a long look to come apart.
        let sound = played(id, hz, 1.0, [8.0, 8.0], &[("hardness", 1.0), ("beats", 4.0)]);
        for (ratio, _) in kind.partials(hz).filter(|(_, pair)| *pair).take(3) {
            let at = hz * ratio;
            let apart = 4.0 * ratio.sqrt();
            let height = |hz: f32| single(&sound[..4 * 48_000], hz);
            let between = height(at + 0.5 * apart);
            for mode in [at, at + apart] {
                assert!(height(mode) > between + 6.0, "{id}: nothing rings at {mode} Hz");
            }
        }
    }
}

/// A bar struck over its cord, at 22.4% from the end, hardly sounds its first
/// mode, and one struck in the middle none of its second.
#[test]
fn the_place_chooses_the_modes() {
    let at = |place: f32| {
        played(
            "marimba",
            130.81,
            1.0,
            [0.5, 0.5],
            &[("place", place), ("hardness", 1.0)],
        )
    };
    let (cord, usual, middle) = (at(0.224), at(0.42), at(0.5));
    let (over, beside) = (partial(&cord, 130.81), partial(&usual, 130.81));
    assert!(over < beside - 25.0, "{over}, not {beside}");
    let second = 130.81 * 3.92;
    assert!(partial(&middle, second) < partial(&usual, second) - 20.0);
}

/// A harder mallet and a faster blow are brighter, and a faster one louder.
#[test]
fn hard_and_fast_is_bright() {
    for id in ["marimba", "vibraphone", "tubular-bells", "singing-bowl"] {
        let one = |velocity, hardness| played(id, 261.63, velocity, [1.0, 1.0], &[("hardness", hardness)]);
        assert!(bright(&one(1.0, 0.9)) > 1.05 * bright(&one(1.0, 0.2)), "{id}");
        assert!(bright(&one(1.0, 0.6)) > bright(&one(0.2, 0.6)), "{id}");
        assert!(
            size(&one(1.0, 0.6), 0.0, 0.2) > 3.0 * size(&one(0.2, 0.6), 0.0, 0.2),
            "{id}"
        );
    }
}

/// Letting go stops an instrument with dampers and leaves the others ringing.
#[test]
fn only_dampers_stop_a_note() {
    for (id, stops) in [
        ("vibraphone", true),
        ("tubular-bells", true),
        ("celesta", true),
        ("singing-bowl", false),
        ("glockenspiel", false),
    ] {
        let held = played(id, 440.0 * 2.0, 1.0, [1.0, 1.0], &[]);
        let let_go = played(id, 440.0 * 2.0, 1.0, [0.2, 1.0], &[]);
        let left = size(&let_go, 0.7, 0.9) / size(&held, 0.7, 0.9);
        assert_eq!(left < 0.05, stops, "{id}: {left}");
        assert_eq!(left > 0.95, !stops, "{id}: {left}");
    }
}

/// A pair beats as often as it is told to.
#[test]
fn a_bowl_beats_as_set() {
    let sound = played(
        "singing-bowl",
        220.0,
        1.0,
        [4.0, 4.0],
        &[("beats", 2.0), ("hardness", 0.0)],
    );
    // The level each 20 ms has its lowest points half a second apart.
    let levels: Vec<f32> = (0..190)
        .map(|i| size(&sound, 0.1 + 0.02 * i as f32, 0.12 + 0.02 * i as f32))
        .collect();
    let lows: Vec<usize> = (12..178)
        .filter(|&i| (i - 12..=i + 12).all(|j| levels[j] >= levels[i]))
        .collect();
    assert!(lows.len() >= 5, "{lows:?}");
    for pair in lows.windows(2) {
        assert!((24..=26).contains(&(pair[1] - pair[0])), "{lows:?}");
    }
}

/// An open tube makes the first mode louder, and shut it leaves a third.
#[test]
fn the_tube_moves_the_first_mode() {
    let first = |tube| {
        partial(
            &played("vibraphone", 349.23, 1.0, [0.5, 0.5], &[("tube", tube)]),
            349.23,
        )
    };
    let fell = first(1.0) - first(0.0);
    assert!((8.0..10.0).contains(&fell), "{fell} dB");
}

/// A fast roll is louder than one stroke, and no more than three times.
#[test]
fn a_roll_does_not_add_up_without_end() {
    let index = find("marimba").unwrap();
    let mut player = Player::new(index, RATE);
    let mut roll = Vec::new();
    for _ in 0..60 {
        player.note(0, 130.81);
        roll.extend(player.play(0.0625));
    }
    let single = played("marimba", 130.81, 1.0, [1.0, 1.0], &[]);
    let ratio = size(&roll, 3.0, 3.5) / size(&single, 0.0, 0.2);
    assert!((1.0..3.0).contains(&ratio), "{ratio}");
}

/// No control makes a click when it moves while the solid rings: no step
/// between two samples is much higher than the sound's own.
#[test]
fn moved_controls_do_not_click() {
    for id in ["marimba", "vibraphone", "tubular-bells", "singing-bowl", "celesta"] {
        let index = find(id).unwrap();
        let controls = crate::instrument::catalogue()[index].controls;
        for (k, control) in controls.iter().enumerate() {
            let step = |moves: bool| {
                let mut player = Player::new(index, RATE);
                player.note(0, 261.63);
                let _ = player.play(0.1);
                if moves {
                    player.set(k, control.at(0.0));
                }
                let mut sound = player.play(0.05);
                if moves {
                    player.set(k, control.at(1.0));
                }
                sound.extend(player.play(0.1));
                sound
                    .windows(3)
                    .map(|x| (x[0] - 2.0 * x[1] + x[2]).abs())
                    .fold(0.0f32, f32::max)
            };
            let (still, moved) = (step(false), step(true));
            assert!(moved < 2.0 * still + 2e-4, "{id} {}: {moved}, not {still}", control.id);
        }
    }
}
