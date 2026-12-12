use super::*;
use crate::testing::RATE;

/// One attack or release time, in frames, for these tests.
const FRAMES: usize = 480;

/// The time for [`FRAMES`] at [`RATE`].
fn seconds() -> f32 {
    FRAMES as f32 / RATE
}

/// A step reaches 1 - 1/e of its height one attack time after it starts,
/// the meaning a time has on Dynamics.
#[test]
fn a_step_reaches_its_time_constant_after_one_attack_time() {
    let coefficients = Coefficients::new(seconds(), 1.0, RATE);
    let mut follower = Follower::new();
    let mut level = 0.0;
    for _ in 0..FRAMES {
        level = follower.tick(1.0, Detection::Peak, coefficients);
    }
    let expected = 1.0 - (-1.0f32).exp();
    assert!((level - expected).abs() < 1e-3, "{level} against {expected}");
}

/// After the step stops, the level falls to 1/e of its height in one
/// release time.
#[test]
fn a_stopped_step_falls_to_its_time_constant_after_one_release_time() {
    let coefficients = Coefficients::new(0.0, seconds(), RATE);
    let mut follower = Follower::new();
    assert_eq!(
        follower.tick(1.0, Detection::Peak, coefficients),
        1.0,
        "an attack of 0 jumps"
    );
    let mut level = 1.0;
    for _ in 0..FRAMES {
        level = follower.tick(0.0, Detection::Peak, coefficients);
    }
    let expected = (-1.0f32).exp();
    assert!((level - expected).abs() < 1e-3, "{level} against {expected}");
}

/// A full-scale sine settles at 1/√2 in RMS, and near its peak in Peak
/// with a release much longer than its cycle.
#[test]
fn a_sine_reads_its_rms_and_its_peak() {
    let coefficients = Coefficients::new(0.0005, 1.0, RATE);
    let rms_coefficients = Coefficients::new(0.2, 0.2, RATE);
    let mut peak = Follower::new();
    let mut rms = Follower::new();
    let (mut peak_level, mut rms_level) = (0.0, 0.0);
    for n in 0..(RATE as usize * 3) {
        let x = (std::f32::consts::TAU * 100.0 * n as f32 / RATE).sin();
        peak_level = peak.tick(x, Detection::Peak, coefficients);
        rms_level = rms.tick(x, Detection::Rms, rms_coefficients);
    }
    assert!((peak_level - 1.0).abs() < 0.01, "peak {peak_level}");
    assert!(
        (rms_level - std::f32::consts::FRAC_1_SQRT_2).abs() < 0.01,
        "rms {rms_level}"
    );
}

/// A sample that is not finite reads as 0 and leaves no trace.
#[test]
fn a_non_finite_sample_reads_as_zero() {
    let coefficients = Coefficients::new(0.0, 0.0, RATE);
    let mut follower = Follower::new();
    for x in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(follower.tick(x, Detection::Rms, coefficients), 0.0);
    }
    assert_eq!(follower.tick(0.5, Detection::Peak, coefficients), 0.5);
}

/// A falling level flushes to 0 rather than becoming a denormal, and reset
/// returns to silence.
#[test]
fn a_falling_level_reaches_zero_and_reset_clears() {
    let coefficients = Coefficients::new(0.0, 0.0001, RATE);
    let mut follower = Follower::new();
    follower.tick(1.0, Detection::Peak, coefficients);
    for _ in 0..RATE as usize {
        follower.tick(0.0, Detection::Peak, coefficients);
    }
    assert_eq!(follower.level(Detection::Peak), 0.0);
    follower.tick(1.0, Detection::Peak, coefficients);
    follower.reset();
    assert_eq!(follower, Follower::new());
}

/// Switching the detection keeps a steady level: Peak to RMS and back reads
/// the same 0.25, where the raw state would read 0.5 in RMS.
#[test]
fn switching_the_detection_keeps_the_level() {
    let coefficients = Coefficients::new(0.01, 0.15, RATE);
    let mut follower = Follower::new();
    for _ in 0..RATE as usize {
        follower.tick(0.25, Detection::Peak, coefficients);
    }
    follower.switch_detection(Detection::Peak, Detection::Rms);
    assert!((follower.level(Detection::Rms) - 0.25).abs() < 1e-6);
    follower.switch_detection(Detection::Rms, Detection::Peak);
    assert!((follower.level(Detection::Peak) - 0.25).abs() < 1e-6);
    follower.switch_detection(Detection::Peak, Detection::Peak);
    assert!((follower.level(Detection::Peak) - 0.25).abs() < 1e-6);
}

/// A level too small to keep reads as silence after a switch to RMS, where
/// its square would become a denormal.
#[test]
fn a_tiny_level_switched_to_rms_is_silence() {
    let coefficients = Coefficients::new(0.0, 0.0, RATE);
    let mut follower = Follower::new();
    follower.tick(1e-20, Detection::Peak, coefficients);
    follower.switch_detection(Detection::Peak, Detection::Rms);
    assert_eq!(follower, Follower::new());
}

/// A very long time still moves the level: the share is worked out in
/// `f64`, where in `f32` the share for 1000 s rounds to 1 and stalls.
#[test]
fn a_very_long_attack_still_moves() {
    let coefficients = Coefficients::new(1_000.0, 1_000.0, RATE);
    let mut follower = Follower::new();
    let level = follower.tick(1.0, Detection::Peak, coefficients);
    assert!(level > 0.0, "{level}");
}
