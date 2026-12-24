//! The report: what it finds, and what it says has changed.

use super::*;
use crate::instrument::find;

/// Every instrument with a pitch plays within 15 cents of each of its tuning
/// notes, with its default settings, and stays under the limit. The sketches
/// do no better yet: brass is 12 cents flat at 880 Hz.
#[test]
fn every_instrument_is_near_its_notes() {
    for (i, entry) in catalogue().iter().enumerate() {
        for &hz in entry.pitches {
            let note = tuning(i, hz);
            let off = note
                .cents
                .unwrap_or_else(|| panic!("{} has no pitch at {hz}", entry.id));
            assert!(off.abs() < 15.0, "{} is {off} cents off at {hz}", entry.id);
            assert_eq!(note.limited, 0, "{} at {hz}", entry.id);
            assert!(note.onset.is_some());
        }
    }
}

/// Random controls give no sample that is not finite, and the same run twice.
#[test]
fn random_controls_stay_finite() {
    for (i, entry) in catalogue().iter().enumerate() {
        let run = random(i, 2.0);
        assert_eq!(run.not_finite, 0, "{}", entry.id);
        assert!(run.peak > 0.0 && run.peak <= LIMIT, "{}", entry.id);
        assert_eq!(run, random(i, 2.0));
    }
}

/// Copies add up in memory, and the share of real time comes from the clock.
#[test]
fn cost_counts_copies() {
    let reed = find("reed").unwrap();
    let one = cost(reed, 1, None);
    assert_eq!(one.percent, None);
    assert_eq!(cost(reed, 4, None).bytes, 4 * one.bytes);
    // A clock that says 1 ms for 100 ms of sound.
    let clock = |job: &mut dyn FnMut()| {
        job();
        0.001
    };
    let timed = cost(reed, 1, Some(&clock));
    assert!((timed.percent.unwrap() - 1.0).abs() < 1e-6);
}

/// A report that is not from any instrument, to change by hand.
fn sample() -> Report {
    Report {
        instrument: "test".into(),
        sketch: true,
        tuning: vec![Tuning {
            hz: 220.0,
            cents: Some(1.0),
            onset: Some(0.1),
            peak: 0.5,
            limited: 0,
            loudness: Some(-12.0),
            soft_loudness: Some(-24.0),
            soft_cents: Some(0.0),
        }],
        rates: Vec::new(),
        random: Random {
            seconds: 20.0,
            peak: 0.9,
            not_finite: 0,
            limited: 0,
        },
        cost: vec![Cost {
            copies: 64,
            percent: Some(10.0),
            bytes: 2048,
        }],
    }
}

/// Small differences are left out, and each large one is one line.
#[test]
fn changes_are_named() {
    let before = sample();
    assert!(before.changes(&before).is_empty());
    let mut now = sample();
    now.tuning[0].cents = Some(1.4);
    now.cost[0].percent = Some(12.0);
    assert!(now.changes(&before).is_empty());
    now.tuning[0].cents = None;
    now.tuning[0].onset = Some(0.64);
    now.random.limited = 7;
    now.cost[0].percent = Some(20.0);
    now.cost[0].bytes = 4096;
    assert_eq!(
        now.changes(&before),
        [
            "test: cents off at 220 Hz was 1.0, is -",
            "test: ms to speak at 220 Hz was 100, is 640",
            "test: samples at the limit with random controls was 0, is 7",
            "test: % of real time for 64 copies was 10.00, is 20.00",
            "test: KB for 64 copies was 2, is 4",
        ]
    );
    now.tuning[0].hz = 330.0;
    now.cost[0].copies = 2;
    assert_eq!(now.changes(&before).len(), 1);
}

/// Soft notes and other sample rates are compared too, and a report from before
/// they were measured has nothing to compare.
#[test]
fn soft_notes_and_rates_are_compared() {
    let mut before = sample();
    before.rates = vec![AtRate {
        rate: 96_000.0,
        cents: Some(1.0),
        band: 1.0,
        band_hz: 4000.0,
        note: 220.0,
    }];
    assert!(before.changes(&before).is_empty());
    let mut now = before.clone();
    now.tuning[0].soft_loudness = Some(-20.0);
    now.tuning[0].soft_cents = Some(3.0);
    now.rates[0].cents = Some(2.0);
    now.rates[0].band = 8.0;
    now.rates[0].band_hz = 8000.0;
    assert_eq!(
        now.changes(&before),
        [
            "test: loudness of a soft note at 220 Hz was -24.0, is -20.0",
            "test: cents off of a soft note at 220 Hz was 0.0, is 3.0",
            "test: most cents off at a rate of 96000 was 1.0, is 2.0",
            "test: most dB an octave differs at a rate of 96000 was 1.0, is 8.0",
            "test: Hz of that octave at a rate of 96000 was 4000, is 8000",
        ]
    );
    // The same difference in another octave is a change, unless it is small.
    let mut moved = before.clone();
    moved.rates[0].band_hz = 8000.0;
    assert_eq!(
        moved.changes(&before),
        ["test: Hz of that octave at a rate of 96000 was 4000, is 8000"]
    );
    let mut small = before.clone();
    (small.rates[0].band, moved.rates[0].band) = (0.1, -0.1);
    assert!(moved.changes(&small).is_empty());
    before.tuning[0].soft_loudness = None;
    before.tuning[0].soft_cents = None;
    before.rates.clear();
    assert!(now.changes(&before).is_empty());
}

/// The text gives each measurement, with a dash for one that is missing.
#[test]
fn the_text_gives_the_numbers() {
    let mut report = sample();
    report.tuning[0].cents = None;
    let text = report.text();
    assert!(text.starts_with("test (sketch)\n"));
    assert!(text.contains("220.0           -         100   0.50"), "{text}");
    assert!(text.contains("64 copies: 10.00 % of real time, 2 KB"), "{text}");
}

/// A sweep has a line for each value, from one end of the range to the other.
#[test]
fn a_sweep_crosses_the_range() {
    let text = sweep(find("reed").unwrap(), 0, 220.0, 3, RATE);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 5, "{text}");
    assert!(lines[0].starts_with("reed, breath at 220 Hz"));
    // No breath has no pitch, and half the range plays the note.
    assert!(lines[2].contains("0.000           -"), "{text}");
    assert!(lines[3].contains("55.000      220."), "{text}");
}

/// The spread is from the softest to the loudest note, and one note has none.
#[test]
fn the_spread_is_over_the_notes() {
    let mut report = sample();
    assert_eq!(report.spread(), None);
    let mut high = report.tuning[0].clone();
    high.loudness = Some(-20.0);
    report.tuning.push(high);
    assert_eq!(report.spread(), Some(8.0));
    assert!(report.text().contains("8.0 dB from softest"));
}

/// An instrument at its own rate differs in nothing, and the bank of modes in
/// little at another.
#[test]
fn rates_are_compared() {
    let modal = find("modal-resonator").unwrap();
    let same = at_rate(modal, RATE);
    assert_eq!(same.band, 0.0);
    let other = at_rate(modal, 96_000.0);
    assert!(other.band.abs() < 1.0 && other.cents.unwrap().abs() < 1.0, "{other:?}");
}
