use super::*;
use crate::tuning::BuiltIn;

/// C major's classes in a 12-note tuning.
const MAJOR: [usize; 7] = [0, 2, 4, 5, 7, 9, 11];

/// C major, rooted on C.
fn c_major() -> Scale {
    Scale::from_classes(0, &MAJOR)
}

/// A note.
fn note(class: usize, octave: i32) -> Note {
    Note { class, octave }
}

/// Every note of every built-in tuning, from octave -10 to 10, written as an
/// `f32` pitch and read back as cents, snaps to itself.
#[test]
fn every_note_snaps_to_itself_through_an_f32_pitch() {
    for built_in in BuiltIn::ALL {
        let tuning = built_in.tuning();
        for octave in -10..=10 {
            for class in 0..tuning.count() {
                let cents = cents_of_pitch(tuning.pitch_of(class, octave));
                assert_eq!(
                    nearest(&tuning, Scale::CHROMATIC, cents),
                    Some(note(class, octave)),
                    "{built_in:?} class {class} octave {octave}"
                );
            }
        }
    }
}

/// An exact tie picks the lower note: in 12 equal C major, 1000 cents lies
/// halfway between A and B.
#[test]
fn an_exact_tie_picks_the_lower_note() {
    let tuning = Tuning::EQUAL_12;
    assert_eq!(nearest(&tuning, c_major(), 1000.0), Some(note(9, 0)));
    assert_eq!(nearest(&tuning, c_major(), 1000.0 + 1e-9), Some(note(11, 0)));
    // E to F is one semitone: 450 is the tie, and goes to E.
    assert_eq!(nearest(&tuning, c_major(), 450.0), Some(note(4, 0)));
}

/// In just 5-limit C major, B (15/8, about 1088.27 cents) and the C above
/// meet at about 1144.13 cents: B below it, C above it.
#[test]
fn just_b_and_c_meet_at_their_midpoint() {
    let tuning = BuiltIn::Just5Limit.tuning();
    let b = tuning.cents_of(11, 0);
    let midpoint = (b + 1200.0) / 2.0;
    assert!((midpoint - 1144.13).abs() < 0.01, "{midpoint}");
    assert_eq!(nearest(&tuning, c_major(), midpoint - 1e-9), Some(note(11, 0)));
    assert_eq!(nearest(&tuning, c_major(), midpoint + 1e-9), Some(note(0, 1)));
}

/// A pitch just under C is in the octave below by `floor`, and finds the C
/// above, which only the search of the next octave reaches. A pitch below C
/// finds the B below.
#[test]
fn the_search_crosses_the_period_both_ways() {
    let tuning = Tuning::EQUAL_12;
    // 0.7 as an f32 is 8399.99986 cents: octave 6, a hair under its top.
    let cents = cents_of_pitch(0.7);
    assert!(cents < 8400.0, "{cents}");
    assert_eq!(nearest(&tuning, c_major(), cents), Some(note(0, 7)));
    assert_eq!(nearest(&tuning, c_major(), -60.0), Some(note(11, -1)));
    assert_eq!(nearest(&tuning, c_major(), -40.0), Some(note(0, 0)));
}

/// A jump past several notes lands on the nearest one.
#[test]
fn a_far_pitch_lands_on_its_nearest_note() {
    let tuning = Tuning::EQUAL_12;
    assert_eq!(nearest(&tuning, c_major(), 950.0), Some(note(9, 0)));
    assert_eq!(nearest(&tuning, c_major(), 3_000.0), Some(note(5, 2)));
    assert_eq!(nearest(&tuning, c_major(), -2_500.0), Some(note(11, -3)));
}

/// A scale of one note snaps every pitch to that class, in the nearest
/// octave; its neighbours are the same class an octave away.
#[test]
fn a_scale_of_one_note_has_it_in_every_octave() {
    let tuning = Tuning::EQUAL_12;
    let g = Scale::from_classes(0, &[7]);
    assert_eq!(nearest(&tuning, g, 0.0), Some(note(7, -1)));
    assert_eq!(nearest(&tuning, g, 150.0), Some(note(7, 0)));
    assert_eq!(nearest(&tuning, g, 1_300.0), Some(note(7, 0)));
    assert_eq!(below(&tuning, g, note(7, 0)), Some(note(7, -1)));
    assert_eq!(above(&tuning, g, note(7, 0)), Some(note(7, 1)));
}

/// The neighbours of a note wrap at the period, and in just 5-limit, E's
/// neighbours lie at unequal gaps: Eb is about 70.67 cents below, F about
/// 111.73 above.
#[test]
fn neighbours_wrap_and_keep_their_own_gaps() {
    let tuning = Tuning::EQUAL_12;
    assert_eq!(below(&tuning, c_major(), note(0, 0)), Some(note(11, -1)));
    assert_eq!(above(&tuning, c_major(), note(11, 0)), Some(note(0, 1)));
    assert_eq!(above(&tuning, c_major(), note(4, 2)), Some(note(5, 2)));
    let just = BuiltIn::Just5Limit.tuning();
    let e = note(4, 0);
    let (eb, f) = (
        below(&just, Scale::CHROMATIC, e).unwrap(),
        above(&just, Scale::CHROMATIC, e).unwrap(),
    );
    assert_eq!((eb, f), (note(3, 0), note(5, 0)));
    assert!((e.cents(&just) - eb.cents(&just) - 70.67).abs() < 0.01);
    assert!((f.cents(&just) - e.cents(&just) - 111.73).abs() < 0.01);
}

/// A period other than the octave: 13 equal steps of the 3/1 tritave,
/// about 1901.96 cents. Every class round-trips through an `f32` pitch, a
/// pitch just under the period finds class 0 of the next period, one just
/// under 0 finds class 12 of the period below, and the neighbours wrap.
#[test]
fn a_tritave_tuning_snaps_and_wraps_by_its_own_period() {
    let tritave = Tuning::equal(13, crate::tuning::cents(3.0)).unwrap();
    let period = tritave.period_cents();
    assert!((period - 1901.955).abs() < 0.001, "{period}");
    for octave in -3..=3 {
        for class in 0..13 {
            let cents = cents_of_pitch(tritave.pitch_of(class, octave));
            assert_eq!(
                nearest(&tritave, Scale::CHROMATIC, cents),
                Some(note(class, octave)),
                "class {class} octave {octave}"
            );
        }
    }
    assert_eq!(nearest(&tritave, Scale::CHROMATIC, period - 1.0), Some(note(0, 1)));
    assert_eq!(nearest(&tritave, Scale::CHROMATIC, -1.0), Some(note(0, 0)));
    assert_eq!(nearest(&tritave, Scale::CHROMATIC, -100.0), Some(note(12, -1)));
    assert_eq!(below(&tritave, Scale::CHROMATIC, note(0, 0)), Some(note(12, -1)));
    assert_eq!(above(&tritave, Scale::CHROMATIC, note(12, 0)), Some(note(0, 1)));
}

/// A scale with no class of the tuning in has no note: neither an empty one
/// nor one whose only cells lie past the tuning's last class.
#[test]
fn a_scale_with_no_class_in_has_no_note() {
    let tuning = Tuning::EQUAL_12;
    let empty = Scale::new(0, 0);
    let past = Scale::new(0, 1 << 20);
    for scale in [empty, past] {
        assert_eq!(nearest(&tuning, scale, 100.0), None);
        assert_eq!(below(&tuning, scale, note(0, 0)), None);
        assert_eq!(above(&tuning, scale, note(0, 0)), None);
        assert!(!contains(&tuning, scale, note(0, 0)));
    }
    assert!(contains(&tuning, c_major(), note(4, 3)));
    assert!(!contains(&tuning, c_major(), note(1, 3)));
}

/// A pitch that is not a number has no note, and huge pitches and the
/// octaves at the ends of `i32` never panic.
#[test]
fn no_input_panics() {
    let tuning = Tuning::EQUAL_12;
    for cents in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(nearest(&tuning, c_major(), cents), None);
    }
    for cents in [1e30, -1e30, cents_of_pitch(f32::MAX), cents_of_pitch(f32::MIN)] {
        let found = nearest(&tuning, c_major(), cents).unwrap();
        assert!(found.pitch(&tuning).is_finite(), "{cents}");
    }
    for octave in [i32::MAX, i32::MIN] {
        let edge = note(0, octave);
        assert!(below(&tuning, c_major(), edge).is_some());
        assert!(above(&tuning, c_major(), edge).is_some());
    }
}

/// `at_or_below` finds the scale note at or below a pitch: the note itself
/// when the pitch is on one, the one under it between notes, and the last
/// note of the octave below under the scale's first class.
#[test]
fn at_or_below_finds_the_note_under_a_pitch() {
    let tuning = BuiltIn::Equal12.tuning();
    let scale = c_major();
    let cents = |class: usize, octave: i32| tuning.cents_of(class, octave);
    assert_eq!(at_or_below(&tuning, scale, cents(4, 0)), Some(note(4, 0)));
    assert_eq!(at_or_below(&tuning, scale, cents(4, 0) - 1e-9), Some(note(2, 0)));
    assert_eq!(at_or_below(&tuning, scale, cents(1, 2)), Some(note(0, 2)));
    assert_eq!(at_or_below(&tuning, scale, cents(0, 0) - 50.0), Some(note(11, -1)));
    assert_eq!(at_or_below(&tuning, Scale::from_classes(0, &[]), 0.0), None);
    assert_eq!(at_or_below(&tuning, scale, f64::NAN), None);
}

/// Two scale steps in C major move E4 to G4: E, F, G (D. Benson, *Music: A
/// Mathematical Offering*, 2006, ch. 5, scales as subsets of a tuning's
/// classes, counted along their own notes).
#[test]
fn two_scale_steps_move_e_to_g_in_c_major() {
    let tuning = Tuning::EQUAL_12;
    assert_eq!(steps_from(&tuning, c_major(), 400.0, 2), 700.0);
}

/// A note bent 20 cents above E keeps the bend after the move, so a bend or a
/// vibrato on the input survives (note-effects.md, Moving a pitch by scale
/// steps, item 3).
#[test]
fn a_bent_note_keeps_its_bend() {
    let tuning = Tuning::EQUAL_12;
    assert!((steps_from(&tuning, c_major(), 420.0, 2) - 720.0).abs() < 1e-9);
}

/// Steps cross the period in both directions: B4 up one is C5, C4 down one is
/// B3, and C4 down eight is B2, a period and one note below.
#[test]
fn steps_cross_the_period_both_ways() {
    let tuning = Tuning::EQUAL_12;
    assert_eq!(steps_from(&tuning, c_major(), 1100.0, 1), 1200.0);
    assert_eq!(steps_from(&tuning, c_major(), 0.0, -1), -100.0);
    assert_eq!(steps_from(&tuning, c_major(), 0.0, -8), -1300.0);
    assert_eq!(steps_from(&tuning, c_major(), 0.0, 7), 1200.0);
}

/// A pitch off the scale counts from the scale note below it and keeps its
/// distance: C# in C major, up one, is D plus 100 cents.
#[test]
fn a_pitch_off_the_scale_counts_from_the_note_below() {
    let tuning = Tuning::EQUAL_12;
    assert_eq!(steps_from(&tuning, c_major(), 100.0, 1), 300.0);
}

/// Zero steps, and a pitch that is not finite, come back unchanged to the
/// last bit, whatever the scale.
#[test]
fn zero_steps_change_nothing() {
    let tuning = Tuning::EQUAL_12;
    for cents in [0.0, 123.456_789, -5_000.25, 1e9] {
        assert_eq!(steps_from(&tuning, c_major(), cents, 0).to_bits(), cents.to_bits());
    }
    assert!(steps_from(&tuning, c_major(), f64::NAN, 3).is_nan());
    assert_eq!(steps_from(&tuning, c_major(), f64::INFINITY, 3), f64::INFINITY);
}

/// A scale with no class in counts as chromatic.
#[test]
fn an_empty_scale_counts_as_chromatic() {
    let tuning = Tuning::EQUAL_12;
    assert_eq!(steps_from(&tuning, Scale::from_classes(0, &[]), 0.0, 3), 300.0);
}

/// Steps count the tuning's own classes and period: in 19 equal divisions, the
/// chromatic scale's next note is one nineteenth of an octave up, and 19 steps
/// are one period.
#[test]
fn steps_follow_a_tuning_of_another_size() {
    let tuning = BuiltIn::Equal19.tuning();
    let scale = Scale::CHROMATIC;
    let one = steps_from(&tuning, scale, 0.0, 1);
    assert!((one - 1200.0 / 19.0).abs() < 1e-9, "{one}");
    let period = steps_from(&tuning, scale, 0.0, 19);
    assert!((period - 1200.0).abs() < 1e-9, "{period}");
}

/// The scale's root does not change a move by steps: the steps count from
/// the note itself, and a scale's classes do not depend on its root, so C
/// major with root C and the same classes with root A move every note
/// alike (note-effects.md, rule 5: no `root` on Pitch math or Note
/// variation).
#[test]
fn the_root_does_not_change_a_move() {
    let tuning = Tuning::EQUAL_12;
    let classes = [0, 2, 4, 5, 7, 9, 11];
    let on_c = Scale::from_classes(0, &classes);
    let on_a = Scale::from_classes(9, &classes);
    for cents in [-1_250.0, -100.0, 0.0, 130.0, 400.0, 1_100.0, 2_350.0] {
        for steps in [-9, -2, -1, 1, 3, 8] {
            assert_eq!(
                steps_from(&tuning, on_c, cents, steps),
                steps_from(&tuning, on_a, cents, steps),
                "{cents} by {steps}"
            );
        }
    }
}

/// Every note of a scale, built as its `f32` pitch from `pitch_of`, moves
/// to the scale note `steps` away, within a thousandth of a cent. An `f32`
/// pitch's cents land a little under the note, and the anchor's tolerance
/// keeps that from anchoring on the note below (note-effects.md, Moving a
/// pitch by scale steps).
fn every_note_moves_to_its_neighbour(tuning: Tuning, classes: &[usize]) {
    let scale = Scale::from_classes(0, classes);
    let notes = classes.len() as i32;
    for octave in -5..=5 {
        for (place, &class) in classes.iter().enumerate() {
            let cents = cents_of_pitch(tuning.pitch_of(class, octave));
            for steps in [-7, -2, -1, 1, 2, 7] {
                let moved = place as i32 + steps;
                let target = tuning.cents_of(
                    classes[moved.rem_euclid(notes) as usize],
                    octave + moved.div_euclid(notes),
                );
                let got = steps_from(&tuning, scale, cents, steps);
                assert!(
                    (got - target).abs() < 1e-3,
                    "class {class} octave {octave} by {steps}: {got} against {target}"
                );
            }
        }
    }
}

/// Every note of C major in 12 equal, octaves −5 to +5, moves by ±1, ±2,
/// and ±7 steps to the right note: F5 up one is G5, not F#5.
#[test]
fn every_note_of_c_major_moves_to_the_right_note() {
    every_note_moves_to_its_neighbour(Tuning::EQUAL_12, &MAJOR);
}

/// Every note of a seven-note scale in 19 equal moves to the right note.
#[test]
fn every_note_of_a_19_equal_scale_moves_to_the_right_note() {
    every_note_moves_to_its_neighbour(BuiltIn::Equal19.tuning(), &[0, 3, 6, 8, 11, 14, 17]);
}

/// A scale note anchors on itself even when another class of the tuning lies
/// within [`ANCHOR_TOLERANCE`] above it, so it lands on the next note, not
/// one too far; a pitch a hair under a note still anchors on that note.
#[test]
fn a_scale_note_anchors_on_itself_beside_a_close_class() {
    let tuning = Tuning::from_cents(&[0.0, 0.005, 100.0], 1200.0).unwrap();
    let chromatic = Scale::CHROMATIC;
    assert!((steps_from(&tuning, chromatic, 0.0, 1) - 0.005).abs() < 1e-9);
    assert!((steps_from(&tuning, chromatic, 0.005, 1) - 100.0).abs() < 1e-9);
    assert!((steps_from(&tuning, chromatic, 100.0 - 1e-4, 1) - (1200.0 - 1e-4)).abs() < 1e-9);
}
