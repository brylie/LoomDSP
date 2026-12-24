use super::*;

/// Drains a ring into a list, with the lost count.
fn drain<const N: usize>(ring: &mut StateRing<N>) -> (Vec<[f32; 2]>, u64) {
    let mut got = Vec::new();
    let mut push = |p, _| got.push(p);
    let mut sink = StateSink::new(&mut push);
    ring.drain_into(&mut sink);
    let lost = sink.lost_count();
    (got, lost)
}

/// Points come out oldest first, and draining empties the ring.
#[test]
fn points_come_out_in_order() {
    let mut ring = StateRing::<4>::new();
    ring.push([1.0, 2.0]);
    ring.push([3.0, 4.0]);
    assert_eq!(drain(&mut ring), (vec![[1.0, 2.0], [3.0, 4.0]], 0));
    assert!(ring.is_empty());
    assert_eq!(drain(&mut ring), (vec![], 0));
}

/// A full ring drops its oldest points and counts them, once.
#[test]
fn a_full_ring_drops_the_oldest_and_counts_them() {
    let mut ring = StateRing::<3>::new();
    for i in 0..5 {
        ring.push([i as f32, 0.0]);
    }
    assert_eq!(drain(&mut ring), (vec![[2.0, 0.0], [3.0, 0.0], [4.0, 0.0]], 2));
    ring.push([9.0, 0.0]);
    assert_eq!(drain(&mut ring), (vec![[9.0, 0.0]], 0));
}

/// A lost count goes with the next point given, and one with no point after
/// it stays trailing.
#[test]
fn lost_points_go_with_the_next_point() {
    let mut got = Vec::new();
    let mut push = |p: [f32; 2], lost| got.push((p[0], lost));
    let mut sink = StateSink::new(&mut push);
    sink.lost(3);
    sink.point([1.0, 0.0]);
    sink.point([2.0, 0.0]);
    sink.lost(2);
    assert_eq!((sink.trailing_lost(), sink.lost_count()), (2, 5));
    assert_eq!(got, [(1.0, 3), (2.0, 0)]);
}

/// Clearing forgets the points and the lost count.
#[test]
fn clear_forgets_everything() {
    let mut ring = StateRing::<2>::new();
    for _ in 0..3 {
        ring.push([1.0, 1.0]);
    }
    ring.clear();
    assert_eq!(drain(&mut ring), (vec![], 0));
}
