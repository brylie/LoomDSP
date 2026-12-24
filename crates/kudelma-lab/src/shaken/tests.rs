//! How each shaken instrument sounds, apart from what the lab's report
//! measures. The tables and the promises of the algorithm are tested in
//! `kudelma-dsp`.

use crate::instrument::{catalogue, find};
use crate::player::Player;

const RATE: f32 = 48_000.0;

/// The size of a sound.
fn size(sound: &[f32]) -> f32 {
    (sound.iter().map(|x| x * x).sum::<f32>() / sound.len() as f32).sqrt()
}

/// The place of control `id` on `instrument`.
fn control(instrument: &str, id: &str) -> usize {
    let controls = catalogue()[find(instrument).unwrap()].controls;
    controls.iter().position(|control| control.id == id).unwrap()
}

/// What `instrument` plays when the hand swings `hz` times a second over `far`
/// of its range, with no note at all.
fn swung(instrument: &str, hz: f32, far: f32, seconds: f32) -> Vec<f32> {
    let mut player = Player::new(find(instrument).unwrap(), RATE);
    let hand = control(instrument, "hand");
    // A player's hand moves smoothly, so it is set every 2 ms and glides.
    (0..(seconds / 0.002) as usize)
        .flat_map(|i| {
            let turn = i as f32 * 0.002 * hz;
            player.set(hand, 100.0 * far * (std::f32::consts::TAU * turn).sin());
            player.play(0.002)
        })
        .collect()
}

/// Many more beads make the sound smoother, not much louder.
#[test]
fn more_beads_are_not_much_louder() {
    for id in ["maracas", "shaker", "tambourine", "sleigh-bells"] {
        let with = |beads: f32| {
            let mut player = Player::new(find(id).unwrap(), RATE);
            player.set(control(id, "beads"), beads);
            let sound: Vec<f32> = (0..12)
                .flat_map(|_| {
                    player.note(0, 220.0);
                    player.play(0.25)
                })
                .collect();
            size(&sound)
        };
        let apart = 20.0 * (with(100.0) / with(0.0)).log10();
        assert!((-2.0..9.0).contains(&apart), "{id}: {apart} dB");
    }
}

/// No hit wakes the skin of the tambourine, and a stroke does.
#[test]
fn jingles_do_not_wake_the_skin() {
    let skin = |sound: &[f32]| kudelma_analysis::tone::harmonics(sound, f64::from(RATE), 210.0, 1)[0];
    let shaken = swung("tambourine", 4.0, 0.5, 0.6);
    let mut player = Player::new(find("tambourine").unwrap(), RATE);
    player.note(0, 220.0);
    let struck = player.play(0.2);
    assert!(skin(&struck) > skin(&shaken[9600..19_200]) + 30.0);
}
