use super::*;

/// A face with a new picture of `units` units and no priority but its area.
fn face(id: u32, units: u32, area: f32) -> Candidate {
    Candidate {
        face: (id, 0),
        units,
        fresh: true,
        focused: false,
        selected: false,
        area,
        changed: false,
    }
}

/// A tick at `now` after a frame where one unit cost 1 ms, so the slice
/// holds 4 units.
fn loaded(budget: &mut FrameBudget, now: Instant, candidates: &[Candidate]) -> Vec<(u32, usize)> {
    budget.measured(Duration::from_millis(100), 100);
    budget.tick(now, candidates)
}

/// The ticks from `start`, `n` of them, each [`TICK`] apart.
fn ticks(start: Instant, n: u32) -> impl Iterator<Item = Instant> {
    (0..n).map(move |i| start + TICK * i)
}

/// In priority order: the focused face, then a selected one, then the rest
/// by area; one that does not fit in what is left skips the tick.
#[test]
fn faces_draw_in_priority_order_within_the_slice() {
    let mut budget = FrameBudget::default();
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
        loaded(&mut budget, now, &[big, selected, focused]),
        vec![(3, 0)],
        "the focused face first"
    );
    assert_eq!(
        loaded(&mut budget, now + TICK, &[big, selected]),
        vec![(2, 0)],
        "then a selected one"
    );
    let small = face(4, 1, 50.0);
    assert_eq!(
        loaded(&mut budget, now + TICK * 2, &[small, big]),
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
    let mut budget = FrameBudget::default();
    let heavy = face(1, 5, 100.0);
    let mut times = ticks(Instant::now(), 400);
    for _ in 0..3 {
        assert!(loaded(&mut budget, times.next().unwrap(), &[heavy]).is_empty());
    }
    assert_eq!(budget.pace((1, 0)), Pace::Half);
    assert_eq!(budget.simplified().collect::<Vec<_>>(), vec![(1, 0)]);
    // At 15 fps it competes on every other tick: three misses take six.
    for _ in 0..6 {
        loaded(&mut budget, times.next().unwrap(), &[heavy]);
    }
    assert_eq!(budget.pace((1, 0)), Pace::OnChange);
    // Only a change of its still picture draws it now.
    assert!(loaded(&mut budget, times.next().unwrap(), &[heavy]).is_empty());
    let changed = Candidate { changed: true, ..heavy };
    assert_eq!(loaded(&mut budget, times.next().unwrap(), &[changed]), vec![(1, 0)]);

    // Now it fits: a second of room steps it to 15 fps, and another to 30.
    let light = face(1, 2, 100.0);
    for _ in 0..30 {
        loaded(&mut budget, times.next().unwrap(), &[light]);
    }
    assert_eq!(budget.pace((1, 0)), Pace::Half);
    for _ in 0..30 {
        loaded(&mut budget, times.next().unwrap(), &[light]);
    }
    assert_eq!(budget.pace((1, 0)), Pace::Full);
    assert_eq!(budget.simplified().count(), 0);
    assert_eq!(loaded(&mut budget, times.next().unwrap(), &[light]), vec![(1, 0)]);
}

/// A tick with no frame measured since the last one counts as room: on a
/// still screen nothing is drawn, so a stepped-down face steps back up.
#[test]
fn a_tick_with_no_frame_counts_as_room() {
    let mut budget = FrameBudget::default();
    let heavy = face(1, 5, 100.0);
    let mut times = ticks(Instant::now(), 200);
    for _ in 0..3 {
        loaded(&mut budget, times.next().unwrap(), &[heavy]);
    }
    assert_eq!(budget.pace((1, 0)), Pace::Half);
    // At 15 fps it draws on one of two ticks, now with room.
    let drawn: Vec<_> = (0..2)
        .flat_map(|_| budget.tick(times.next().unwrap(), &[heavy]))
        .collect();
    assert_eq!(drawn, vec![(1, 0)], "room");
    let still = Candidate { fresh: false, ..heavy };
    for _ in 0..30 {
        budget.tick(times.next().unwrap(), &[still]);
    }
    assert_eq!(budget.pace((1, 0)), Pace::Full);
}

/// Before any frame was measured every face fits, and a unit's cost is the
/// frames' time over their units, so a small frame weighs as little as the
/// work it did: a hover's frame of 10 units at 1 ms barely moves a cost
/// learned from frames of 10,000 units at 10 ms.
#[test]
fn a_units_cost_is_weighted_by_the_work_each_frame_did() {
    let mut budget = FrameBudget::default();
    let now = Instant::now();
    assert_eq!(
        budget.tick(now, &[face(1, 100_000, 1.0)]),
        vec![(1, 0)],
        "unmeasured: it fits"
    );
    budget.measured(Duration::from_millis(4), 4);
    assert_eq!(budget.unit, Some(Duration::from_millis(1)));
    let mut budget = FrameBudget::default();
    for _ in 0..8 {
        budget.measured(Duration::from_millis(10), 10_000);
    }
    budget.measured(Duration::from_millis(1), 10);
    let unit = budget.unit.expect("a cost").as_nanos();
    assert!((1_000..1_100).contains(&unit), "about 1 µs, not 100 µs: {unit} ns");
    budget.measured(Duration::from_millis(5), 0);
    assert_eq!(
        budget.unit.map(|u| u.as_nanos()),
        Some(unit),
        "an empty frame tells nothing"
    );
}

/// A face that left the screen is forgotten, so it comes back at full pace.
#[test]
fn a_face_that_leaves_is_forgotten() {
    let mut budget = FrameBudget::default();
    let heavy = face(1, 5, 100.0);
    for at in ticks(Instant::now(), 3) {
        loaded(&mut budget, at, &[heavy]);
    }
    assert_eq!(budget.pace((1, 0)), Pace::Half);
    budget.retain(|face| face != (1, 0));
    assert_eq!(budget.pace((1, 0)), Pace::Full);
}

/// A still screen after a face stepped down: two seconds of ticks with no
/// frame measured bring it back to full pace, and then nothing waits, so the
/// ticks stop (ui-layer.md, section 3, rule 9).
#[test]
fn a_still_screen_steps_a_face_back_up_and_the_ticks_stop() {
    let trace = crate::Trace {
        points: vec![[0.0, 0.0], [0.5, 0.5], [1.0, 0.0]],
        ..crate::Trace::default()
    };
    /// The face with `newest` as its trace.
    fn face(newest: Option<&crate::Trace>) -> MovingFace<'_> {
        MovingFace {
            face: (1, 0),
            newest: newest.map(Newest::Trace),
            key: Some(7),
            focused: false,
            selected: false,
            area: 100.0,
            held: true,
        }
    }
    let mut faces = MovingFaces::default();
    let start = Instant::now();
    // Each tick a new picture over a slice where a unit costs 10 ms.
    let pictures: Vec<crate::Trace> = (0..9)
        .map(|n| crate::Trace {
            points: vec![[0.0, 0.0], [0.5, n as f32 / 10.0], [1.0, 0.0]],
            ..crate::Trace::default()
        })
        .collect();
    for (n, picture) in pictures.iter().enumerate() {
        faces.budget.measured(Duration::from_millis(30), 3);
        faces.tick(start + TICK * n as u32, &[face(Some(picture))]);
    }
    assert!(faces.is_simplified((1, 0)), "stepped down");
    let still = [face(Some(&trace))];
    for n in 9..(9 + 61) {
        faces.tick(start + TICK * n, &still);
    }
    assert!(!faces.is_simplified((1, 0)), "back at full pace");
    assert_eq!(faces.picture((1, 0)), Some(&trace), "the still picture drawn");
    assert!(!faces.waiting(&still), "nothing waits, so no deadline");
}

/// "Simplified" never sticks: a stepped-down face that is deleted, or
/// zoomed past the Full step, leaves the faces, and the canvas reports that
/// none is stepped down; so does turning reduced motion on.
#[test]
fn a_stepped_down_face_that_leaves_reports_none_simplified() {
    let picture = |y: f32| crate::Trace {
        points: vec![[0.0, 0.0], [0.5, y], [1.0, 0.0]],
        ..crate::Trace::default()
    };
    let pictures: Vec<crate::Trace> = (0..3).map(|n| picture(n as f32 / 10.0)).collect();
    /// The face with `newest` as its trace.
    fn face(newest: Option<&crate::Trace>) -> MovingFace<'_> {
        MovingFace {
            face: (1, 0),
            newest: newest.map(Newest::Trace),
            key: Some(7),
            focused: false,
            selected: false,
            area: 100.0,
            held: true,
        }
    }
    let start = Instant::now();
    let step_down = |faces: &mut MovingFaces| {
        let mut reports = Vec::new();
        for (n, picture) in pictures.iter().enumerate() {
            faces.budget.measured(Duration::from_millis(30), 3);
            reports.push(faces.tick(start + TICK * n as u32, &[face(Some(picture))]).1);
        }
        assert!(reports.contains(&Some(true)), "{reports:?}");
    };
    // Deleted, or past the Full step: it is no longer among the faces.
    let mut faces = MovingFaces::default();
    step_down(&mut faces);
    assert_eq!(faces.tick(start + TICK * 3, &[]), (true, Some(false)));
    // Reduced motion turned on.
    let mut faces = MovingFaces::default();
    step_down(&mut faces);
    assert_eq!(faces.clear(), Some(false));
    assert_eq!(faces.clear(), None, "said once");
}

/// A number line's and a ring's live marks are moving pictures too: a new
/// one waits for the shared tick, as a trace does, and moves no trace
/// version, since the overlay draws marks (module-faces.md, rule 5;
/// ui-layer.md, section 3, rule 9).
#[test]
fn a_faces_marks_wait_for_the_shared_tick() {
    let live = |outer: f32| crate::phase_ring::RingLive {
        outer: Some(outer),
        ..crate::phase_ring::RingLive::default()
    };
    let (first, second) = (live(0.1), live(0.2));
    /// The ring face with `newest` as its live phases.
    fn face(newest: &crate::phase_ring::RingLive) -> MovingFace<'_> {
        MovingFace {
            face: (1, 0),
            newest: Some(Newest::Ring(newest)),
            key: None,
            focused: false,
            selected: false,
            area: 100.0,
            held: true,
        }
    }
    let mut faces = MovingFaces::default();
    let start = Instant::now();
    faces.tick(start, &[face(&first)]);
    assert_eq!(faces.ring((1, 0)), Some(&first), "the first at once");
    let version = faces.version();
    faces.tick(start + Duration::from_millis(10), &[face(&second)]);
    assert_eq!(faces.ring((1, 0)), Some(&first), "held until the tick");
    assert!(faces.waiting(&[face(&second)]));
    faces.tick(start + TICK, &[face(&second)]);
    assert_eq!(faces.ring((1, 0)), Some(&second));
    assert_eq!(faces.version(), version, "marks build no traces");
}
