use super::*;

/// Middle C is pitch 0, and each octave doubles the frequency exactly.
#[test]
fn octaves_are_exact() {
    assert_eq!(hz(0), MIDDLE_C);
    assert_eq!(hz(PER_OCTAVE), MIDDLE_C * 2.0);
    assert_eq!(hz(-3 * PER_OCTAVE), MIDDLE_C / 8.0);
    assert_eq!(steps(0.1), PER_OCTAVE);
}

/// Every step is within a few parts in 10^15 of `2^(steps / 12288)`, the
/// theory the constants come from.
#[test]
fn steps_follow_the_exponential() {
    for s in (-5 * PER_OCTAVE..5 * PER_OCTAVE).step_by(7) {
        let exact = MIDDLE_C * (s as f64 / PER_OCTAVE as f64).exp2();
        let error = (hz(s) - exact).abs() / exact;
        assert!(error < 1e-14, "step {s}: error {error}");
    }
}

/// A semitone is 1024 steps, and A above middle C is 440 Hz.
#[test]
fn a_440_is_on_the_grid() {
    let a = steps(0.9 / 12.0);
    assert_eq!(a, 9 * 1024);
    assert!((hz(a) - 440.0).abs() < 1e-9);
}

/// The grid's last bits are pinned, so a change to how they are computed
/// shows here, not as a slow drift in a chaotic render on one machine.
#[test]
fn golden_bits() {
    let bits: Vec<u64> = [1, 1_000, 12_287, -5_555, 40_000]
        .iter()
        .map(|&s| hz(s).to_bits())
        .collect();
    assert_eq!(bits, GOLDEN, "{bits:#x?}");
}

/// The bits [`golden_bits`] expects.
const GOLDEN: [u64; 5] = [
    4_643_310_441_441_324_762,
    4_643_577_267_590_419_122,
    4_647_813_521_821_399_740,
    4_640_932_919_138_360_624,
    4_657_711_614_328_024_194,
];

/// A pitch that is not a number gives middle C, and a wild one holds at the
/// grid's edge.
#[test]
fn wild_pitches_hold() {
    assert_eq!(steps(f32::NAN), 0);
    assert_eq!(steps(f32::INFINITY), 0);
    assert_eq!(hz(steps(1e30)), hz(40 * PER_OCTAVE));
}
