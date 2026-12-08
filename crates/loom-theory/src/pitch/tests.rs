//! Tests for the 12-note class of a pitch.

use super::*;

/// Middle C is class 0, a semitone up is 1, and B below middle C is 11.
#[test]
fn whole_semitones_name_their_class() {
    assert_eq!(class_12(0.0), 0);
    assert_eq!(class_12(1.0 / 120.0), 1);
    assert_eq!(class_12(-1.0 / 120.0), 11);
    assert_eq!(class_12(7.0 / 120.0), 7);
    assert_eq!(class_12(0.1), 0, "an octave up is C again");
    assert_eq!(class_12(-0.3 + 4.0 / 120.0), 4, "E three octaves down");
}

/// A pitch between two names goes to the nearer one: 40 cents above C is
/// C, 60 cents is C sharp.
#[test]
fn a_pitch_between_names_takes_the_nearest() {
    let cents = |c: f32| c / 100.0 / 120.0;
    assert_eq!(class_12(cents(40.0)), 0);
    assert_eq!(class_12(cents(60.0)), 1);
    assert_eq!(class_12(cents(-40.0)), 0);
    // 19-note equal temperament: step 6 is 378.9 cents, nearest E (400).
    assert_eq!(class_12(cents(1200.0 * 6.0 / 19.0)), 4);
}

/// Infinity and NaN read as C, never a panic.
#[test]
fn a_non_finite_pitch_is_class_0() {
    assert_eq!(class_12(f32::NAN), 0);
    assert_eq!(class_12(f32::INFINITY), 0);
    assert_eq!(class_12(f32::NEG_INFINITY), 0);
}
