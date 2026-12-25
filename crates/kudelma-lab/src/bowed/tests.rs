//! What the viola and its arm must do, apart from what the lab's report measures.

use super::*;
use crate::instrument::{catalogue, find};
use crate::player::Player;
use crate::scene::Scene;
use kudelma_analysis::tone;
use std::f32::consts::TAU;

mod sections;

const RATE: f32 = 48_000.0;

/// The viola plays `hz` for 1.5 seconds. `set` names controls and their values.
fn played(hz: f32, rate: f32, set: &[(&str, f32)]) -> Vec<f32> {
    let index = find("viola").unwrap();
    let mut scene = Scene::of_one_note(index, hz, 1.5, 1.5);
    for (name, value) in set {
        scene.controls[number(name)] = *value;
    }
    Player::of_scene(scene, rate).play(1.5)
}

/// The number of control `id`.
fn number(id: &str) -> usize {
    VIOLA_ENTRY
        .controls
        .iter()
        .position(|control| control.id == id)
        .unwrap()
}

/// The size of a sound.
fn size(sound: &[f32]) -> f32 {
    (sound.iter().map(|x| x * x).sum::<f32>() / sound.len() as f32).sqrt()
}

/// How far a steady note is from `hz`, in cents.
fn off(sound: &[f32], hz: f32) -> f64 {
    let hz = f64::from(hz);
    let found = tone::pitch(&sound[57_600..67_200], f64::from(RATE), hz / 5.0, hz * 5.0).unwrap();
    tone::cents(found.hz, hz)
}

/// A still bow is silent, and one drawn either way plays the same.
#[test]
fn the_bow_works_both_ways() {
    assert!(size(&played(220.0, RATE, &[("speed", 0.0)])) < 1e-4);
    let (there, back) = (
        played(220.0, RATE, &[("speed", 0.2)]),
        played(220.0, RATE, &[("speed", -0.2)]),
    );
    assert!(size(&there) > 0.02);
    assert!(there.iter().zip(&back).all(|(a, b)| (a + b).abs() < 1e-5));
}

/// The weight is a share of what the string bears. Well inside it the note
/// holds on every string.
#[test]
fn the_note_holds_at_usual_weights() {
    for hz in [130.81, 220.0, 330.0, 587.33] {
        for weight in [25.0, 40.0, 55.0] {
            let cents = off(&played(hz, RATE, &[("weight", weight)]), hz);
            assert!(cents.abs() < 10.0, "{hz} Hz at {weight}%: {cents} cents");
        }
    }
}

/// The friction lags behind the sliding, so no slip falls on a whole sample. A
/// high note on smooth hair then has little that is not its own: nothing below
/// it within 35 dB of its strongest partial. The strongest of the first four,
/// as the body may hold the first one down, as some notes of a real violin's
/// are (2% of the CNSM held notes above 400 Hz are 15 dB down).
#[test]
fn high_notes_are_clean() {
    for k in 24..37 {
        let hz = 130.81 * (k as f32 / 12.0).exp2();
        let sound = played(hz, RATE, &[("hair", 0.0)]);
        let mut spectrum = tone::Spectrum::new(16_384);
        let mut levels = vec![0.0; spectrum.bins()];
        spectrum.read(&sound[48_000..64_384], &mut levels);
        let most = |from: f32, to: f32| {
            let at = |part: f32| (hz * part / RATE * 16_384.0) as usize;
            levels[at(from)..at(to)].iter().copied().fold(f32::MIN, f32::max)
        };
        let strongest = (1..5)
            .map(|k| most(k as f32 - 0.1, k as f32 + 0.1))
            .fold(f32::MIN, f32::max);
        let under = most(0.2, 0.8) - strongest;
        assert!(under < -35.0, "{hz} Hz: {under} dB");
    }
}

/// Every semitone of three octaves is in tune, and not only the notes of the
/// report. A bow whose slips fall on whole samples pulls high notes flat.
#[test]
fn every_semitone_is_in_tune() {
    for rate in [44_100.0, RATE, 96_000.0] {
        for k in 0..37 {
            let hz = 130.81 * (k as f32 / 12.0).exp2();
            let sound = played(hz, rate, &[]);
            let (from, ideal) = (rate as usize, f64::from(hz));
            let steady = &sound[from..from + 9600];
            let found = tone::pitch(steady, f64::from(rate), ideal / 5.0, ideal * 5.0).unwrap();
            let cents = tone::cents(found.hz, ideal);
            assert!(cents.abs() < 5.0, "{hz} Hz at {rate}: {cents} cents");
        }
    }
}

/// Moving the arm bows the string with no note held, and a still arm does not.
#[test]
fn the_arm_bows() {
    let swung = |swing: f32| {
        let mut player = Player::new(find("viola").unwrap(), RATE);
        let mut sound = Vec::new();
        for i in 0..200 {
            let place = swing * (TAU * i as f32 / 100.0).sin();
            player.set(number("arm"), place);
            sound.extend(player.play(0.01));
        }
        size(&sound[24_000..])
    };
    assert!(swung(0.0) < 1e-4);
    assert!(swung(60.0) > 0.01);
}

/// The string stops soon after the bow has left it.
#[test]
fn a_note_ends() {
    let mut player = Player::new(find("viola").unwrap(), RATE);
    player.note(0, 440.0);
    let held = size(&player.play(1.0)[24_000..]);
    player.release(0);
    let _ = player.play(1.0);
    assert!(size(&player.play(0.1)) < 0.02 * held);
}

/// No setting of any control stops the viola for good: after each one it plays
/// its usual note again.
#[test]
fn it_never_gets_stuck() {
    let index = find("viola").unwrap();
    for (k, control) in catalogue()[index].controls.iter().enumerate() {
        for end in [0.0, 1.0] {
            let mut player = Player::new(index, RATE);
            player.note(0, 220.0);
            player.set(k, control.at(end));
            let _ = player.play(1.0);
            player.set(k, control.default);
            if control.id == "technique" {
                // A technique is picked up at the next note.
                player.note(0, 220.0);
            }
            let sound = player.play(1.5);
            let cents = off(&sound, 220.0);
            assert!(cents.abs() < 10.0, "{} at {end}: {cents} cents", control.id);
        }
    }
}

/// The number of a technique in the control's list.
fn technique(way: Technique) -> f32 {
    Technique::ALL.iter().position(|&one| one == way).unwrap() as f32
}

/// The viola's notes at `hz`, each with its start and its length, in one `way`.
fn notes(way: Technique, rate: f32, notes: &[(f32, f64, f64)], seconds: f64) -> Vec<f32> {
    let index = find("viola").unwrap();
    let mut player = Player::new(index, rate);
    player.set(number("technique"), technique(way));
    (0..(seconds * f64::from(rate)) as u64)
        .map(|frame| {
            let is = |at: f64| (at * f64::from(rate)).round() as u64 == frame;
            for &(hz, start, length) in notes {
                if is(start + length) {
                    player.release(0);
                }
                if is(start) {
                    player.note(0, hz);
                }
            }
            player.tick()
        })
        .collect()
}

/// The size of 10 ms of a sound from `at` seconds on.
fn at(sound: &[f32], at: f64) -> f32 {
    let from = (at * f64::from(RATE)) as usize;
    size(&sound[from..from + 480])
}

/// Every technique that leaves the string a steady pitch is in tune at each
/// rate. A harmonic sounds an octave up, and a high one two.
#[test]
fn techniques_are_in_tune() {
    for rate in [44_100.0, 48_000.0, 96_000.0] {
        for hz in [130.81, 220.0, 440.0, 880.0] {
            for (way, times) in [
                (Technique::Detache, 1.0),
                (Technique::Legato, 1.0),
                (Technique::Spiccato, 1.0),
                (Technique::Harmonic, 2.0),
                (Technique::HighHarmonic, 4.0),
                (Technique::Pizzicato, 1.0),
            ] {
                let wanted = f64::from(hz) * times;
                // Above the violin's top note, notes are a little flat.
                let within = if wanted > 2100.0 { 13.0 } else { 5.0 };
                let sound = notes(way, rate, &[(hz, 0.0, 1.0)], 0.5);
                let from = (0.15 * rate) as usize;
                let found = tone::pitch(
                    &sound[from..from + (0.2 * rate) as usize],
                    f64::from(rate),
                    wanted / 1.7,
                    wanted * 1.7,
                );
                let cents = tone::cents(found.unwrap().hz, wanted);
                assert!(cents.abs() < within, "{way:?} {hz} Hz at {rate}: {cents} cents");
            }
        }
    }
}

/// Martelé, staccato, spiccato, and plucked notes end by themselves while the key is down,
/// and a long note does not.
#[test]
fn short_notes_end() {
    let left = |way| {
        let sound = notes(way, RATE, &[(220.0, 0.0, 2.0)], 1.0);
        at(&sound, 0.8) / at(&sound, 0.06)
    };
    for way in [
        Technique::Martele,
        Technique::Staccato,
        Technique::Spiccato,
        Technique::Pizzicato,
    ] {
        assert!(left(way) < 0.1, "{way:?}: {}", left(way));
    }
    assert!(left(Technique::Detache) > 0.5);
}

/// A short stroke is played to its end, however short the key was down.
#[test]
fn a_short_key_gives_a_whole_stroke() {
    for way in [Technique::Martele, Technique::Staccato, Technique::Spiccato] {
        let long = notes(way, RATE, &[(220.0, 0.0, 1.0)], 0.2);
        let short = notes(way, RATE, &[(220.0, 0.0, 0.02)], 0.2);
        assert!((at(&short, 0.07) / at(&long, 0.07) - 1.0).abs() < 0.05, "{way:?}");
    }
}

/// A small gap between two joined notes is not heard, and between two long ones
/// the sound falls.
#[test]
fn joined_notes_have_no_gap() {
    let gap = |way| {
        let sound = notes(way, RATE, &[(220.0, 0.0, 0.5), (247.0, 0.56, 0.5)], 1.0);
        at(&sound, 0.55) / at(&sound, 0.4)
    };
    let (joined, long) = (gap(Technique::Legato), gap(Technique::Detache));
    assert!(joined > 0.7, "joined: {joined}");
    assert!(long < 0.6 * joined, "long: {long}");
}

/// A trembling bow turns thirteen times a second, and the sound dips each time.
#[test]
fn a_trembling_bow_dips() {
    let sound = notes(Technique::Tremolo, RATE, &[(440.0, 0.0, 2.0)], 2.0);
    let sizes: Vec<_> = (50..150).map(|k| at(&sound, f64::from(k) * 0.01)).collect();
    let half = 0.7 * sizes.iter().copied().fold(0.0, f32::max);
    let dips = sizes.windows(2).filter(|two| two[0] >= half && two[1] < half).count();
    assert!((12..=14).contains(&dips), "{dips} dips");
}

/// A technique chosen during a note changes nothing until the next one.
#[test]
fn a_technique_waits_for_the_next_note() {
    let run = |changes: bool| {
        let mut player = Player::new(find("viola").unwrap(), RATE);
        player.note(0, 220.0);
        let mut sound = player.play(0.3);
        if changes {
            player.set(number("technique"), technique(Technique::Pizzicato));
        }
        sound.extend(player.play(0.3));
        player.note(0, 220.0);
        (sound, player.play(0.5))
    };
    let ((before, after), (same, plucked)) = (run(false), run(true));
    assert_eq!(before, same);
    assert!(at(&plucked, 0.45) < 0.2 * at(&after, 0.45));
}

/// A finger that rocks moves the pitch by as much as it is asked to.
#[test]
fn the_pitch_follows_vibrato() {
    let mut player = Player::new(find("viola").unwrap(), RATE);
    player.note(0, 440.0);
    let sound: Vec<_> = (0..96_000)
        .map(|frame| {
            player.bend_all(0.3 * (TAU * 5.5 * frame as f32 / RATE).sin());
            player.tick()
        })
        .collect();
    let found: Vec<_> = (0..90)
        .map(|k| {
            let from = 48_000 + k * 480;
            tone::cents(
                tone::pitch(&sound[from..from + 960], 48_000.0, 300.0, 600.0)
                    .unwrap()
                    .hz,
                440.0,
            )
        })
        .collect();
    let (low, high) = found.iter().fold((0.0f64, 0.0f64), |(l, h), &c| (l.min(c), h.max(c)));
    assert!(
        (-35.0..-22.0).contains(&low) && (22.0..35.0).contains(&high),
        "{low} to {high}"
    );
}

/// A mute takes the high partials away and leaves the pitch.
#[test]
fn a_mute_darkens() {
    let (open, muted) = (played(220.0, RATE, &[]), played(220.0, RATE, &[("mute", 100.0)]));
    let rough = |sound: &[f32]| {
        let steps: Vec<_> = sound.windows(2).map(|two| two[1] - two[0]).collect();
        size(&steps) / size(sound)
    };
    assert!(rough(&muted) < 0.7 * rough(&open), "{} {}", rough(&muted), rough(&open));
    assert!(off(&muted, 220.0).abs() < 5.0);
}

/// Every technique stays finite and within the limit while all else moves.
#[test]
fn techniques_are_safe() {
    let index = find("viola").unwrap();
    for way in 0..7 {
        let mut player = Player::new(index, RATE);
        for step in 0..60u32 {
            for (i, control) in VIOLA_ENTRY.controls.iter().enumerate() {
                let x = (step * 7919 + i as u32 * 104_729).wrapping_mul(2_654_435_761) >> 16;
                let x = x as f32 / 65_535.0;
                player.set(i, control.min + x * (control.max - control.min));
            }
            player.set(number("technique"), way as f32);
            player.note(0, 130.0 * (step % 25) as f32 / 8.0 + 131.0);
            let _ = player.play(0.1);
            if step % 3 == 0 {
                player.release(0);
            }
            let _ = player.play(0.1);
        }
        let faults = player.faults();
        assert_eq!((faults.limited, faults.not_finite), (0, 0), "technique {way}");
    }
}

/// Fast plucks do not pile up: the finger stops the string first.
#[test]
fn plucks_do_not_pile_up() {
    for hz in [131.0, 220.0, 440.0] {
        let mut player = Player::new(find("viola").unwrap(), RATE);
        player.set(number("technique"), technique(Technique::Pizzicato));
        let peaks: Vec<_> = (0..12)
            .map(|_| {
                player.note(0, hz);
                player.play(0.1).iter().fold(0.0f32, |most, x| most.max(x.abs()))
            })
            .collect();
        let most = peaks.iter().copied().fold(0.0, f32::max);
        assert!(most < 2.0 * peaks[0], "{hz} Hz: {peaks:?}");
    }
}

/// How far the sound between the partials is below the partials, in decibels.
fn between(hz: f32, rate: f32, hair: f32) -> f32 {
    let sound = played(hz, rate, &[("hair", hair)]);
    let mut spectrum = tone::Spectrum::new(32_768);
    let mut levels = vec![0.0; spectrum.bins()];
    let from = (0.5 * rate) as usize;
    spectrum.read(&sound[from..from + 32_768], &mut levels);
    let (mut on, mut off) = (0.0, 0.0);
    for (k, level) in levels.iter().enumerate() {
        let part = k as f32 * rate / 32_768.0 / hz;
        let power = 10.0f32.powf(level / 10.0);
        if !(0.5..20.0).contains(&part) {
            continue;
        }
        if (part - part.round()).abs() < 0.1 {
            on += power;
        } else {
            off += power;
        }
    }
    10.0 * (off / on).log10()
}

/// Rough hair adds the same noise at every sample rate, and leaves the pitch.
#[test]
fn rough_hair_is_heard() {
    for hz in [131.0, 440.0] {
        let [low, usual, high] = [44_100.0, RATE, 96_000.0].map(|rate| between(hz, rate, 100.0));
        assert!(
            (low - usual).abs() < 2.0 && (high - usual).abs() < 2.0,
            "{low} {usual} {high}"
        );
        let smooth = between(hz, RATE, 0.0);
        assert!(usual > smooth + 15.0, "{hz} Hz: {smooth} to {usual} dB");
        // The lab's controls are in percent.
        let all = 100.0;
        let cents = off(&played(hz, RATE, &[("hair", all)]), hz);
        assert!(cents.abs() < 5.0, "{hz} Hz: {cents} cents");
    }
}

/// Each instrument's number in the catalogue, its lowest note, and how many
/// semitones it plays.
fn family() -> [(usize, f32, i32); 6] {
    [
        ("violin", 196.0, 41),
        ("viola", 130.81, 33),
        ("cello", 65.41, 45),
        ("double-bass", 41.2, 39),
        ("viola-da-gamba", 73.42, 31),
        ("erhu", 293.66, 36),
    ]
    .map(|(id, lowest, notes)| (find(id).unwrap(), lowest, notes))
}

/// The whole family is in tune over its whole range, at each sample rate.
#[test]
fn the_family_is_in_tune() {
    for (index, lowest, notes) in family() {
        // Every other note, and the top one, which may be odd.
        for k in (0..notes).step_by(2).chain([notes]) {
            let hz = lowest * (k as f32 / 12.0).exp2();
            for rate in [44_100.0, 48_000.0, 96_000.0] {
                let sound = Player::of_scene(Scene::of_one_note(index, hz, 1.6, 1.6), rate).play(1.6);
                let h = f64::from(hz);
                let from = rate as usize;
                let part = &sound[from..from + from / 2];
                let found = tone::pitch(part, f64::from(rate), h / 1.7, h * 1.7).unwrap();
                let cents = tone::cents(found.hz, h);
                assert!(cents.abs() < 5.0, "{index}: {hz} Hz at {rate}: {cents} cents");
            }
        }
    }
}

/// A short stroke and a pluck sound on every instrument, and die away.
#[test]
fn the_family_has_its_techniques() {
    for (index, lowest, _) in family() {
        for way in [Technique::Martele, Technique::Spiccato, Technique::Pizzicato] {
            let mut player = Player::new(index, RATE);
            player.set(number("technique"), technique(way));
            player.note(0, 2.0 * lowest);
            let sound = player.play(3.0);
            let peak = sound.iter().fold(0.0f32, |most, x| most.max(x.abs()));
            assert!((0.04..0.5).contains(&peak), "{index} {way:?}: {peak}");
            assert!(at(&sound, 2.9) < 0.05 * peak, "{index} {way:?} rings on");
        }
    }
}

/// A harmonic that sounds the violin's top note is in tune at the lowest rate the
/// lab takes. Higher harmonics sound above its range, and are flat by up to 20
/// cents at every rate.
#[test]
fn a_harmonic_is_in_tune_up_to_the_top_note() {
    let rate = 44_100.0;
    let mut scene = Scene::of_one_note(find("violin").unwrap(), 1046.5, 1.5, 1.5);
    scene.controls[number("technique")] = technique(Technique::Harmonic);
    let sound = Player::of_scene(scene, rate).play(1.5);
    let found = tone::pitch(&sound[44_100..54_000], f64::from(rate), 1500.0, 2600.0).unwrap();
    let off = tone::cents(found.hz, 2093.0);
    assert!(off.abs() < 5.0, "{off} cents");
}

/// A bow that turns at its end plays on: the dip is short, and the note is in
/// tune again after each turn, on every instrument and at three sample rates.
#[test]
fn a_note_goes_on_after_the_turn() {
    for (index, lowest, _) in family() {
        for rate in [44_100.0, RATE, 96_000.0] {
            let hz = 2.0 * lowest;
            let mut player = Player::new(index, rate);
            player.set(number("bow"), 1.0);
            player.set(number("speed"), 0.4);
            player.note(0, hz);
            let sound = player.play(6.0);
            // At 0.4 m/s every bow turns within 2 s, and again and again.
            let tenth = (0.1 * rate) as usize;
            let sizes: Vec<f32> = sound.chunks(tenth).skip(5).map(size).collect();
            let usual = sizes.iter().sum::<f32>() / sizes.len() as f32;
            assert!(sizes.iter().all(|&x| x > 0.2 * usual), "{index} at {rate}: {sizes:?}");
            let h = f64::from(hz);
            let off: Vec<f64> = sound
                .chunks(tenth)
                .skip(5)
                .map(|part| {
                    tone::pitch(part, f64::from(rate), h / 1.7, h * 1.7).map_or(1200.0, |x| tone::cents(x.hz, h))
                })
                .collect();
            let true_ones = off.iter().filter(|cents| cents.abs() < 5.0).count();
            assert!(true_ones * 10 > off.len() * 8, "{index} at {rate}: {off:?}");
        }
    }
}

/// C1 is in tune on the double bass, though it is below its range, and so is the
/// lowest note a string is made for. A lower one plays at it.
#[test]
fn the_lowest_notes_are_in_tune() {
    for rate in [44_100.0, 96_000.0] {
        for (asked, wanted) in [(32.703f32, 32.703f64), (30.0, 30.0), (25.0, 30.0)] {
            let index = find("double-bass").unwrap();
            let sound = Player::of_scene(Scene::of_one_note(index, asked, 2.5, 2.5), rate).play(2.5);
            let part = &sound[rate as usize..2 * rate as usize];
            let found = tone::pitch(part, f64::from(rate), wanted / 1.7, wanted * 1.7).unwrap();
            let cents = tone::cents(found.hz, wanted);
            assert!(cents.abs() < 5.0, "{asked} Hz at {rate}: {cents} cents");
        }
    }
}
