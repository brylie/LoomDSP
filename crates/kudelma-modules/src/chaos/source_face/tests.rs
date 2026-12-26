use super::*;
use crate::chaos::CHAOTIC_SOURCE;

/// The module's parameters at their defaults, on `system`.
fn params(system: f32) -> Vec<f32> {
    let mut values: Vec<f32> = CHAOTIC_SOURCE.params.iter().map(|p| p.default).collect();
    values[ChaoticSource::SYSTEM] = system;
    values
}

/// The heights of the column nearest `chaos`.
fn column(system: f32, chaos: f32) -> Vec<f32> {
    let at = (chaos * (COLUMNS - 1) as f32).round() / (COLUMNS - 1) as f32;
    let near = dots(&params(system)).iter().filter(|dot| (dot[0] - at).abs() < 1e-4);
    near.map(|dot| dot[1]).collect()
}

/// Logistic's tone splits as Chaos rises: 2 values where its cycle of 2
/// plays, 4 past 39%, many in chaos, and few again in the cycle of 3 near
/// 81% (oscillators.md, rule 30; R. M. May, 1976).
#[test]
fn logistic_splits_from_two_to_four_to_many() {
    assert_eq!(column(0.0, 0.2).len(), 2);
    assert_eq!(column(0.0, 0.45).len(), 4);
    assert!(column(0.0, 0.95).len() >= 16, "{:?}", column(0.0, 0.95));
    assert_eq!(column(0.0, 0.815).len(), 3);
}

/// Hénon's tone doubles later, near 49%.
#[test]
fn henon_splits_later() {
    assert_eq!(column(1.0, 0.3).len(), 2);
    assert_eq!(column(1.0, 0.55).len(), 4);
    assert!(column(1.0, 0.95).len() >= 12, "{:?}", column(1.0, 0.95));
}

/// Lorenz's flow and the stochastic wave split nowhere, so their picture is
/// empty.
#[test]
fn a_flow_and_the_wave_have_no_dots() {
    assert!(dots(&params(2.0)).is_empty());
    assert!(dots(&params(3.0)).is_empty());
}

/// A picture is worked out once: a second face draws the same dots from the
/// same place, at any Chaos. Each is inside the plot, and there are few
/// enough to draw with the tile.
#[test]
fn a_picture_is_kept() {
    let mut other = params(0.0);
    other[ChaoticSource::CHAOS] = 0.9;
    let (first, second) = (dots(&params(0.0)), dots(&other));
    assert!(std::ptr::eq(first, second));
    assert!(first.len() < 2_000, "{} dots", first.len());
    assert!(first.iter().flatten().all(|v| (0.0..=1.0).contains(v)));
}
