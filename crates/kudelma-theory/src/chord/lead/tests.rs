use super::*;
use crate::chord::{intervals, resolve};
use crate::snap::cents_of_pitch;

/// The name root `semitone` above C.
fn name(semitone: u8) -> Root {
    Root::Name { semitone }
}

/// An interval shape.
fn shape(semitones: &'static [u8]) -> Shape {
    Shape::Intervals(semitones)
}

/// The next chord of `row` in 12 equal divisions, chromatic, with the module
/// at root position and no spread, as cents from the lowest, rounded.
fn next(row: &mut Leading, root: u8, semitones: &'static [u8], own: Option<u8>) -> Vec<i64> {
    let pitches = row.next(
        name(root),
        shape(semitones),
        Voicing::default(),
        own,
        &Tuning::EQUAL_12,
        Scale::CHROMATIC,
    );
    let mut cents: Vec<i64> = pitches
        .as_slice()
        .iter()
        .map(|&p| cents_of_pitch(p).round() as i64)
        .collect();
    cents.sort_unstable();
    cents
}

/// The worked example of the specification, worked by hand there: C major,
/// A minor, F major and G 7, all written in root position, voice to C4 E4 G4,
/// C4 E4 A4, C4 F4 A4, and B3 D4 F4 G4. Cents count from C4.
#[test]
fn the_worked_example_keeps_the_notes_the_chords_share() {
    let mut row = Leading::new();
    assert_eq!(
        next(&mut row, 0, intervals::MAJOR, None),
        [0, 400, 700],
        "C major, the anchor"
    );
    assert_eq!(
        next(&mut row, 9, intervals::MINOR, None),
        [0, 400, 900],
        "A minor, first inversion"
    );
    assert_eq!(
        next(&mut row, 5, intervals::MAJOR, None),
        [0, 500, 900],
        "F major, second inversion"
    );
    assert_eq!(
        next(&mut row, 7, intervals::SEVENTH, None),
        [-100, 200, 500, 700],
        "G 7, first inversion"
    );
}

/// The movement of the worked example's second chord, by hand: from C4 E4 G4
/// (0, 400, 700) to C4 E4 A4 (0, 400, 900), the new notes are 0, 0 and 200
/// cents from their nearest old note, and the old ones 0, 0 and 200 from
/// their nearest new note: 400 in all.
#[test]
fn movement_sums_the_nearest_distances_both_ways() {
    let row = Leading {
        anchor: Some(0.0),
        before: [0.0, 400.0, 700.0, 0.0],
        len: 3,
    };
    assert_eq!(row.movement(&[0.0, 400.0, 900.0]), 400.0);
    // A triad to a seventh chord: G7 B3 D4 F4 G4 from C4 F4 A4.
    let row = Leading {
        anchor: Some(0.0),
        before: [0.0, 500.0, 900.0, 0.0],
        len: 3,
    };
    assert_eq!(row.movement(&[-100.0, 200.0, 500.0, 700.0]), 800.0);
}

/// The first chord keeps its own inversion, or the module's when it has
/// none: it is the anchor, not chosen.
#[test]
fn the_anchor_keeps_its_inversion() {
    let mut row = Leading::new();
    assert_eq!(next(&mut row, 0, intervals::MAJOR, Some(1)), [400, 700, 1200]);
    let mut row = Leading::new();
    let module = Voicing {
        inversion: 2,
        ..Voicing::default()
    };
    let pitches = row.next(
        name(0),
        shape(intervals::MAJOR),
        module,
        None,
        &Tuning::EQUAL_12,
        Scale::CHROMATIC,
    );
    assert_eq!(
        pitches,
        resolve(
            name(0),
            shape(intervals::MAJOR),
            module,
            &Tuning::EQUAL_12,
            Scale::CHROMATIC
        )
    );
}

/// A later chord with its own inversion keeps it: only its place moves.
/// A minor in root position after C major is A3 C4 E4, the root-position
/// place whose mean (33 cents) lies in the window round C major's 367.
#[test]
fn a_later_chord_keeps_its_own_inversion() {
    let mut row = Leading::new();
    next(&mut row, 0, intervals::MAJOR, None);
    assert_eq!(next(&mut row, 9, intervals::MINOR, Some(0)), [-300, 0, 400]);
}

/// A row of falling fifths, twelve major chords round the circle and back to
/// C, never walks away: every chord's mean stays within half an octave of
/// the anchor's.
#[test]
fn the_window_keeps_a_long_row_in_place() {
    let mut row = Leading::new();
    let anchor = next(&mut row, 0, intervals::MAJOR, None);
    let centre = anchor.iter().sum::<i64>() as f64 / 3.0;
    let mut root = 0u8;
    for _ in 0..24 {
        root = (root + 5) % 12;
        let chord = next(&mut row, root, intervals::MAJOR, None);
        let mean = chord.iter().sum::<i64>() as f64 / chord.len() as f64;
        assert!(
            (centre - 600.0..centre + 600.0).contains(&mean),
            "{chord:?} left the window round {centre}"
        );
    }
}

/// A tie goes to the lower inversion. Worked by hand: after C augmented
/// (0, 400, 800 cents, mean 400), D augmented in root position (200, 600,
/// 1000) and in second inversion (−200, 200, 600) each move 1,200 cents, and
/// its first inversion (−600, −200, 200) moves 2,000. Root position wins.
#[test]
fn a_tie_goes_to_the_lower_inversion() {
    let mut row = Leading::new();
    next(&mut row, 0, intervals::AUG, None);
    assert_eq!(next(&mut row, 2, intervals::AUG, None), [200, 600, 1000]);
}

/// Spread opens the chosen chord, after the choice: with spread 1 the worked
/// example's A minor is the open form of C4 E4 A4, C4 A4 E5.
#[test]
fn spread_applies_after_the_choice() {
    let mut row = Leading::new();
    let open = Voicing {
        spread: 1,
        ..Voicing::default()
    };
    let tuning = &Tuning::EQUAL_12;
    let _ = row.next(name(0), shape(intervals::MAJOR), open, None, tuning, Scale::CHROMATIC);
    let pitches = row.next(name(9), shape(intervals::MINOR), open, None, tuning, Scale::CHROMATIC);
    let mut cents: Vec<i64> = pitches
        .as_slice()
        .iter()
        .map(|&p| cents_of_pitch(p).round() as i64)
        .collect();
    cents.sort_unstable();
    assert_eq!(cents, [0, 900, 1600]);
}
