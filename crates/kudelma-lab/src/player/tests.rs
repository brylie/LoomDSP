//! The player: notes, voices, the LFO, and what it does with bad samples.

use super::*;
use crate::instrument::{Control, Tuned, find};
use crate::scene::Note;

/// The rate of every test.
const RATE: f32 = 48_000.0;

/// The largest size of a sample.
fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |most, x| most.max(x.abs()))
}

/// Every instrument is silent before a note, sounds with one, and falls silent
/// after it.
#[test]
fn every_instrument_starts_sounds_and_ends() {
    for (i, entry) in catalogue().iter().enumerate() {
        let mut player = Player::new(i, RATE);
        assert!(peak(&player.play(0.1)) < 1e-3, "{} sounds before a note", entry.id);
        player.note(0, 220.0);
        assert!(peak(&player.play(1.0)) > 0.05, "{} does not sound", entry.id);
        player.release(0);
        let _ = player.play(12.0);
        assert!(peak(&player.play(0.1)) < 0.01, "{} does not end", entry.id);
        assert_eq!(player.faults(), Faults::default(), "{}", entry.id);
    }
}

/// The same scene gives the same samples, bit for bit, and block sizes do not
/// matter.
#[test]
fn a_scene_plays_the_same_every_time() {
    for i in 0..catalogue().len() {
        let scene = Scene::of_one_note(i, 330.0, 0.2, 0.3);
        let whole = Player::of_scene(scene.clone(), RATE).play(0.3);
        let mut again = Player::of_scene(scene, RATE);
        let mut parts = vec![0.0; whole.len()];
        for part in parts.chunks_mut(77) {
            again.fill(part);
        }
        assert!(whole.iter().zip(&parts).all(|(a, b)| a.to_bits() == b.to_bits()));
    }
}

/// A scene's note starts at its time, to the sample, and notes that overlap
/// add up on voices of their own.
#[test]
fn notes_start_on_time_and_overlap() {
    let modal = find("modal-resonator").unwrap();
    let note = |start, hz| Note {
        start,
        length: 0.1,
        hz,
        velocity: 1.0,
    };
    let mut scene = Scene::of_one_note(modal, 200.0, 0.1, 0.5);
    scene.notes = vec![note(0.1, 200.0), note(0.15, 310.0)];
    let mut player = Player::of_scene(scene.clone(), RATE);
    assert_eq!(player.voices.len(), 2);
    let both = player.play(0.5);
    let start = both.iter().position(|&x| x != 0.0).unwrap();
    assert!((4800..4803).contains(&start), "{start}");
    let alone = |k: usize| {
        let mut one = scene.clone();
        one.notes = vec![scene.notes[k]];
        Player::of_scene(one, RATE).play(0.5)
    };
    for ((sum, a), b) in both.iter().zip(alone(0)).zip(alone(1)) {
        assert!((sum - (a + b)).abs() < 1e-5);
    }
}

/// The LFO moves its control to both sides and never past the range, and a
/// control that is set glides there.
#[test]
fn the_lfo_moves_one_control() {
    let mut player = Player::new(find("viola").unwrap(), RATE);
    player.set(0, 0.0);
    player.set_lfo(Some(Lfo {
        control: 0,
        hz: 10.0,
        depth: 0.8,
    }));
    let (mut low, mut high) = (0.0f32, 0.0f32);
    for _ in 0..9600 {
        player.tick();
        low = low.min(player.controls[0]);
        high = high.max(player.controls[0]);
    }
    assert!(
        (-0.6..-0.5).contains(&low) && (0.5..=0.6).contains(&high),
        "{low} {high}"
    );
    let still = player.entry().controls[1].default;
    assert_eq!(player.controls[1], still);
}

/// An instrument that gives what it should not: a huge sample, then NaN.
struct Broken(u32);

impl Instrument for Broken {
    fn tick(&mut self, _: &Play<'_>) -> f32 {
        self.0 += 1;
        if self.0 == 3 { f32::NAN } else { 9.0 }
    }

    fn bytes(&self) -> usize {
        4
    }
}

/// A sample past the limit is held and counted. One that is not finite is
/// silence, is counted, and its copy starts again.
#[test]
fn bad_samples_are_held_and_counted() {
    static BROKEN: Entry = Entry {
        id: "broken",
        name: "Broken",
        sketch: true,
        source: "",
        struck: false,
        pitches: &[],
        tuned: Tuned::Repeats,
        controls: &[Control::new("a", "A", "", [0.0, 1.0], 0.0)],
        make: |_| Box::new(Broken(0)),
    };
    let mut player = Player::new(0, RATE);
    player.entry = &BROKEN;
    (player.targets, player.controls) = (vec![0.0], vec![0.0]);
    player.set_voices(1);
    let heard: Vec<f32> = (0..4).map(|_| player.tick()).collect();
    assert_eq!(heard, [LIMIT, LIMIT, 0.0, LIMIT]);
    assert_eq!(
        player.faults(),
        Faults {
            not_finite: 1,
            limited: 3
        }
    );
    assert_eq!(player.bytes(), 4);
}

/// Calls for a voice, a control, or an instrument that is not there change
/// nothing, and a pitch that is not a number is replaced.
#[test]
fn calls_out_of_range_are_safe() {
    let mut player = Player::new(usize::MAX, RATE);
    assert_eq!(player.entry().id, catalogue().last().unwrap().id);
    player.set(99, 1.0);
    player.note(9, 100.0);
    player.release(9);
    player.bend(9, 100.0);
    player.note(0, f32::NAN);
    assert_eq!(player.voices[0].hz, 220.0);
    player.press(60, f32::NAN, 1.0);
    player.press(60, 220.0, f32::NAN);
    assert!(player.keys.is_empty());
    player.lift(60);
    player.bend_all(f32::NAN);
    assert_eq!(player.bend, 1.0);
}

/// The pitches of the voices that are held, in order.
fn held(player: &Player) -> Vec<f32> {
    let mut held: Vec<f32> = player.voices.iter().filter(|v| v.gate).map(|v| v.hz).collect();
    held.sort_by(f32::total_cmp);
    held
}

/// Keys play chords, each lets go of its own note, and one key more than there
/// are voices takes the oldest.
#[test]
fn keys_play_chords() {
    let mut player = Player::new(find("reed").unwrap(), RATE);
    player.set_voices(3);
    for (key, hz) in [(60, 260.0), (64, 330.0), (67, 390.0)] {
        player.press(key, hz, 1.0);
    }
    assert_eq!(held(&player), [260.0, 330.0, 390.0]);
    player.lift(64);
    assert_eq!(held(&player), [260.0, 390.0]);
    player.press(71, 490.0, 1.0);
    player.press(74, 590.0, 1.0);
    assert_eq!(held(&player), [390.0, 490.0, 590.0]);
    // A key pressed again keeps its voice.
    player.press(74, 590.0, 1.0);
    assert_eq!(held(&player).len(), 3);
    player.let_go();
    assert!(held(&player).is_empty());
}

/// In one-note playing a new key moves the note with no new attack, and letting
/// go of it goes back to the key still down.
#[test]
fn one_note_playing_is_smooth() {
    let mut player = Player::new(find("reed").unwrap(), RATE);
    player.set_one_note(true);
    player.press(60, 260.0, 1.0);
    let _ = player.play(0.01);
    player.press(62, 290.0, 1.0);
    assert_eq!((held(&player), player.voices[0].strike), (vec![290.0], false));
    player.lift(62);
    assert_eq!(held(&player), [260.0]);
    player.lift(60);
    assert!(held(&player).is_empty());
    // A struck instrument strikes each key.
    let mut struck = Player::new(find("marimba").unwrap(), RATE);
    struck.set_one_note(true);
    struck.press(60, 260.0, 1.0);
    let _ = struck.play(0.01);
    struck.press(62, 290.0, 1.0);
    assert!(struck.voices[0].strike);
}

/// Every instrument plays a soft note softer than a hard one, and still plays
/// it.
#[test]
fn every_instrument_follows_velocity() {
    for (i, entry) in catalogue().iter().enumerate() {
        let level = |velocity: f32| {
            let mut player = Player::new(i, RATE);
            player.press(57, 220.0, velocity);
            peak(&player.play(1.0))
        };
        let (soft, hard) = (level(0.3), level(1.0));
        assert!(soft > 0.01 && soft < 0.8 * hard, "{}: {soft} and {hard}", entry.id);
    }
}

/// The pitch wheel moves a held note by its semitones.
#[test]
fn the_pitch_wheel_bends_a_held_note() {
    let mut player = Player::new(find("reed").unwrap(), RATE);
    player.press(57, 220.0, 1.0);
    player.bend_all(2.0);
    let sound = player.play(1.0);
    let found = kudelma_analysis::tone::pitch(&sound[38_400..], f64::from(RATE), 100.0, 500.0).unwrap();
    let off = kudelma_analysis::tone::cents(found.hz, 220.0);
    assert!((off - 200.0).abs() < 10.0, "{off}");
}

/// Instruments of one scene add up, each at its own level.
#[test]
fn instruments_of_a_scene_add_up() {
    let part = |text: &str| Player::of_scene(Scene::parse(text).unwrap(), RATE).play(0.5);
    let (reed, shaker) = (
        "instrument = reed\nnote = 0 1 220\n",
        "instrument = shaker\nnote = 0 1 220\n",
    );
    let both = part(&format!("{reed}{shaker}level = -6.0206\n"));
    for ((sum, a), b) in both.iter().zip(part(reed)).zip(part(shaker)) {
        assert!((sum - (a + 0.5 * b)).abs() < 1e-5);
    }
}

/// The random source steps its control over the range it is given, the same
/// every time.
#[test]
fn the_random_source_steps() {
    let run = || {
        let mut player = Player::new(find("reed").unwrap(), RATE);
        player.random = Some(Lfo {
            control: 1,
            hz: 10.0,
            depth: 0.3,
        });
        // The end of each step, when the glide has got there.
        let values: Vec<f32> = (0..40)
            .map(|_| {
                let _ = player.play(0.1);
                player.controls[1]
            })
            .collect();
        values
    };
    let values = run();
    assert_eq!(values, run());
    let low = values.iter().copied().fold(f32::MAX, f32::min);
    let high = values.iter().copied().fold(f32::MIN, f32::max);
    // The middle is 49, and 0.3 of the range is 22.5.
    assert!(
        (26.0..35.0).contains(&low) && (63.0..72.0).contains(&high),
        "{low} {high}"
    );
}
