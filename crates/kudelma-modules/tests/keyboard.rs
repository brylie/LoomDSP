//! The Keyboard (`docs/design/note-effects.md`, Keyboard): each key's hold
//! plays a note on the module's own voices.

use kudelma_core::testing::run;
use kudelma_core::{Module, ModuleConfig, PanelRead, param};
use kudelma_modules::ui;

const RATE: f32 = 48_000.0;

/// A Keyboard with its defaults: one voice, Legato.
fn keyboard() -> Box<dyn Module> {
    let create = ui::KEYBOARD.role.factory().expect("a DSP module");
    let mut m = create(&ModuleConfig {
        sample_rate: RATE,
        max_block: 512,
    });
    for (i, spec) in ui::KEYBOARD.params.iter().enumerate() {
        m.set_param(i, spec.default);
    }
    m.reset();
    m
}

/// The parameter index of key `n`, counted from 1.
fn key(n: usize) -> usize {
    param!(ui::KEYBOARD, "key1").index() + n - 1
}

/// Runs one buffer of `frames`; returns pitch, gate, and velocity.
fn play(m: &mut dyn Module, frames: usize) -> [Vec<f32>; 3] {
    let level = vec![0.0; frames];
    let mut outs = vec![vec![0.0; frames]; 5];
    {
        let mut refs: Vec<&mut [f32]> = outs.iter_mut().map(Vec::as_mut_slice).collect();
        run(m, RATE, &[&level], &[false], &mut refs, &[]);
    }
    [outs[0].clone(), outs[1].clone(), outs[2].clone()]
}

/// A held key plays from the next buffer until it is let go, at its pitch
/// and the `velocity` setting.
#[test]
fn a_held_key_plays_until_let_go() {
    let mut m = keyboard();
    let [_, gate, _] = play(m.as_mut(), 8);
    assert!(gate.iter().all(|&g| g == 0.0), "silent with no key");
    m.set_param(key(5), 1.0);
    let [pitch, gate, velocity] = play(m.as_mut(), 8);
    assert!(gate.iter().all(|&g| g == 1.0));
    assert!(
        (pitch[0] - 4.0 / 120.0).abs() < 1e-6,
        "E4, 4 semitones over C4: {}",
        pitch[0]
    );
    assert!((velocity[0] - 0.8).abs() < 1e-6);
    m.set_param(key(5), 0.0);
    let [_, gate, _] = play(m.as_mut(), 8);
    assert!(gate.iter().all(|&g| g == 0.0), "let go");
}

/// A press and a release before the same buffer play a note 10 ms long,
/// at any block size, so an envelope has time to rise.
#[test]
fn a_tap_plays_ten_milliseconds() {
    let tap = (ui::TAP_SECONDS * RATE).round() as usize;
    for frames in [1, 8, 512] {
        let mut m = keyboard();
        m.set_param(key(1), 1.0);
        m.set_param(key(1), 0.0);
        let mut gate: Vec<f32> = Vec::new();
        while gate.len() < tap + 64 {
            gate.extend(play(m.as_mut(), frames)[1].iter());
        }
        assert!(gate[..tap].iter().all(|&g| g == 1.0), "block {frames}");
        assert!(gate[tap..].iter().all(|&g| g == 0.0), "block {frames}");
    }
}

/// Turning `octave` while a key is held never bends it; the next key takes
/// the new octave.
#[test]
fn octave_reaches_the_next_note() {
    let mut m = keyboard();
    m.set_param(key(1), 1.0);
    play(m.as_mut(), 4);
    m.set_param(param!(ui::KEYBOARD, "octave").index(), 1.0);
    let [pitch, _, _] = play(m.as_mut(), 4);
    assert_eq!(pitch[0], 0.0, "C4 stays C4");
    m.set_param(key(1), 0.0);
    m.set_param(key(2), 1.0);
    let [pitch, gate, _] = play(m.as_mut(), 4);
    // The one voice is freed and taken again on one frame: its gate is low
    // for that frame (polyphony.md, rule 21).
    assert_eq!(gate[..2], [0.0, 1.0]);
    assert!((pitch[1] - (0.1 + 1.0 / 120.0)).abs() < 1e-6, "C sharp 5: {}", pitch[1]);
}

/// With one voice in Legato the latest key sounds, and letting it go
/// returns to the key still held, as on MIDI Note.
#[test]
fn one_voice_plays_the_latest_key() {
    let mut m = keyboard();
    m.set_param(key(1), 1.0);
    play(m.as_mut(), 4);
    m.set_param(key(8), 1.0);
    let [pitch, gate, _] = play(m.as_mut(), 4);
    assert_eq!(gate[3], 1.0);
    assert!((pitch[3] - 7.0 / 120.0).abs() < 1e-6, "G4");
    m.set_param(key(8), 0.0);
    let [pitch, gate, _] = play(m.as_mut(), 4);
    assert_eq!(gate[3], 1.0, "C4 still held");
    assert_eq!(pitch[3], 0.0);
}

/// `reset` ends every note; a key still held starts again at the next
/// buffer.
#[test]
fn reset_restarts_a_held_key() {
    let mut m = keyboard();
    m.set_param(key(3), 1.0);
    play(m.as_mut(), 4);
    m.reset();
    let [_, gate, _] = play(m.as_mut(), 4);
    assert_eq!(gate[0], 1.0, "held again");
}

/// The spoken line names the range played and the keys held.
#[test]
fn the_keyboard_speaks_its_range_and_keys() {
    let line = ui::KEYBOARD.panel.spoken.expect("a spoken line");
    let mut params: Vec<f32> = ui::KEYBOARD.params.iter().map(|p| p.default).collect();
    params[key(1)] = 1.0;
    params[key(5)] = 1.0;
    params[param!(ui::KEYBOARD, "octave").index()] = -1.0;
    let read = PanelRead {
        data: &[],
        displays: &[],
        params: &params,
        tempo: 120.0,
        quarters_per_bar: 4.0,
        inputs_cabled: 0,
        link: None,
    };
    assert_eq!(line(&read), "Keyboard, C3 to B3, 2 keys held");
    assert_eq!(ui::range_words(0.0), "C4 to B4");
}
