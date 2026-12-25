//! What one bowed string must do. The lab measures its pitch, its loudness, and
//! its sound.

use super::*;
use crate::testing::subnormals;

const RATE: f32 = 48_000.0;

/// A note at `hz` that is held, and does not start in this sample.
fn held(hz: f32) -> Play {
    Play {
        hz,
        gate: true,
        ..Play::default()
    }
}

/// Plays `samples` samples of a note at `hz` that starts now.
fn played(bowed: &mut Bowed, settings: &Settings, hz: f32, samples: usize) -> Vec<f32> {
    (0..samples)
        .map(|i| {
            let strike = (i == 0).then_some(1.0);
            bowed.tick(settings, Play { strike, ..held(hz) })
        })
        .collect()
}

/// `samples` more samples of `play`.
fn more(bowed: &mut Bowed, settings: &Settings, play: Play, samples: usize) -> Vec<f32> {
    (0..samples).map(|_| bowed.tick(settings, play)).collect()
}

/// The size of a sound.
fn size(sound: &[f32]) -> f32 {
    (sound.iter().map(|x| x * x).sum::<f32>() / sound.len() as f32).sqrt()
}

/// The largest step between two samples.
fn step(sound: &[f32]) -> f32 {
    sound.windows(2).map(|two| (two[1] - two[0]).abs()).fold(0.0, f32::max)
}

/// The usual viola.
const VIOLA_PLAYED: Settings = Settings::usual(Instrument::Viola);

/// The lowest note of each instrument.
const LOWEST_NOTES: [(Instrument, f32); 6] = [
    (Instrument::Violin, 196.0),
    (Instrument::Viola, 130.81),
    (Instrument::Cello, 65.41),
    (Instrument::DoubleBass, 41.2),
    (Instrument::ViolaDaGamba, 73.42),
    (Instrument::Erhu, 293.66),
];

/// A string that nobody plays is silent, and so is one under a still bow.
#[test]
fn a_still_bow_is_silent() {
    let mut bowed = Bowed::new(RATE, 1);
    let rest = more(&mut bowed, &VIOLA_PLAYED, Play::default(), 4_800);
    assert!(rest.iter().all(|&x| x == 0.0));
    let still = Settings {
        speed: 0.0,
        ..VIOLA_PLAYED
    };
    assert!(size(&played(&mut bowed, &still, 220.0, 24_000)) < 1e-4);
}

/// Every instrument sounds with every technique at three sample rates, and a
/// note that is let go dies away.
#[test]
fn everything_sounds_and_ends() {
    for rate in [44_100.0, RATE, 96_000.0] {
        for instrument in Instrument::ALL {
            for technique in Technique::ALL {
                let settings = Settings {
                    technique,
                    ..Settings::usual(instrument)
                };
                let mut bowed = Bowed::new(rate, 1);
                let second = rate as usize;
                let sound = played(&mut bowed, &settings, 330.0, second / 2);
                let loudest = sound.iter().fold(0.0f32, |most, x| most.max(x.abs()));
                assert!(
                    (0.03..0.9).contains(&loudest),
                    "{instrument:?} {technique:?}: {loudest}"
                );
                let _ = more(&mut bowed, &settings, Play::default(), 4 * second);
                let after = more(&mut bowed, &settings, Play::default(), second / 10);
                assert!(size(&after) < 1e-3, "{instrument:?} {technique:?} rings on");
            }
        }
    }
}

/// The bow turns when it goes the other way, and only then: at its end, with a
/// new stroke, and with the arm. A joined note and an endless bow go on.
#[test]
fn the_bow_tells_its_turns() {
    let turns = |settings: &Settings, strikes: &[usize], samples: usize| {
        let mut bowed = Bowed::new(RATE, 1);
        (0..samples)
            .filter(|i| {
                let strike = strikes.contains(i).then_some(1.0);
                let _ = bowed.tick(settings, Play { strike, ..held(220.0) });
                bowed.turned()
            })
            .count()
    };
    let second = RATE as usize;
    let fast = Settings {
        speed: 0.4,
        ..VIOLA_PLAYED
    };
    // 0.65 m at 0.4 m/s takes a little over 1.6 s.
    assert_eq!(turns(&fast, &[0], 4 * second), 2);
    let endless = Settings { turns: false, ..fast };
    assert_eq!(turns(&endless, &[0], 4 * second), 0);
    assert_eq!(turns(&fast, &[0, second], second + second / 2), 1);
    let joined = Settings {
        technique: Technique::Legato,
        ..fast
    };
    assert_eq!(turns(&joined, &[0, second], second + second / 2), 0);
    let mut bowed = Bowed::new(RATE, 1);
    let swung = (0..2 * second)
        .filter(|&i| {
            let arm = 0.5 * (TAU * 2.0 * i as f32 / RATE).sin();
            let _ = bowed.tick(&fast, Play { arm, ..Play::default() });
            bowed.turned()
        })
        .count();
    assert_eq!(swung, 8, "twice in each of four swings");
}

/// Every new note turns the bow, after a rest of any length too. The first one
/// does not, nor does a joined one or a pluck.
#[test]
fn a_new_note_turns_the_bow_after_a_rest() {
    let second = RATE as usize;
    let ways = |technique: Technique, rest: usize| {
        let settings = Settings {
            technique,
            ..VIOLA_PLAYED
        };
        let mut bowed = Bowed::new(RATE, 1);
        [0; 4].map(|_| {
            let _ = played(&mut bowed, &settings, 220.0, second / 2);
            let way = bowed.state.arm.way;
            let _ = more(&mut bowed, &settings, Play::default(), rest);
            way
        })
    };
    for rest in [0, 480, 2 * second] {
        assert_eq!(ways(Technique::Detache, rest), [1.0, -1.0, 1.0, -1.0], "{rest}");
        assert_eq!(ways(Technique::Legato, rest), [1.0; 4], "{rest}");
        assert_eq!(ways(Technique::Pizzicato, rest), [1.0; 4], "{rest}");
    }
}

/// A trembling bow is as fast after two minutes as at the start.
#[test]
fn a_trembling_bow_keeps_its_time() {
    let settings = Settings {
        technique: Technique::Tremolo,
        ..VIOLA_PLAYED
    };
    let second = RATE as usize;
    let mut bowed = Bowed::new(RATE, 1);
    let _ = played(&mut bowed, &settings, 220.0, 1);
    let mut turns = |after: usize| {
        let _ = more(&mut bowed, &settings, held(220.0), after * second);
        (0..4 * second)
            .filter(|_| {
                let _ = bowed.tick(&settings, held(220.0));
                bowed.turned()
            })
            .count()
    };
    // Two turns at 6.5 times in a second, for four seconds.
    for after in [0, 64, 60] {
        let found = turns(after);
        assert!((51..=53).contains(&found), "{after} s later: {found}");
    }
}

/// An arm that moves with no note held is as loud after a short stroke as after
/// a long one.
#[test]
fn an_arm_bows_with_its_whole_weight_after_any_stroke() {
    let after = |technique: Technique| {
        let settings = Settings {
            technique,
            ..VIOLA_PLAYED
        };
        let mut bowed = Bowed::new(RATE, 1);
        let _ = played(&mut bowed, &settings, 220.0, 24_000);
        let _ = more(
            &mut bowed,
            &settings,
            Play {
                hz: 220.0,
                ..Play::default()
            },
            48_000,
        );
        let sound: Vec<f32> = (0..96_000)
            .map(|i| {
                let arm = 0.5 * (TAU * i as f32 / RATE).sin();
                let play = Play {
                    hz: 220.0,
                    arm,
                    ..Play::default()
                };
                bowed.tick(&settings, play)
            })
            .collect();
        size(&sound[48_000..])
    };
    let long = after(Technique::Detache);
    assert!(long > 0.02, "{long}");
    for short in [
        Technique::Martele,
        Technique::Staccato,
        Technique::Spiccato,
        Technique::Tremolo,
    ] {
        let ratio = after(short) / long;
        assert!((0.9..1.1).contains(&ratio), "{short:?}: {ratio}");
    }
}

/// A short stroke that ends while the arm moves hands the string to it with no
/// step larger than the sound's own.
#[test]
fn a_stroke_hands_over_to_the_arm() {
    for technique in [Technique::Martele, Technique::Staccato, Technique::Spiccato] {
        let settings = Settings {
            technique,
            ..VIOLA_PLAYED
        };
        let mut bowed = Bowed::new(RATE, 1);
        let sound: Vec<f32> = (0..96_000)
            .map(|i| {
                let arm = 0.5 * (TAU * i as f32 / RATE).sin();
                let strike = (i == 12_000).then_some(1.0);
                let play = Play {
                    hz: 220.0,
                    gate: i == 12_000,
                    strike,
                    arm,
                };
                bowed.tick(&settings, play)
            })
            .collect();
        let own = step(&sound[48_000..]);
        let found = step(&sound[12_000..24_000]);
        assert!(found < 2.0 * own, "{technique:?}: {found} against {own}");
    }
}

/// When a note has died away, nothing is left that a processor is slow with.
#[test]
fn silence_is_exact() {
    for technique in Technique::ALL {
        let settings = Settings {
            technique,
            mute: 0.5,
            ..VIOLA_PLAYED
        };
        let mut bowed = Bowed::new(RATE, 1);
        let _ = played(&mut bowed, &settings, 880.0, 4_800);
        // The arm moves, and then rests.
        let _ = more(
            &mut bowed,
            &settings,
            Play {
                hz: 880.0,
                arm: 0.1,
                ..Play::default()
            },
            4_800,
        );
        for second in 0..30 {
            let rest = Play {
                hz: 880.0,
                arm: 0.1,
                ..Play::default()
            };
            let _ = more(&mut bowed, &settings, rest, 48_000);
            let slow = subnormals(&bowed);
            assert!(slow.is_empty(), "{technique:?} after {second} s: {slow:?}");
        }
    }
}

/// A pluck is as loud as it is pulled.
#[test]
fn a_pluck_is_as_loud_as_its_pull() {
    let settings = Settings {
        technique: Technique::Pizzicato,
        ..VIOLA_PLAYED
    };
    let loud = |pull: f32| {
        let mut bowed = Bowed::new(RATE, 1);
        let strike = Some(pull);
        let first = bowed.tick(&settings, Play { strike, ..held(220.0) });
        let mut sound = vec![first];
        sound.extend(more(&mut bowed, &settings, held(220.0), 24_000));
        size(&sound)
    };
    let ratio = loud(0.5) / loud(1.0);
    assert!((ratio - 0.5).abs() < 0.02, "{ratio}");
    assert!(loud(0.0) < 1e-4);
}

/// A new instrument plays at once, with no step larger than the sound's own.
#[test]
fn a_new_instrument_makes_no_click() {
    for (from, to) in [
        (Instrument::Viola, Instrument::Cello),
        (Instrument::DoubleBass, Instrument::Erhu),
    ] {
        let [from, to] = [from, to].map(Settings::usual);
        let mut bowed = Bowed::new(RATE, 1);
        let before = played(&mut bowed, &from, 220.0, 48_000);
        let after = more(&mut bowed, &to, held(220.0), 48_000);
        let own = step(&before[24_000..]).max(step(&after[24_000..]));
        let at = [&before[47_999..], &after[..2_400]].concat();
        assert!(step(&at) < 1.5 * own, "{} against {own}", step(&at));
        assert!(size(&after[24_000..]) > 0.02);
    }
}

/// Reset is the same as new, with the seed it is given.
#[test]
fn reset_is_new() {
    let mut bowed = Bowed::new(RATE, 1);
    let erhu = Settings::usual(Instrument::Erhu);
    let _ = played(&mut bowed, &erhu, 440.0, 4_800);
    bowed.reset(7);
    assert_eq!(bowed, Bowed::new(RATE, 7));
}

/// A copy goes on as the first one does, and one for another rate is refused.
#[test]
fn a_copy_goes_on() {
    let mut first = Bowed::new(RATE, 1);
    let _ = played(&mut first, &VIOLA_PLAYED, 220.0, 9_600);
    let mut second = Bowed::new(RATE, 5);
    assert!(second.copy_from(&first));
    let same = |bowed: &mut Bowed| more(bowed, &VIOLA_PLAYED, held(220.0), 9_600);
    assert_eq!(same(&mut first), same(&mut second));
    let mut other = Bowed::new(44_100.0, 1);
    assert!(!other.copy_from(&first));
    assert_eq!(other, Bowed::new(44_100.0, 1));
}

/// Another seed is another noise of the hair.
#[test]
fn the_seed_picks_the_noise() {
    let rough = Settings {
        hair: 1.0,
        ..VIOLA_PLAYED
    };
    let sound = |seed: u32| played(&mut Bowed::new(RATE, seed), &rough, 220.0, 24_000);
    assert_eq!(sound(1), sound(1));
    assert_ne!(sound(1), sound(2));
}

/// A note far outside any instrument's range stays finite and quiet enough: below
/// full scale, but for the heaviest and fastest bow on a note under the violin's
/// body, which comes to 1.06. Such a growl is noise near 3 kHz, where the body
/// is at its strongest since it follows the recorded violins, and so far below
/// the range nothing is promised.
#[test]
fn any_note_is_safe() {
    for rate in [44_100.0, RATE, 192_000.0] {
        for hz in [0.0, 8.0, 30.0, 3_000.0, 4_500.0, 20_000.0] {
            for weight in [0.08, 1.5] {
                for place in [0.04, 0.25] {
                    let settings = Settings {
                        speed: 0.6,
                        weight,
                        place,
                        ..Settings::usual(Instrument::Violin)
                    };
                    let mut bowed = Bowed::new(rate, 1);
                    let sound = played(&mut bowed, &settings, hz, 24_000);
                    let peak = sound.iter().fold(0.0f32, |top, x| top.max(x.abs()));
                    let most = if hz < 150.0 && weight > 1.0 { 1.1 } else { 1.0 };
                    assert!(peak < most, "{hz} Hz at {rate}, {weight} at {place}: {peak}");
                }
            }
        }
    }
}

/// How long a bow and a string last is told from their own numbers.
#[test]
fn the_times_are_told() {
    assert!((Instrument::Viola.bow_for(0.2) - 3.25).abs() < 1e-5);
    assert!((Instrument::Viola.bow_for(-0.2) - 3.25).abs() < 1e-5);
    assert!(Instrument::Viola.bow_for(0.0).is_infinite());
    assert!((Instrument::DoubleBass.rings_for() - 1.6).abs() < 1e-6);
}

/// A bowed note that starts while a finger is still on the string takes the
/// finger away.
#[test]
fn a_bowed_note_lifts_the_finger() {
    let after = |technique: Technique| {
        let mut bowed = Bowed::new(RATE, 1);
        for (technique, samples) in [(Technique::Pizzicato, 96), (technique, 1)] {
            let settings = Settings {
                technique,
                ..VIOLA_PLAYED
            };
            let _ = played(&mut bowed, &settings, 220.0, samples);
        }
        (bowed.state.touching, bowed.state.slipping)
    };
    assert_eq!(after(Technique::Detache), (0.0, 0.0));
    let (touching, slipping) = after(Technique::Pizzicato);
    assert!(touching > 0.9 * TOUCHES && slipping == 1.0);
}

/// A strike while the string moves to a new length does not stop it on the
/// way.
#[test]
fn a_strike_lets_the_string_arrive() {
    let mut bowed = Bowed::new(RATE, 1);
    let mut look = |place: f32, samples: u32| {
        let Bowed { state, lines } = &mut bowed;
        state.look([220.0, 1.0], 0.2, 0.5, place, [true, true]);
        for _ in 0..samples {
            state.nut.read(&lines[0]);
            state.bridge.read(&lines[1]);
        }
        [state.nut.delay, state.bridge.delay]
    };
    // While the bow moves, the loss is made anew at every eighth look. If the
    // bow stops at that look, nothing is left to do but to arrive.
    let last = 0.2;
    let mut settled = [0.0; 2];
    for _ in 0..12 {
        settled = look(last, LOOK);
    }
    for moves in 0..4 {
        for _ in 0..12 {
            look(0.1, LOOK);
        }
        for step in 0..moves {
            look(0.11 + 0.01 * step as f32, LOOK);
        }
        // The strike comes 5 samples after the bow's last move.
        look(last, 5);
        let mut struck = [0.0; 2];
        for _ in 0..12 {
            struck = look(last, LOOK);
        }
        for (a, b) in struck.iter().zip(settled) {
            assert!((a - b).abs() < 0.01, "after {moves} moves: {struck:?}, not {settled:?}");
        }
    }
}

/// How much one wave of `sound` repeats the last, for a period near `period`
/// samples: 1 is a perfect copy, and noise is near 0.
fn repeats(sound: &[f32], period: f32) -> f32 {
    let count = sound.len() / 2;
    let like = |lag: usize| {
        let (one, next) = (&sound[..count], &sound[lag..lag + count]);
        let both: f32 = one.iter().zip(next).map(|(a, b)| a * b).sum();
        both / (count as f32 * size(one) * size(next))
    };
    ((0.94 * period) as usize..(1.12 * period) as usize + 2)
        .map(like)
        .fold(0.0, f32::max)
}

/// A bow that presses far too hard growls, and the note is still heard in it: much of
/// each wave repeats the last, but not all, on every instrument. The body's many
/// small resonances spread the rough part of a growl over some 50 ms, so less of
/// it repeats: on the violin, 0.34 where the tone filter alone gave 0.47.
#[test]
fn a_growl_keeps_its_note() {
    for (instrument, hz) in [
        (Instrument::Violin, 392.0),
        (Instrument::Viola, 261.63),
        (Instrument::Cello, 130.81),
        (Instrument::DoubleBass, 82.41),
        (Instrument::ViolaDaGamba, 146.83),
        (Instrument::Erhu, 587.33),
    ] {
        let at = |weight: f32| {
            let settings = Settings {
                weight,
                ..Settings::usual(instrument)
            };
            let sound = played(&mut Bowed::new(RATE, 1), &settings, hz, 72_000);
            repeats(&sound[24_000..], RATE / hz)
        };
        let (usual, growl) = (at(0.4), at(1.5));
        assert!(usual > 0.99, "{instrument:?}: {usual}");
        assert!((0.3..0.98).contains(&growl), "{instrument:?}: {growl}");
    }
}

/// The weight is eased without a step or a way back, and never past what the place bears.
#[test]
fn more_weight_is_never_less() {
    for place in [0.04, 0.1, 0.25, 0.45] {
        let pressed: Vec<f32> = (0..=240).map(|i| eased(i as f32 / 100.0, place)).collect();
        assert!(pressed.windows(2).all(|w| w[1] > w[0] && w[1] - w[0] < 0.0101));
        assert_eq!(pressed[40], 0.4);
        assert!(pressed[240] < BEARS_AT_MOST);
    }
}

/// A staccato note is ended by its bow, which slows down and comes to rest on the
/// string: the note fades in a fifth of a second, is gone while the key is still
/// down, and is gone sooner than a spiccato one, whose string rings.
#[test]
fn staccato_is_short() {
    for (instrument, hz) in [
        (Instrument::Violin, 440.0),
        (Instrument::Viola, 220.0),
        (Instrument::Cello, 98.0),
    ] {
        let after = |technique: Technique| {
            let settings = Settings {
                technique,
                ..Settings::usual(instrument)
            };
            let sound = played(&mut Bowed::new(RATE, 1), &settings, hz, 24_000);
            let full = size(&sound[2400..4320]);
            // While the bow slows down, and when it has come to rest.
            [9600..12_000, 19_200..21_600].map(|then| size(&sound[then]) / full)
        };
        let (staccato, spiccato) = (after(Technique::Staccato), after(Technique::Spiccato));
        assert!(staccato[0] > 0.1, "{instrument:?} fades: {staccato:?}");
        assert!(staccato[1] < 0.1, "{instrument:?} is gone: {staccato:?}");
        assert!(
            staccato[1] < 0.6 * spiccato[1],
            "{instrument:?}: {staccato:?}, {spiccato:?}"
        );
    }
}

/// The lowest note of each instrument has time to speak in a staccato stroke: it
/// is at least half as loud as a long one gets.
#[test]
fn a_low_staccato_speaks() {
    for (instrument, hz) in LOWEST_NOTES {
        let loudest = |technique: Technique| {
            let settings = Settings {
                technique,
                ..Settings::usual(instrument)
            };
            let sound = played(&mut Bowed::new(RATE, 1), &settings, hz, 48_000);
            sound.chunks(2_400).map(size).fold(0.0, f32::max)
        };
        let ratio = loudest(Technique::Staccato) / loudest(Technique::Detache);
        assert!(ratio > 0.5, "{instrument:?} at {hz} Hz: {ratio}");
    }
}

/// A staccato stroke that is over stays over when the pitch falls: the bow does not
/// come back to the string before the next note.
#[test]
fn a_falling_pitch_wakes_no_staccato() {
    let settings = Settings {
        technique: Technique::Staccato,
        ..VIOLA_PLAYED
    };
    let mut bowed = Bowed::new(RATE, 1);
    let _ = played(&mut bowed, &settings, 220.0, 12_000);
    let mut pressed = bowed.state.arm.on;
    for _ in 0..12_000 {
        let _ = bowed.tick(&settings, held(41.2));
        let now = bowed.state.arm.on;
        assert!(now <= pressed, "the bow came back: {now} after {pressed}");
        pressed = now;
    }
}

/// An arm that moves long after a short or a trembling stroke starts the string as
/// gently as it does after a long one.
#[test]
fn an_arm_starts_gently_after_any_stroke() {
    let quickest = |technique: Technique| {
        let settings = Settings {
            technique,
            ..Settings::usual(Instrument::DoubleBass)
        };
        let mut bowed = Bowed::new(RATE, 1);
        let rest = Play {
            hz: 41.2,
            ..Play::default()
        };
        let _ = played(&mut bowed, &settings, 41.2, 24_000);
        let _ = more(&mut bowed, &settings, rest, 48_000);
        // The arm jumps into a steady, slow stroke.
        let mut last = bowed.state.arm.speed;
        (0..9_600)
            .map(|i| {
                let arm = (i as f32 / RATE * 0.5).min(1.0);
                let _ = bowed.tick(&settings, Play { arm, ..rest });
                let now = bowed.state.arm.speed;
                let gains = (now - last).abs() * RATE;
                last = now;
                gains
            })
            .fold(0.0, f32::max)
    };
    let long = quickest(Technique::Detache);
    for technique in [
        Technique::Martele,
        Technique::Staccato,
        Technique::Spiccato,
        Technique::Tremolo,
    ] {
        let found = quickest(technique);
        assert!(found < 1.1 * long, "{technique:?}: {found} m/s² against {long}");
    }
}

/// A high harmonic is much softer than the note itself, on every instrument.
#[test]
fn a_high_harmonic_is_soft() {
    for instrument in Instrument::ALL {
        let loud = |technique: Technique| {
            let settings = Settings {
                technique,
                ..Settings::usual(instrument)
            };
            size(&played(&mut Bowed::new(RATE, 1), &settings, 261.63, 48_000)[24_000..])
        };
        let ratio = loud(Technique::HighHarmonic) / loud(Technique::Detache);
        assert!((0.2..0.7).contains(&ratio), "{instrument:?}: {ratio}");
    }
}

/// The heaviest bow makes a string slip, and so sound, soon after a light one does, at
/// the lowest note of each instrument. The body alone lets no push of the bow through.
#[test]
fn a_heavy_bow_still_speaks() {
    for (instrument, hz) in LOWEST_NOTES {
        let settings = Settings {
            weight: 1.5,
            body: 1.0,
            ..Settings::usual(instrument)
        };
        let sound = played(&mut Bowed::new(RATE, 1), &settings, hz, 24_000);
        let speaks = sound.chunks(480).position(|part| size(part) > 0.02);
        assert!(speaks.is_some_and(|at| at < 15), "{instrument:?}: {speaks:?}");
    }
}

/// A stroke never starts into the end of the bow. Six notes of rising speed on
/// the double bass, each as loud over its first 300 ms as the same note from
/// rest. The harder strokes use more bow than the ones before them, so the bow
/// comes back to its start, and a stroke that went the other way from there
/// would turn at once: measured, the third and the fifth note were 7.6 and
/// 8.2 dB quieter. Now the third to the sixth are within 0.9 dB. The second is
/// 4 dB louder, since the string still rings from the first and the bow goes
/// on the same way, so the test allows more above than below.
#[test]
fn a_stroke_does_not_start_into_the_end_of_the_bow() {
    let hz = 65.41;
    let settings = |speed: f32| Settings {
        speed,
        ..Settings::usual(Instrument::DoubleBass)
    };
    let speeds = [0.03, 0.06, 0.09, 0.13, 0.16, 0.2];
    let window = (0.3 * RATE) as usize;
    let mut bowed = Bowed::new(RATE, 1);
    for (note, speed) in speeds.into_iter().enumerate() {
        let settings = settings(speed);
        let alone = size(&played(&mut Bowed::new(RATE, 1), &settings, hz, window));
        let start = size(&played(&mut bowed, &settings, hz, window));
        let carried = 20.0 * (start / alone).log10();
        assert!(
            (-3.0..5.0).contains(&carried),
            "note {}: {carried} dB from the note alone",
            note + 1
        );
        more(&mut bowed, &settings, held(hz), window);
        more(
            &mut bowed,
            &settings,
            Play { hz, ..Play::default() },
            (0.4 * RATE) as usize,
        );
    }
}

/// A new stroke still goes the other way where the bow has room: two notes in
/// the middle of the bow turn it, and a Legato note does not.
#[test]
fn a_new_stroke_turns_a_bow_that_has_room() {
    let settings = Settings::usual(Instrument::Viola);
    let mut bowed = Bowed::new(RATE, 1);
    played(&mut bowed, &settings, 220.0, 48_000);
    assert!(bowed.used() > 0.2 && bowed.goes_on());
    played(&mut bowed, &settings, 220.0, 4_800);
    assert!(!bowed.goes_on(), "the second stroke goes back");
}
