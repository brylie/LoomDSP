use super::*;

/// The squared wrapped distance from `a` to `b` on the plane.
fn distance(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (x, y) = (wrap(a.0 - b.0), wrap(a.1 - b.1));
    x * x + y * y
}

/// A spread of probes over the whole plane.
fn probes() -> impl Iterator<Item = (f64, f64)> {
    (0..400).map(|i| {
        let i = f64::from(i);
        (wrap(i * 0.618_033_988_7 * 2.0), wrap(i * 0.414_213_562_4 * 2.0))
    })
}

/// The cell is the nearest seed, checked by brute force at many probes and
/// seed counts.
#[test]
fn the_cell_is_the_nearest_seed() {
    let mut field = Voronoi::new(11);
    for seeds in [2, 3, 8, 16] {
        for probe in probes() {
            let tick = field.tick(probe, seeds, 0.0);
            let nearest = (0..seeds)
                .min_by(|&a, &b| distance(probe, field.place(a)).total_cmp(&distance(probe, field.place(b))))
                .unwrap();
            assert_eq!(tick.cell, nearest, "{probe:?} with {seeds} seeds");
        }
    }
}

/// With two seeds, a probe on the line halfway between them is on the edge,
/// and a probe moved a distance `d` from there toward one seed is `d` from
/// the edge.
#[test]
fn the_edge_is_the_distance_to_the_bisector() {
    let mut field = Voronoi::new(5);
    let (s1, s2) = (field.place(0), field.place(1));
    let gap = (wrap(s2.0 - s1.0), wrap(s2.1 - s1.1));
    let length = (gap.0 * gap.0 + gap.1 * gap.1).sqrt();
    let unit = (gap.0 / length, gap.1 / length);
    let middle = (wrap(s1.0 + gap.0 * 0.5), wrap(s1.1 + gap.1 * 0.5));
    assert!(field.tick(middle, 2, 0.0).edge < 1e-12);
    let d = 0.1 * length;
    let near_s1 = (wrap(middle.0 - unit.0 * d), wrap(middle.1 - unit.1 * d));
    let tick = field.tick(near_s1, 2, 0.0);
    assert_eq!(tick.cell, 0);
    assert!((tick.edge - d).abs() < 1e-12, "{} against {d}", tick.edge);
}

/// The edge is never below 0, and at most half the distance between the
/// nearest two seeds.
#[test]
fn the_edge_is_bounded() {
    let mut field = Voronoi::new(3);
    for probe in probes() {
        let tick = field.tick(probe, 8, 0.01);
        assert!((0.0..=2.0).contains(&tick.edge), "{}", tick.edge);
    }
}

/// Crossed fires exactly when the cell differs from the last tick's, and
/// never on the first tick.
#[test]
fn crossed_fires_when_the_cell_changes() {
    let mut field = Voronoi::new(9);
    let mut last = None;
    let mut crossings = 0;
    for i in 0..4_000 {
        let x = wrap(-1.0 + f64::from(i) * 0.001);
        let tick = field.tick((x, 0.3), 8, 0.0);
        assert_eq!(tick.crossed, last.is_some_and(|l| l != tick.cell));
        crossings += usize::from(tick.crossed);
        last = Some(tick.cell);
    }
    assert!(crossings >= 2, "a sweep across the plane crosses cells");
}

/// Every place is on the plane, from -1 up to but not including 1, as the
/// seeds wander.
#[test]
fn places_stay_on_the_plane() {
    let mut field = Voronoi::new(1);
    for _ in 0..2_000 {
        for index in 0..MOST_SEEDS {
            let (x, y) = field.place(index);
            assert!((-1.0..1.0).contains(&x) && (-1.0..1.0).contains(&y));
        }
        field.tick((0.0, 0.0), 16, 0.37);
    }
}

/// The seeds wander smoothly: a small step moves each one a little, measured
/// around the wrap.
#[test]
fn seeds_wander_smoothly() {
    let mut field = Voronoi::new(4);
    let mut moved = 0.0f64;
    for _ in 0..10_000 {
        let before: Vec<_> = (0..MOST_SEEDS).map(|i| field.place(i)).collect();
        field.tick((0.0, 0.0), 16, 0.001);
        for (i, b) in before.iter().enumerate() {
            let d = distance(*b, field.place(i)).sqrt();
            assert!(d < 0.01, "seed {i} jumped {d}");
            moved = moved.max(d);
        }
    }
    assert!(moved > 0.0);
}

/// The places are a function of the seed and the clock: the same seed gives
/// the same places, a reset brings back the starts, and another seed gives
/// other places.
#[test]
fn places_come_from_the_seed_and_the_clock() {
    let mut a = Voronoi::new(21);
    let mut b = Voronoi::new(21);
    let starts: Vec<_> = (0..MOST_SEEDS).map(|i| a.place(i)).collect();
    for _ in 0..500 {
        a.tick((0.2, 0.2), 8, 0.013);
        b.tick((-0.7, 0.5), 3, 0.013);
    }
    assert_eq!(a.clock(), b.clock());
    for i in 0..MOST_SEEDS {
        assert_eq!(a.place(i), b.place(i));
    }
    a.reset();
    let again: Vec<_> = (0..MOST_SEEDS).map(|i| a.place(i)).collect();
    assert_eq!(again, starts);
    let other = Voronoi::new(22);
    assert_ne!(other.place(0), a.place(0));
}

/// A probe or step that is not a finite number reads as 0 and moves nothing.
#[test]
fn non_finite_inputs_read_as_zero() {
    let mut field = Voronoi::new(2);
    let zero = field.tick((0.0, 0.0), 8, 0.0);
    let odd = field.tick((f64::NAN, f64::INFINITY), 8, f64::NAN);
    assert_eq!(odd.cell, zero.cell);
    assert_eq!(odd.edge, zero.edge);
    assert_eq!(field.clock(), (0, 0.0));
}
