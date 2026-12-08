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
