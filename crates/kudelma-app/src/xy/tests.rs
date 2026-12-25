use super::*;
use kudelma_core::{PAIR_CHUNK, ProbeId};

const RATE: f32 = 48_000.0;

/// Feeds pairs in chunks from engine frame `from`, and returns the next frame.
fn feed(trace: &mut XyTrace, from: u64, pairs: &[[f32; 2]]) -> u64 {
    let mut frame = from;
    for part in pairs.chunks(PAIR_CHUNK) {
        let mut chunk = PairChunk {
            probe: ProbeId(1),
            frame,
            kind: kudelma_core::PairKind::Ports,
            len: part.len() as u32,
            values: [0.0; PAIR_CHUNK * 2],
        };
        for (out, pair) in chunk.values.as_chunks_mut::<2>().0.iter_mut().zip(part) {
            out.copy_from_slice(pair);
        }
        trace.push(&chunk);
        frame += part.len() as u64;
    }
    frame
}

/// `frames` pairs of two sines at 480 Hz, `phase` of a cycle apart.
fn sines(frames: usize, amplitude: f32, phase: f32) -> Vec<[f32; 2]> {
    (0..frames)
        .map(|i| {
            let at = i as f32 * 480.0 / RATE;
            [
                amplitude * (std::f32::consts::TAU * at).sin(),
                amplitude * (std::f32::consts::TAU * (at + phase)).sin(),
            ]
        })
        .collect()
}

/// Two sines a quarter cycle apart draw a circle: every point is the same
/// distance from the middle (panel-widgets.md, XY scope).
#[test]
fn a_quarter_cycle_apart_draws_a_circle() {
    let mut trace = XyTrace::new(RATE);
    feed(&mut trace, 0, &sines(960, 0.5, 0.25));
    let points = trace.trace(100, 1.0, false, true).points;
    assert_eq!(points.len(), 100, "one cycle");
    for [x, y] in points {
        let across = x * 2.0 - 1.0;
        let radius = (across * across + y * y).sqrt();
        assert!((radius - 0.5).abs() < 0.002, "radius {radius}");
    }
}

/// Equal signals draw a diagonal, and with `rotate`, a vertical line.
#[test]
fn equal_signals_draw_a_diagonal_and_rotate_to_a_vertical_line() {
    let mut trace = XyTrace::new(RATE);
    feed(&mut trace, 0, &sines(960, 0.5, 0.0));
    for [x, y] in trace.trace(100, 1.0, false, true).points {
        assert!((x * 2.0 - 1.0 - y).abs() < 0.001, "diagonal: {x} {y}");
    }
    let turned = trace.trace(100, 1.0, true, true).points;
    assert!(turned.iter().all(|p| (p[0] - 0.5).abs() < 0.001), "vertical");
    assert!(turned.iter().any(|p| p[1] > 0.6), "0.5 reaches 0.71 up");
}

/// A signal only on `x` leans up and to the left when rotated.
#[test]
fn a_signal_on_x_alone_leans_up_and_left() {
    let mut trace = XyTrace::new(RATE);
    feed(&mut trace, 0, &[[0.5, 0.0]; 64]);
    let [x, y] = trace.trace(10, 1.0, true, true).points[0];
    assert!(x < 0.5, "left of the middle: {x}");
    assert!(y > 0.0, "above the middle: {y}");
}

/// Points outside the range clamp to the edge and never wrap. Rotation comes
/// first, so a full-scale mono sine clamps at the top and bottom.
#[test]
fn points_clamp_to_the_edge() {
    let mut trace = XyTrace::new(RATE);
    feed(&mut trace, 0, &[[5.0, -5.0]; 64]);
    assert_eq!(trace.trace(10, 1.0, false, true).points[0], [1.0, -1.0]);
    assert_eq!(trace.trace(10, 10.0, false, true).points[0], [0.75, -0.5]);
    let mut mono = XyTrace::new(RATE);
    feed(&mut mono, 0, &[[1.0, 1.0]; 64]);
    let [x, y] = mono.trace(10, 1.0, true, true).points[0];
    assert_eq!((x, y), (0.5, 1.0), "1.41 reaches the top edge");
}

/// A pair with a NaN is dropped, and infinity clamps to the edge, also when a
/// rotation would subtract two of them.
#[test]
fn values_that_are_not_finite() {
    let mut trace = XyTrace::new(RATE);
    feed(
        &mut trace,
        0,
        &[[0.5, 0.5], [f32::NAN, 0.5], [0.5, f32::NAN], [f32::INFINITY, 0.0]],
    );
    let points = trace.trace(100, 1.0, false, true).points;
    assert_eq!(points.len(), 2, "the two pairs with a NaN are gone");
    assert_eq!(points[1], [1.0, 0.0]);
    let mut both = XyTrace::new(RATE);
    feed(&mut both, 0, &[[f32::INFINITY, f32::INFINITY]]);
    let points = both.trace(100, 1.0, true, true).points;
    assert!(points[0].iter().all(|v| v.is_finite()));
    assert_eq!(points[0], [0.5, 1.0]);
}

/// Only a received window without a drawable pair gets the mark, at either zoom.
#[test]
fn the_invalid_mark_tracks_the_window_before_decimation() {
    let mut trace = XyTrace::new(RATE);
    for full in [false, true] {
        assert!(!trace.trace(3000, 1.0, false, full).invalid);
    }
    let mut pairs = vec![[f32::NAN, 0.0]; 3001];
    pairs[1] = [0.0, 0.0];
    let next = feed(&mut trace, 0, &pairs);
    for full in [false, true] {
        assert!(!trace.trace(3000, 1.0, false, full).invalid);
        assert!(trace.trace(2999, 1.0, false, full).invalid);
    }
    feed(&mut trace, next, &[[0.0, f32::INFINITY]]);
    assert!(!trace.trace(2999, 1.0, false, true).invalid);
}

/// When `time` holds more frames than the limit, every Nth pair is kept: at
/// 48 kHz, 0.1 s is 4800 frames, so N is 3 (panel-widgets.md, XY scope).
#[test]
fn a_long_time_keeps_every_nth_pair() {
    let mut trace = XyTrace::new(RATE);
    feed(&mut trace, 0, &sines(9600, 0.5, 0.25));
    let points = trace.trace(4800, 1.0, false, true).points;
    assert!(points.len() <= MAX_POINTS, "{}", points.len());
    assert_eq!(points.len(), 1600);
}

/// A gap in the chunks clears the history, so no line joins two blocks that
/// were not next to each other.
#[test]
fn a_gap_clears_the_history() {
    let mut trace = XyTrace::new(RATE);
    feed(&mut trace, 0, &[[0.5, 0.5]; 64]);
    feed(&mut trace, 1000, &[[-0.5, -0.5]; 32]);
    let points = trace.trace(480, 1.0, false, true).points;
    assert_eq!(points.len(), 32);
    assert!(points.iter().all(|p| p[1] < 0.0));
}

/// At the Reduced step, one point at the latest position.
#[test]
fn the_reduced_step_is_one_point() {
    let mut trace = XyTrace::new(RATE);
    feed(&mut trace, 0, &[[0.5, 0.5], [-0.5, 0.25]]);
    assert_eq!(trace.trace(100, 1.0, false, false).points, [[0.25, 0.25]]);
}

/// A silent signal draws nothing, and a still one the same trace every time.
#[test]
fn silent_and_still_signals() {
    let mut silent = XyTrace::new(RATE);
    feed(&mut silent, 0, &[[0.0, 0.0]; 512]);
    assert_eq!(silent.trace(100, 1.0, false, true), kudelma_canvas::Trace::default());
    let mut still = XyTrace::new(RATE);
    let frame = feed(&mut still, 0, &[[0.25, 0.5]; 256]);
    let before = still.trace(100, 1.0, false, true);
    feed(&mut still, frame, &[[0.25, 0.5]; 256]);
    assert_eq!(still.trace(100, 1.0, false, true), before);
}

/// A still signal gives the same trace at every step, also when `time` holds a
/// number of frames that does not divide by the kept step N. Otherwise the point
/// count changes as frames arrive, and each change wakes the UI (rule 7).
#[test]
fn a_still_signal_keeps_one_trace_when_every_nth_pair_is_kept() {
    for (rate, frames) in [(48_000.0, 4181), (96_000.0, 8362), (44_100.0, 4300), (48_000.0, 4800)] {
        let mut trace = XyTrace::new(rate);
        let mut frame = feed(&mut trace, 0, &vec![[0.25, 0.5]; 2 * rate as usize / 10]);
        let first = trace.trace(frames, 1.0, false, true);
        assert!(!first.points.is_empty());
        for _ in 0..19 {
            frame = feed(&mut trace, frame, &[[0.25, 0.5]; 128]);
            assert_eq!(
                trace.trace(frames, 1.0, false, true),
                first,
                "{rate} Hz, {frames} frames"
            );
        }
    }
}

/// A window longer than the short store keeps every `stride`th pair, with
/// the stride a power of two: 32 s at 48 kHz is 1,536,000 frames, so a
/// stride of 1024 and 1500 points, all of the window (panel-widgets.md, XY
/// scope, A module's own window).
#[test]
fn a_long_window_keeps_every_strideth_pair() {
    let mut trace = XyTrace::new(RATE);
    let frames = (32.0 * RATE) as usize;
    trace.set_window(frames);
    let pairs = sines(frames + 10_000, 0.5, 0.25);
    feed(&mut trace, 0, &pairs);
    assert_eq!(trace.stride, 1024);
    assert!(trace.long.iter().all(|(frame, _)| frame % 1024 == 0));
    let drawn = trace.trace(frames, 1.0, false, true);
    assert!((1499..=1501).contains(&drawn.points.len()), "{}", drawn.points.len());
    assert!(trace.long.len() <= LONG_CAPACITY);
}

/// The long store keeps the same pairs whatever the chunks, so the trace is
/// the same and does not shimmer.
#[test]
fn a_long_window_does_not_depend_on_the_chunks() {
    let frames = (2.0 * RATE) as usize;
    let pairs = sines(frames, 0.5, 0.25);
    let mut whole = XyTrace::new(RATE);
    whole.set_window(frames);
    feed(&mut whole, 0, &pairs);
    let mut late = XyTrace::new(RATE);
    late.set_window(frames);
    feed(&mut late, 0, &pairs[..7]);
    feed(&mut late, 7, &pairs[7..]);
    assert_eq!(
        whole.trace(frames, 1.0, false, true),
        late.trace(frames, 1.0, false, true)
    );
}

/// A window back within the short store empties the long store, and
/// reduced motion draws only the newest point of a long window.
#[test]
fn the_long_store_follows_the_window() {
    let mut trace = XyTrace::new(RATE);
    let frames = (4.0 * RATE) as usize;
    trace.set_window(frames);
    feed(&mut trace, 0, &sines(frames, 0.5, 0.25));
    assert_eq!(trace.trace(frames, 1.0, false, false).points.len(), 1);
    trace.set_window(960);
    assert_eq!(trace.stride, 0);
    assert!(trace.long.is_empty());
}

/// A unipolar scope frames 0 to 1: 0.5 is the middle, 0 the bottom left,
/// and 1 the top right.
#[test]
fn a_unipolar_scope_frames_0_to_1() {
    let mut trace = XyTrace::new(RATE);
    feed(&mut trace, 0, &[[0.5, 0.5], [0.001, 0.001], [1.0, 1.0]]);
    let points = trace.trace_centred(3, 0.5, 0.5, false, true).points;
    let near = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01;
    assert!(near(points[0], [0.5, 0.0]), "{points:?}");
    assert!(near(points[1], [0.0, -1.0]), "{points:?}");
    assert!(near(points[2], [1.0, 1.0]), "{points:?}");
}

/// Feeds state points in one chunk numbered from `first`, made in the block
/// at engine frame `frame`, and returns the next number.
fn feed_state(trace: &mut XyTrace, first: u64, frame: u64, points: &[[f32; 2]]) -> u64 {
    let mut next = first;
    for part in points.chunks(PAIR_CHUNK) {
        let mut chunk = PairChunk {
            probe: ProbeId(1),
            frame,
            kind: kudelma_core::PairKind::State { first: next },
            len: part.len() as u32,
            values: [0.0; PAIR_CHUNK * 2],
        };
        for (out, point) in chunk.values.as_chunks_mut::<2>().0.iter_mut().zip(part) {
            out.copy_from_slice(point);
        }
        trace.push(&chunk);
        next += part.len() as u64;
    }
    next
}

/// A state trace keeps the last 2048 points by count, however few frames
/// they came in, and draws each one (panel-widgets.md, XY scope, A module's
/// state).
#[test]
fn a_state_trace_keeps_the_last_points_by_count() {
    let mut trace = XyTrace::new(RATE);
    let points: Vec<[f32; 2]> = (0..3000).map(|i| [i as f32 / 3000.0, 0.5]).collect();
    // All in one block's frame: the window is not frames but points.
    feed_state(&mut trace, 0, 100, &points);
    let drawn = trace.trace(60 * RATE as usize, 1.0, false, true);
    assert_eq!(drawn.points.len(), MAX_POINTS);
    let first_kept = point(points[3000 - MAX_POINTS], 1.0, 0.0, false);
    assert_eq!(drawn.points[0], first_kept, "the oldest are dropped");
}

/// A gap in the points' numbers clears the trace, as a lost chunk does.
#[test]
fn a_gap_in_state_points_clears_the_trace() {
    let mut trace = XyTrace::new(RATE);
    let next = feed_state(&mut trace, 0, 0, &[[0.1, 0.1]; 40]);
    feed_state(&mut trace, next + 5, 64, &[[0.2, 0.2]; 3]);
    assert_eq!(trace.trace(RATE as usize, 1.0, false, true).points.len(), 3);
}

/// Points older than the window, counted back from the newest point's block,
/// are not drawn: the 60 s cap.
#[test]
fn a_state_trace_drops_points_older_than_its_window() {
    let mut trace = XyTrace::new(RATE);
    let next = feed_state(&mut trace, 0, 0, &[[0.1, 0.1]; 10]);
    feed_state(&mut trace, next, 61 * RATE as u64, &[[0.2, 0.2]; 4]);
    assert_eq!(trace.trace(60 * RATE as usize, 1.0, false, true).points.len(), 4);
}

/// A state space face's path keeps a point each time the system has moved a
/// step, at most its count of them, and always ends at the newest pair, so
/// the dot moves with every chunk while the kept points stay still
/// (module-faces.md, The shape form, The path).
#[test]
fn a_path_ends_at_the_newest_pair() {
    let mut trace = XyTrace::new(RATE);
    let frames = (6.0 * RATE) as usize;
    trace.set_path(frames, kudelma_core::STATE_PATH_POINTS, true);
    let mut pairs = sines(frames + 1_001, 0.5, 0.25);
    // A move under a step, so the newest pair is not one the path keeps.
    let [x, y] = pairs[pairs.len() - 2];
    let newest = [x + 0.01, y];
    *pairs.last_mut().expect("pairs") = newest;
    feed(&mut trace, 0, &pairs);
    let path = trace.path(1.0, 0.0);
    assert_eq!(path.points.last(), Some(&point(newest, 1.0, 0.0, false)));
    assert!(path.points.len() > 100, "a long path");
    // Each kept point is about a step from the one before it, however fast
    // the signal is. A frame's x is half as wide as a value.
    let steps = path.points[..path.points.len() - 2].windows(2);
    for pair in steps {
        let moved = (2.0 * (pair[1][0] - pair[0][0])).hypot(pair[1][1] - pair[0][1]);
        assert!((0.9..1.5).contains(&(moved / kudelma_core::STATE_PATH_STEP)), "{moved}");
    }
}

/// A point that moves many times faster than its set rate, as a fast phase
/// cable makes it, leaves a path of the same length, not a longer one in
/// coarser lines.
#[test]
fn a_fast_point_leaves_a_path_of_the_same_length() {
    let turns = |frames_a_turn: f32| {
        let mut trace = XyTrace::new(RATE);
        trace.set_path(RATE as usize, 100, true);
        let circle = |i: usize| {
            let at = std::f32::consts::TAU * i as f32 / frames_a_turn;
            [0.5 * at.cos(), 0.5 * at.sin()]
        };
        feed(&mut trace, 0, &(0..48_000).map(circle).collect::<Vec<_>>());
        let points = trace.path(1.0, 0.0).points;
        let lines = points.windows(2);
        let length: f32 = lines
            .map(|p| (2.0 * (p[1][0] - p[0][0])).hypot(p[1][1] - p[0][1]))
            .sum();
        (points.len(), length)
    };
    let [(slow, slow_length), (fast, fast_length)] = [48_000.0 / 3.0, 48_000.0 / 30.0].map(turns);
    assert!(slow.abs_diff(fast) <= 1, "{slow} and {fast} points");
    assert!(
        (slow_length - fast_length).abs() < 0.1,
        "{slow_length} and {fast_length}"
    );
}

/// A system at rest at 0 is a point, not a silence, so its dot shows.
#[test]
fn a_path_at_rest_still_has_its_point() {
    let mut trace = XyTrace::new(RATE);
    trace.set_path(48_000, 400, true);
    feed(&mut trace, 0, &[[0.0, 0.0]; 960]);
    assert_eq!(trace.path(1.0, 0.0).points.last(), Some(&[0.5, 0.0]));
}

/// A flow that jumps, as on a reset, starts its path again at the new place,
/// so no line crosses the shape, whether the jump falls inside a chunk or
/// between two. A map jumps at every step and keeps its points (module-faces.md,
/// The shape form, The path).
#[test]
fn a_jump_starts_a_flows_path_again() {
    let chunk = kudelma_core::PAIR_CHUNK;
    let after = |before: usize, joined: bool| {
        let mut trace = XyTrace::new(RATE);
        trace.set_path(RATE as usize, 100, joined);
        let old = (0..before).map(|i| [0.3 + 0.002 * (i % 200) as f32, 0.5]);
        let new = (0..50).map(|i| [0.05, -0.96 + 0.002 * i as f32]);
        feed(&mut trace, 0, &old.chain(new).collect::<Vec<_>>());
        trace.path(1.0, 0.0).points
    };
    for before in [3 * chunk, 3 * chunk + chunk / 2] {
        let flow = after(before, true);
        assert!(flow.len() > 2, "a path at the new place");
        assert!(flow.iter().all(|[_, y]| *y < 0.0), "{before}: nothing of the old place");
        let map = after(before, false);
        assert!(map.iter().any(|[_, y]| *y > 0.0), "{before}: a map keeps its points");
    }
}

/// Lorenz's X and Z from the Attractor itself at its fastest Rate, with a
/// high Reset at each frame in `resets`. 44.1 kHz is the slowest rate a
/// device plays at here, so its frames move the furthest.
fn fastest_lorenz(frames: usize, resets: &[usize]) -> Vec<[f32; 2]> {
    use kudelma_core::{ModuleConfig, ModuleRole, param};
    use kudelma_modules::chaos::ATTRACTOR;
    const SLOWEST: f32 = 44_100.0;
    let ModuleRole::Dsp(create) = ATTRACTOR.role else {
        unreachable!("a module with sound code")
    };
    let mut module = create(&ModuleConfig {
        sample_rate: SLOWEST,
        max_block: frames,
    });
    let rate = param!(ATTRACTOR, "rate").index();
    module.set_param(rate, ATTRACTOR.params[rate].max);
    module.set_param(param!(ATTRACTOR, "chaos").index(), 1.0);
    module.reset();
    let phase = vec![0.0; frames];
    let mut reset = phase.clone();
    for &frame in resets {
        reset[frame] = 1.0;
    }
    let mut outs = vec![vec![0.0; frames]; ATTRACTOR.outputs.len()];
    let mut slices: Vec<&mut [f32]> = outs.iter_mut().map(Vec::as_mut_slice).collect();
    kudelma_core::testing::run(
        module.as_mut(),
        SLOWEST,
        &[&phase, &reset],
        &[false, true],
        &mut slices,
        &[],
    );
    let output = |name| {
        ATTRACTOR
            .outputs
            .iter()
            .position(|port| port.name == name)
            .expect("an output")
    };
    let (x, z) = (&outs[output("x")], &outs[output("z")]);
    x.iter().zip(z).map(|(&x, &z)| [x, z]).collect()
}

/// The path a flow leaves by `pairs`, over a window that holds them all.
fn whole_path(pairs: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let mut trace = XyTrace::new(RATE);
    trace.set_path(pairs.len(), kudelma_core::STATE_PATH_POINTS, true);
    feed(&mut trace, 0, pairs);
    trace.path(1.0, 0.0).points
}

/// The fastest Rate moves Lorenz's point far less than a jump in one frame, so
/// its path is never cut and reaches its full length (module-faces.md, The
/// shape form, The path).
#[test]
fn the_fastest_rate_does_not_cut_the_path() {
    let pairs = fastest_lorenz(88_200, &[]);
    let furthest = pairs
        .windows(2)
        .map(|p| (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1]))
        .fold(0.0, f32::max);
    assert!(furthest > 0.0 && furthest < PATH_JUMP * 0.25, "{furthest}");
    assert_eq!(
        whole_path(&pairs).len(),
        kudelma_core::STATE_PATH_POINTS + 1,
        "a full path"
    );
}

/// A reset in the middle of the Attractor's path leaves only what the point
/// did after it: the path from the start, with no line back to the old place.
#[test]
fn a_reset_starts_the_attractors_path_again() {
    let at = 30_000;
    let pairs = fastest_lorenz(at + 1_000, &[at]);
    let moved = (pairs[at][0] - pairs[at - 1][0]).hypot(pairs[at][1] - pairs[at - 1][1]);
    assert!(moved > PATH_JUMP, "the reset moves the point far: {moved}");
    let path = whole_path(&pairs);
    assert!(path.len() > 2, "a path after the reset");
    assert_eq!(path, whole_path(&pairs[at..]));
}

/// A map keeps each step it takes, also one much shorter than a flow's step,
/// so its staircase does not break where it settles (module-faces.md, The
/// shape form, The path).
#[test]
fn a_map_keeps_every_step() {
    let mut trace = XyTrace::new(RATE);
    trace.set_path(RATE as usize, 32, false);
    let near = kudelma_core::STATE_PATH_STEP * 0.1;
    let pairs: Vec<[f32; 2]> = (0..10)
        .flat_map(|step| [[near * step as f32, near * (step + 1) as f32]; 100])
        .collect();
    feed(&mut trace, 0, &pairs);
    // Ten kept, and the newest again.
    assert_eq!(trace.path(1.0, 0.0).points.len(), 11);
}

/// Pendulum's arms, as its face reads them.
fn pendulums_arms() -> Option<kudelma_core::StateArms> {
    let (_, face) = kudelma_modules::phys::PENDULUM.face().expect("a face");
    face.state_space().expect("a state space face").view_at(&[]).arms
}

/// Pendulum's pairs are its two angles as phases, and its path is the way of
/// the tip, with the arms' joints from the pivot as they are now.
#[test]
fn a_pendulums_angles_become_its_tip_and_arms() {
    let mut trace = XyTrace::new(RATE);
    trace.set_path(RATE as usize, kudelma_core::STATE_PATH_POINTS, true);
    trace.set_arms(pendulums_arms());
    // The inner arm points right, and the outer hangs.
    feed(&mut trace, 0, &[[0.75, 0.5]; 10]);
    let drawn = trace.path(1.0, 0.0);
    let near = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3;
    let [pivot, elbow, tip] = drawn.joints[..] else {
        panic!("a pivot, an elbow, and a tip");
    };
    assert!(near(pivot, [0.5, 0.0]) && near(elbow, [0.75, 0.0]) && near(tip, [0.75, -0.5]));
    assert_eq!(drawn.points.last(), Some(&tip));
}

/// An angle's phase falls from 1 to 0 as an arm goes over the top, but the
/// tip moves on, so a tumble does not cut the path.
#[test]
fn a_tumble_does_not_cut_the_path() {
    let mut trace = XyTrace::new(RATE);
    let turn = RATE as usize;
    trace.set_path(turn, kudelma_core::STATE_PATH_POINTS, true);
    trace.set_arms(pendulums_arms());
    // Both arms in one line, once round from straight down.
    let pairs: Vec<[f32; 2]> = (0..turn).map(|i| [(0.5 + i as f32 / turn as f32).fract(); 2]).collect();
    feed(&mut trace, 0, &pairs);
    // The way round a circle of radius 1, in steps of the path.
    let around = (std::f32::consts::TAU / kudelma_core::STATE_PATH_STEP) as usize;
    let kept = trace.path(1.0, 0.0).points.len();
    assert!(kept.abs_diff(around) < around / 20, "{kept} points, not {around}");
}

/// A live picture is the newest one that arrived whole, without its unused
/// points, even when chunks cut it in two or a chunk was lost.
#[test]
fn a_live_picture_waits_until_it_is_whole() {
    let mut trace = XyTrace::new(RATE);
    assert!(trace.whole(3).points.is_empty());
    let picture = |at: f32| [[at, 0.0], [f32::NAN; 2], [0.5, at]];
    let next = feed_state(&mut trace, 0, 0, &picture(0.25));
    assert_eq!(trace.whole(3).points, [[0.25, 0.0], [0.5, 0.25]]);
    let [first, second, last] = picture(0.75);
    let next = feed_state(&mut trace, next, 128, &[first, second]);
    assert_eq!(trace.whole(3).points, [[0.25, 0.0], [0.5, 0.25]], "half has come");
    let next = feed_state(&mut trace, next, 128, &[last]);
    assert_eq!(trace.whole(3).points, [[0.75, 0.0], [0.5, 0.75]]);
    // A lost chunk: what follows is still cut at the right places.
    feed_state(
        &mut trace,
        next + 2,
        256,
        &[[0.9, 0.9], [0.125, 0.0], [f32::NAN; 2], [0.5, 0.125]],
    );
    assert_eq!(trace.whole(3).points, [[0.125, 0.0], [0.5, 0.125]]);
}
