//! Tests for drop voicings and for a chord on a root at any pitch
//! (p2-modules.md, Chord). Every expected value is worked out by hand, in
//! cents above middle C.

use super::*;
use crate::tuning::Tuning;

/// The pitch of `cents` above middle C, as the tuning gives it.
fn at(cents: f64) -> f32 {
    crate::tuning::pitch_of_cents(cents)
}

/// The pitches of `pitches`, from the lowest, in cents, for a readable
/// failure.
fn cents_up(pitches: Pitches) -> Vec<f64> {
    // To a thousandth of a cent: an `f32` pitch holds a cent to about 2e-5.
    let to_cents = |p: f32| (snap::cents_of_pitch(p) * 1_000.0).round() / 1_000.0;
    let mut cents: Vec<f64> = pitches.as_slice().iter().map(|&p| to_cents(p)).collect();
    cents.reverse();
    cents
}

/// The chord of `shape` on C with `drop`, in 12 equal steps.
fn on_c(shape: &'static [u8], drop: Drop) -> Pitches {
    let voicing = Voicing {
        drop,
        ..Voicing::default()
    };
    resolve(
        Root::Name { semitone: 0 },
        Shape::Intervals(shape),
        voicing,
        &Tuning::EQUAL_12,
        Scale::CHROMATIC,
    )
}

/// The spec's drop table: from the top, Drop 2 moves the second note down an
/// octave, Drop 3 the third, Drop 2 and 4 the second and the fourth; on a
/// triad only Drop 2 moves a note.
#[test]
fn drops_follow_the_table() {
    let cases: [(&'static [u8], Drop, &[f64]); 8] = [
        (intervals::MAJOR, Drop::None, &[0.0, 400.0, 700.0]),
        (intervals::MAJOR, Drop::Two, &[-800.0, 0.0, 700.0]),
        (intervals::MAJOR, Drop::Three, &[0.0, 400.0, 700.0]),
        (intervals::MAJOR, Drop::TwoAndFour, &[0.0, 400.0, 700.0]),
        (intervals::SEVENTH, Drop::None, &[0.0, 400.0, 700.0, 1000.0]),
        (intervals::SEVENTH, Drop::Two, &[-500.0, 0.0, 400.0, 1000.0]),
        (intervals::SEVENTH, Drop::Three, &[-800.0, 0.0, 700.0, 1000.0]),
        (intervals::SEVENTH, Drop::TwoAndFour, &[-1200.0, -500.0, 400.0, 1000.0]),
    ];
    for (shape, drop, want) in cases {
        let want: Vec<f32> = want.iter().rev().map(|&c| at(c)).collect();
        assert_eq!(on_c(shape, drop).as_slice(), &want[..], "{shape:?} {drop:?}");
    }
}

/// A drop comes after inversion: C major in first inversion is E4 G4 C5, and
/// Drop 2 moves its G down to G3.
#[test]
fn a_drop_follows_the_inversion() {
    let voicing = Voicing {
        inversion: 1,
        drop: Drop::Two,
        ..Voicing::default()
    };
    let pitches = resolve(
        Root::Name { semitone: 0 },
        Shape::Intervals(intervals::MAJOR),
        voicing,
        &Tuning::EQUAL_12,
        Scale::CHROMATIC,
    );
    assert_eq!(cents_up(pitches), [-500.0, 400.0, 1200.0]);
}

/// "Needs four notes" counts the shape: Drop 2 needs 3, the others 4.
#[test]
fn each_drop_says_the_notes_it_needs() {
    assert_eq!(Drop::ALL.map(Drop::needs), [0, 3, 4, 4]);
}

/// Each pitch of `got` is within a thousandth of a cent of `want`, from the
/// lowest.
fn near(got: Pitches, want: &[f64]) {
    let got = cents_up(got);
    assert_eq!(got.len(), want.len(), "{got:?} against {want:?}");
    for (g, w) in got.iter().zip(want) {
        assert!((g - w).abs() < 1e-3, "{got:?} against {want:?}");
    }
}

/// The chord of `shape` on a root at `cents`, in `tuning`.
fn from_cents(cents: f64, shape: &'static [u8], tuning: &Tuning) -> Pitches {
    resolve_from_pitch(at(cents), Shape::Intervals(shape), Voicing::default(), tuning)
}

/// In 12 equal steps, a root at D +14 cents gives D, F#, and A, each 14
/// cents sharp.
#[test]
fn a_root_off_its_note_moves_the_whole_chord() {
    near(
        from_cents(214.0, intervals::MAJOR, &Tuning::EQUAL_12),
        &[214.0, 614.0, 914.0],
    );
}

/// On an exact note, a root at any pitch gives the name root's chord.
#[test]
fn an_exact_root_gives_the_named_chord() {
    for semitone in 0..12_u8 {
        let named = resolve(
            Root::Name { semitone },
            Shape::Intervals(intervals::MIN7),
            Voicing::default(),
            &Tuning::EQUAL_12,
            Scale::CHROMATIC,
        );
        near(
            from_cents(f64::from(semitone) * 100.0, intervals::MIN7, &Tuning::EQUAL_12),
            &cents_up(named),
        );
    }
}

/// In 12 equal steps a glide moves every note smoothly, across each halfway
/// point too: from 0 to 200 cents in steps of 0.01 cent, no note moves more
/// than the root does.
#[test]
fn a_glide_moves_every_note_smoothly() {
    let mut last = cents_up(from_cents(0.0, intervals::MAJOR, &Tuning::EQUAL_12));
    for step in 1..=20_000 {
        let root = f64::from(step) * 0.01;
        let now = cents_up(from_cents(root, intervals::MAJOR, &Tuning::EQUAL_12));
        for (n, l) in now.iter().zip(&last) {
            assert!((n - l).abs() < 0.011, "at {root} cents: {last:?} to {now:?}");
        }
        assert!((now[0] - root).abs() < 1e-3, "the lowest note is the root");
        last = now;
    }
}

/// A 12-note tuning with a pure major third, 386 cents, on class 4.
fn pure_third() -> Tuning {
    let classes = [
        0.0,
        100.0,
        200.0,
        300.0,
        386.0,
        500.0,
        600.0,
        700.0,
        800.0,
        900.0,
        1000.0,
        1100.0,
    ];
    Tuning::from_cents(&classes, 1_200.0).unwrap()
}

/// In an uneven tuning the chord is built on the nearest class as on a scale
/// step, then moved: a root at 410 cents is nearest class 4 (386), whose
/// major chord is 386, 800 (786 snapped), and 1100 (1086 snapped), moved up
/// 24 cents.
#[test]
fn an_uneven_tuning_builds_on_the_nearest_class() {
    near(
        from_cents(410.0, intervals::MAJOR, &pure_third()),
        &[410.0, 824.0, 1124.0],
    );
}

/// Halfway between two classes of an uneven tuning, the intervals step, as
/// the spec says. The halfway point between class 4 (386) and class 5 (500)
/// is 443 cents. Just under it the chord is built on class 4 and its fifth
/// is 1,156.9 cents; just over it, on class 5, and its fifth is 1,143.1.
#[test]
fn an_uneven_tuning_steps_at_the_halfway_point() {
    near(
        from_cents(442.9, intervals::MAJOR, &pure_third()),
        &[442.9, 856.9, 1156.9],
    );
    near(
        from_cents(443.1, intervals::MAJOR, &pure_third()),
        &[443.1, 843.1, 1143.1],
    );
}

/// A root that is not a number gives no chord, so the module can hold its
/// last one.
#[test]
fn a_root_that_is_not_a_number_gives_no_chord() {
    for pitch in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let pitches = resolve_from_pitch(
            pitch,
            Shape::Intervals(intervals::MAJOR),
            Voicing::default(),
            &Tuning::EQUAL_12,
        );
        assert!(pitches.as_slice().is_empty());
    }
}

/// The fold comes after the move. A root at 5,614 cents is built on Ab
/// (5,600): its third is 6,000 cents, at the top of the span, but moved up
/// 14 cents it is past it, so it folds down an octave to 4,814, and the fifth
/// (6,314) to 5,114.
#[test]
fn the_fold_comes_after_the_move() {
    near(
        from_cents(5_614.0, intervals::MAJOR, &Tuning::EQUAL_12),
        &[4_814.0, 5_114.0, 5_614.0],
    );
}
