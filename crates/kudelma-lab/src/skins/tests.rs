//! How each drum sounds, apart from what the lab's report measures. The tables and
//! the promises of the algorithm are tested in `kudelma-dsp`.

use super::*;
use crate::instrument::{catalogue, find};
use crate::player::Player;
use crate::scene::Scene;
use kudelma_analysis::tone;

const RATE: f32 = 48_000.0;

const ALL: [(&str, Drum); 6] = [
    ("timpani", Drum::Timpani),
    ("tom", Drum::Tom),
    ("bass-drum", Drum::BassDrum),
    ("snare-drum", Drum::SnareDrum),
    ("frame-drum", Drum::FrameDrum),
    ("hand-drum", Drum::HandDrum),
];

/// A hard stick, in percent, as the lab counts it.
const HARD: f32 = 80.0;

/// One stroke on `id` at `hz`, heard for `seconds`. `set` names controls and
/// their values.
fn played(id: &str, hz: f32, velocity: f32, seconds: f64, set: &[(&str, f32)]) -> Vec<f32> {
    let index = find(id).unwrap();
    let mut scene = Scene::of_one_note(index, hz, seconds, seconds);
    scene.notes[0].velocity = velocity;
    for (name, value) in set {
        let controls = catalogue()[index].controls;
        let k = controls.iter().position(|control| control.id == *name).unwrap();
        scene.controls[k] = *value;
    }
    Player::of_scene(scene, RATE).play(seconds)
}

/// How high the partial at `hz` stands in `sound`, in decibels.
fn level(sound: &[f32], hz: f32) -> f64 {
    tone::harmonics(sound, f64::from(RATE), f64::from(hz), 1)[0]
}

/// The size of a part of a sound, from one time to another.
fn size(sound: &[f32], from: f32, to: f32) -> f32 {
    let part = &sound[(from * RATE) as usize..(to * RATE) as usize];
    (part.iter().map(|x| x * x).sum::<f32>() / part.len() as f32).sqrt()
}

/// On the drum that was measured, the timpani's modes ring where and as long as
/// the table says.
#[test]
fn timpani_ring_as_measured() {
    // Played soft, so the pitch does not fall.
    let sound = played("timpani", 172.0, 0.2, 1.5, &[("hardness", HARD)]);
    for (hz, seconds) in [(172.0, 0.8), (258.0, 1.7), (338.84, 2.7), (419.68, 1.7), (500.52, 2.6)] {
        let found = tone::partial_near(&sound[4800..24_000], f64::from(RATE), hz, 40.0).unwrap();
        assert!(tone::cents(found, hz).abs() < 3.0, "{hz} Hz is at {found}");
        let part = |from: usize| level(&sound[from..from + 9600], hz as f32);
        let ring = 60.0 * 0.3 / (part(9600) - part(24_000));
        assert!((ring / seconds - 1.0).abs() < 0.12, "{hz} Hz rings {ring} s");
    }
}

/// With no pitch drop, nothing is sharp at any strength.
#[test]
fn the_drop_can_be_left_out() {
    let sound = played("tom", 110.0, 1.0, 0.3, &[("drop", 0.0)]);
    let found = tone::partial_near(&sound[..9600], f64::from(RATE), 110.0, 400.0).unwrap();
    assert!(tone::cents(found, 110.0).abs() < 5.0, "{found}");
}

/// In the middle, only the round modes sound. Near the rim, the others do.
#[test]
fn the_place_chooses_the_modes() {
    let at = |place: f32| {
        let sound = played("timpani", 130.81, 0.3, 0.4, &[("place", place)]);
        level(&sound[2400..], 130.81) - level(&sound[2400..], 130.81 * 0.81)
    };
    assert!(at(100.0) < at(25.0) - 12.0, "{} and {}", at(100.0), at(25.0));
}

/// The snares keep still under a soft stroke, rattle under a hard one, and come
/// after the stick.
#[test]
fn snares_need_a_push() {
    let rattle = |velocity: f32, tension: f32| -> Vec<f32> {
        let with = |snares: f32| {
            let set = [("snares", snares), ("tension", tension)];
            played("snare-drum", 185.0, velocity, 0.3, &set)
        };
        let wires: Vec<f32> = with(100.0).iter().zip(with(0.0)).map(|(a, b)| a - b).collect();
        // Wires at rest still damp the skin a little, so only what they add in
        // the highs counts: the second difference takes away the skin's low
        // tones.
        wires.windows(3).map(|w| w[0] - 2.0 * w[1] + w[2]).collect()
    };
    let soft = rattle(0.04, 100.0);
    assert!(soft.iter().all(|x| x.abs() < 1e-4), "a soft stroke rattles");
    let hard = rattle(1.0, 40.0);
    assert!(size(&hard, 0.0, 0.1) > 0.01);
    assert!(size(&hard, 0.0, 0.002) < 0.35 * size(&hard, 0.006, 0.015));
    let tight = rattle(1.0, 100.0);
    assert!(size(&tight, 0.05, 0.1) < 0.5 * size(&hard, 0.05, 0.1));
}

/// A hand in place changes which part of the bass drum takes the blow. The
/// muffled recording has a thump near 85 Hz and little of the 40 Hz note.
#[test]
fn muffling_the_bass_drum_changes_the_blow() {
    let hit = |damp| played("bass-drum", 40.0, 1.0, 0.6, &[("drop", 0.0), ("damp", damp)]);
    let free = hit(0.0);
    let held = hit(50.0);
    let balance = |x: &[f32]| level(&x[..4800], 84.0) - level(&x[..4800], 40.0);
    assert!(balance(&held) > balance(&free) + 12.0);
    assert!(size(&held, 0.5, 0.6) < 0.1 * size(&held, 0.0, 0.08));
}

/// The long concert tail belongs at the top of Ring. At the usual note a
/// hard stroke loses at least 12 dB more in two seconds at the default.
#[test]
fn the_long_bass_drum_tail_is_a_choice() {
    let tail = |controls: &[(&str, f32)]| {
        let sound = played("bass-drum", 40.0, 1.0, 2.4, controls);
        size(&sound, 2.0, 2.4) / size(&sound, 0.0, 0.08)
    };
    let usual = tail(&[]);
    let long = tail(&[("ring", 3.0)]);
    assert!(long > 4.0 * usual && long > 0.05, "{usual}, {long}");
}

/// A hand on the skin stops it.
#[test]
fn a_hand_stops_the_skin() {
    for (id, drum) in ALL {
        let left = |damp: f32| {
            let sound = played(id, drum.usual_hz(), 0.5, 0.5, &[("damp", damp)]);
            size(&sound, 0.1, 0.15)
        };
        assert!(left(80.0) < 0.1 * left(0.0), "{id}");
    }
}

/// A roll at full strength grows to a level and stays there.
#[test]
fn a_roll_does_not_run_away() {
    for (id, drum) in ALL {
        let mut player = Player::new(find(id).unwrap(), RATE);
        let mut tops = Vec::new();
        for _ in 0..60 {
            player.note(0, drum.usual_hz());
            let sound = player.play(0.06);
            tops.push(sound.iter().fold(0.0f32, |a, b| a.max(b.abs())));
        }
        let top = |part: &[f32]| part.iter().fold(0.0f32, |a, b| a.max(*b));
        assert!(top(&tops) < 0.9, "{id} reaches {}", top(&tops));
        assert!(top(&tops[40..]) < 1.15 * top(&tops[10..40]), "{id} still grows");
    }
}

/// A pedal tunes the skin while it rings, and the next note does not cut off
/// the last.
#[test]
fn a_skin_is_tuned_while_it_rings() {
    let mut player = Player::new(find("timpani").unwrap(), RATE);
    player.note(0, 110.0);
    let _ = player.play(0.2);
    player.bend_all(3.0);
    let sound = player.play(0.6);
    let wanted = 110.0 * 2f64.powf(0.25);
    let found = tone::partial_near(&sound[4800..], f64::from(RATE), wanted, 60.0).unwrap();
    assert!(tone::cents(found, wanted).abs() < 5.0, "{found}");
}

/// No control makes a click when it moves while the skin rings.
#[test]
fn moved_controls_do_not_click() {
    let index = find("snare-drum").unwrap();
    for (k, control) in catalogue()[index].controls.iter().enumerate() {
        let step = |moves: bool| {
            let mut player = Player::new(index, RATE);
            // The rattle is noise, and would hide a click.
            player.set(5, 0.0);
            player.note(0, 185.0);
            let _ = player.play(0.1);
            let mut sound = Vec::new();
            for end in [0.0, 1.0] {
                if moves && k != 5 {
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
