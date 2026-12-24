use super::*;

/// The values a map visits after settling, rounded to find its cycle.
fn cycle(chaos: f64) -> Vec<f64> {
    let mut map = IteratedMap::new(0.5);
    for _ in 0..20_000 {
        map.step(chaos);
    }
    let mut seen: Vec<f64> = Vec::new();
    for _ in 0..64 {
        let v = (map.step(chaos) * 1e6).round() / 1e6;
        if !seen.contains(&v) {
            seen.push(v);
        }
    }
    seen
}

/// Chaos maps 0 to 1 onto r from 2.8 to 4, and a value that is not
/// finite counts as full Chaos.
#[test]
fn chaos_spans_r_from_2_8_to_4() {
    assert_eq!(r(0.0), 2.8);
    assert_eq!(r(1.0), 4.0);
    assert_eq!(r(-1.0), 2.8);
    assert_eq!(r(f64::NAN), 4.0);
}

/// Below r = 3 the value settles on the fixed point 1 − 1/r (Strogatz,
/// section 10.3).
#[test]
fn low_chaos_settles_on_the_fixed_point() {
    for chaos in [0.0, 0.1, 0.15] {
        let values = cycle(chaos);
        assert_eq!(values.len(), 1, "{chaos}: {values:?}");
        assert!((values[0] - (1.0 - 1.0 / r(chaos))).abs() < 1e-5);
    }
}

/// Past each doubling point the cycle doubles: 2 between 3 and 3.449, 4
/// between 3.449 and 3.544, 8 between 3.544 and 3.564 (May 1976).
#[test]
fn the_period_doubles() {
    let at = |r_wanted: f64| (r_wanted - LOWEST_R) / R_SPAN;
    assert_eq!(cycle(at(3.2)).len(), 2);
    assert_eq!(cycle(at(3.5)).len(), 4);
    assert_eq!(cycle(at(3.555)).len(), 8);
}

/// At full Chaos the value never repeats within the run and covers most
/// of 0 to 1.
#[test]
fn full_chaos_wanders_over_the_range() {
    let mut map = IteratedMap::new(0.5);
    let (mut least, mut most) = (1.0f64, 0.0f64);
    let mut values = Vec::new();
    for _ in 0..4096 {
        let v = map.step(1.0);
        least = least.min(v);
        most = most.max(v);
        values.push(v);
    }
    assert!(least < 0.01 && most > 0.99, "{least} to {most}");
    values.sort_by(f64::total_cmp);
    values.dedup();
    assert!(values.len() > 4000);
}

/// Reset puts the value back at the start, so the same run plays again.
#[test]
fn reset_repeats_the_run() {
    let mut map = IteratedMap::new(0.3);
    let first: Vec<f64> = (0..16).map(|_| map.step(1.0)).collect();
    map.reset(0.3);
    let again: Vec<f64> = (0..16).map(|_| map.step(1.0)).collect();
    assert_eq!(first, again);
}
