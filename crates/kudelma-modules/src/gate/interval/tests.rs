use super::*;

/// What the measure is after each rising edge in `edges`.
fn measures(edges: &[u64]) -> Vec<Option<u64>> {
    let mut interval = GateInterval::default();
    edges.iter().map(|&edge| interval.rose(edge)).collect()
}

/// The first gate has no measure. From the second on, each edge gives the
/// gap before it, so a change of tempo counts one gate later.
#[test]
fn each_gap_is_measured_at_its_end() {
    assert_eq!(measures(&[50, 150, 250, 300]), [None, Some(100), Some(100), Some(50)]);
}

/// A gap over four times the last measure is a pause and is left out. A gap
/// of exactly four times counts.
#[test]
fn one_long_gap_is_a_pause() {
    assert_eq!(measures(&[0, 100, 501, 601]), [None, Some(100), Some(100), Some(100)]);
    assert_eq!(measures(&[0, 100, 500]), [None, Some(100), Some(400)]);
}

/// A second long gap in a row counts: the rhythm has slowed down. Then the
/// next pause is left out again.
#[test]
fn two_long_gaps_are_a_slower_rhythm() {
    assert_eq!(
        measures(&[0, 100, 1_100, 2_100, 12_100, 13_100]),
        [None, Some(100), Some(100), Some(1_000), Some(1_000), Some(1_000)]
    );
}

/// A cleared measure starts from nothing, also for the pause.
#[test]
fn clear_forgets_everything() {
    let mut interval = GateInterval::default();
    interval.rose(0);
    interval.rose(10);
    interval.rose(1_000);
    interval.clear();
    assert_eq!(interval.rose(2_000), None);
    assert_eq!(interval.rose(2_500), Some(500));
}
