use super::*;
use crate::filter::test_support::{amplitude_at, process, sine, spoken};

/// Imaginary is a quarter period behind Real for a 1 kHz sine, and both
/// keep the input's level (rules 41 and 42).
#[test]
fn imaginary_is_a_quarter_period_behind_real() {
    let input = sine(1_000.0, 0.5, 1.0);
    let out = process(&mut Hilbert::new(), &[&input], 3, 512);
    for output in &out[..2] {
        assert!((amplitude_at(output, 1_000.0) - 0.5).abs() < 0.001);
    }
    // 48 frames is one period: Imaginary 12 frames later matches Real.
    let tail = 24_000..47_000;
    let worst = tail.map(|n| (out[0][n] - out[1][n + 12]).abs()).fold(0.0, f32::max);
    assert!(worst < 0.005, "{worst}");
}

/// The envelope of a 1 kHz sine of amplitude 0.5 is 0.5 within 1% after
/// settling.
#[test]
fn the_envelope_is_the_amplitude() {
    let input = sine(1_000.0, 0.5, 1.0);
    let out = process(&mut Hilbert::new(), &[&input], 3, 512);
    assert!(out[2][24_000..].iter().all(|e| (e - 0.5).abs() < 0.005));
}

/// The same output at block sizes 1, 77, and 512.
#[test]
fn block_size_does_not_change_the_output() {
    let input = sine(300.0, 0.5, 0.2);
    let one = process(&mut Hilbert::new(), &[&input], 3, 1);
    assert_eq!(one, process(&mut Hilbert::new(), &[&input], 3, 77));
    assert_eq!(one, process(&mut Hilbert::new(), &[&input], 3, 512));
}

/// The spoken line (rule 45).
#[test]
fn the_spoken_line() {
    assert_eq!(
        spoken(spoken_line, &[]),
        "Quarter-Cycle Pair. 90 degrees from 20 Hz up."
    );
}
