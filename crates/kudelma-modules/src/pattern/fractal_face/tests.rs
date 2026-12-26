use super::*;
use crate::pattern::ESCAPE_TIME;

/// The parameters at their defaults, with these set.
fn params(set: &[(usize, f32)]) -> Vec<f32> {
    let mut values: Vec<f32> = ESCAPE_TIME.params.iter().map(|p| p.default).collect();
    for &(index, value) in set {
        values[index] = value;
    }
    values
}

/// At the defaults the middle of the view, -0.5, is inside the set, its left
/// edge escapes at once, and a place by the set's edge is brighter.
#[test]
fn the_image_is_dark_inside_and_bright_at_the_edge() {
    let view = view(&params(&[]));
    assert_eq!(bright(&view, [0.0, 0.0]), 0);
    let far = bright(&view, [-1.0, 1.0]);
    let near = bright(&view, [0.4, 0.0]);
    assert!(far > 0 && near > far, "{far} and {near}");
    assert_eq!(side(&params(&[]), [0.0, 0.0]), "Inside the set, Count 1");
    // The corner is outside the escape radius after one step: a count of 0.
    // c = 0.3 on the real line runs past the cusp at 1/4 and stays 11 steps
    // before the one that passes 2: 11 / 64.
    assert_eq!(side(&params(&[]), [-1.0, 1.0]), "Outside the set, Count 0.00");
    assert_eq!(side(&params(&[]), [0.4, 0.0]), "Outside the set, Count 0.17");
}

/// Two settings that change no picture leave the image's numbers alone, so it
/// is not worked out again; Zoom, Limit, and Set change them.
#[test]
fn only_the_view_makes_a_new_image() {
    let base = view(&params(&[]));
    assert_eq!(view(&params(&[(Fractal::RATE, 20.0), (Fractal::X, 0.5)])), base);
    for changed in [(Fractal::ZOOM, 3.0), (Fractal::LIMIT, 32.0), (Fractal::SET, 1.0)] {
        assert_ne!(view(&params(&[changed])), base);
    }
}

/// A place and its point in the view are each other's inverse, close up too.
#[test]
fn a_place_is_seen_where_the_view_has_it() {
    let view = view(&params(&[(Fractal::ZOOM, 5_000.0), (Fractal::CENTRE_X, -0.243_6)]));
    let (_, there) = place(&view, [0.25, -0.75]);
    let [x, y] = seen(&view, there);
    assert!((x - 0.25).abs() < 1e-4 && (y + 0.75).abs() < 1e-4, "{x} and {y}");
}

/// The trail holds the running orbit alone, oldest first, and a frame with no
/// step adds nothing.
#[test]
fn the_trail_is_the_running_orbit() {
    let mut trail = Trail::default();
    trail.follow((9.0, 9.0), true);
    trail.follow((0.0, 0.0), true);
    for i in 1..=40 {
        for _ in 0..3 {
            trail.follow((f64::from(i), 0.0), false);
        }
    }
    let places: Vec<_> = trail.places().collect();
    assert_eq!(places[0], Some((9.0, 0.0)));
    assert_eq!(places[PLACES - 1], Some((40.0, 0.0)));
    trail.follow((0.5, 0.5), true);
    assert_eq!(trail.places().flatten().collect::<Vec<_>>(), [(0.5, 0.5)]);
}

/// The picture has the orbit's dots and its newest place, leaves out what the
/// view does not show, and joins the handle to the point only when a jack
/// moves it.
#[test]
fn the_picture_shows_the_point_and_its_orbit() {
    let still = now(&params(&[]), &[[0.0, 0.0], [0.25, 0.0], [1.5, 0.0], [0.5, 0.5]]);
    assert_eq!(still.runs.len(), 1);
    assert_eq!(still.runs[0].points, [[0.25, 0.0]]);
    assert_eq!(still.path, [[0.5, 0.5]]);
    assert_eq!(still.named, Some([0.0, 0.0]));
    let moved = now(&params(&[(Fractal::X, -0.5)]), &[[0.25, 0.0]]);
    assert_eq!(moved.runs[0].points, [[-0.5, 0.0], [0.25, 0.0]]);
    assert_eq!(moved.runs[1].look, StateLook::Held);
    assert!(moved.path.is_empty());
}
