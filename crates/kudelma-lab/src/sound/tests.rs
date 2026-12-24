//! The numbers of whole sounds.

use super::*;
use crate::find;
use crate::player::Player;
use crate::report::RATE;
use crate::scene::Scene;

/// One second of instrument `id` at `hz`.
fn note(id: &str, hz: f32) -> Vec<f32> {
    Player::of_scene(Scene::of_one_note(find(id).unwrap(), hz, 1.0, 1.0), RATE).play(1.0)
}

/// A plucked note's pitch is found with no hint, and every form of its numbers
/// has a line for each moment.
#[test]
fn a_note_is_measured() {
    let sound = Sound::measure(&note("kalimba", 196.0), f64::from(RATE), None, STEP);
    assert!(tone::cents(sound.hz.unwrap(), 196.0).abs() < 2.0);
    assert_eq!((sound.harmonics.len(), sound.moments.len()), (HARMONICS, 20));
    assert!(sound.moments[3].hz.is_some_and(|hz| (hz - 196.0).abs() < 0.5));
    assert!(sound.moments[0].level > sound.moments[19].level);
    let text = sound.text("a pluck");
    assert!(text.starts_with("a pluck: 1.00 s, pitch 196.0"), "{text}");
    assert_eq!(text.lines().count(), 3 + HARMONICS);
    let table = sound.table();
    let lines: Vec<&str> = table.lines().collect();
    assert_eq!(lines.len(), 21);
    assert!(lines.iter().all(|line| line.split(',').count() == 4 + HARMONICS));
    assert!(lines[2].starts_with("0.050,196"), "{}", lines[2]);
    let json: serde_json::Value = serde_json::from_str(&sound.json()).unwrap();
    assert_eq!(json["moments"].as_array().unwrap().len(), 20);
}

/// A bar's partials are found at the ratios of a free bar.
#[test]
fn a_bars_partials_are_listed() {
    let modal = find("modal-resonator").unwrap();
    let mut scene = Scene::of_one_note(modal, 220.0, 1.0, 1.0);
    scene.controls[0] = 1.0;
    let sound = Sound::measure(&Player::of_scene(scene, RATE).play(1.0), f64::from(RATE), None, STEP);
    for ratio in [1.0, 2.757, 5.404] {
        let hz = 220.0 * ratio;
        assert!(
            sound.partials.iter().any(|partial| (partial.hz - hz).abs() < 1.0),
            "{hz}: {:?}",
            sound.partials
        );
    }
}

/// Noise has a level and no pitch, and its table leaves the pitch empty.
#[test]
fn noise_has_no_pitch() {
    let mut seed = 5;
    let noise: Vec<f32> = (0..24_000).map(|_| kudelma_dsp::noise::next_white(&mut seed)).collect();
    let sound = Sound::measure(&noise, f64::from(RATE), None, STEP);
    assert_eq!((sound.hz, sound.harmonics.len()), (None, 0));
    assert!(sound.text("noise").contains("pitch - Hz"));
    assert!(sound.table().lines().nth(1).unwrap().starts_with("0.000,,"));
}

/// Nothing, silence, and a pitch that makes no sense are measured without
/// harm, and a long sound has a table that is not too long.
#[test]
fn odd_sounds_are_safe() {
    let rate = f64::from(RATE);
    assert_eq!(Sound::measure(&[], rate, None, STEP).moments.len(), 0);
    let silence = Sound::measure(&[0.0; 4800], rate, Some(1e9), 0.0);
    assert_eq!((silence.hz, silence.onset), (None, None));
    assert!(silence.partials.is_empty());
    let long = Sound::measure(&vec![0.0; 48_000 * 200], rate, None, STEP);
    assert!(long.moments.len() <= 2000);
}
