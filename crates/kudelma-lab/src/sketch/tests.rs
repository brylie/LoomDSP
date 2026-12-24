//! The parts the sketches share, and what each model must do.

use super::*;
use crate::instrument::{Play, catalogue, find};
use crate::player::Player;
use crate::scene::Scene;

/// The rate of every test.
const RATE: f32 = 48_000.0;

/// A gesture rises while the note is held, falls after it, and starts at the
/// first note's pitch with no glide.
#[test]
fn a_gesture_follows_the_note() {
    let mut hand = Gesture::new(RATE);
    let mut play = Play {
        hz: 300.0,
        gate: true,
        strike: true,
        velocity: 1.0,
        controls: &[0.0; 4],
    };
    hand.tick(&play);
    assert_eq!(hand.hz, 300.0);
    (0..9600).for_each(|_| hand.tick(&play));
    assert!(hand.level > 0.99);
    play.gate = false;
    (0..19_200).for_each(|_| hand.tick(&play));
    assert!(hand.level < 0.01);
}

/// The sound of `id` at 220 Hz with control `index` at `value`, after it has
/// settled.
fn settled(id: &str, index: usize, value: f32) -> Vec<f32> {
    let mut scene = Scene::of_one_note(find(id).unwrap(), 220.0, 1.5, 1.5);
    scene.controls[index] = value;
    Player::of_scene(scene, RATE).play(1.5)[57_600..].to_vec()
}

/// The size of a sound.
fn rms(sound: &[f32]) -> f32 {
    (sound.iter().map(|x| x * x).sum::<f32>() / sound.len() as f32).sqrt()
}

/// A still bow is silent, and a bow drawn either way plays the same note as
/// loudly.
#[test]
fn the_bow_works_both_ways() {
    assert!(rms(&settled("viola", 0, 0.0)) < 1e-3);
    let (there, back) = (settled("viola", 0, 0.2), settled("viola", 0, -0.2));
    assert!(rms(&there) > 0.05);
    assert!((rms(&there) / rms(&back) - 1.0).abs() < 0.02);
}

/// The reed is silent below a third of the pressure that shuts it and speaks
/// above, as the theory says (Fletcher, section 6).
#[test]
fn the_reed_needs_a_third_of_the_closing_pressure() {
    assert!(rms(&settled("reed", 0, 25.0)) < 0.02);
    assert!(rms(&settled("reed", 0, 45.0)) > 0.1);
}

/// A still player makes no sound on a flute or a brass.
#[test]
fn no_breath_is_silence() {
    for id in ["flute", "brass"] {
        assert!(rms(&settled(id, 0, 0.0)) < 1e-3, "{id}");
    }
}

/// Every sketch counts its buffers in its size, and each voice of it is under the
/// limit of 64 KB. A section counts as the voices of its players.
#[test]
fn a_copy_knows_its_size() {
    for entry in catalogue() {
        let copy = (entry.make)(RATE);
        let bytes = copy.bytes() / copy.voices();
        assert!((64..64 * 1024).contains(&bytes), "{}: {bytes}", entry.id);
    }
    assert!((find("viola").map(|i| (catalogue()[i].make)(RATE).bytes())) > Some(16_000));
}

/// A filter set for 48 kHz does the same at another rate.
#[test]
fn a_filter_keeps_its_tone_at_another_rate() {
    assert!((at_rate(0.6, RATE) - 0.6).abs() < 1e-6);
    let seconds = |share: f32, rate: f32| -1.0 / (1.0 - share).ln() / rate;
    let (here, there) = (seconds(0.3, RATE), seconds(at_rate(0.3, 96_000.0), 96_000.0));
    assert!((here / there - 1.0).abs() < 1e-4);
    assert_eq!(lag(0.5), 1.0);
    let mut kept = Kept::new();
    assert_eq!(kept.of(2.0, |x| x + 1.0), 3.0);
    assert_eq!(kept.of(2.0, |_| unreachable!()), 3.0);
}

/// Every instrument plays the lowest and the highest notes that the lab takes,
/// and some between, also where a string has few partials.
#[test]
fn the_whole_range_can_be_played() {
    use crate::player::{HIGHEST, LOWEST};
    for (index, entry) in catalogue().iter().enumerate() {
        for hz in [LOWEST, 1000.0, 3999.0, 4000.0, 4001.0, HIGHEST] {
            let mut player = Player::of_scene(Scene::of_one_note(index, hz, 0.05, 0.1), RATE);
            let sound = player.play(0.1);
            assert_eq!(player.faults().not_finite, 0, "{} at {hz} Hz", entry.id);
            assert!(sound.iter().all(|x| x.is_finite()));
        }
    }
}

/// The ear's curve is the K-weighting of ITU-R BS.1770 within 1 dB.
#[test]
fn the_ear_is_the_k_weighting() {
    use kudelma_analysis::tone;
    use kudelma_dsp::ring::heard;
    let loud = |hz: f32| {
        let turn = std::f32::consts::TAU * hz / RATE;
        let sound: Vec<f32> = (0..48_000).map(|i| (turn * i as f32).sin()).collect();
        tone::loudest(&sound, f64::from(RATE))
    };
    let middle = loud(500.0);
    for hz in [60.0, 125.0, 250.0, 1000.0, 2000.0, 4000.0, 8000.0] {
        let said = 20.0 * f64::from((heard(hz) / heard(500.0)).log10());
        let real = loud(hz) - middle;
        assert!((said - real).abs() < 1.0, "{hz} Hz: {said}, not {real}");
    }
}
