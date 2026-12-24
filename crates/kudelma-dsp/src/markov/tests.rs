//! Tests for the counted Markov chain against its theory: chances are the
//! counts over the row total, and an even `u` gives each move its share.

use super::*;

/// A chain with the moves `0 -> 1` three times and `0 -> 3` once.
fn three_to_one() -> Chain {
    let mut chain = Chain::default();
    for _ in 0..3 {
        chain.add(0, 1);
    }
    chain.add(0, 3);
    chain
}

/// Sweeping `u` evenly over 0 to 1 picks each move in proportion to its
/// count: the maximum-likelihood chance (Anderson and Goodman, 1957).
#[test]
fn an_even_sweep_gives_each_move_its_share() {
    let chain = three_to_one();
    let steps = 1000;
    let mut picks = [0u32; MAX_STATES];
    for i in 0..steps {
        let u = (i as f32 + 0.5) / steps as f32;
        picks[chain.pick(0, u).unwrap()] += 1;
    }
    assert_eq!(picks[1], 750);
    assert_eq!(picks[3], 250);
    assert_eq!(picks.iter().sum::<u32>(), steps);
}

/// A row with one move always takes it, at every `u`.
#[test]
fn a_single_move_is_always_taken() {
    let mut chain = Chain::default();
    chain.add(2, 5);
    for u in [0.0, 0.25, 0.999, 1.0] {
        assert_eq!(chain.pick(2, u), Some(5));
    }
}

/// A row with no moves gives no pick.
#[test]
fn an_empty_row_has_no_pick() {
    assert_eq!(Chain::default().pick(0, 0.5), None);
    assert_eq!(three_to_one().pick(1, 0.5), None);
}

/// The ends of `u` take the first and the last move, and NaN or a value
/// outside 0 to 1 is held to an end, never past the row.
#[test]
fn the_ends_and_bad_values_stay_in_the_row() {
    let chain = three_to_one();
    assert_eq!(chain.pick(0, 0.0), Some(1));
    assert_eq!(chain.pick(0, 1.0), Some(3));
    assert_eq!(chain.pick(0, 7.0), Some(3));
    assert_eq!(chain.pick(0, -1.0), Some(1));
    assert_eq!(chain.pick(0, f32::NAN), Some(1));
}

/// Counts stop at the top instead of wrapping to zero.
#[test]
fn counts_saturate() {
    let mut chain = Chain::default();
    for _ in 0..70_000 {
        chain.add(0, 0);
    }
    assert_eq!(chain.count(0, 0), u16::MAX);
}

/// States past the table are ignored, the totals add up, and clear forgets.
#[test]
fn totals_out_of_range_and_clear() {
    let mut chain = three_to_one();
    chain.add(MAX_STATES, 0);
    chain.add(0, MAX_STATES);
    assert_eq!(chain.count(MAX_STATES, 0), 0);
    assert_eq!(chain.pick(MAX_STATES, 0.5), None);
    assert_eq!(chain.row_total(0), 4);
    assert_eq!(chain.moves(), 4);
    chain.clear();
    assert_eq!(chain, Chain::default());
}

/// With nothing learned, a blended pick follows the prior's shares.
#[test]
fn a_blended_pick_with_nothing_learned_follows_the_prior() {
    let chain = Chain::default();
    let prior = [1.0, 3.0];
    assert_eq!(chain.pick_blended(0, &prior, 16.0, 0.2), Some(0));
    assert_eq!(chain.pick_blended(0, &prior, 16.0, 0.3), Some(1));
    assert_eq!(chain.pick_blended(0, &prior, 16.0, 1.0), Some(1));
}

/// The prior counts as `weight` moves: four moves to state 0 against a prior
/// worth 4 all on state 1 make an even split.
#[test]
fn the_prior_counts_as_weight_moves() {
    let mut chain = Chain::default();
    for _ in 0..4 {
        chain.add(0, 0);
    }
    let prior = [0.0, 2.0];
    assert_eq!(chain.pick_blended(0, &prior, 4.0, 0.49), Some(0));
    assert_eq!(chain.pick_blended(0, &prior, 4.0, 0.51), Some(1));
    // Weight 0 is what it learned alone.
    assert_eq!(chain.pick_blended(0, &prior, 0.0, 0.99), Some(0));
}

/// No prior and nothing learned is no pick; states past the prior row are
/// never picked.
#[test]
fn a_blended_pick_stays_inside_the_prior_row() {
    let mut chain = Chain::default();
    assert_eq!(chain.pick_blended(0, &[0.0, 0.0], 8.0, 0.5), None);
    chain.add(0, 5);
    assert_eq!(chain.pick_blended(0, &[1.0, 1.0], 0.0, 0.5), None);
    assert_eq!(chain.pick_blended(0, &[f64::NAN, 1.0], 1.0, 0.0), Some(1));
}

/// The blended weights are the prior scaled to `weight` plus the counts,
/// and are 0 past the prior row.
#[test]
fn blended_weights_add_the_counts_to_the_scaled_prior() {
    let mut chain = Chain::EMPTY;
    chain.add(0, 1);
    chain.add(0, 1);
    let mut out = [9.0; 4];
    let total = chain.blended_weights(0, &[1.0, 3.0, 0.0], 4.0, &mut out);
    assert_eq!(out, [1.0, 5.0, 0.0, 0.0]);
    assert_eq!(total, 6.0);
}
