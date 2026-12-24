//! The small sums the instruments share.

use super::*;

/// A filter does the same in a second at any rate.
#[test]
fn a_filter_is_the_same_at_any_rate() {
    let left = |share: f32, rate: f32| (1.0 - share).powf(rate * 0.001);
    let wanted = left(per_sample(0.001, 48_000.0), 48_000.0);
    assert!((wanted - (-1.0f32).exp()).abs() < 1e-3);
    assert_eq!(at_rate(0.1, 48_000.0), 0.1);
    for rate in [44_100.0, 96_000.0, 192_000.0] {
        assert!((left(per_sample(0.001, rate), rate) - wanted).abs() < 1e-3, "{rate}");
        let (here, there) = (left(0.02, 48_000.0), left(at_rate(0.02, rate), rate));
        assert!((here - there).abs() < 1e-3, "{rate}");
    }
}

/// The way goes through its three points, and never turns back between them.
#[test]
fn the_way_goes_through_its_points() {
    let points = [0.1, 0.2, 1.0];
    assert_eq!([0.0, 0.5, 1.0].map(|at| through(points, at)), points);
    let steps: Vec<f32> = (0..=20).map(|n| through(points, n as f32 / 20.0)).collect();
    assert!(steps.windows(2).all(|pair| pair[1] > pair[0]));
}

/// A sound that is cut off goes on from its last sample and fades, even when the
/// next is cut off too, and nothing is left of it in the end.
#[test]
fn a_cut_sound_fades_from_where_it_was() {
    let mut parting = Parting::new(48_000.0);
    assert_eq!(parting.tick(0.5), 0.5);
    parting.cut();
    let first = parting.tick(0.0);
    assert_eq!(first, 0.5);
    let second = parting.tick(0.0);
    assert!(second < first && second > 0.95 * first);
    parting.cut();
    assert_eq!(parting.tick(0.0), second, "a second cut adds nothing");
    let end = (0..2000).map(|_| parting.tick(0.0)).last();
    assert_eq!(end, Some(0.0));
}

/// Two equal losses halve the time, and a slow one hardly matters next to a fast one.
#[test]
fn two_losses_are_faster_than_one() {
    assert_eq!(both(2.0, 2.0), 1.0);
    assert!((both(1.0, 1e6) - 1.0).abs() < 1e-5);
}
