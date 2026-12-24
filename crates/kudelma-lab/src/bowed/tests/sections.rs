//! What a section of players does that one player does not.

use super::super::*;
use crate::instrument::{catalogue, find};
use crate::player;
use kudelma_analysis::tone;

/// The sample rate of these tests.
const RATE: f32 = 48_000.0;

/// A player and the section of them.
const PAIRS: [(&str, &str); 4] = [
    ("violin", "violins"),
    ("viola", "violas"),
    ("cello", "cellos"),
    ("double-bass", "double-basses"),
];

/// The number of control `id`.
fn number(id: &str) -> usize {
    SECTION_CONTROLS.iter().position(|control| control.id == id).unwrap()
}

/// `seconds` of a section's note at `hz`, with the controls in `set`.
fn played(id: &str, hz: f32, seconds: f64, set: &[(&str, f32)]) -> Vec<f32> {
    let mut player = player::Player::new(find(id).unwrap(), RATE);
    for &(name, value) in set {
        player.set(number(name), value);
    }
    let _ = player.play(0.2);
    player.note(0, hz);
    player.play(seconds)
}

/// The size of a sound.
fn size(sound: &[f32]) -> f32 {
    (sound.iter().map(|x| x * x).sum::<f32>() / sound.len() as f32).sqrt()
}

/// How much the level moves between pieces of 50 ms, as a share of its mean.
fn moves(sound: &[f32]) -> f32 {
    let sizes: Vec<_> = sound.as_chunks::<2_400>().0.iter().map(|piece| size(piece)).collect();
    let mean = sizes.iter().sum::<f32>() / sizes.len() as f32;
    let apart = sizes.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / sizes.len() as f32;
    apart.sqrt() / mean
}

/// A section is in tune as a whole, whatever its number of players.
#[test]
fn a_section_is_in_tune() {
    for id in ["violins", "violas", "cellos", "double-basses"] {
        for players in 0..PLAYERS.len() {
            let sound = played(id, 220.0, 3.0, &[("players", players as f32)]);
            let found = tone::pitch(&sound[48_000..], f64::from(RATE), 150.0, 300.0).unwrap();
            let cents = tone::cents(found.hz, 220.0);
            assert!(cents.abs() < 5.0, "{id}, choice {players}: {cents} cents");
        }
    }
}

/// Players who differ make the level move, as one player alone does not.
#[test]
fn a_section_shimmers() {
    let much = moves(&played("violins", 440.0, 3.0, &[("differ", 100.0)])[24_000..]);
    let still = [("differ", 0.0), ("vibrato", 0.0), ("wander", 0.0)];
    let one = moves(&played("violins", 440.0, 3.0, &still)[24_000..]);
    assert!(much > 5.0 * one, "{much}, not {one}");
}

/// The number of players changes the level by less than 6 dB.
#[test]
fn sections_are_about_as_loud() {
    for (differ, vibrato) in [(0.0, 0.0), (0.0, 12.0), (50.0, 12.0), (100.0, 12.0), (50.0, 50.0)] {
        let sizes: Vec<_> = (0..PLAYERS.len())
            .map(|players| {
                let set = [("players", players as f32), ("differ", differ), ("vibrato", vibrato)];
                size(&played("violas", 220.0, 4.0, &set)[48_000..])
            })
            .collect();
        let most = sizes.iter().copied().fold(0.0, f32::max);
        let least = sizes.iter().copied().fold(1.0, f32::min);
        assert!(most < 2.0 * least, "at {differ}% and {vibrato} cents: {sizes:?}");
    }
}

/// The people who play do not set the level either: whoever they are, two players
/// and twelve are within 6 dB, where they differ in nothing but their vibrato and
/// at the usual setting.
#[test]
fn any_people_are_about_as_loud() {
    for seed in 1..=4u32 {
        for (difference, vibrato) in [(0.0, 12.0), (0.5, 12.0)] {
            let sizes = PLAYERS.map(|players| {
                let mut section = Section::new(RATE, &std::array::from_fn(|lane| 100 * seed + lane as u32));
                let settings = section::Settings {
                    players,
                    vibrato,
                    difference,
                    ..section::Settings::usual(Which::Viola)
                };
                let sound: Vec<f32> = (0..192_000)
                    .map(|at| {
                        let play = bowed::Play {
                            hz: 220.0,
                            gate: true,
                            strike: (at == 0).then_some(1.0),
                            arm: 0.0,
                        };
                        section.tick(&settings, play)
                    })
                    .collect();
                size(&sound[48_000..])
            });
            let most = sizes.iter().copied().fold(0.0, f32::max);
            let least = sizes.iter().copied().fold(1.0, f32::min);
            assert!(
                most < 2.0 * least,
                "{seed}, at {difference} and {vibrato} cents: {sizes:?}"
            );
        }
    }
}

/// A short note reaches every player, however late, and then it ends.
#[test]
fn a_short_note_reaches_everyone() {
    let mut player = player::Player::new(find("violins").unwrap(), RATE);
    player.set(number("differ"), 100.0);
    player.set(
        number("technique"),
        super::technique(kudelma_dsp::bowed::Technique::Spiccato),
    );
    let _ = player.play(0.2);
    player.note(0, 440.0);
    let mut sound = player.play(0.02);
    player.release(0);
    sound.extend(player.play(2.0));
    assert!(size(&sound[..9_600]) > 0.01);
    assert!(size(&sound[72_000..]) < 0.001);
}

/// How each player is tuned, in cents, and their sound alone, at a rate, with the section's usual settings but
/// no vibrato.
fn each_player(which: Which, hz: f32, rate: f32) -> Vec<(f32, Vec<f32>)> {
    let mut section = Section::new(rate, &SECTION_SEEDS);
    let settings = section::Settings {
        players: MOST,
        vibrato: 0.0,
        // The drift moves each player's pitch by up to 3 cents on purpose.
        wander: 0.0,
        ..section::Settings::usual(which)
    };
    let mut sounds = vec![Vec::new(); MOST];
    for at in 0..(1.5 * rate) as usize {
        let play = bowed::Play {
            hz,
            gate: true,
            strike: (at == 0).then_some(1.0),
            arm: 0.0,
        };
        section.tick_each(&settings, play, |number, sound| sounds[number].push(sound));
    }
    let tuned = |number| section.tuned(number, MOST, settings.difference);
    sounds
        .into_iter()
        .enumerate()
        .map(|(number, sound)| (tuned(number), sound))
        .collect()
}

/// Each player of every section speaks within 100 ms from middle C up, however
/// late they are, and is within 5 cents of their own tuning at three rates. The
/// sum of them cannot say so: it swells and beats, and that moves a reading.
#[test]
fn each_player_is_in_time_and_in_tune() {
    let sections = [
        (Which::Violin, 2093.0),
        (Which::Viola, 659.26),
        (Which::Cello, 440.0),
        (Which::DoubleBass, 261.63),
    ];
    let (mut latest, mut worst) = (0.0f64, 0.0f64);
    for (which, highest) in sections {
        for hz in [261.63, highest] {
            for rate in [44_100.0, RATE, 96_000.0] {
                for (tuning, sound) in &each_player(which, hz, rate) {
                    let wide = f64::from(rate);
                    latest = latest.max(tone::onset_seconds(sound, wide).unwrap());
                    let held = &sound[(0.5 * rate) as usize..];
                    let (low, high) = (f64::from(hz) * 0.8, f64::from(hz) * 1.25);
                    let found = tone::pitch(held, wide, low, high).unwrap();
                    worst = worst.max((tone::cents(found.hz, f64::from(hz)) - f64::from(*tuning)).abs());
                }
            }
        }
    }
    assert!(latest < 0.1, "{latest} s");
    assert!(worst < 5.0, "{worst} cents");
}

/// However the controls move, a dozen players at one time stay under the lab's
/// limit.
#[test]
fn a_section_stays_under_the_limit() {
    for id in ["violins", "violas", "cellos", "double-basses"] {
        let run = crate::report::random(find(id).unwrap(), crate::report::RANDOM_SECONDS);
        assert_eq!(run.limited, 0, "{id}: peak {}", run.peak);
    }
}

/// A section at its usual settings is about as loud as one player, so one module can
/// take the other's place. It is softer, as players who differ partly cancel.
#[test]
fn a_section_is_about_as_loud_as_one_player() {
    for (one, many) in PAIRS {
        let pitches = catalogue()[find(many).unwrap()].pitches;
        let softer = pitches.iter().map(|&hz| {
            let mut player = player::Player::new(find(one).unwrap(), RATE);
            let _ = player.play(0.2);
            player.note(0, hz);
            let (one, many) = (player.play(3.0), played(many, hz, 3.0, &[]));
            f64::from(size(&one[24_000..]) / size(&many[24_000..])).log10() * 20.0
        });
        let softer: Vec<f64> = softer.collect();
        let mean = softer.iter().sum::<f64>() / softer.len() as f64;
        assert!((0.0..4.0).contains(&mean), "{many}: {mean:.1} dB softer, {softer:.1?}");
    }
}

/// A dozen players who move as one, at full speed and the usual weight, stay below where
/// a section's peaks start to bend, so this is their level by itself.
#[test]
fn a_dozen_as_one_stay_below_full_scale() {
    for (_, many) in PAIRS {
        for &hz in catalogue()[find(many).unwrap()].pitches {
            for speed in [0.2, 0.6] {
                let set = [("players", 5.0), ("differ", 0.0), ("vibrato", 0.0), ("speed", speed)];
                let sound = played(many, hz, 2.0, &set);
                let peak = sound.iter().fold(0.0f32, |peak, x| peak.max(x.abs()));
                assert!(peak < 0.8, "{many} at {hz} Hz and {speed} m/s: {peak}");
            }
        }
    }
}
