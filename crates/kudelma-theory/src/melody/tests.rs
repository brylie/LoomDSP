//! Tests for melody styles, against the published values and hand-worked
//! cases.

use super::*;

/// C major pitches above the root, in cents.
const C_MAJOR: [f64; 7] = [0.0, 200.0, 400.0, 500.0, 700.0, 900.0, 1100.0];

/// The profiles are Krumhansl and Kessler's, tonic first, with the tonic
/// highest and the dominant next in major.
#[test]
fn the_profiles_are_the_published_ratings() {
    assert_eq!(MAJOR_PROFILE[0], 6.35);
    assert_eq!(MAJOR_PROFILE[7], 5.19);
    assert_eq!(MINOR_PROFILE[3], 5.38);
    let highest = MAJOR_PROFILE.iter().copied().fold(0.0, f64::max);
    assert_eq!(highest, MAJOR_PROFILE[0]);
}

/// A scale with a major third reads as major; natural minor and dorian do
/// not; a just third (386 cents) still counts.
#[test]
fn a_major_third_makes_a_scale_major() {
    assert!(is_major(C_MAJOR));
    assert!(!is_major([0.0, 200.0, 300.0, 500.0, 700.0, 800.0, 1000.0]));
    assert!(is_major([0.0, 386.3, 702.0]));
}

/// A degree is looked up by its nearest semitone, going round at the octave.
#[test]
fn fit_reads_the_nearest_semitone() {
    assert_eq!(fit(0.0, true), 6.35);
    assert_eq!(fit(1200.0, true), 6.35);
    assert_eq!(fit(702.0, true), 5.19);
    assert_eq!(fit(-500.0, true), MAJOR_PROFILE[7]);
    assert_eq!(fit(300.0, false), 5.38);
}

/// The styles carry Temperley's fitted variances, and Even has none.
#[test]
fn the_styles_carry_the_fitted_variances() {
    assert_eq!(Style::Folk.variances(), Some((23.0, 11.0)));
    assert_eq!(Style::Hymn.variances(), Some((19.0, 7.0)));
    assert_eq!(Style::Song.variances(), Some((34.0, 11.0)));
    assert_eq!(Style::Wide.variances(), Some((50.0, 15.0)));
    assert_eq!(Style::Even.variances(), None);
    assert_eq!(Style::from_index(0), Style::Folk);
    assert_eq!(Style::from_index(9), Style::Even);
}

/// A step outweighs a leap to an equally fitting pitch, and Hymn favours the
/// step more than Wide does.
#[test]
fn a_step_outweighs_a_leap() {
    // From E4 (400): to F4 (500, a step) and to the F an octave up (1700).
    let step = weight(Style::Folk, true, 400.0, 500.0, 600.0, 500.0);
    let leap = weight(Style::Folk, true, 400.0, 1700.0, 600.0, 500.0);
    assert!(step > 100.0 * leap, "{step} {leap}");
    let ratio =
        |style| weight(style, true, 400.0, 500.0, 400.0, 500.0) / weight(style, true, 400.0, 900.0, 400.0, 900.0);
    assert!(ratio(Style::Hymn) > ratio(Style::Wide));
}

/// The range curve pulls a line back toward the centre: from the top, a
/// move down outweighs the same move up.
#[test]
fn the_range_pulls_toward_the_centre() {
    // Centre C5 (1200); at G5 (1900), a tone down to F5 against a tone up to A5.
    let down = weight(Style::Folk, true, 1900.0, 1700.0, 1200.0, 500.0);
    let up = weight(Style::Folk, true, 1900.0, 2100.0, 1200.0, 900.0);
    assert!(down > up);
}

/// Even weighs every move alike.
#[test]
fn even_weighs_every_move_alike() {
    assert_eq!(weight(Style::Even, true, 0.0, 2400.0, 1200.0, 100.0), 1.0);
    assert_eq!(weight(Style::Even, false, 0.0, 0.0, 1200.0, 0.0), 1.0);
}
