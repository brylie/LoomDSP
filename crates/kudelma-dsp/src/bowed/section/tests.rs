//! What a section does that one player does not. The lab measures its sound.

use super::super::{Instrument, Technique};
use super::*;

const RATE: f32 = 48_000.0;

/// The seeds of a section that `seed` stands for.
fn seeds(seed: u32) -> [u32; SEEDS] {
    std::array::from_fn(|lane| 100 * seed + lane as u32)
}

/// Eight violins.
const VIOLINS: Settings = Settings::usual(Instrument::Violin);

/// `samples` samples of a note at 440 Hz, which starts now when `new`.
fn played(section: &mut Section, settings: &Settings, new: bool, samples: usize) -> Vec<f32> {
    (0..samples)
        .map(|i| {
            let play = Play {
                hz: 440.0,
                gate: true,
                strike: (new && i == 0).then_some(1.0),
                arm: 0.0,
            };
            section.tick(settings, play)
        })
        .collect()
}

/// The size of a sound.
fn size(sound: &[f32]) -> f32 {
    (sound.iter().map(|x| x * x).sum::<f32>() / sound.len() as f32).sqrt()
}

/// The largest step between two samples.
fn step(sound: &[f32]) -> f32 {
    sound.windows(2).map(|two| (two[1] - two[0]).abs()).fold(0.0, f32::max)
}

/// Any number of players is in tune in the mean, and no two are the same.
#[test]
fn players_differ_around_the_middle() {
    for seed in 0..200 {
        let section = Section::new(RATE, &seeds(seed));
        for count in 1..=MOST {
            let cents: f32 = (0..count).map(|number| section.tuned(number, count, 1.0)).sum();
            assert!(
                cents.abs() < 0.001 * count as f32,
                "{seed}, {count} players: {cents} cents"
            );
        }
        for (i, one) in section.players.iter().enumerate() {
            let furthest = section.tuned(i, MOST, 1.0);
            assert!(furthest.abs() < 1.5 * TUNED, "{seed}: {furthest} cents");
            for other in &section.players[i + 1..] {
                assert!((one.own.tuning - other.own.tuning).abs() > 0.01, "{seed}");
                assert!((one.own.late - other.own.late).abs() > 0.001, "{seed}");
            }
        }
    }
}

/// With no noise of the hair at all, another seed is still another section, as
/// the people are others. The same seed is the same one.
#[test]
fn the_seed_picks_the_people() {
    let mut quiet = VIOLINS;
    quiet.each.hair = 0.0;
    let sound = |seed: u32| played(&mut Section::new(RATE, &seeds(seed)), &quiet, true, 24_000);
    assert_eq!(sound(1), sound(1));
    let [one, other] = [sound(1), sound(2)];
    let apart: Vec<f32> = one.iter().zip(&other).map(|(a, b)| a - b).collect();
    assert!(size(&apart) > 0.5 * size(&one), "{} of {}", size(&apart), size(&one));
}

/// Other people who take the seats during a note make no step larger than the
/// sound's own. Before a note they are there at once.
#[test]
fn other_people_take_their_seats_without_a_click() {
    let mut section = Section::new(RATE, &seeds(1));
    section.reseed(&seeds(2));
    assert_eq!(section, Section::new(RATE, &seeds(2)));
    let before = played(&mut section, &VIOLINS, true, 48_000);
    section.reseed(&seeds(3));
    let after = played(&mut section, &VIOLINS, false, 48_000);
    let own = step(&before[4_800..]).max(step(&after[24_000..]));
    let at = [&before[47_999..], &after[..4_800]].concat();
    assert!(step(&at) < 1.5 * own, "{} against {own}", step(&at));
    let sizes = |section: &Section| section.players.iter().map(|player| player.own.size).collect::<Vec<_>>();
    assert_eq!(sizes(&section), sizes(&Section::new(RATE, &seeds(3))));
}

/// A player who joins a trembling section trembles too, at their own pace: no two
/// of the dozen turn their bows equally often, so the turns never fall together
/// for long.
#[test]
fn who_joins_trembles_at_their_own_pace() {
    let mut settings = VIOLINS;
    settings.each.technique = Technique::Tremolo;
    settings.players = 2;
    let mut section = Section::new(RATE, &seeds(1));
    let _ = played(&mut section, &settings, true, 100_000);
    settings.players = 12;
    let _ = played(&mut section, &settings, false, 4_800);
    let mut turns = [0_u32; MOST];
    for _ in 0..10 * RATE as usize {
        let _ = played(&mut section, &settings, false, 1);
        for (count, player) in turns.iter_mut().zip(&section.players) {
            *count += u32::from(player.string.turned());
        }
    }
    // Two turns at 6.5 times in a second, for ten seconds, and up to 15% from it.
    for (number, &count) in turns.iter().enumerate() {
        assert!((109..=151).contains(&count), "player {number}: {count}");
    }
    let mut sorted = turns;
    sorted.sort_unstable();
    assert!(sorted.windows(2).all(|pair| pair[0] != pair[1]), "{turns:?}");
    assert!(sorted[MOST - 1] - sorted[0] >= 20, "{turns:?}");
}

/// Players who join or leave during a note make no step larger than the sound's
/// own, and the section stays about as loud.
#[test]
fn players_come_and_go_without_a_click() {
    let of = |players: usize| Settings { players, ..VIOLINS };
    let mut section = Section::new(RATE, &seeds(1));
    let few = played(&mut section, &of(2), true, 48_000);
    let joining = played(&mut section, &of(12), false, 48_000);
    let leaving = played(&mut section, &of(2), false, 48_000);
    // Two players alone step this far when their strings slip at one time.
    let own = step(&few[4_800..]);
    for (what, sound) in [("joining", &joining), ("leaving", &leaving)] {
        let found = step(&sound[..4_800]);
        assert!(found < 1.5 * own, "{what}: {found} against {own}");
    }
    let ratio = size(&joining[24_000..]) / size(&few[24_000..]);
    assert!((0.5..2.0).contains(&ratio), "{ratio}");
    assert_eq!(section.players.iter().filter(|player| player.own.here > 0.0).count(), 2);
}

/// Nobody misses a note while their lateness moves.
#[test]
fn a_moving_lateness_loses_no_note() {
    let mut section = Section::new(RATE, &seeds(1));
    let mut settings = VIOLINS;
    settings.each.technique = Technique::Spiccato;
    for i in 0..96_000 {
        settings.difference = 0.5 + 0.5 * (TAU * 9.0 * i as f32 / RATE).sin();
        let play = Play {
            hz: 440.0,
            gate: true,
            strike: (i % 9_600 == 0).then_some(1.0),
            arm: 0.0,
        };
        let _ = section.tick(&settings, play);
    }
    for player in &section.players[..8] {
        assert_eq!(player.own.notes, 10);
    }
}

/// Reset is the same as new, with the seed it is given.
#[test]
fn reset_is_new() {
    let mut section = Section::new(RATE, &seeds(1));
    let _ = played(&mut section, &VIOLINS, true, 4_800);
    section.reset(&seeds(7));
    assert_eq!(section, Section::new(RATE, &seeds(7)));
}

/// A copy goes on as the first one does, and one for another rate is refused.
#[test]
fn a_copy_goes_on() {
    let mut first = Section::new(RATE, &seeds(1));
    let _ = played(&mut first, &VIOLINS, true, 9_600);
    let mut second = Section::new(RATE, &seeds(5));
    assert!(second.copy_from(&first));
    let same = |section: &mut Section| played(section, &VIOLINS, false, 9_600);
    assert_eq!(same(&mut first), same(&mut second));
    assert!(!Section::new(44_100.0, &seeds(1)).copy_from(&first));
}

/// Each player has their own noise.
#[test]
fn no_two_players_share_their_noise() {
    let section = Section::new(RATE, &seeds(1));
    for (i, one) in section.players.iter().enumerate() {
        for other in &section.players[i + 1..] {
            assert_ne!(one.string.state.hair, other.string.state.hair);
        }
    }
}

/// A peak passes untouched up to where the bend starts, always rises, and never comes to
/// full scale.
#[test]
fn a_peak_bends_and_never_arrives() {
    for x in [0.0, 0.5, -0.79, 0.8] {
        assert_eq!(bent(x), x);
    }
    let mut last = 0.0;
    for step in 0..5_000 {
        let now = bent(step as f32 * 1e-3);
        assert!(now >= last && now < 1.0, "{step}: {now}");
        last = now;
    }
    assert_eq!(bent(-2.0), -bent(2.0));
}

/// Twelve players who move as one stay below full scale by themselves, before any peak
/// is bent. At full speed and the usual weight they stay far below where the bend
/// starts, and with the heaviest bow, at any place and on any body, below 1. This
/// holds from the lowest note of each instrument up. The lowest notes are the loudest.
#[test]
fn a_dozen_as_one_stay_below_full_scale_before_the_bend() {
    let loudest = |settings: &Settings, hz: f32| {
        let mut section = Section::new(RATE, &seeds(1));
        let start = Play {
            hz,
            gate: true,
            strike: Some(1.0),
            arm: 0.0,
        };
        let held = Play { strike: None, ..start };
        let first = section.straight(settings, start, |_, _| ()).abs();
        (0..36_000).fold(first, |peak, _| {
            peak.max(section.straight(settings, held, |_, _| ()).abs())
        })
    };
    for (instrument, lowest) in [
        (Instrument::Violin, 196.0),
        (Instrument::Viola, 130.81),
        (Instrument::Cello, 65.41),
        (Instrument::DoubleBass, 41.2),
        (Instrument::ViolaDaGamba, 73.42),
        (Instrument::Erhu, 293.66),
    ] {
        for up in [0.0, 3.0, 7.0, 12.0, 24.0] {
            let hz = lowest * exp2(up / 12.0);
            let mut settings = Settings {
                players: MOST,
                difference: 0.0,
                vibrato: 0.0,
                ..Settings::usual(instrument)
            };
            settings.each.speed = 0.6;
            let usual = loudest(&settings, hz);
            assert!(usual < 0.6, "{instrument:?} at {hz} Hz: {usual}");
            for technique in [Technique::Detache, Technique::Martele, Technique::Spiccato] {
                for (weight, place, body) in [(1.5, 0.1, 0.8), (1.5, 0.1, 1.0), (1.0, 0.04, 0.8), (1.5, 0.25, 0.0)] {
                    settings.each.technique = technique;
                    (settings.each.weight, settings.each.place, settings.each.body) = (weight, place, body);
                    let peak = loudest(&settings, hz);
                    assert!(
                        peak < 0.95,
                        "{instrument:?} at {hz} Hz, {technique:?}, {weight}, {place}, {body}: {peak}"
                    );
                }
            }
        }
    }
}

/// Far below an instrument's range, a dozen players with a heavy, fast bow do come past
/// full scale together, and the bend keeps the section below it.
#[test]
fn a_dozen_far_below_the_range_are_held_by_the_bend() {
    let mut settings = Settings {
        players: MOST,
        difference: 0.0,
        vibrato: 0.0,
        ..Settings::usual(Instrument::Erhu)
    };
    (
        settings.each.speed,
        settings.each.weight,
        settings.each.body,
        settings.each.place,
    ) = (0.6, 1.5, 1.0, 0.04);
    let mut section = Section::new(RATE, &seeds(1));
    let (mut before, mut after) = (0.0f32, 0.0f32);
    for i in 0..96_000 {
        let play = Play {
            hz: 42.0,
            gate: true,
            strike: (i == 0).then_some(1.0),
            arm: 0.0,
        };
        let sound = section.straight(&settings, play, |_, _| ());
        before = before.max(sound.abs());
        after = after.max(bent(sound).abs());
    }
    assert!(before > 1.0, "{before} does not reach the bend's work");
    assert!(after < 1.0, "{after}");
}
