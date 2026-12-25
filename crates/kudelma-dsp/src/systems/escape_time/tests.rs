use super::*;

/// Runs one step per tick at `point` until the first orbit finishes, and
/// returns its tick.
fn first_finish(set: Set, point: (f64, f64), limit: u32) -> Tick {
    let mut orbit = EscapeTime::new();
    for _ in 0..=limit {
        let tick = orbit.tick(1.0, set, point, limit);
        if tick.escaped || tick.count > 0.0 {
            return tick;
        }
    }
    panic!("no orbit finished within the limit");
}

/// c = 0 stays at 0 forever, so it never escapes and counts as inside.
#[test]
fn the_origin_is_inside() {
    let tick = first_finish(Set::Mandelbrot, (0.0, 0.0), 16);
    assert_eq!(tick.count, 1.0);
    assert!(!tick.escaped);
}

/// c = 1 runs 0, 1, 2, 5: |2|^2 is 4, not above it, so it escapes on the
/// third step, after two steps that stayed.
#[test]
fn one_escapes_on_the_third_step() {
    let tick = first_finish(Set::Mandelbrot, (1.0, 0.0), 64);
    assert!(tick.escaped);
    assert_eq!(tick.count, 2.0 / 64.0);
}

/// c = -1 cycles 0, -1, 0, -1: a period-2 orbit inside the set.
#[test]
fn minus_one_cycles_inside() {
    let mut orbit = EscapeTime::new();
    let places: Vec<f64> = (0..4)
        .map(|_| orbit.tick(1.0, Set::Mandelbrot, (-1.0, 0.0), 64).z.0)
        .collect();
    assert_eq!(places, [-1.0, 0.0, -1.0, 0.0]);
    assert_eq!(first_finish(Set::Mandelbrot, (-1.0, 0.0), 64).count, 1.0);
}

/// c = i runs 0, i, -1 + i, -i, -1 + i, ...: it stays bounded, so the tip
/// of the set's spike is inside.
#[test]
fn i_stays_bounded() {
    assert_eq!(first_finish(Set::Mandelbrot, (0.0, 1.0), 256).count, 1.0);
}

/// A point just right of the cusp at 1/4 escapes, and one just left of it
/// stays: the cardioid's cusp is at 1/4 on the real line.
#[test]
fn the_cusp_is_at_a_quarter() {
    assert_eq!(first_finish(Set::Mandelbrot, (0.24, 0.0), 256).count, 1.0);
    assert!(first_finish(Set::Mandelbrot, (0.26, 0.0), 256).escaped);
}

/// A point outside the disc of radius 2 escapes on the first step, after
/// no step that stayed, so it counts 0.
#[test]
fn far_points_escape_at_once() {
    let tick = first_finish(Set::Mandelbrot, (2.5, 0.0), 64);
    assert!(tick.escaped);
    assert_eq!(tick.count, 0.0);
}

/// With c = 0 the Julia set is the unit circle: z squares each step, so a
/// point inside it stays and one outside escapes.
#[test]
fn the_julia_set_of_zero_is_the_unit_circle() {
    let set = Set::Julia(0.0, 0.0);
    assert_eq!(first_finish(set, (0.0, 0.9), 64).count, 1.0);
    // 1.1 squared three times is 1.1^8, about 2.14, so |z|^2 passes 4 on
    // the third step.
    let tick = first_finish(set, (1.1, 0.0), 64);
    assert!(tick.escaped);
    assert_eq!(tick.count, 2.0 / 64.0);
}

/// A Julia constant outside the disc of radius 2 uses |c| as the escape
/// radius, so an orbit whose |z| is between 2 and |c| is not called escaped
/// too early.
#[test]
fn a_large_julia_constant_widens_the_radius() {
    let mut orbit = EscapeTime::new();
    // z0 = 0, c = (-2.5, 0): z1 = -2.5, |z1|^2 = 6.25 is not above |c|^2.
    let tick = orbit.tick(1.0, Set::Julia(-2.5, 0.0), (0.0, 0.0), 64);
    assert!(!tick.escaped);
    assert_eq!(tick.z, (-2.5, 0.0));
    // z2 = 6.25 - 2.5 = 3.75 escapes.
    assert!(orbit.tick(1.0, Set::Julia(-2.5, 0.0), (0.0, 0.0), 64).escaped);
}

/// Half a step per tick takes a step on every second tick, so the count is
/// the same as at one step per tick.
#[test]
fn a_fraction_of_a_step_carries() {
    let mut orbit = EscapeTime::new();
    let mut ticks = 0;
    loop {
        ticks += 1;
        if orbit.tick(0.5, Set::Mandelbrot, (1.0, 0.0), 64).escaped {
            break;
        }
    }
    assert_eq!(ticks, 6);
}

/// A tick takes at most four steps, however many it owes, and drops the
/// rest, so a tick's cost has a bound.
#[test]
fn a_tick_takes_at_most_four_steps() {
    let mut fast = EscapeTime::new();
    let mut slow = EscapeTime::new();
    let a = fast.tick(1000.0, Set::Mandelbrot, (-1.0, 0.0), 1_000_000);
    for _ in 0..4 {
        slow.tick(1.0, Set::Mandelbrot, (-1.0, 0.0), 1_000_000);
    }
    let b = slow.tick(0.0, Set::Mandelbrot, (-1.0, 0.0), 1_000_000);
    assert_eq!(a.z, b.z);
}

/// After an orbit ends, the next one starts from where the point is then.
#[test]
fn the_next_orbit_starts_from_the_point_now() {
    let mut orbit = EscapeTime::new();
    for _ in 0..3 {
        orbit.tick(1.0, Set::Julia(0.0, 0.0), (3.0, 0.0), 64);
    }
    // The first orbit escaped on its first step and the next ones started
    // from 3; now the point moves to 0.5 and the orbit restarts there after
    // its next escape.
    let tick = orbit.tick(1.0, Set::Julia(0.0, 0.0), (0.5, 0.0), 64);
    assert!(tick.escaped);
    assert_eq!(tick.z, (0.5, 0.0));
    assert_eq!(orbit.tick(1.0, Set::Julia(0.0, 0.0), (0.5, 0.0), 64).z, (0.25, 0.0));
}

/// A point or constant that is not a finite number reads as 0, and the
/// orbit stays finite.
#[test]
fn non_finite_points_read_as_zero() {
    let mut orbit = EscapeTime::new();
    for _ in 0..100 {
        let tick = orbit.tick(f64::NAN, Set::Julia(f64::INFINITY, 0.0), (f64::NAN, 1.0), 8);
        assert!(tick.z.0.is_finite() && tick.z.1.is_finite());
        let tick = orbit.tick(1.0, Set::Mandelbrot, (f64::INFINITY, 0.0), 8);
        assert!(tick.z.0.is_finite() && tick.z.1.is_finite());
    }
}

/// Every orbit place stays small: a step from inside the escape radius
/// lands within `r^2 + |c|`.
#[test]
fn the_orbit_stays_bounded() {
    let mut orbit = EscapeTime::new();
    for i in 0..10_000 {
        let x = (f64::from(i) * 0.000_37).sin() * 2.0;
        let y = (f64::from(i) * 0.000_53).cos() * 2.0;
        let tick = orbit.tick(1.0, Set::Mandelbrot, (x, y), 32);
        assert!(tick.z.0.abs() < 16.0 && tick.z.1.abs() < 16.0, "{:?}", tick.z);
    }
}

/// An orbit that escapes on its last allowed step counts below 1, so a
/// count of exactly 1 always means the orbit stayed inside. With c = 0 and
/// 1.00390625 = 1 + 2^-8, |z|^2 first passes 4 on the eighth step.
#[test]
fn an_escape_on_the_last_step_counts_below_one() {
    let tick = first_finish(Set::Julia(0.0, 0.0), (1.003_906_25, 0.0), 8);
    assert!(tick.escaped);
    assert_eq!(tick.count, 7.0 / 8.0);
}

/// A limit lowered mid-orbit finishes the orbit as inside before another
/// step, so the count never goes above 1.
#[test]
fn a_lowered_limit_keeps_the_count_in_range() {
    let set = Set::Julia(0.0, 0.0);
    let point = (1.000_976_562_5, 0.0);
    let mut orbit = EscapeTime::new();
    for _ in 0..9 {
        let tick = orbit.tick(1.0, set, point, 64);
        assert!(!tick.escaped);
    }
    for _ in 0..64 {
        let tick = orbit.tick(1.0, set, point, 8);
        assert!((0.0..=1.0).contains(&tick.count), "{}", tick.count);
    }
}

/// The count of one place for a picture is the count its orbit plays, inside
/// and out, on the Mandelbrot set and on a Julia set.
#[test]
fn a_places_count_is_the_one_its_orbit_plays() {
    for set in [Set::Mandelbrot, Set::Julia(-0.8, 0.156)] {
        let mut inside = 0;
        for i in 0..41 {
            for j in 0..41 {
                let point = (f64::from(i) * 0.1 - 2.5, f64::from(j) * 0.1 - 2.0);
                let played = first_finish(set, point, 40);
                match escape_after(set, point, 40) {
                    Some(steps) => {
                        assert!(played.escaped, "{point:?}");
                        assert_eq!(played.count, f64::from(steps) / 40.0, "{point:?}");
                    }
                    None => {
                        assert!(!played.escaped && played.count == 1.0, "{point:?}");
                        inside += 1;
                    }
                }
            }
        }
        assert!(inside > 0, "some of the plane is inside");
    }
}

/// A tick says when a new orbit starts: the first, and one after each that
/// ends.
#[test]
fn a_tick_says_when_an_orbit_starts() {
    let mut orbit = EscapeTime::new();
    let starts: Vec<bool> = (0..7)
        .map(|_| orbit.tick(1.0, Set::Mandelbrot, (1.0, 0.0), 16).started)
        .collect();
    assert_eq!(starts, [true, false, true, false, false, true, false]);
}
