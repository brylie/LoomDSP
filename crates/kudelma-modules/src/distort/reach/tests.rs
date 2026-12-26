//! Tests of the running peak.

use super::*;

/// It jumps to a peak at once, falls to 37% of it in its time, and ends at
/// exactly 0.
#[test]
fn it_jumps_up_and_falls_slowly() {
    let mut reach = Reach::new(48_000.0);
    reach.tick(-0.8);
    assert_eq!(reach.value(), 0.8);
    for _ in 0..(FALL_SECONDS * 48_000.0) as usize {
        reach.tick(0.0);
    }
    assert!(
        (reach.value() / 0.8 - (-1.0_f32).exp()).abs() < 0.005,
        "{}",
        reach.value()
    );
    for _ in 0..48_000 * 5 {
        reach.tick(0.0);
    }
    assert_eq!(reach.value(), 0.0);
}

/// An input past the axis reads as its end, and one that is not a number
/// changes nothing.
#[test]
fn it_stays_on_the_axis() {
    let mut reach = Reach::new(48_000.0);
    reach.tick(3.0);
    assert_eq!(reach.value(), 1.0);
    let mut reach = Reach::new(48_000.0);
    reach.tick(0.5);
    reach.tick(f32::NAN);
    assert!(reach.value() > 0.49);
}
