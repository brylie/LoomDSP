use super::*;
use crate::chaos::ATTRACTOR;
use kudelma_core::param;

/// Attractor's parameters at their defaults, with System and Chaos set.
fn params(system: f32, chaos: f32) -> Vec<f32> {
    let mut values: Vec<f32> = ATTRACTOR.params.iter().map(|p| p.default).collect();
    for (key, value) in [
        (param!(ATTRACTOR, "system"), system),
        (param!(ATTRACTOR, "chaos"), chaos),
    ] {
        let index = ATTRACTOR
            .params
            .iter()
            .position(|p| p.name == key.name())
            .expect("a parameter");
        values[index] = value;
    }
    values
}

/// At full Chaos the still shape has both of Lorenz's lobes, and its second
/// line mirrors its first; every point is inside the picture.
#[test]
fn lorenz_draws_both_lobes_and_their_mirror() {
    let runs = shape(&params(0.0, 1.0));
    let [path, mirror] = runs.as_slice() else {
        panic!("a path and its mirror, not {} runs", runs.len());
    };
    let (path, mirror) = (&path.points, &mirror.points);
    assert!((200..800).contains(&path.len()), "{} points", path.len());
    assert!(path.iter().any(|p| p[0] > 0.3) && path.iter().any(|p| p[0] < -0.3));
    assert!(path.iter().flatten().all(|v| (-1.0..=1.0).contains(v)));
    assert!(path.iter().zip(mirror).all(|(a, b)| a[0] == -b[0] && a[1] == b[1]));
}

/// No line of the still shape turns much more than the set angle into the
/// next, but where a single step of the system turns that far, so the tips
/// of the lobes are round.
#[test]
fn the_lobes_are_round() {
    let runs = shape(&params(0.0, 1.0));
    let turns = runs[0].points.windows(3).map(|p| {
        let [a, b] = [(p[0], p[1]), (p[1], p[2])].map(|(from, to)| (to[1] - from[1]).atan2(to[0] - from[0]));
        (b - a).sin().atan2((b - a).cos()).abs()
    });
    let widest = turns.fold(0.0, f32::max);
    assert!(widest < 0.6, "{} degrees", widest.to_degrees());
}

/// Where the point never settles, the shape is a closed line: it ends where
/// it began, so it shows no loose end. It has both wings and leaves their
/// eyes open, at every such Chaos.
#[test]
fn a_shape_that_never_settles_has_no_loose_end() {
    for chaos in [0.8, 0.85, 0.9, 0.95, 1.0] {
        let runs = shape(&params(0.0, chaos));
        let line = &runs[0].points;
        let (first, last) = (line[0], line[line.len() - 1]);
        let gap = (first[0] - last[0]).hypot(first[1] - last[1]);
        assert!(gap < 1e-3, "chaos {chaos}: {gap}");
        // The eye of the right wing is Lorenz's still point.
        let rho = kudelma_dsp::systems::attractor::rho(f64::from(chaos));
        let eye = [(8.0 / 3.0 * (rho - 1.0)).sqrt() / 20.0, (rho - 1.0 - 25.0) / 25.0];
        let near = (runs.iter().flat_map(|run| &run.points))
            .map(|p| (f64::from(p[0]) - eye[0]).hypot(f64::from(p[1]) - eye[1]))
            .fold(f64::MAX, f64::min);
        assert!(near > 0.05, "chaos {chaos}: a line {near} from the eye");
    }
}

/// At no Chaos Lorenz's path runs into a still point, so its last points
/// are one place.
#[test]
fn lorenz_settles_with_no_chaos() {
    let runs = shape(&params(0.0, 0.0));
    let [.., before, last] = runs[0].points.as_slice() else {
        panic!("a path");
    };
    assert!((before[0] - last[0]).abs() < 0.02 && (before[1] - last[1]).abs() < 0.02);
}

/// Hénon draws the set the map lands on: many dots in chaos, and one for
/// each step of a short cycle.
#[test]
fn henon_draws_the_points_it_lands_on() {
    let chaos = shape(&params(1.0, 1.0));
    assert!(chaos[0].points.len() > 500, "{} dots", chaos[0].points.len());
    // a = 0.2 + 1.2 × 0.5 = 0.8, a cycle of two.
    assert_eq!(shape(&params(1.0, 0.5))[0].points.len(), 2);
}

/// The words follow Side: high while X is above 0.
#[test]
fn the_place_follows_side() {
    let (lorenz, henon) = (params(0.0, 1.0), params(1.0, 1.0));
    assert_eq!(place(&lorenz, [-0.4, 0.5]), "Left wing");
    assert_eq!(place(&lorenz, [0.4, 0.5]), "Right wing");
    assert_eq!(place(&henon, [0.0, 0.5]), "Left half");
    assert_eq!(place(&henon, [0.1, 0.5]), "Right half");
}

/// The point stays inside the picture at every Chaos a cable can reach, both
/// ends included: no coordinate is ever held at the picture's edge, from the
/// start or long after it.
#[test]
fn the_point_never_reaches_the_edge() {
    for henon in [false, true] {
        for chaos in [0.0, 0.1, 0.25, 0.5, 0.75, 0.9, 1.0] {
            let mut systems = Systems::new();
            let most = (0..20_000)
                .map(|_| {
                    let point = if henon {
                        systems.henon(chaos)
                    } else {
                        systems.lorenz(1.0, chaos)
                    };
                    let [x, y, z] = Attractor::scaled(point, henon);
                    // Each view draws two of the three.
                    x.abs().max(if henon { y.abs() } else { z.abs() })
                })
                .fold(0.0, f32::max);
            assert!(most < 1.0, "henon {henon}, chaos {chaos}: {most}");
        }
    }
}
