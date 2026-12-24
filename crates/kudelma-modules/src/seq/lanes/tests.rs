use super::*;

/// The line-up cycle is the least common multiple of the lanes' cycles in
/// twelfths of a shared step: 5 and 16 steps at ×1 give 80 steps, and 7 at
/// ×2 with 12 at ×½ and two lanes of 16 give 336 (p2-modules.md, The
/// line-up readout).
#[test]
fn the_line_up_cycle_is_the_lcm_of_the_lanes() {
    let one = Rate::from_value(3.0);
    let twice = Rate::from_value(4.0);
    let half = Rate::from_value(2.0);
    assert_eq!(Lanes::cycle_twelfths([5, 16, 16, 16], [one; 4]), 80 * 12);
    assert_eq!(
        Lanes::cycle_twelfths([7, 12, 16, 16], [twice, half, one, one]),
        336 * 12
    );
}

/// A Pitch cell's value picks a note over two octaves of the scale, so 0 is
/// the root and 1 the root two octaves up.
#[test]
fn a_pitch_value_spans_two_octaves_of_the_scale() {
    let tuning = Tuning::default();
    let major = Scale::from_classes(0, &[0, 2, 4, 5, 7, 9, 11]);
    let low = Lanes::pitch(0.0, major, &tuning).unwrap();
    let high = Lanes::pitch(1.0, major, &tuning).unwrap();
    assert!((high - low - 0.2).abs() < 1e-6, "{low} {high}");
    // One step of fourteen up is D, two semitones above C.
    let second = Lanes::pitch(1.0 / 14.0, major, &tuning).unwrap();
    assert!((second - low - 2.0 / 120.0).abs() < 1e-6, "{second}");
}
