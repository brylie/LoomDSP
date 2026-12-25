use super::*;
use crate::field::VORONOI;

/// Seed points for the tests: the module's own at its first seed.
fn seeds(count: usize) -> Vec<Place> {
    let plane = Plane::new(VORONOI_STREAMS.word(1, 0, 0));
    let place = |index| {
        let (x, y) = plane.place(index);
        [x as f32, y as f32]
    };
    (0..count).map(place).collect()
}

/// The area of a shape with no hollows.
fn area(points: &[Place]) -> f32 {
    let next = points.iter().cycle().skip(1);
    let twice: f32 = points.iter().zip(next).map(|(a, b)| a[0] * b[1] - a[1] * b[0]).sum();
    twice.abs() * 0.5
}

/// The parameters at their defaults, with the probe set to `x` and `y`.
fn params(x: f32, y: f32) -> Vec<f32> {
    let mut values: Vec<f32> = VORONOI.params.iter().map(|p| p.default).collect();
    (values[VoronoiField::X], values[VoronoiField::Y]) = (x, y);
    values
}

/// The cells share out the whole plane, 4 square units, at every count, and
/// each edge is as far from the seed point on one side as on the other.
#[test]
fn the_cells_fill_the_plane() {
    for count in 2..=MOST_SEEDS {
        let seeds = seeds(count);
        let mut total = 0.0;
        for own in 0..count {
            let shape = cell(&seeds, own);
            total += area(&shape.iter().map(|corner| corner.at).collect::<Vec<_>>());
            for (i, corner) in shape.iter().enumerate().filter(|(_, corner)| corner.beyond != own) {
                let next = shape[(i + 1) % shape.len()].at;
                let middle = [0, 1].map(|axis| (corner.at[axis] + next[axis]) * 0.5);
                let other = way(moved(seeds[own], middle), seeds[corner.beyond]);
                let (near, far) = (dot(middle, middle).sqrt(), dot(other, other).sqrt());
                assert!((near - far).abs() < 1e-3, "{count} seeds, cell {own}: {near} and {far}");
            }
        }
        assert!((total - 4.0).abs() < 1e-3, "{count} seeds cover {total}");
    }
}

/// The lit parts are the probe's whole cell, cut where the plane wraps, and
/// the white line is as long as the module's own distance to the edge.
#[test]
fn the_reading_is_the_modules() {
    let seeds = seeds(8);
    let mut plane = Plane::new(VORONOI_STREAMS.word(1, 0, 0));
    for probe in [[0.0, 0.0], [0.95, -0.9], [-0.4, 0.7]] {
        let tick = plane.tick((f64::from(probe[0]), f64::from(probe[1])), 8, 0.0);
        let (lit, reach) = reading(&seeds, probe);
        let own = cell(&seeds, tick.cell)
            .iter()
            .map(|corner| corner.at)
            .collect::<Vec<_>>();
        let shown: f32 = lit.iter().map(|run| area(&run.points)).sum();
        assert!((shown - area(&own)).abs() < 1e-3, "the cell at {probe:?}");
        let long: f32 = reach
            .iter()
            .map(|run| (run.points[1][0] - run.points[0][0]).hypot(run.points[1][1] - run.points[0][1]))
            .sum();
        assert!((long - tick.edge as f32).abs() < 1e-3, "{long} and {}", tick.edge);
    }
}

/// Everything drawn is on the plane, the point is the probe, and the dashed
/// line runs from the handle to it the short way around, or not at all when
/// the jacks move nothing.
#[test]
fn the_dashed_line_goes_the_short_way_around() {
    let mut points = seeds(5);
    points.push([-0.8, 0.1]);
    let shifts = |now: &StateNow| now.runs.iter().filter(|run| run.look == StateLook::Shift).count();
    let picture = now(&params(0.9, 0.1), &points);
    assert_eq!(picture.path, [[-0.8, 0.1]]);
    assert_eq!(shifts(&picture), 2, "out at the right and in at the left");
    let on_plane = |v: &f32| v.abs() <= 1.0 + 1e-4;
    assert!(picture.runs.iter().flat_map(|run| &run.points).flatten().all(on_plane));
    assert_eq!(shifts(&now(&params(-0.8, 0.1), &points)), 0);
    // At the plane's edge, the point is drawn under its handle.
    points[5] = [-1.0, -1.0];
    let edge = now(&params(1.0, 1.0), &points);
    assert_eq!((edge.path.clone(), shifts(&edge)), (vec![[1.0, 1.0]], 0));
    assert_eq!(now(&params(0.0, 0.0), &[]).path, Vec::<Place>::new());
}
