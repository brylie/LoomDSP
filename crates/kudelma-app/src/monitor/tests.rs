use super::*;
use kudelma_core::output;
use kudelma_modules::osc;
use std::collections::HashSet;

/// A running engine's meter reaches the subscription without an app
/// timer, and the update names only the watched probe.
#[test]
fn telemetry_stream_reports_a_watched_meter() {
    use kudelma_core::{EngineConfig, ModuleId, ProbeKind, create_engine};
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../patch-library/patches/sine.ron");
    crate::patch_file::load(path)
        .unwrap()
        .load_into(&mut parts.controller)
        .unwrap();
    let output = parts
        .controller
        .output(ModuleId(3), output!(osc::OSCILLATOR, "out"))
        .unwrap();
    let probe = parts.controller.add_probe(output, ProbeKind::Meter).unwrap();
    parts.controller.commit().unwrap();
    let mut left = [0.0; 512];
    let mut right = [0.0; 512];
    for _ in 0..10 {
        parts.engine.process(&mut left, &mut right);
    }
    let monitor = Monitor::new(parts.telemetry, 48_000.0, 1);
    monitor.watch(WatchList {
        meters: HashSet::from([probe]),
        ..WatchList::default()
    });
    let watched = monitor.clone();
    let updates = crate::watcher::run_for_test(1, move |outlet| run(&watched, outlet));
    let update = updates.recv().unwrap();
    assert_eq!(update.levels.len(), 1);
    assert_eq!(update.levels[0].0, probe);
    assert!(update.levels[0].1.peak > 0.0);
}

#[test]
fn only_visible_changes_are_sent() {
    let probe = ProbeId(1);
    let mut shown = HashMap::new();
    let silent = [(probe, Level::default())];
    // A new probe at level 0 looks the same as no meter: nothing to send.
    assert!(changed(&shown, &silent, &HashSet::new()).is_empty());
    let loud = [(
        probe,
        Level {
            rms: 0.5,
            peak: 0.8,
            right: None,
            last: 0.0,
        },
    )];
    assert_eq!(changed(&shown, &loud, &HashSet::new()).len(), 1);
    shown.insert(probe, steps(loud[0].1));
    // Less than one step of 256: not drawn, not sent.
    let close = [(
        probe,
        Level {
            rms: 0.501,
            peak: 0.799,
            right: None,
            last: 0.0,
        },
    )];
    assert!(changed(&shown, &close, &HashSet::new()).is_empty());
}

/// A change on the right side wakes the UI even when the left is still.
#[test]
fn right_meter_changes_are_visible() {
    let probe = ProbeId(1);
    let now = Instant::now();
    let mut levels = Levels::default();
    let reading = MeterReading {
        probe,
        frame: 0,
        frames: 64,
        peak: 0.0,
        rms: 0.0,
        right: Some((0.5, 0.5)),
        last: 0.0,
    };
    levels.update(&[reading], now);
    let level = levels.get(probe).unwrap();
    assert_eq!(level.peak, 0.0);
    assert!(level.right.unwrap().1 > 0.0);
    assert_eq!(changed(&HashMap::new(), &[(probe, level)], &HashSet::new()).len(), 1);
}

fn chunk(probe: ProbeId, frame: u64, value: impl Fn(u64) -> f32) -> ScopeChunk {
    let mut samples = [0.0; kudelma_core::SCOPE_CHUNK];
    for (i, s) in samples.iter_mut().enumerate() {
        *s = value(frame + i as u64);
    }
    ScopeChunk {
        probe,
        frame,
        len: kudelma_core::SCOPE_CHUNK as u32,
        samples,
    }
}

fn scope_watch(probe: ProbeId, full: bool) -> WatchList {
    WatchList {
        scopes: HashMap::from([(
            probe,
            ScopeWant {
                window: 480,
                trigger: Trigger::Auto,
                slope: Slope::Rising,
                drawn: None,
            },
        )]),
        full_traces: full,
        ..WatchList::default()
    }
}

/// Feeds the watcher 16 ms of a signal per call, as the thread does at
/// 60 fps with 48 kHz audio, and returns how many updates carried a
/// trace.
fn traces_sent(watch: &WatchList, value: impl Fn(u64) -> f32 + Copy, calls: u64) -> usize {
    traces_sent_after(watch, value, 0, calls)
}

/// As [`traces_sent`], after `lead_in` calls whose traces are sent but not
/// counted, so a test can start once the history is full.
fn traces_sent_after(watch: &WatchList, value: impl Fn(u64) -> f32 + Copy, lead_in: u64, calls: u64) -> usize {
    let probe = *watch.scopes.keys().next().unwrap();
    let mut watcher = Watcher::default();
    let start = Instant::now();
    let mut sent = 0;
    let chunk_frames = kudelma_core::SCOPE_CHUNK as u64;
    let per_call = 12; // 768 frames, 16 ms
    for call in 0..lead_in + calls {
        let chunks: Vec<ScopeChunk> = (0..per_call)
            .map(|i| chunk(probe, (call * per_call + i) * chunk_frames, value))
            .collect();
        let update = watcher.take(watch, &[], chunks, 48_000.0, start + SCOPE_INTERVAL * call as u32);
        if call >= lead_in && !update.traces.is_empty() {
            sent += 1;
        }
        watcher.sent(&update);
    }
    sent
}

/// A silent or constant scope sends one trace, then none: nothing on
/// screen changes (panels.md, Drawing the scope trace, Redraw).
#[test]
fn a_still_signal_sends_no_traces() {
    let watch = scope_watch(ProbeId(3), true);
    assert_eq!(traces_sent(&watch, |_| 0.0, 30), 1);
    assert_eq!(traces_sent(&watch, |_| 0.5, 30), 1);
}

/// A moving signal sends a trace each time it changes. At the middle
/// zoom only the level is drawn, so a steady wave sends one.
#[test]
fn a_moving_signal_sends_traces_close_up_and_only_its_level_further_out() {
    let saw = |frame: u64| (std::f32::consts::TAU * 440.0 * frame as f32 / 48_000.0).sin();
    assert!(traces_sent(&scope_watch(ProbeId(3), true), saw, 30) > 20);
    assert_eq!(traces_sent(&scope_watch(ProbeId(3), false), saw, 30), 1);
}

/// A full-trace scope of `window` samples, drawn at `width` × `height`
/// physical pixels.
fn drawn_scope_watch(window: usize, width: u32, height: u32) -> WatchList {
    let mut watch = scope_watch(ProbeId(3), true);
    let want = watch.scopes.get_mut(&ProbeId(3)).unwrap();
    want.window = window;
    want.drawn = Some(DrawnSize { width, height });
    watch
}

/// A sine with a period of `period` samples, worked out in `f64` so a late
/// frame is as exact as an early one.
fn sine_of_period(period: f64) -> impl Fn(u64) -> f32 + Copy {
    move |frame| ((frame as f64 / period).fract() * std::f64::consts::TAU).sin() as f32
}

/// Middle C at 48 kHz has a period of 183.47 samples, so each read samples
/// the wave at a new phase and its points slide along the curve. Drawn at
/// 432 × 240 (a 9 × 5 scope at zoom 2 on a 2× screen), its line holds still,
/// so it sends once, then nothing over 200 reads. With `window + 1` samples
/// the right end of the line slides and wakes the UI (panels.md, Drawing the
/// scope trace, What counts as moved).
#[test]
fn a_steady_sine_sends_its_trace_once() {
    let watch = drawn_scope_watch(240, 432, 240);
    assert_eq!(traces_sent(&watch, sine_of_period(183.47), 201), 1);
}

/// A steady sine with one NaN in each window: the NaN is left out of the
/// trace, so the trace sent has only finite points, and it is sent once,
/// then not again over 200 reads. A NaN is never a change merely because it
/// never equals itself (panels.md, Drawing the scope trace, Redraw).
#[test]
fn a_steady_signal_with_one_nan_sends_once() {
    let watch = drawn_scope_watch(240, 432, 240);
    let probe = ProbeId(3);
    let sine = sine_of_period(480.0);
    let value = |frame: u64| if frame % 480 == 120 { f32::NAN } else { sine(frame) };
    let mut watcher = Watcher::default();
    let start = Instant::now();
    let chunk_frames = kudelma_core::SCOPE_CHUNK as u64;
    let mut sent = Vec::new();
    for call in 0..201u64 {
        let chunks: Vec<ScopeChunk> = (0..12)
            .map(|i| chunk(probe, (call * 12 + i) * chunk_frames, value))
            .collect();
        let update = watcher.take(&watch, &[], chunks, 48_000.0, start + SCOPE_INTERVAL * call as u32);
        sent.extend(update.traces.iter().map(|(_, trace)| trace.clone()));
        watcher.sent(&update);
    }
    assert_eq!(sent.len(), 1, "sent once, then nothing");
    let trace = &sent[0];
    assert!(trace.points.iter().flatten().all(|v| v.is_finite()));
    assert_eq!(trace.points.len(), 241, "one of 242 samples left out");
}

/// A triggered 0.5 s window is reduced to groups, and its period is not a
/// whole number of samples. Drawn at 87 × 48, the smallest size of a full
/// trace on a 1× screen, it sends nothing over 200 reads once the history
/// is full. A point that reached the segment cap would count as moved, so
/// this also shows a still trace never reaches it.
#[test]
fn a_long_steady_window_sends_nothing_once_settled() {
    let watch = drawn_scope_watch(24_000, 87, 48);
    let period = 3590.13;
    assert!(24_000.0 / period > 6.0, "several cycles in the window");
    // One second of lead-in fills the history, so the trace triggers.
    assert_eq!(traces_sent_after(&watch, sine_of_period(period), 63, 200), 0);
}

/// A drawn size and some points, for the line checks below.
fn size(width: u32, height: u32) -> Option<DrawnSize> {
    Some(DrawnSize { width, height })
}

/// A full trace of `points`, with the level a scope would give it.
fn full(points: Vec<[f32; 2]>) -> kudelma_canvas::Trace {
    kudelma_canvas::Trace {
        points,
        second: Vec::new(),
        level: 1.0,
        ..Default::default()
    }
}

/// `count` points along `curve`, from x = 0 to 1.
fn along(count: usize, mut curve: impl FnMut(f32) -> f32) -> Vec<[f32; 2]> {
    (0..count)
        .map(|i| {
            let x = i as f32 / (count - 1) as f32;
            [x, curve(x)]
        })
        .collect()
}

/// A steep edge that holds still is not a change, even when its points
/// move. A shift of the edge by 0.2 pixels is not either, though a compare
/// at fixed columns would read it as a jump of the frame's height. A shift by
/// a whole pixel is a change.
#[test]
fn a_still_steep_edge_does_not_count() {
    let edge = |shift: f32| {
        full(vec![
            [-0.01, -1.0],
            [0.5 + shift, -1.0],
            [0.5 + shift + 0.0005, 1.0],
            [1.01, 1.0],
        ])
    };
    let pixel = 1.0 / 432.0;
    let shown = edge(0.0);
    assert!(!scope_moved(Some(&shown), &edge(0.0), size(432, 240)));
    assert!(!scope_moved(Some(&shown), &edge(0.2 * pixel), size(432, 240)));
    assert!(scope_moved(Some(&shown), &edge(pixel), size(432, 240)));
    // The same edge, with more points along its flat parts.
    let mut more = edge(0.0).points;
    more.insert(1, [0.25, -1.0]);
    more.insert(4, [0.75, 1.0]);
    assert!(!scope_moved(Some(&shown), &full(more), size(432, 240)));
}

/// A reduced trace can gain or lose one point between reads. Along the
/// same line that is no change.
#[test]
fn one_point_more_on_the_same_line_does_not_count() {
    let curve = |x: f32| 0.8 * (std::f32::consts::TAU * 3.0 * x).sin();
    let shown = full(along(1022, curve));
    let next = full(along(1023, curve));
    assert!(!scope_moved(Some(&shown), &next, size(87, 48)));
    assert!(!scope_moved(Some(&next), &shown, size(87, 48)));
}

/// A move under half a pixel is not sent and one over it is, both ways. The
/// same move sends at a larger drawn size where it did not at the smaller.
/// With no drawn size known, any change sends.
#[test]
fn half_a_pixel_is_the_line() {
    let curve = |x: f32| 0.5 * (std::f32::consts::TAU * x).sin();
    let shown = full(along(240, curve));
    // 0.004 of the half height: 0.48 pixels at 240 high, 0.96 at 480.
    let raised = full(along(240, |x| curve(x) + 0.004));
    assert!(!scope_moved(Some(&shown), &raised, size(432, 240)));
    assert!(scope_moved(Some(&shown), &raised, size(432, 480)));
    let higher = full(along(240, |x| curve(x) + 0.006));
    assert!(scope_moved(Some(&shown), &higher, size(432, 240)));
    assert!(scope_moved(Some(&higher), &shown, size(432, 240)));
    assert!(scope_moved(Some(&shown), &raised, None), "no size: any change");
    assert!(!scope_moved(Some(&shown), &shown.clone(), None));
}

/// A point inside the frame far from the other line is a change, but a
/// point past the frame's edge is not tested, since the frame clips it. It
/// still shapes the line a point inside is measured against.
#[test]
fn only_points_inside_the_frame_are_tested() {
    let shown = full(vec![[-0.5, 0.0], [1.0, 0.0]]);
    // Only the point past the left edge moved.
    let next = full(vec![[-0.5, 1.0], [0.0, 0.0], [1.0, 0.0]]);
    assert!(!scope_moved(Some(&shown), &next, size(100, 100)));
    // The point at x = 0 lies on the shown line only because the shown
    // point past the edge reaches it.
    let start = full(vec![[0.0, 0.0], [1.0, 0.0]]);
    assert!(!scope_moved(Some(&shown), &start, size(100, 100)));
    // A point inside, 25 pixels off the shown line.
    let bent = full(vec![[-0.5, 1.0], [0.0, 0.5], [0.5, 0.0], [1.0, 0.0]]);
    assert!(scope_moved(Some(&shown), &bent, size(100, 100)));
}

/// A segment from a point inside the frame to one past its right edge is
/// drawn up to the edge. When only the point past the edge moves, every point
/// inside holds still, but the end of the line at the edge moves. A move of
/// that end by about a pixel counts, and one of a quarter pixel does not.
#[test]
fn where_the_line_crosses_an_edge_is_tested() {
    let ending = |y: f32| full(vec![[0.0, 0.0], [0.99, 0.0], [1.01, y]]);
    let shown = ending(0.0);
    // At 100 x 100 the edge lies halfway along the last segment, so its end
    // at the edge rises by y / 2 of the half height: 50 * y / 2 pixels.
    assert!(scope_moved(Some(&shown), &ending(0.04), size(100, 100)), "a pixel");
    assert!(scope_moved(Some(&ending(0.04)), &shown, size(100, 100)), "both ways");
    assert!(
        !scope_moved(Some(&shown), &ending(0.01), size(100, 100)),
        "a quarter pixel"
    );
    // The same at the left edge.
    let starting = |y: f32| full(vec![[-0.01, y], [0.01, 0.0], [1.0, 0.0]]);
    assert!(scope_moved(Some(&starting(0.0)), &starting(0.04), size(100, 100)));
    assert!(scope_moved(Some(&starting(0.04)), &starting(0.0), size(100, 100)));
    assert!(!scope_moved(Some(&starting(0.0)), &starting(0.01), size(100, 100)));
}

/// At the Reduced step a trace is its level: any change of its 256 steps is
/// sent. With full traces the points alone count, so a level change sends
/// nothing. A trace that gains or loses its points, or the first trace, is a
/// change.
#[test]
fn levels_and_empty_traces() {
    let level = |level: f32| kudelma_canvas::Trace {
        level,
        ..kudelma_canvas::Trace::default()
    };
    assert!(scope_moved(Some(&level(0.5)), &level(0.5 + 1.0 / 255.0), size(87, 48)));
    assert!(!scope_moved(Some(&level(0.5)), &level(0.5), size(87, 48)));
    let line = full(along(10, |_| 0.0));
    let quieter = kudelma_canvas::Trace {
        level: 0.5,
        ..line.clone()
    };
    assert!(
        !scope_moved(Some(&line), &quieter, size(87, 48)),
        "the points alone count"
    );
    assert!(scope_moved(Some(&level(1.0)), &line, size(87, 48)));
    assert!(scope_moved(Some(&line), &level(1.0), size(87, 48)));
    assert!(scope_moved(None, &level(0.0), size(87, 48)), "nothing shown yet");
}

/// 1024 points at a drawn size of 1 × 1 put the whole line in every
/// point's window, yet the check tries at most [`SCOPE_SEGMENT_CAP`]
/// segments for each point, each way. A point that reaches the cap counts as
/// moved (panels.md, Drawing the scope trace, Bounded cost).
#[test]
fn the_check_is_bounded_at_any_size() {
    let tiny = DrawnSize { width: 1, height: 1 };
    let bound = 2 * 1024 * SCOPE_SEGMENT_CAP;
    let noise = |seed: u32| -> Vec<[f32; 2]> {
        let mut state = seed;
        along(1024, |_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0
        })
    };
    for (a, b) in [
        (noise(1), noise(1)),
        (noise(1), noise(2)),
        (along(1024, |_| 1.0), along(1024, |_| -1.0)),
    ] {
        let check = line_check(&a, &b, tiny);
        assert!(check.tests <= bound, "{} tests", check.tests);
    }
    // Two flat lines a pixel apart: the first point tries the cap and moved.
    let check = line_check(&along(1024, |_| 1.0), &along(1024, |_| -1.0), tiny);
    assert!(check.moved);
    assert_eq!(check.tests, SCOPE_SEGMENT_CAP);
}

/// panels.md, Signal activity on ports: carrying within one read of a
/// signal above -80 dB, a one-sample trigger counts, and silent 400 ms
/// after it stops. Each change is sent once.
#[test]
fn activity_turns_on_at_once_and_off_after_two_quiet_reads() {
    let probe = ProbeId(4);
    let watch = WatchList {
        activity: HashSet::from([probe]),
        ..WatchList::default()
    };
    let mut watcher = Watcher::default();
    let start = Instant::now();
    let mut changes = Vec::new();
    // The thread drains every 33 ms. One reading at 99 ms holds a
    // one-sample trigger: its block's peak is 1.0. Then silence.
    for tick in 0..30u32 {
        let ms = tick * 33;
        let peak = if ms == 99 { 1.0 } else { 0.0 };
        let reading = MeterReading {
            probe,
            frame: 0,
            frames: 128,
            peak,
            rms: peak / 11.3,
            right: None,
            last: 0.0,
        };
        let now = start + Duration::from_millis(u64::from(ms));
        let update = watcher.take(&watch, &[reading], [], 48_000.0, now);
        for &(_, carrying) in &update.activity {
            changes.push((ms, carrying));
        }
        watcher.sent(&update);
    }
    assert_eq!(changes.len(), 2, "{changes:?}");
    assert_eq!(changes[0], (99, true), "carrying at once");
    let off = changes[1];
    assert!(!off.1);
    assert!(
        (99 + 300..=99 + 500).contains(&off.0),
        "silent about 400 ms later: {changes:?}"
    );
    // Below -80 dB is silent.
    let mut watcher = Watcher::default();
    let quiet = MeterReading {
        probe,
        frame: 0,
        frames: 128,
        peak: 0.000_05,
        rms: 0.0,
        right: None,
        last: 0.0,
    };
    assert!(watcher.take(&watch, &[quiet], [], 48_000.0, start).is_empty());
}

/// Readings of probes the UI does not draw as meters are not sent: an
/// activity probe must not redraw the window.
#[test]
fn only_drawn_meters_are_sent() {
    let mut watcher = Watcher::default();
    let reading = |probe| MeterReading {
        probe: ProbeId(probe),
        frame: 0,
        frames: 128,
        peak: 0.5,
        rms: 0.3,
        right: None,
        last: 0.0,
    };
    let watch = WatchList {
        meters: HashSet::from([ProbeId(1)]),
        ..WatchList::default()
    };
    let update = watcher.take(&watch, &[reading(1), reading(2)], [], 48_000.0, Instant::now());
    assert_eq!(update.levels.len(), 1);
    assert_eq!(update.levels[0].0, ProbeId(1));
    watcher.sent(&update);
    let again = watcher.take(&watch, &[reading(1), reading(2)], [], 48_000.0, Instant::now());
    assert!(again.is_empty(), "{again:?}");
}

/// One block's reading of a level, for a history.
fn reading(probe: ProbeId, frame: u64, rms: f32) -> MeterReading {
    MeterReading {
        probe,
        frame,
        frames: 128,
        peak: rms,
        rms,
        right: None,
        last: 0.0,
    }
}

/// Runs a watcher over `seconds` of readings, in steps like the thread's, and
/// counts the updates that carry a history.
fn history_updates(
    watcher: &mut Watcher,
    watch: &WatchList,
    start: &mut u64,
    seconds: f32,
    level: impl Fn(u64) -> f32,
) -> usize {
    let probe = *watch.histories.keys().next().unwrap();
    let mut sends = 0;
    let now = Instant::now();
    let steps = (seconds * 48_000.0 / 1280.0) as u64;
    let first = *start;
    *start += steps * 1280;
    for step in 0..steps {
        let readings: Vec<MeterReading> = (0..10)
            .map(|i| {
                let frame = first + (step * 10 + i) * 128;
                reading(probe, frame, level(frame))
            })
            .collect();
        let update = watcher.take(watch, &readings, Vec::new(), 48_000.0, now);
        if !update.histories.is_empty() {
            sends += 1;
        }
        watcher.sent(&update);
    }
    sends
}

/// A list watching one level history of one second.
fn history_watch() -> WatchList {
    WatchList {
        histories: HashMap::from([(
            ProbeId(1),
            TraceWant {
                settings: 1.0,
                drawn: Some(DrawnSize::new(200.0, 60.0)),
            },
        )]),
        ..WatchList::default()
    }
}

/// A silent input sends the UI nothing (panel-widgets.md, rule 7).
#[test]
fn a_silent_history_sends_nothing() {
    let mut watcher = Watcher::default();
    assert_eq!(history_updates(&mut watcher, &history_watch(), &mut 0, 2.0, |_| 0.0), 0);
}

/// A steady tone stops sending once its columns have filled the window, even
/// with rounding noise on each reading.
#[test]
fn a_steady_history_stops_sending_once_settled() {
    let mut watcher = Watcher::default();
    let watch = history_watch();
    let mut frame = 0;
    let noisy = |frame: u64| 0.5 + 1e-4 * (frame as f32).sin();
    assert!(
        history_updates(&mut watcher, &watch, &mut frame, 2.0, noisy) > 0,
        "filling"
    );
    assert_eq!(
        history_updates(&mut watcher, &watch, &mut frame, 2.0, noisy),
        0,
        "settled"
    );
}

/// Changing the window starts the history again, on that window.
#[test]
fn a_new_window_starts_the_history_again() {
    let mut watcher = Watcher::default();
    let mut watch = history_watch();
    history_updates(&mut watcher, &watch, &mut 0, 1.0, |_| 0.5);
    watch.histories.get_mut(&ProbeId(1)).unwrap().settings = 5.0;
    watcher.take(&watch, &[], Vec::new(), 48_000.0, Instant::now());
    assert_eq!(watcher.histories[&ProbeId(1)].window(), 5.0);
}

/// The same column movement only wakes the UI at a size where it is visible.
#[test]
fn columns_use_half_a_pixel_and_only_drawn_lines() {
    let trace = |y: f32, peak: f32| kudelma_canvas::Trace {
        points: vec![[0.0, y]],
        second: vec![[0.0, peak]],
        ..kudelma_canvas::Trace::default()
    };
    let a = trace(0.0, 0.5);
    let small = Some(DrawnSize::new(100.0, 50.0));
    let large = Some(DrawnSize::new(100.0, 100.0));
    assert!(!columns_moved(None, &kudelma_canvas::Trace::default(), small, true));
    assert!(columns_moved(None, &a, small, true));
    assert!(!columns_moved(Some(&a), &trace(0.01, 0.5), large, true));
    assert!(!columns_moved(Some(&a), &trace(0.011, 0.5), small, true));
    assert!(columns_moved(Some(&a), &trace(0.011, 0.5), large, true));
    assert!(!columns_moved(Some(&a), &trace(0.0, 0.52), large, false));
    assert!(columns_moved(Some(&a), &trace(0.0, 0.52), large, true));
    assert!(columns_moved(Some(&a), &trace(0.0001, 0.5), None, true));
}

/// One chunk of a sine at engine frame `frame`.
fn sine_chunk(probe: ProbeId, frame: u64, amplitude: f32) -> ScopeChunk {
    let mut chunk = ScopeChunk {
        probe,
        frame,
        len: kudelma_core::SCOPE_CHUNK as u32,
        samples: [0.0; kudelma_core::SCOPE_CHUNK],
    };
    for (i, sample) in chunk.samples.iter_mut().enumerate() {
        let at = (frame + i as u64) as f64 / 48_000.0;
        *sample = amplitude * (std::f64::consts::TAU * 1000.0 * at).sin() as f32;
    }
    chunk
}

/// Runs a watcher over `steps` steps of chunks, and counts the updates that
/// carry a spectrum.
fn spectrum_updates(watcher: &mut Watcher, watch: &WatchList, start: &mut u64, steps: u64, amplitude: f32) -> usize {
    let probe = *watch.spectra.keys().next().unwrap();
    let mut sends = 0;
    for _ in 0..steps {
        let chunks: Vec<ScopeChunk> = (0..12)
            .map(|i| sine_chunk(probe, *start + i * kudelma_core::SCOPE_CHUNK as u64, amplitude))
            .collect();
        *start += 12 * kudelma_core::SCOPE_CHUNK as u64;
        let update = watcher.take(watch, &[], chunks, 48_000.0, Instant::now());
        if !update.spectra.is_empty() {
            sends += 1;
        }
        watcher.sent(&update);
    }
    sends
}

/// A list watching one spectrum.
fn spectrum_watch(hold: bool) -> WatchList {
    WatchList {
        spectra: HashMap::from([(
            ProbeId(1),
            TraceWant {
                settings: SpectrumWant { tilt: false, hold },
                drawn: Some(DrawnSize::new(200.0, 90.0)),
            },
        )]),
        full_traces: true,
        ..WatchList::default()
    }
}

/// A silent input sends the UI nothing (panel-widgets.md, rule 7).
#[test]
fn a_silent_spectrum_sends_nothing() {
    let mut watcher = Watcher::default();
    let mut frame = 0;
    assert_eq!(
        spectrum_updates(&mut watcher, &spectrum_watch(false), &mut frame, 100, 0.0),
        0
    );
}

/// A steady tone stops sending once the line has settled, with or without the
/// hold line (panel-widgets.md, Spectrum, Data and redraw).
#[test]
fn a_steady_spectrum_stops_sending_once_settled() {
    for hold in [false, true] {
        let mut watcher = Watcher::default();
        let watch = spectrum_watch(hold);
        let mut frame = 0;
        assert!(
            spectrum_updates(&mut watcher, &watch, &mut frame, 100, 0.5) > 0,
            "starting"
        );
        assert_eq!(
            spectrum_updates(&mut watcher, &watch, &mut frame, 100, 0.5),
            0,
            "settled"
        );
    }
}

/// A scope and a spectrum on one output share a probe, and each gets its own
/// result.
#[test]
fn a_scope_and_a_spectrum_on_one_probe_stay_apart() {
    let probe = ProbeId(1);
    let mut watcher = Watcher::default();
    let mut watch = spectrum_watch(false);
    watch.scopes.insert(
        probe,
        ScopeWant {
            window: 480,
            trigger: Trigger::Auto,
            slope: Slope::Rising,
            drawn: None,
        },
    );
    watch.full_traces = true;
    let chunks: Vec<ScopeChunk> = (0..100).map(|i| sine_chunk(probe, i * 64, 0.5)).collect();
    let update = watcher.take(&watch, &[], chunks, 48_000.0, Instant::now());
    assert_eq!(update.traces.len(), 1);
    assert_eq!(update.spectra.len(), 1);
    assert_ne!(update.traces[0].1, update.spectra[0].1);
    assert_eq!(update.spectra[0].1.points.len(), crate::spectrum::COLUMNS);
}

/// One chunk of pairs for an XY scope.
fn pair_chunk(probe: ProbeId, frame: u64, pair: impl Fn(u64) -> [f32; 2]) -> kudelma_core::PairChunk {
    let mut chunk = kudelma_core::PairChunk {
        probe,
        frame,
        kind: kudelma_core::PairKind::Ports,
        len: kudelma_core::PAIR_CHUNK as u32,
        values: [0.0; kudelma_core::PAIR_CHUNK * 2],
    };
    for (i, out) in chunk.values.as_chunks_mut::<2>().0.iter_mut().enumerate() {
        out.copy_from_slice(&pair(frame + i as u64));
    }
    chunk
}

/// A list watching one XY scope.
fn xy_watch() -> WatchList {
    WatchList {
        xy: HashMap::from([(
            ProbeId(1),
            TraceWant {
                settings: XyWant {
                    path: None,
                    arms: None,
                    points: 0,
                    frames: 480,
                    range: 1.0,
                    centre: 0.0,
                    dots: false,
                    rotate: false,
                },
                drawn: Some(DrawnSize::new(120.0, 120.0)),
            },
        )]),
        full_traces: true,
        ..WatchList::default()
    }
}

/// Runs a watcher over `steps` steps of pair chunks, and counts the sends.
fn xy_sends(
    watcher: &mut Watcher,
    watch: &WatchList,
    start: &mut u64,
    steps: u64,
    pair: impl Fn(u64) -> [f32; 2],
) -> usize {
    let mut sends = 0;
    for _ in 0..steps {
        let chunk = pair_chunk(ProbeId(1), *start, &pair);
        *start += kudelma_core::PAIR_CHUNK as u64;
        let xy = watcher.take_pairs(watch, [chunk], 48_000.0);
        if !xy.is_empty() {
            sends += 1;
        }
        watcher.sent(&Update {
            xy,
            ..Update::default()
        });
    }
    sends
}

/// A silent XY scope sends nothing, and a still one sends once, so neither
/// draws frames (panel-widgets.md, rule 7). A moving one keeps sending.
#[test]
fn only_a_moving_xy_scope_sends() {
    let watch = xy_watch();
    let mut frame = 0;
    assert_eq!(
        xy_sends(&mut Watcher::default(), &watch, &mut frame, 50, |_| [0.0, 0.0]),
        0,
        "silent"
    );
    let mut still = Watcher::default();
    let mut frame = 0;
    xy_sends(&mut still, &watch, &mut frame, 20, |_| [0.25, 0.5]);
    assert_eq!(
        xy_sends(&mut still, &watch, &mut frame, 20, |_| [0.25, 0.5]),
        0,
        "still"
    );
    let mut moving = Watcher::default();
    let mut frame = 0;
    let wave = |f: u64| [(f / kudelma_core::PAIR_CHUNK as u64) as f32 * 0.025, 0.25];
    assert_eq!(xy_sends(&mut moving, &watch, &mut frame, 20, wave), 20, "moving");
}

/// A trace leaves with its scope.
#[test]
fn an_xy_scope_off_screen_keeps_nothing() {
    let mut watcher = Watcher::default();
    let mut frame = 0;
    xy_sends(&mut watcher, &xy_watch(), &mut frame, 5, |_| [0.25, 0.5]);
    assert!(watcher.take_pairs(&WatchList::default(), [], 48_000.0).is_empty());
    assert!(watcher.xy.is_empty() && watcher.shown_xy.is_empty());
}

/// A whole cycle of paired sines keeps its outline as the points slide along it.
#[test]
fn a_steady_xy_circle_sends_once_after_the_window_fills() {
    let watch = xy_watch();
    let mut watcher = Watcher::default();
    let tone = |n: u64| {
        let phase = n as f64 * std::f64::consts::TAU * 997.3 / 48_000.0;
        [0.5 * phase.cos() as f32, 0.5 * phase.sin() as f32]
    };
    // Feed more than a window at once so the first drawing is settled.
    let chunks = (0..10).map(|i| pair_chunk(ProbeId(1), i * kudelma_core::PAIR_CHUNK as u64, tone));
    let xy = watcher.take_pairs(&watch, chunks, 48_000.0);
    assert_eq!(xy.len(), 1);
    watcher.sent(&Update {
        xy,
        ..Update::default()
    });
    let mut frame = 10 * kudelma_core::PAIR_CHUNK as u64;
    assert_eq!(xy_sends(&mut watcher, &watch, &mut frame, 200, tone), 0);
}

/// XY compares segments, dots and empty frames in drawn pixels.
#[test]
fn xy_wakes_on_a_visible_shift_in_either_axis() {
    let size = Some(DrawnSize::new(128.0, 128.0));
    let line = [[0.0, 0.0], [0.5, 0.0], [1.0, 0.0]];
    let shifted = |pixels: f32| line.map(|[x, _]| [x, pixels / 64.0]);
    assert!(!xy_distance::moved(&line, &shifted(0.5), size));
    assert!(xy_distance::moved(&line, &shifted(0.625), size));
    assert!(!xy_distance::moved(&line, &[[0.0, 0.0], [1.0, 0.0]], size));
    assert!(!xy_distance::moved(&[[0.5, 0.0]], &[[0.502, 0.0]], size));
    assert!(xy_distance::moved(&[[0.5, 0.0]], &[[0.505, 0.0]], size));
    assert!(xy_distance::moved(&line, &[], size));
    assert!(xy_distance::moved(&line, &shifted(0.1), None));
}

/// A tall spectrum and history send a small change that a short frame hides.
#[test]
fn steady_column_displays_send_visible_level_changes() {
    let mut tiny = history_watch();
    let mut tall = history_watch();
    tiny.histories.get_mut(&ProbeId(1)).unwrap().drawn = Some(DrawnSize::new(128.0, 64.0));
    tall.histories.get_mut(&ProbeId(1)).unwrap().drawn = Some(DrawnSize::new(128.0, 256.0));
    for (watch, visible) in [(tiny, false), (tall, true)] {
        let mut watcher = Watcher::default();
        // Each 128-sample read holds four cycles of a 1500 Hz sine.
        let rms = 0.5 * std::f32::consts::FRAC_1_SQRT_2;
        let mut frame = 0;
        assert!(history_updates(&mut watcher, &watch, &mut frame, 2.0, |_| rms) > 0);
        assert_eq!(history_updates(&mut watcher, &watch, &mut frame, 2.0, |_| rms), 0);
        assert_eq!(
            history_updates(&mut watcher, &watch, &mut frame, 2.0, |_| rms * 1.02) > 0,
            visible
        );
    }
    let mut watch = spectrum_watch(false);
    for (height, visible) in [(64.0, false), (512.0, true)] {
        watch.spectra.get_mut(&ProbeId(1)).unwrap().drawn = Some(DrawnSize::new(128.0, height));
        let mut watcher = Watcher::default();
        let mut frame = 0;
        assert!(spectrum_updates(&mut watcher, &watch, &mut frame, 100, 0.5) > 0);
        assert_eq!(spectrum_updates(&mut watcher, &watch, &mut frame, 100, 0.5), 0);
        // Compare settled tones. An abrupt amplitude jump inside an FFT
        // window has its own visible spectrum.
        let mut next_tone = SpectrumAnalyser::new(48_000.0);
        let probe = ProbeId(1);
        for chunk in 0..100 {
            next_tone.push(&sine_chunk(probe, chunk * kudelma_core::SCOPE_CHUNK as u64, 0.5 * 1.02));
        }
        watcher.spectra.insert(probe, next_tone);
        let update = watcher.take(&watch, &[], [], 48_000.0, Instant::now());
        assert_eq!(!update.spectra.is_empty(), visible);
    }
}

/// With reduced motion on, a moving scope sends a still snapshot at most
/// once a second, and its first at once; a meter's level still goes out
/// on every change, as its bar keeps its ballistics (module-faces.md,
/// Reduced motion, The four displays).
#[test]
fn with_reduced_motion_a_trace_goes_out_at_most_once_a_second() {
    let probe = ProbeId(3);
    let watch = WatchList {
        reduced_motion: true,
        meters: HashSet::from([probe]),
        ..scope_watch(probe, true)
    };
    let wave = |frame: u64| (std::f32::consts::TAU * 440.0 * frame as f32 / 48_000.0).sin();
    let mut watcher = Watcher::default();
    let start = Instant::now();
    let (mut traces, mut levels) = (Vec::new(), 0);
    let per_call = 12;
    let chunk_frames = kudelma_core::SCOPE_CHUNK as u64;
    for call in 0..150_u64 {
        let chunks: Vec<ScopeChunk> = (0..per_call)
            .map(|i| chunk(probe, (call * per_call + i) * chunk_frames, wave))
            .collect();
        let rms = 0.1 + 0.8 * (call % 7) as f32 / 7.0;
        let now = start + SCOPE_INTERVAL * call as u32;
        let mut update = watcher.take(&watch, &[reading(probe, call * 768, rms)], chunks, 48_000.0, now);
        watcher.hold_snapshots(&watch, &mut update, now);
        if !update.traces.is_empty() {
            traces.push(now.duration_since(start));
        }
        levels += usize::from(!update.levels.is_empty());
        watcher.sent(&update);
    }
    assert_eq!(traces.first(), Some(&Duration::ZERO), "the first snapshot at once");
    assert!(
        (2..=3).contains(&traces.len()),
        "about once a second over 2.4 s: {traces:?}"
    );
    for pair in traces.windows(2) {
        assert!(
            pair[1] - pair[0] >= Duration::from_secs(1),
            "a second apart: {traces:?}"
        );
    }
    assert!(levels > 100, "the meter still moves on every change: {levels}");
}

/// A level whose peak and RMS hold still is sent when its last sample
/// moves, as a Constant turned from +0.3 to -0.3 or a square LFO does: a
/// face's dot follows the last sample (module-faces.md, The probe's
/// reading; #947 fixes, item 1).
#[test]
fn a_level_whose_last_sample_changes_sign_is_sent() {
    let probe = ProbeId(1);
    let level = |last: f32| Level {
        rms: 0.3,
        peak: 0.3,
        right: None,
        last,
    };
    let mut shown = HashMap::new();
    shown.insert(probe, steps(level(0.3)));
    let faces = HashSet::from([probe]);
    assert!(
        changed(&shown, &[(probe, level(0.3))], &faces).is_empty(),
        "nothing moved"
    );
    assert_eq!(
        changed(&shown, &[(probe, level(-0.3))], &faces).len(),
        1,
        "the sign changed"
    );
}

/// A plain meter's last sample is not compared: on a steady tone, whose
/// last sample moves every block while its level holds, a meter that no
/// face reads sends nothing (#947 Checkpoint B review, item 9).
#[test]
fn a_meter_only_probe_whose_last_moves_sends_nothing() {
    let probe = ProbeId(1);
    let level = |last: f32| Level {
        rms: 0.3,
        peak: 0.4,
        right: None,
        last,
    };
    let mut shown = HashMap::new();
    shown.insert(probe, steps(level(0.3)));
    let none = HashSet::new();
    assert!(
        changed(&shown, &[(probe, level(-0.2))], &none).is_empty(),
        "the meter holds"
    );
    let louder = Level { rms: 0.5, ..level(0.3) };
    assert_eq!(
        changed(&shown, &[(probe, louder)], &none).len(),
        1,
        "a level step still sends"
    );
}

/// Runs a watcher over `calls` reads of a captured LFO, one read every
/// 33 ms, each with a chunk of pairs of `wave` at 40 Hz, and gives the times
/// a cycle went out.
fn wave_sends(watch: &WatchList, calls: u64, wave: impl Fn(u64, f32) -> f32) -> Vec<Duration> {
    let mut watcher = Watcher::default();
    let start = Instant::now();
    let mut sent = Vec::new();
    let per_read = 1_600_u64;
    for call in 0..calls {
        let chunks: Vec<PairChunk> = (0..per_read / kudelma_core::PAIR_CHUNK as u64)
            .map(|i| {
                let first = call * per_read + i * kudelma_core::PAIR_CHUNK as u64;
                pair_chunk(ProbeId(1), first, |n| {
                    let phase = (n as f32 * 40.0 / 48_000.0).fract();
                    [phase, wave(call, phase)]
                })
            })
            .collect();
        let now = start + Duration::from_millis(33 * call);
        let mut update = Update {
            xy: watcher.take_pairs(watch, chunks, 48_000.0),
            ..Update::default()
        };
        update.waves = watcher.take_waves(watch);
        watcher.hold_snapshots(watch, &mut update, now);
        if !update.waves.is_empty() {
            sent.push(now.duration_since(start));
        }
        watcher.sent(&update);
    }
    sent
}

/// A captured cycle goes out when it changes, and a steady one once
/// (module-faces.md, The Waveform face, The captured cycle).
#[test]
fn a_captured_cycle_goes_out_when_it_changes() {
    let watch = WatchList {
        waves: HashSet::from([ProbeId(1)]),
        ..WatchList::default()
    };
    let steady = wave_sends(&watch, 30, |_, p| (std::f32::consts::TAU * p).sin());
    assert_eq!(steady.len(), 1, "a steady wave once: {steady:?}");
    let growing = wave_sends(&watch, 30, |call, p| {
        (call as f32 * 0.03) * (std::f32::consts::TAU * p).sin()
    });
    assert!(growing.len() > 20, "a changing wave every read: {growing:?}");
    // Off screen, nothing.
    assert!(wave_sends(&WatchList::default(), 10, |_, p| p).is_empty());
}

/// With reduced motion on, a changing captured cycle goes out at most once a
/// second, as a scope's snapshot does (module-faces.md, The Waveform face,
/// Reduced motion).
#[test]
fn with_reduced_motion_a_captured_cycle_goes_out_at_most_once_a_second() {
    let watch = WatchList {
        waves: HashSet::from([ProbeId(1)]),
        reduced_motion: true,
        ..WatchList::default()
    };
    let sent = wave_sends(&watch, 75, |call, p| {
        (call as f32 * 0.01) * (std::f32::consts::TAU * p).sin()
    });
    assert!(
        (2..=3).contains(&sent.len()),
        "about once a second over 2.5 s: {sent:?}"
    );
    for pair in sent.windows(2) {
        assert!(pair[1] - pair[0] >= Duration::from_secs(1), "a second apart: {sent:?}");
    }
}

/// A captured cycle that is taken but not sent, as when reduced motion
/// holds the update back or the channel is full, goes out with the next
/// update; once sent, it is not sent again.
#[test]
fn a_captured_cycle_not_sent_goes_out_later() {
    let watch = WatchList {
        waves: HashSet::from([ProbeId(1)]),
        ..WatchList::default()
    };
    let mut watcher = Watcher::default();
    // Two and a half cycles at 40 Hz: one whole cycle between two wraps.
    let chunks: Vec<PairChunk> = (0..3_000 / kudelma_core::PAIR_CHUNK as u64)
        .map(|i| {
            pair_chunk(ProbeId(1), i * kudelma_core::PAIR_CHUNK as u64, |n| {
                let phase = (n as f32 * 40.0 / 48_000.0).fract();
                [phase, phase]
            })
        })
        .collect();
    watcher.take_pairs(&watch, chunks, 48_000.0);
    // Taken, then dropped unsent.
    assert_eq!(watcher.take_waves(&watch).len(), 1);
    let update = Update {
        waves: watcher.take_waves(&watch),
        ..Update::default()
    };
    assert_eq!(update.waves.len(), 1, "still pending after a drop");
    watcher.sent(&update);
    assert!(watcher.take_waves(&watch).is_empty(), "sent once");
}

/// With reduced motion on, a state space face's path steps every 250 ms,
/// where a scope of the same signal waits a second (module-faces.md, The
/// shape form).
#[test]
fn with_reduced_motion_a_path_steps_four_times_a_second() {
    let times = |path: bool| {
        let mut watch = xy_watch();
        watch.reduced_motion = true;
        for want in watch.xy.values_mut() {
            want.settings.path = path.then_some(kudelma_core::STATE_PATH_POINTS);
        }
        let mut watcher = Watcher::default();
        let start = Instant::now();
        let mut sent = 0;
        for call in 0..60_u64 {
            let first = call * kudelma_core::PAIR_CHUNK as u64;
            let circle = |n: u64| {
                let at = n as f32 * 0.003;
                [0.5 * at.sin(), 0.5 * at.cos()]
            };
            let now = start + Duration::from_millis(33 * call);
            let mut update = Update {
                xy: watcher.take_pairs(&watch, [pair_chunk(ProbeId(1), first, circle)], 48_000.0),
                ..Update::default()
            };
            watcher.hold_snapshots(&watch, &mut update, now);
            sent += usize::from(!update.xy.is_empty());
            watcher.sent(&update);
        }
        sent
    };
    // 60 reads of 33 ms are 1.95 s.
    assert_eq!(times(false), 2, "a scope's snapshots");
    assert!((7..=8).contains(&times(true)), "{} steps", times(true));
}

/// A path's dot that moves along its own line still goes out: the line is
/// the same, and where the point is has changed.
#[test]
fn a_dot_on_a_closed_path_still_moves() {
    let mut watch = xy_watch();
    for want in watch.xy.values_mut() {
        want.settings.path = Some(kudelma_core::STATE_PATH_POINTS);
    }
    // One turn in 240 frames, so the 480 frame window holds the whole circle.
    let circle = |n: u64| {
        let at = std::f32::consts::TAU * n as f32 / 240.0;
        [0.5 * at.sin(), 0.5 * at.cos()]
    };
    let (mut watcher, mut frame) = (Watcher::default(), 0);
    xy_sends(&mut watcher, &watch, &mut frame, 20, circle);
    assert!(xy_sends(&mut watcher, &watch, &mut frame, 10, circle) > 5);
}
