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

/// A lean that changes from note to note, slow then quick, widens and narrows
/// the players' spread, and no one loses or repeats a note (rule 20).
#[test]
fn a_changing_lean_loses_no_note() {
    let mut section = Section::new(RATE, &seeds(1));
    let settings = Settings {
        difference: 1.0,
        ..legato(1.0)
    };
    // Ten notes, 0.8 s and 0.1 s apart in turn.
    let starts: Vec<usize> = (0..10).map(|n| (n / 2) * 43_200 + (n % 2) * 38_400).collect();
    for i in 0..240_000 {
        let play = Play {
            hz: 440.0,
            gate: true,
            strike: starts.contains(&i).then_some(1.0),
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

/// A copy taken in the middle of a lean goes on as the first does, and knows how
/// long ago the last note came (rule 20).
#[test]
fn a_copy_goes_on_in_a_lean() {
    let settings = legato(1.0);
    let mut first = Section::new(RATE, &seeds(1));
    let _ = played(&mut first, &settings, true, 4_800);
    let mut second = Section::new(RATE, &seeds(5));
    assert!(second.copy_from(&first));
    // A note 0.1 s after the last does not lean, in either.
    let next = |section: &mut Section| played(section, &settings, true, 9_600);
    assert_eq!(next(&mut first), next(&mut second));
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
                // Players who move as one: no drift takes them apart.
                wander: 0.0,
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
        // Players who move as one: no drift takes them apart.
        wander: 0.0,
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

/// Notes that start at `starts`, in seconds, each held until `held` seconds after
/// it starts, over `seconds` in all: what the section plays.
fn notes(settings: &Settings, starts: &[f32], held: f32, seconds: f32) -> Vec<f32> {
    let mut section = Section::new(RATE, &seeds(1));
    let at: Vec<usize> = starts.iter().map(|s| (s * RATE) as usize).collect();
    (0..(seconds * RATE) as usize)
        .map(|i| {
            let gate = at.iter().any(|&a| i >= a && i < a + (held * RATE) as usize);
            let play = Play {
                hz: 587.33,
                gate,
                strike: at.contains(&i).then_some(1.0),
                arm: 0.0,
            };
            section.tick(settings, play)
        })
        .collect()
}

/// The level from `from` seconds, over 10 ms, in decibels.
fn level_at(sound: &[f32], from: f32) -> f32 {
    let at = (from * RATE) as usize;
    20.0 * size(&sound[at..at + (0.01 * RATE) as usize]).log10()
}

/// Legato violins, with or without a lean.
fn legato(lean: f32) -> Settings {
    let mut settings = Settings { lean, ..VIOLINS };
    settings.each.technique = Technique::Legato;
    settings
}

/// A slow Legato note leans in: its bow starts slower and lighter (rule 20).
#[test]
fn a_slow_legato_note_leans_in() {
    let [upright, leaning] = [0.0, 1.0].map(|lean| notes(&legato(lean), &[0.0], 2.0, 1.0));
    // 40 ms in, the leaning note is far below the upright one, by much more than
    // players who beat apart differ.
    let early = level_at(&upright, 0.04) - level_at(&leaning, 0.04);
    assert!(early > 8.0, "{early} dB");
    // From half a second both have come to the whole bow.
    let late = 20.0 * (size(&upright[(0.5 * RATE) as usize..]) / size(&leaning[(0.5 * RATE) as usize..])).log10();
    assert!(late.abs() < 2.0, "{late} dB");
}

/// The first note after silence leans fully, as the first note does (rule 20).
#[test]
fn the_first_note_after_silence_leans() {
    let [upright, leaning] = [0.0, 1.0].map(|lean| notes(&legato(lean), &[0.0, 3.0], 1.0, 4.0));
    let drop = level_at(&upright, 3.04) - level_at(&leaning, 3.04);
    assert!(drop > 10.0, "{drop} dB");
}

/// A quick run does not lean: from its second note on, each note speaks as it
/// does with no lean (rule 20).
#[test]
fn a_quick_run_speaks_in_time() {
    let starts: Vec<f32> = (0..12).map(|n| 0.2 * n as f32).collect();
    let [upright, leaning] = [0.0, 1.0].map(|lean| notes(&legato(lean), &starts, 0.18, 2.6));
    for &start in &starts[2..] {
        // Players who beat apart differ by a few dB. A note that leant would be
        // 10 dB or more below.
        let gap = level_at(&upright, start + 0.03) - level_at(&leaning, start + 0.03);
        assert!(gap.abs() < 5.0, "the note at {start} s: {gap} dB");
    }
}

/// Only Legato leans: every other technique is the same at every Lean (rule 20).
#[test]
fn only_legato_leans() {
    for technique in [
        Technique::Detache,
        Technique::Martele,
        Technique::Staccato,
        Technique::Spiccato,
        Technique::Tremolo,
        Technique::Harmonic,
        Technique::HighHarmonic,
        Technique::Pizzicato,
    ] {
        let [upright, leaning] = [0.0, 1.0].map(|lean| {
            let mut settings = Settings { lean, ..VIOLINS };
            settings.each.technique = technique;
            notes(&settings, &[0.0, 1.0], 0.8, 1.5)
        });
        assert!(upright == leaning, "{technique:?}");
    }
}

/// A held note wanders: its level moves more than with a still bow (rule 19).
#[test]
fn a_held_note_wanders() {
    let moves = |wander: f32| {
        let sound = notes(&Settings { wander, ..VIOLINS }, &[0.0], 4.0, 4.0);
        let levels: Vec<f32> = (0..60).map(|k| level_at(&sound, 1.0 + 0.05 * k as f32)).collect();
        let mean = levels.iter().sum::<f32>() / levels.len() as f32;
        (levels.iter().map(|l| (l - mean).powi(2)).sum::<f32>() / levels.len() as f32).sqrt()
    };
    let [still, wandering] = [0.0, 1.0].map(moves);
    assert!(wandering > still, "{still} dB still, {wandering} dB wandering");
}

/// The drift moves each player's pitch by up to 3 cents, and by more than a
/// cent at some time: measured on the pitch the section gives a player (rule 19).
#[test]
fn the_pitch_wanders_little() {
    let settings = Settings {
        difference: 0.0,
        vibrato: 0.0,
        ..VIOLINS
    };
    let mut section = Section::new(RATE, &seeds(1));
    let mut most: f32 = 0.0;
    for i in 0..(10.0 * RATE) as usize {
        let play = Play {
            hz: 440.0,
            gate: true,
            strike: (i == 0).then_some(1.0),
            arm: 0.0,
        };
        let _ = section.tick(&settings, play);
        let cents = 1200.0 * section.players[0].own.bend.log2();
        most = most.max(cents.abs());
    }
    assert!(most <= WANDER[3] + 0.01 && most > 1.0, "{most} cents");
}
