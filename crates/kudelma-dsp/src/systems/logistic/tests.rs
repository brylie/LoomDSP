use super::*;

/// The values `step` visits after it has settled, rounded to `places`.
fn settled(r: f64, places: i32) -> Vec<i64> {
    let mut map = Logistic::new(0.2);
    for _ in 0..10_000 {
        map.step(r);
    }
    let scale = 10f64.powi(places);
    let mut seen: Vec<i64> = (0..64).map(|_| (map.step(r) * scale).round() as i64).collect();
    seen.sort_unstable();
    seen.dedup();
    seen
}

/// May's sequence: one value below r = 3, then cycles of 2 and 4, then
/// chaos near 4 (May 1976).
#[test]
fn it_doubles_its_period_into_chaos() {
    assert_eq!(settled(2.8, 6).len(), 1);
    assert_eq!(settled(3.2, 6).len(), 2);
    assert_eq!(settled(3.5, 6).len(), 4);
    assert!(settled(3.99, 6).len() > 40);
}

/// Below r = 3 it settles on `1 − 1/r`, the rest point of the theory.
#[test]
fn it_settles_on_the_rest_point() {
    let mut map = Logistic::new(0.3);
    for _ in 0..10_000 {
        map.step(2.5);
    }
    assert!((map.value() - (1.0 - 1.0 / 2.5)).abs() < 1e-12);
}

/// From 0.5 at r = 4 the exact path is 1, then 0 for ever. The map instead
/// holds off 0 and 1 and goes on to chaos.
#[test]
fn it_never_dies_at_0_or_1() {
    let mut map = Logistic::new(0.5);
    let late: Vec<f64> = (0..200).map(|_| map.step(4.0)).skip(100).collect();
    assert!(late.iter().any(|&v| v > 0.5), "it stays alive");
}

/// A long run at a low r falls near 0, as the theory says, and the map
/// leaves again when r rises.
#[test]
fn it_wakes_after_a_low_r() {
    let mut map = Logistic::new(0.3);
    for _ in 0..100_000 {
        map.step(0.5);
    }
    assert_eq!(map.value(), FLOOR);
    let late: Vec<f64> = (0..200).map(|_| map.step(3.9)).skip(100).collect();
    assert!(late.iter().any(|&v| v > 0.5));
}

/// At any r the value stays in 0 to 1, and a wild r is held or ignored.
#[test]
fn it_stays_in_0_to_1() {
    let mut map = Logistic::new(0.7);
    for r in [4.0, 9.0, -3.0, f64::NAN, f64::INFINITY] {
        for _ in 0..100 {
            let v = map.step(r);
            assert!((0.0..=1.0).contains(&v));
        }
    }
}
