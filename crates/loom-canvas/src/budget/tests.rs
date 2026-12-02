use super::*;

/// A face with `units` units and no priority but its area.
fn face(id: u32, units: u32, area: f32) -> Candidate {
    Candidate {
        face: (id, 0),
        units,
        focused: false,
        selected: false,
        area,
        changed: false,
    }
}

/// A budget where one unit costs 1 ms, so the slice holds 4 units.
fn budget() -> FrameBudget {
    let mut budget = FrameBudget::default();
    budget.measured(Duration::from_millis(100), 100);
    budget
}

/// The ticks from `start`, `n` of them, each [`TICK`] apart.
fn ticks(start: Instant, n: u32) -> impl Iterator<Item = Instant> {
    (0..n).map(move |i| start + TICK * i)
}

/// In priority order: the focused face, then a selected one, then the rest
/// by area; one that does not fit in what is left skips the tick.
#[test]
fn faces_draw_in_priority_order_within_the_slice() {
    let mut budget = budget();
    let big = face(1, 3, 900.0);
    let selected = Candidate {
        selected: true,
        ..face(2, 3, 100.0)
    };
    let focused = Candidate {
        focused: true,
        ..face(3, 3, 10.0)
    };
    let now = Instant::now();
    assert_eq!(
        budget.tick(now, &[big, selected, focused]),
        vec![(3, 0)],
        "the focused face first"
    );
    assert_eq!(
        budget.tick(now + TICK, &[big, selected]),
        vec![(2, 0)],
        "then a selected one"
    );
    let small = face(4, 1, 50.0);
    assert_eq!(
        budget.tick(now + TICK * 2, &[small, big]),
        vec![(1, 0), (4, 0)],
        "then by area, each that fits"
    );
}

/// The tick is shared and at most 30 fps: one is due at once, the next a
/// tick later.
#[test]
fn the_tick_is_at_most_30_fps() {
    let mut budget = FrameBudget::default();
    let now = Instant::now();
    assert!(budget.due(now));
    budget.tick(now, &[]);
    assert!(!budget.due(now + TICK / 2));
    assert!(budget.due(now + TICK));
    assert_eq!(budget.next_tick(), Some(now + TICK));
}

/// A face that misses three ticks in a row steps down to 15 fps, three
/// more misses to redrawing only on change, and shows the mark; a second of
/// ticks with room steps it back up, one step at a time.
#[test]
fn a_face_that_misses_steps_down_and_back_up() {
    let mut budget = budget();
    let start = Instant::now();
    let heavy = face(1, 5, 100.0);
    let mut times = ticks(start, 400);
    for _ in 0..3 {
        assert!(budget.tick(times.next().unwrap(), &[heavy]).is_empty());
    }
    assert_eq!(budget.pace((1, 0)), Pace::Half);
    assert_eq!(budget.simplified().collect::<Vec<_>>(), vec![(1, 0)]);
    // At 15 fps it competes on every other tick: three misses take six.
    for _ in 0..6 {
        budget.tick(times.next().unwrap(), &[heavy]);
    }
    assert_eq!(budget.pace((1, 0)), Pace::OnChange);
    // Only a change of its still picture draws it now.
    assert!(budget.tick(times.next().unwrap(), &[heavy]).is_empty());
    let changed = Candidate { changed: true, ..heavy };
    assert_eq!(budget.tick(times.next().unwrap(), &[changed]), vec![(1, 0)]);

    // Now it fits: a second of room steps it to 15 fps, and more to 30.
    let light = face(1, 2, 100.0);
    for _ in 0..30 {
        budget.tick(times.next().unwrap(), &[light]);
    }
    assert_eq!(budget.pace((1, 0)), Pace::Half);
    for _ in 0..60 {
        budget.tick(times.next().unwrap(), &[light]);
    }
    assert_eq!(budget.pace((1, 0)), Pace::Full);
    assert_eq!(budget.simplified().count(), 0);
    assert_eq!(budget.tick(times.next().unwrap(), &[light]), vec![(1, 0)]);
}

/// Before any frame was measured every face fits, and a unit's cost is a
/// running mean of the frames measured.
#[test]
fn a_units_cost_follows_the_frames_measured() {
    let mut budget = FrameBudget::default();
    let now = Instant::now();
    assert_eq!(
        budget.tick(now, &[face(1, 100_000, 1.0)]),
        vec![(1, 0)],
        "unmeasured: it fits"
    );
    budget.measured(Duration::from_millis(4), 4);
    budget.measured(Duration::from_millis(8), 4);
    assert_eq!(budget.unit, Some(Duration::from_micros(1_250)));
    budget.measured(Duration::from_millis(5), 0);
    assert_eq!(
        budget.unit,
        Some(Duration::from_micros(1_250)),
        "an empty frame tells nothing"
    );
}

/// A face that left the screen is forgotten, so it comes back at full pace.
#[test]
fn a_face_that_leaves_is_forgotten() {
    let mut budget = budget();
    let heavy = face(1, 5, 100.0);
    for at in ticks(Instant::now(), 3) {
        budget.tick(at, &[heavy]);
    }
    assert_eq!(budget.pace((1, 0)), Pace::Half);
    budget.retain(|face| face != (1, 0));
    assert_eq!(budget.pace((1, 0)), Pace::Full);
}
