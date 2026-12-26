//! The solids against their tables and their promises. The lab measures their
//! sound: tuning, loudness, beats, and brightness.

use super::*;
use crate::testing::{level_at, subnormals};

const RATE: f32 = 48_000.0;

/// `solid` for `count` samples after a strike that may land on the first.
fn play(solid: &mut Solid, settings: &Settings, strike: Option<f32>, free: bool, count: usize) -> Vec<f32> {
    (0..count)
        .map(|i| solid.tick(settings, strike.filter(|_| i == 0), free))
        .collect()
}

/// The highest sample of `sound`.
fn top(sound: &[f32]) -> f32 {
    sound.iter().fold(0.0, |top, x| top.max(x.abs()))
}

/// On small bars the marimba's upper partials slide down, as Rossing measured.
#[test]
fn small_marimba_bars_are_not_tuned_to_the_top() {
    let second = &MARIMBA.partials[1];
    assert_eq!(second.ratio_at(200.0), 4.0);
    assert!((second.ratio_at(TOP) - 2.5).abs() < 1e-3);
    let middle = second.ratio_at(1200.0);
    assert!((2.6..3.9).contains(&middle), "{middle}");
}

/// A low marimba bar is tuned to 1 : 4 : 10, and its third mode has slid to
/// where the recorded one is by C5: 8.1 to 8.6 times the note.
#[test]
fn low_marimba_bars_are_tuned_two_octaves_and_a_tenth_up() {
    let third = &MARIMBA.partials[2];
    assert_eq!(third.ratio_at(65.41), 10.0);
    assert_eq!(third.ratio_at(261.63), 10.0);
    let c5 = third.ratio_at(523.25);
    assert!((7.9..8.7).contains(&c5), "{c5}");
}

/// A marimba bar rings as long as the recorded ones of the University of Iowa
/// do: 5.0 to 5.4 s on C2, 3.0 to 3.3 s on C3, 1.5 to 1.6 s on C4, 1.0 s on
/// C5, and 0.5 s on C6.
#[test]
fn a_low_marimba_bar_rings_for_seconds() {
    let rings = |hz| Instrument::Marimba.rings_for(hz);
    for (hz, least, most) in [
        (65.41, 4.5, 5.5),
        (130.81, 2.8, 3.4),
        (261.63, 1.4, 1.9),
        (523.25, 0.9, 1.1),
        (1046.5, 0.45, 0.6),
    ] {
        assert!((least..most).contains(&rings(hz)), "{hz}: {}", rings(hz));
    }
}

/// Every table fits the ring, and only those with pairs need the whole of it.
#[test]
fn every_table_fits() {
    for instrument in Instrument::ALL {
        let modes: usize = instrument.partials(440.0).map(|(_, pair)| 1 + usize::from(pair)).sum();
        assert!(modes <= if instrument.beats() { MODES } else { FEW }, "{instrument:?}");
        assert_eq!(instrument.beats(), instrument.partials(440.0).any(|(_, pair)| pair));
    }
}

/// Half of the hardness is each instrument's usual mallet, and the ends are the
/// softest and the hardest there is.
#[test]
fn half_hardness_is_the_usual_mallet() {
    for instrument in Instrument::ALL {
        let mut solid = Solid::new(RATE);
        solid.become_one(instrument);
        assert_eq!(solid.mallet_of(0.0), 0.0);
        assert!((solid.mallet_of(0.5) - instrument.kind().hardness).abs() < 1e-6);
        assert!((solid.mallet_of(1.0) - 1.0).abs() < 1e-6);
    }
}

/// A note, an instrument, and a place wait for the next strike: until then what
/// rings goes on as it was.
#[test]
fn a_change_waits_for_the_strike() {
    let marimba = Settings::usual(Instrument::Marimba, 220.0);
    let bowl = Settings {
        place: 0.1,
        hardness: 1.0,
        ..Settings::usual(Instrument::SingingBowl, 330.0)
    };
    let (mut one, mut other) = (Solid::new(RATE), Solid::new(RATE));
    let _ = play(&mut one, &marimba, Some(1.0), true, 1000);
    let _ = play(&mut other, &marimba, Some(1.0), true, 1000);
    assert_eq!(
        play(&mut one, &marimba, None, true, 5000),
        play(&mut other, &bowl, None, true, 5000)
    );
    let _ = play(&mut other, &bowl, Some(1.0), true, 1);
    assert_eq!(other.instrument(), Instrument::SingingBowl);
}

/// After a change, an instrument sounds as it does on a new solid once the old
/// note has given way, and the change is no step.
#[test]
fn a_changed_solid_is_a_new_one() {
    let bells = Settings::usual(Instrument::TubularBells, 440.0);
    let celesta = Settings::usual(Instrument::Celesta, 660.0);
    let mut used = Solid::new(RATE);
    let before = play(&mut used, &bells, Some(1.0), true, 9000);
    let after = play(&mut used, &celesta, Some(1.0), true, 9000);
    let new = play(&mut Solid::new(RATE), &celesta, Some(1.0), true, 9000);
    for (a, b) in after[2000..].iter().zip(&new[2000..]) {
        assert!((a - b).abs() < 1e-6);
    }
    let step = (after[0] - before[8999]).abs();
    let usual = before.windows(2).map(|x| (x[1] - x[0]).abs()).fold(0.0f32, f32::max);
    assert!(step <= usual, "{step}, not {usual}");
}

/// A damper stops any solid, and a mallet left on it leaves only a short sound.
#[test]
fn what_touches_it_stops_it() {
    for instrument in Instrument::ALL {
        let usual = Settings::usual(instrument, 440.0);
        let second = RATE as usize;
        let rings = top(&play(&mut Solid::new(RATE), &usual, Some(1.0), true, second)[second / 2..]);
        let mut solid = Solid::new(RATE);
        let _ = play(&mut solid, &usual, Some(1.0), true, 100);
        let stopped = top(&play(&mut solid, &usual, None, false, second)[second / 2..]);
        let damped = Settings { damp: 1.0, ..usual };
        let dead = top(&play(&mut Solid::new(RATE), &damped, Some(1.0), true, second)[second / 10..]);
        assert!(stopped < 0.03 * rings, "{instrument:?}: {stopped} of {rings}");
        assert!(dead < 2e-3, "{instrument:?}: {dead}");
    }
}

/// One full strike stays in range at any note, place, and mallet, and
/// a note too high to play is silent.
#[test]
fn a_strike_stays_in_range() {
    for instrument in Instrument::ALL {
        for hz in [8.2, 65.0, 440.0, 1500.0, 4186.0, 8000.0, 12_544.0, 30_000.0] {
            for (place, hardness) in [(0.0, 1.0), (0.5, 0.5), (1.0, 0.0)] {
                let settings = Settings {
                    place,
                    hardness,
                    ..Settings::usual(instrument, hz)
                };
                let sound = play(&mut Solid::new(RATE), &settings, Some(1.0), true, 4800);
                let top = top(&sound);
                assert!(top.is_finite() && top <= 0.9, "{instrument:?} at {hz} Hz: {top}");
                // Only a partial below 0.45 of 44.1 kHz plays.
                let plays = instrument.partials(hz).any(|(ratio, _)| hz * ratio < 0.45 * 44_100.0);
                assert!(plays || top == 0.0, "{instrument:?} at {hz} Hz: {top}");
            }
        }
        let usual = top(&play(
            &mut Solid::new(RATE),
            &Settings::usual(instrument, 440.0),
            Some(1.0),
            true,
            4800,
        ));
        assert!((0.05..=0.5).contains(&usual), "{instrument:?}: {usual}");
    }
}

/// The swing is what the face shows: none at rest, and falling after a strike.
#[test]
fn the_swing_falls() {
    let settings = Settings::usual(Instrument::Vibraphone, 440.0);
    let mut solid = Solid::new(RATE);
    assert_eq!(solid.swing(), 0.0);
    let _ = play(&mut solid, &settings, Some(1.0), true, 2000);
    let early = solid.swing();
    let _ = play(&mut solid, &settings, None, true, 48_000);
    assert!(early > 0.05 && solid.swing() < early);
}

/// A reset solid is a new one.
#[test]
fn reset_is_new() {
    let mut solid = Solid::new(RATE);
    let _ = play(
        &mut solid,
        &Settings::usual(Instrument::SingingBowl, 200.0),
        Some(1.0),
        false,
        500,
    );
    solid.reset();
    assert_eq!(solid, Solid::new(RATE));
}

/// When a solid has died away, nothing is left that a processor is slow with.
#[test]
fn silence_is_exact() {
    for instrument in Instrument::ALL {
        let settings = Settings::usual(instrument, 440.0);
        let mut solid = Solid::new(RATE);
        let _ = play(&mut solid, &settings, Some(1.0), true, 4_800);
        for second in 0..60 {
            let _ = play(&mut solid, &settings, None, second < 20, 48_000);
            let slow = subnormals(&solid);
            assert!(slow.is_empty(), "{instrument:?} after {second} s: {slow:?}");
        }
    }
}

/// The ring time that [`Settings::rings`] tells is the one that is heard, with a hand
/// on it, and with the tube open or shut.
#[test]
fn the_ring_time_is_the_one_heard() {
    for (ring, damp, resonator) in [(1.0, 0.0, 1.0), (2.0, 0.0, 0.0), (1.0, 0.5, 1.0), (1.0, 1.0, 0.0)] {
        let settings = Settings {
            ring,
            damp,
            resonator,
            ..Settings::usual(Instrument::Vibraphone, 220.0)
        };
        let told = settings.rings();
        let quarter = (0.25 * told * RATE) as usize;
        let sound = play(&mut Solid::new(RATE), &settings, Some(1.0), true, 4 * quarter);
        let fall = level_at(RATE, &sound[quarter..2 * quarter], 220.0)
            - level_at(RATE, &sound[2 * quarter..3 * quarter], 220.0);
        assert!(
            (fall - 15.0).abs() < 1.5,
            "{ring} {damp}: {fall} dB in a quarter of {told} s"
        );
    }
}

/// A full blow of the usual mallet wakes the marimba's third mode within
/// 25 dB of its first on C4, where three recorded fortissimo notes start it
/// 5 to 13 dB under, and that click is gone a fifth of a second later. A soft
/// blow wakes far less of it, and less of the second mode too, as recorded
/// soft strokes do. Two octaves up the same mallet makes a much smaller
/// click, as the recorded yarn mallet does.
#[test]
fn a_full_blow_clicks_on_the_marimba() {
    // A mode against the first, in decibels, over 20 ms from `from`.
    let mode = |hz: f32, k: usize, speed: f32, from: usize| {
        let settings = Settings::usual(Instrument::Marimba, hz);
        let at = hz * MARIMBA.partials[k].ratio_at(hz);
        let sound = play(&mut Solid::new(RATE), &settings, Some(speed), true, from + 960);
        level_at(RATE, &sound[from..], at) - level_at(RATE, &sound[from..], hz)
    };
    let (full, soft, later) = (
        mode(261.63, 2, 1.0, 0),
        mode(261.63, 2, 0.16, 0),
        mode(261.63, 2, 1.0, 9600),
    );
    assert!((-25.0..0.0).contains(&full), "{full}");
    assert!(soft < full - 15.0, "{soft} {full}");
    assert!(later < full - 35.0, "{later} {full}");
    let second = [mode(261.63, 1, 1.0, 0), mode(261.63, 1, 0.16, 0)];
    assert!(second[1] < second[0] - 5.0, "{second:?}");
    let high = mode(1046.5, 2, 1.0, 0);
    assert!(high < full - 20.0, "{high} {full}");
}

/// Shorter steel bars bring the upper bending modes closer together.
#[test]
fn the_ratios_follow_the_length_of_a_steel_bar() {
    let bar = &GLOCKENSPIEL.partials[1];
    assert!((bar.ratio_at(784.0) - 3.04).abs() < 0.01);
    assert!((bar.ratio_at(4186.0) - 2.67).abs() < 0.01);
    assert!((2.67..3.04).contains(&bar.ratio_at(2093.0)));
}

/// In VCSL Glockenspiel C5 the upper tones of a hard blow die away
/// sooner than the first one. A soft blow wakes them less.
#[test]
fn the_bright_strike_gives_way_to_the_note() {
    let hz = 1046.5;
    let settings = Settings::usual(Instrument::Glockenspiel, hz);
    let modes = GLOCKENSPIEL.partials;
    let balance = |velocity, start| {
        let sound = play(&mut Solid::new(RATE), &settings, Some(velocity), true, start + 3840);
        let level = |mode: usize| level_at(RATE, &sound[start..], hz * modes[mode].ratio_at(hz));
        level(2) - level(0)
    };
    let loud = balance(1.0, 0);
    let soft = balance(0.315, 0);
    let later = balance(1.0, 19_200);
    assert!(loud > -4.0, "{loud}");
    assert!(soft < loud - 2.0, "{soft} against {loud}");
    assert!(later < loud - 10.0, "{later} against {loud}");
}

/// A picture of the tones beats as the sound does. The singing bowl's lowest
/// pair is at the note, so it beats at Beats. The tubular bell's lowest pair is
/// an octave up, at twice the note, so it beats √2 times as fast. Only the
/// bells have pairs, and each tone stands where the solid is tuned.
#[test]
fn the_tones_beat_as_the_solid_does() {
    let beat = |instrument: Instrument| instrument.tones(440.0, 1.5).find_map(|tone| tone.beat);
    assert_eq!(beat(Instrument::SingingBowl), Some(1.5));
    let tube = beat(Instrument::TubularBells).unwrap();
    assert!((tube - 1.5 * 2f32.sqrt()).abs() < 1e-5, "{tube}");
    for instrument in Instrument::ALL {
        let tones: Vec<_> = instrument.tones(440.0, 1.5).collect();
        assert_eq!(
            tones.iter().any(|tone| tone.beat.is_some()),
            instrument.beats(),
            "{instrument:?}"
        );
        let ratios: Vec<_> = instrument.partials(440.0).map(|(ratio, _)| ratio).collect();
        assert_eq!(
            tones.iter().map(|tone| tone.ratio).collect::<Vec<_>>(),
            ratios,
            "{instrument:?}"
        );
        // A higher pair beats faster, by the square root of its pitch.
        let pairs: Vec<_> = tones.iter().filter_map(|tone| Some((tone.ratio, tone.beat?))).collect();
        for pair in pairs.windows(2) {
            let ((low, slow), (high, fast)) = (pair[0], pair[1]);
            assert!((fast / slow - (high / low).sqrt()).abs() < 1e-4, "{instrument:?}");
        }
    }
}
