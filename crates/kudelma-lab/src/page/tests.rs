//! The page's calls, as the browser makes them. Each test has a thread of its
//! own, and so a state of its own.

use super::*;
use crate::instrument::{catalogue, find};

/// The rate of every test.
const RATE: f32 = 48_000.0;

/// Puts `samples` where the page would.
fn give(samples: &[f32]) {
    lab_samples(samples.len());
    with(|state| state.samples.copy_from_slice(samples));
}

/// Puts `text` where the page would, and returns its length.
fn write(text: &str) -> usize {
    lab_text(text.len());
    with(|state| state.text[..text.len()].copy_from_slice(text.as_bytes()));
    text.len()
}

/// What the page reads from the text buffer.
fn read(len: usize) -> serde_json::Value {
    with(|state| serde_json::from_slice(&state.text[..len]).unwrap())
}

/// The next block.
fn run() -> Vec<f32> {
    lab_run();
    with(|state| state.numbers.clone())
}

/// A sine.
fn sine(hz: f32, peak: f32, len: usize) -> Vec<f32> {
    (0..len)
        .map(|i| peak * (std::f32::consts::TAU * hz * i as f32 / RATE).sin())
        .collect()
}

/// The page gets every instrument with its controls.
#[test]
fn the_page_reads_the_catalogue() {
    let list = read(lab_catalogue());
    assert_eq!(list.as_array().unwrap().len(), catalogue().len());
    assert_eq!(list[0]["id"], "violin");
    assert_eq!(list[0]["controls"][1]["scale"], "ratio");
    let solid = &list[find("modal-resonator").unwrap()];
    assert_eq!(solid["controls"][0]["scale"]["choice"][2], "Plate");
}

/// Live play: silence with no instrument, then a note that follows the calls.
#[test]
fn the_page_plays_live() {
    assert_eq!(run(), vec![0.0; BLOCK]);
    lab_choose(find("modal-resonator").unwrap(), RATE);
    assert!(run().iter().all(|&x| x == 0.0));
    lab_set(0, 1.0);
    lab_lfo(1, 2.0, 0.1);
    lab_lfo(99, 2.0, 0.1);
    lab_one_note(1);
    lab_one_note(0);
    lab_bend(1.0);
    lab_press(69, 440.0, 1.0);
    assert!(run().iter().any(|&x| x.abs() > 0.1));
    lab_lift(69);
    lab_let_go();
    assert_eq!((lab_limited(), lab_limit()), (0, LIMIT));
}

/// The page plays a scene as the command does, bit for bit on one machine.
#[test]
fn the_page_plays_what_the_command_plays() {
    let text = "instrument = nylon-guitar\nseconds = 1\nnote = 0 1 220\nlfo = body 3 0.2";
    let expected = Player::of_scene(Scene::parse(text).unwrap(), RATE).play(0.2);
    lab_play_scene(write(text), RATE);
    let heard: Vec<f32> = (0..9600 / BLOCK).flat_map(|_| run()).collect();
    assert_eq!(heard, expected);
    // A scene that cannot be read changes nothing.
    lab_play_scene(write("nonsense"), RATE);
    assert!(run().iter().any(|&x| x != 0.0));
}

/// The page learns what a scene holds, or what is wrong with it.
#[test]
fn the_page_reads_a_scene() {
    let good = read(lab_read_scene(write("instrument = reed\nbreath = 60")));
    assert_eq!(good["scene"]["controls"][0], 60.0);
    assert!(good["error"].is_null());
    let bad = read(lab_read_scene(write("instrument = reed\nbreath = 600")));
    assert!(bad["scene"].is_null());
    assert!(bad["error"].as_str().unwrap().starts_with("line 2"));
}

/// Each measurement reaches the page.
#[test]
fn the_page_measures() {
    let tone = sine(1500.0, 0.5, 4096);
    give(&tone);
    assert_eq!(lab_spectrum(), 2049);
    let loudest = with(|state| (0..2049).max_by(|&a, &b| state.numbers[a].total_cmp(&state.numbers[b])));
    assert_eq!(loudest, Some(128));
    assert_eq!(lab_window(1500.0, RATE), 128);
    give(&tone[..128]);
    lab_levels(1500.0, RATE, 2);
    let levels = with(|state| state.numbers.clone());
    assert_eq!(levels.len(), 3);
    assert!((levels[0] + 6.0).abs() < 0.1 && (levels[1] + 6.0).abs() < 0.1 && levels[2] < -60.0);
    give(&sine(200.0, 0.5, 9600));
    assert!((lab_pitch(RATE, 80.0, 500.0) - 200.0).abs() < 0.1);
    assert!(lab_loudness(RATE) < 0.0);
    give(&[0.0; 9600]);
    assert_eq!(lab_pitch(RATE, 80.0, 500.0), 0.0);
    give(&[0.0, -6.0, -12.0, -18.0, -24.0]);
    assert!((lab_decay(0.1) - 1.0).abs() < 1e-4);
    give(&[-6.0; 5]);
    assert_eq!(lab_decay(0.1), 0.0);
}

/// The page saves a picture, a table, and JSON of what it holds.
#[test]
fn the_page_saves_files() {
    give(&sine(200.0, 0.5, 24_000));
    let file = |what: u32, hz: f32| {
        let len = lab_file(what, hz, RATE);
        with(|state| state.text[..len].to_vec())
    };
    assert!(file(PICTURE, 200.0).starts_with(b"\x89PNG"));
    assert!(file(TABLE, 0.0).starts_with(b"seconds,pitch_hz"));
    let json: serde_json::Value = serde_json::from_slice(&file(2, 0.0)).unwrap();
    assert!((json["hz"].as_f64().unwrap() - 200.0).abs() < 0.1);
}
