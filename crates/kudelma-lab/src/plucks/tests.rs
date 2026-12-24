//! What each plucked string must do, apart from what the lab's report measures.

mod wire;

use super::*;
use crate::instrument::{catalogue, find};
use crate::player::Player;
use crate::scene::Scene;
use kudelma_analysis::tone;

const RATE: f32 = 48_000.0;

const ALL: [(&str, Plucker); 6] = [
    ("nylon-guitar", Plucker::NylonGuitar),
    ("harp", Plucker::Harp),
    ("steel-guitar", Plucker::SteelGuitar),
    ("lute", Plucker::Lute),
    ("koto", Plucker::Koto),
    ("kora", Plucker::Kora),
];

/// A hard plectrum, in percent, as the lab counts it.
const HARD: f32 = 90.0;

/// `id` plays `hz` for `length` seconds, and is heard for `seconds`. `set`
/// names controls and their values.
fn played(id: &str, hz: f32, [length, seconds]: [f64; 2], set: &[(&str, f32)]) -> Vec<f32> {
    let index = find(id).unwrap();
    let mut scene = Scene::of_one_note(index, hz, length, seconds);
    for (name, value) in set {
        let controls = catalogue()[index].controls;
        let k = controls.iter().position(|control| control.id == *name).unwrap();
        scene.controls[k] = *value;
    }
    Player::of_scene(scene, RATE).play(seconds)
}

/// The size of a part of a sound, from one time to another.
fn size(sound: &[f32], from: f32, to: f32) -> f32 {
    let part = &sound[(from * RATE) as usize..(to * RATE) as usize];
    (part.iter().map(|x| x * x).sum::<f32>() / part.len() as f32).sqrt()
}

/// A string plucked at a fifth of its length has no fifth partial.
#[test]
fn the_place_leaves_partials_out() {
    let set = [("place", 20.0), ("body", 0.0), ("hardness", HARD)];
    let sound = played("nylon-guitar", 110.0, [0.5, 0.5], &set);
    let levels = tone::harmonics(&sound, f64::from(RATE), 110.0, 6);
    assert!(
        levels[4] < levels[3] - 15.0 && levels[4] < levels[5] - 15.0,
        "{levels:?}"
    );
}

/// A harmonic leaves out every odd partial, so it sounds an octave up.
#[test]
fn a_harmonic_is_an_octave_up() {
    for (id, _) in ALL {
        let sound = played(id, 220.0, [0.5, 0.5], &[("technique", 1.0), ("body", 0.0)]);
        let levels = tone::harmonics(&sound, f64::from(RATE), 220.0, 3);
        assert!(
            levels[0] < levels[1] - 25.0 && levels[2] < levels[1] - 10.0,
            "{id}: {levels:?}"
        );
    }
}

/// Letting go stops a guitar's string, and not a harp's, unless the player says
/// otherwise.
#[test]
fn let_ring_lets_it_ring() {
    for (id, kind) in ALL {
        let left = |set: &[(&str, f32)]| {
            let sound = played(id, 220.0, [0.3, 1.2], set);
            size(&sound, 0.9, 1.1) / size(&sound, 0.1, 0.3)
        };
        assert_eq!(left(&[]) > 0.05, kind.rings_on(), "{id}");
        assert!(left(&[("let-ring", 0.0)]) < 0.01, "{id}");
        assert!(left(&[("let-ring", 1.0)]) > 0.05, "{id}");
    }
}

/// Fast repeats of one string, and any jump from note to note, make no click
/// and do not grow.
#[test]
fn a_new_note_does_not_click() {
    let mut player = Player::new(find("nylon-guitar").unwrap(), RATE);
    let mut last = 0.0f32;
    let mut top = 0.0f32;
    for i in 0..40 {
        player.note(0, [110.0, 110.0, 82.41, 246.94][i % 4]);
        // While the finger lands, the old note fades in small steps.
        for _ in 0..90 {
            let now = player.tick();
            assert!((now - last).abs() < 0.12, "{} after {last}", now);
            last = now;
        }
        for _ in 0..4710 {
            last = player.tick();
            top = top.max(last.abs());
        }
    }
    assert!(top < 0.9, "{top}");
}

/// No control makes a click when it moves while the string rings.
#[test]
fn moved_controls_do_not_click() {
    let index = find("nylon-guitar").unwrap();
    for (k, control) in catalogue()[index].controls.iter().enumerate() {
        let step = |moves: bool| {
            let mut player = Player::new(index, RATE);
            player.note(0, 196.0);
            let _ = player.play(0.2);
            let mut sound = Vec::new();
            for end in [0.0, 1.0] {
                if moves {
                    player.set(k, control.at(end));
                }
                sound.extend(player.play(0.06));
            }
            sound
                .windows(3)
                .map(|x| (x[0] - 2.0 * x[1] + x[2]).abs())
                .fold(0.0f32, f32::max)
        };
        let (still, moved) = (step(false), step(true));
        assert!(moved < 2.5 * still + 5e-4, "{}: {moved}, not {still}", control.id);
    }
}

/// A bend while the note rings moves the pitch.
#[test]
fn a_string_bends() {
    let mut player = Player::new(find("koto").unwrap(), RATE);
    player.note(0, 293.66);
    let _ = player.play(0.2);
    player.bend_all(2.0);
    let sound = player.play(0.6);
    let found = tone::partial_near(&sound[4800..], f64::from(RATE), 329.63, 60.0).unwrap();
    assert!(tone::cents(found, 329.63).abs() < 5.0, "{found}");
}

/// The body is in the pluck and nothing is worked out after the string: once
/// the pluck has gone, the Body control changes nothing.
#[test]
fn the_body_is_in_the_pluck() {
    for (id, _) in ALL {
        let index = find(id).unwrap();
        let body = catalogue()[index].controls.iter().position(|c| c.id == "body").unwrap();
        let late = |at: f32| {
            let mut player = Player::new(index, RATE);
            player.note(0, 220.0);
            let _ = player.play(3.0);
            player.set(body, at);
            player.play(0.2)
        };
        let (without, with) = (late(0.0), late(100.0));
        let moved = without
            .iter()
            .zip(&with)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        assert!(size(&with, 0.0, 0.2) > 1e-4, "{id} is silent");
        assert!(moved < 1e-5, "{id}: {moved}");
    }
}

/// The lowest and the highest note are in tune, and one beyond them plays at
/// them: B0 and D8, on every instrument.
#[test]
fn the_ends_of_the_range_are_in_tune() {
    for (id, _) in ALL {
        for (asked, wanted) in [
            (25.0f32, 30.868f32),
            (30.868, 30.868),
            (32.703, 32.703),
            (4_698.6, 4_698.6),
            (4_900.0, 4_698.6),
        ] {
            let seconds = if asked < 100.0 { 1.0 } else { 0.4 };
            let sound = played(id, asked, [seconds, seconds], &[]);
            let wide = f64::from(wanted);
            let found = tone::partial_near(&sound[960..], f64::from(RATE), wide, 0.1 * wide).unwrap();
            let cents = tone::cents(found, wide);
            assert!(cents.abs() < 5.0, "{id}, {asked} Hz: {cents} cents");
        }
    }
}
