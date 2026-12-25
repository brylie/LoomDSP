use super::*;
use kudelma_canvas::{Trace, TracePath};
use kudelma_core::SCOPE_CHUNK;
use kudelma_style::SignalRole;

/// A sample rate whose column is a whole number of frames: 2 s over 480
/// columns is 100 frames each.
const RATE: f32 = 24_000.0;

/// One chunk of `probe` from `frame`, each sample `value` of its frame.
fn chunk(probe: ProbeId, frame: u64, value: impl Fn(u64) -> f32) -> ScopeChunk {
    let mut samples = [0.0; SCOPE_CHUNK];
    for (i, s) in samples.iter_mut().enumerate() {
        *s = value(frame + i as u64);
    }
    ScopeChunk {
        probe,
        frame,
        len: SCOPE_CHUNK as u32,
        samples,
    }
}

/// Feeds `seconds` of `value` on `probe` into `traces`.
fn feed(traces: &mut TimeTraces, probe: ProbeId, seconds: f32, value: impl Fn(u64) -> f32) {
    let frames = (seconds * RATE) as u64;
    for start in (0..frames).step_by(SCOPE_CHUNK) {
        traces.push(&chunk(probe, start, &value), RATE);
    }
}

/// A line from `source` drawn as `look`; `output` marks the module's own
/// output.
fn line(source: LineSource, look: PathLook, output: bool) -> Line<LineSource> {
    Line {
        source,
        look,
        output,
        offset: 0.0,
    }
}

/// A probe's line drawn as `look`, from an input.
fn probe(n: u32, look: PathLook) -> Line<LineSource> {
    line(LineSource::Probe(ProbeId(n)), look, false)
}

/// A face of `lines`, drawn `width` pixels across.
fn want(lines: Vec<Line<LineSource>>, range: Option<[f32; 2]>, width: u32) -> TimeTraceWant {
    TimeTraceWant {
        lines,
        range,
        marks: Vec::new(),
        drawn: Some(DrawnSize::new(width as f32, 60.0)),
    }
}

/// The first path of `look` in `trace`.
fn path(trace: &Trace, look: PathLook) -> &TracePath {
    trace
        .paths
        .iter()
        .find(|p| p.look == look)
        .expect("a path of that look")
}

/// The one trace a single face builds now.
fn one(traces: &mut TimeTraces, want: TimeTraceWant, full: bool) -> Trace {
    let wants = HashMap::from([((1, 0), want)]);
    traces.traces(&wants, full, true).remove(0).1
}

const BRIGHT: PathLook = PathLook::Bright(SignalRole::Modulation);
const FAINT: PathLook = PathLook::Faint(SignalRole::Modulation);
const LANE: PathLook = PathLook::Lane(SignalRole::Gate);

/// A steady value draws as a flat line at its height, one point a column,
/// across the face's columns.
#[test]
fn a_steady_value_is_a_flat_line() {
    let mut traces = TimeTraces::default();
    feed(&mut traces, ProbeId(1), 3.0, |_| 0.5);
    let trace = one(&mut traces, want(vec![probe(1, BRIGHT)], Some([-1.0, 1.0]), 100), true);
    let points = &path(&trace, BRIGHT).points;
    assert_eq!(points.len(), 100);
    assert!(points.iter().all(|p| (p[1] - 0.5).abs() < 1e-6));
    assert_eq!(points[0][0], 0.0);
    assert_eq!(points[99][0], 1.0);
}

/// An audio signal fills its band: each column gives its low and its high.
#[test]
fn an_audio_signal_fills_its_band() {
    let mut traces = TimeTraces::default();
    feed(&mut traces, ProbeId(1), 3.0, |f| if f % 2 == 0 { 0.8 } else { -0.8 });
    let trace = one(&mut traces, want(vec![probe(1, BRIGHT)], Some([-1.0, 1.0]), 50), true);
    let points = &path(&trace, BRIGHT).points;
    assert_eq!(points.len(), 100, "a low and a high for each of 50 columns");
    let highest = points.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
    let lowest = points.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
    assert!((highest - 0.8).abs() < 1e-6 && (lowest + 0.8).abs() < 1e-6);
}

/// An unpatched input's normal is a flat faint line, and a history not yet
/// full leaves the older columns empty: no points there, on the normal's
/// line too, so every line starts at the same moment.
#[test]
fn a_normal_is_flat_and_the_past_starts_empty() {
    let mut traces = TimeTraces::default();
    feed(&mut traces, ProbeId(1), 0.5, |_| 0.0);
    let trace = one(
        &mut traces,
        want(
            vec![line(LineSource::Constant(1.0), FAINT, false), probe(1, BRIGHT)],
            Some([0.0, 2.0]),
            100,
        ),
        true,
    );
    let faint = &path(&trace, FAINT).points;
    assert!(faint.iter().all(|p| p[1].abs() < 1e-6), "1 is the middle of 0 to 2");
    let bright = &path(&trace, BRIGHT).points;
    assert!(
        bright.len() < 30,
        "a quarter of the window has samples: {}",
        bright.len()
    );
    assert!(bright[0][0] > 0.7, "they are at the right, the newest");
    assert_eq!(faint.len(), bright.len());
    assert_eq!(faint[0][0], bright[0][0], "the normal starts with the probe");
}

/// A slow ramp, which only moves across each column, draws as one point a
/// column at the column's middle: a smooth line, not a staircase of spans.
#[test]
fn a_slope_is_one_smooth_line() {
    let mut traces = TimeTraces::default();
    let frames = (TRACE_SECONDS * RATE) as u64;
    feed(&mut traces, ProbeId(1), TRACE_SECONDS, |frame| {
        frame as f32 / frames as f32
    });
    let trace = one(&mut traces, want(vec![probe(1, BRIGHT)], Some([0.0, 1.0]), 100), true);
    let points = &path(&trace, BRIGHT).points;
    assert_eq!(points.len(), 100, "one point a column");
    assert!(points.windows(2).all(|pair| pair[1][1] > pair[0][1]), "it only rises");
}

/// A step, which jumps inside one column, keeps its upright edge: that
/// column spans more than the line moves across it.
#[test]
fn a_step_keeps_its_edge() {
    let mut traces = TimeTraces::default();
    let half = (TRACE_SECONDS * RATE / 2.0) as u64;
    feed(&mut traces, ProbeId(1), TRACE_SECONDS, |frame| {
        if frame < half { 0.0 } else { 1.0 }
    });
    let trace = one(&mut traces, want(vec![probe(1, BRIGHT)], Some([0.0, 1.0]), 100), true);
    let points = &path(&trace, BRIGHT).points;
    assert!(
        points
            .windows(2)
            .any(|pair| pair[0][0] == pair[1][0] && pair[1][1] - pair[0][1] > 1.5),
        "an upright edge from the bottom to the top"
    );
}

/// A gate lights its lane where it is high, by the module's gate threshold.
#[test]
fn a_gate_lights_its_lane_where_it_is_high() {
    let mut traces = TimeTraces::default();
    // High for the second half of each second.
    feed(&mut traces, ProbeId(2), 2.5, |f| {
        if (f % 24_000) >= 12_000 { 1.0 } else { 0.0 }
    });
    let trace = one(&mut traces, want(vec![probe(2, LANE)], None, 40), true);
    let lit = path(&trace, LANE).points.iter().filter(|p| p[1] > 0.5).count();
    assert!((18..=22).contains(&lit), "about half of 40 columns are lit: {lit}");
}

/// Two probes stay in step: a step on both at the same frame lands in the
/// same column of each.
#[test]
fn the_lines_of_two_probes_stay_in_step() {
    let mut traces = TimeTraces::default();
    let step = |f: u64| if f >= 36_000 { 1.0 } else { -1.0 };
    feed(&mut traces, ProbeId(1), 3.0, step);
    feed(&mut traces, ProbeId(2), 3.0, step);
    let trace = one(
        &mut traces,
        want(vec![probe(1, FAINT), probe(2, BRIGHT)], Some([-1.0, 1.0]), 60),
        true,
    );
    let rise = |points: &[[f32; 2]]| points.iter().find(|p| p[1] > 0.0).map(|p| p[0]);
    assert_eq!(rise(&path(&trace, FAINT).points), rise(&path(&trace, BRIGHT).points));
}

/// A flat mark is a line across at its level, an edge that follows a line
/// is that line moved by its level, and a zone that follows a line fills
/// one rectangle a run of columns at the same height.
#[test]
fn marks_are_flat_or_follow_their_line() {
    let mut traces = TimeTraces::default();
    feed(&mut traces, ProbeId(1), 3.0, |_| 0.0);
    let mut face = want(vec![probe(1, FAINT)], Some([-1.0, 1.0]), 40);
    face.marks = vec![
        TraceMark::at(0.5),
        TraceMark::edge(0, -0.25),
        TraceMark::zone(0, -0.5, 0.0),
    ];
    let trace = one(&mut traces, face, true);
    assert_eq!(path(&trace, PathLook::Threshold).points, vec![[0.0, 0.5], [1.0, 0.5]]);
    assert!(
        path(&trace, PathLook::Edge)
            .points
            .iter()
            .all(|p| (p[1] + 0.25).abs() < 1e-6)
    );
    assert_eq!(path(&trace, PathLook::Zone).points, vec![[0.0, -0.5], [1.0, 0.0]]);
}

/// A flat span is one rectangle from its one end to the other.
#[test]
fn a_span_fills_from_end_to_end() {
    let mut traces = TimeTraces::default();
    feed(&mut traces, ProbeId(1), 0.5, |_| 0.0);
    let mut face = want(vec![probe(1, BRIGHT)], Some([-1.0, 1.0]), 40);
    face.marks = vec![TraceMark::span(-0.5, 0.5)];
    let trace = one(&mut traces, face, true);
    assert_eq!(path(&trace, PathLook::Span).points, vec![[0.0, -0.5], [1.0, 0.5]]);
}

/// A plot across zero draws the zero line; one that stays above it does
/// not.
#[test]
fn the_zero_line_is_drawn_where_zero_is_in_view() {
    let mut traces = TimeTraces::default();
    feed(&mut traces, ProbeId(1), 0.5, |_| 0.5);
    let face = want(vec![probe(1, BRIGHT)], Some([-1.0, 1.0]), 40);
    let trace = one(&mut traces, face, true);
    assert_eq!(path(&trace, PathLook::Zero).points, vec![[0.0, 0.0], [1.0, 0.0]]);
    let face = want(vec![probe(1, BRIGHT)], Some([0.0, 1.0]), 40);
    let trace = one(&mut traces, face, true);
    assert!(trace.paths.iter().all(|p| p.look != PathLook::Zero));
}

/// At the Reduced step only the module's own outputs go, whatever their
/// look: Compare keeps its gate lane, and its inputs, marks and zero line
/// go.
#[test]
fn reduced_sends_the_outputs_only() {
    let mut traces = TimeTraces::default();
    feed(&mut traces, ProbeId(1), 3.0, |_| 0.2);
    feed(&mut traces, ProbeId(2), 3.0, |_| 1.0);
    let mut face = want(
        vec![
            probe(1, FAINT),
            probe(1, PathLook::Threshold),
            line(LineSource::Probe(ProbeId(2)), LANE, true),
        ],
        None,
        40,
    );
    face.marks = vec![TraceMark::at(0.0)];
    let trace = one(&mut traces, face, false);
    assert_eq!(trace.paths.len(), 1);
    assert_eq!(trace.paths[0].look, LANE);
}

/// A fitted plot takes the smallest of ±1, ±2, ±5, ±10 that holds the
/// signal, so a signal of 3 fills a range of 5.
#[test]
fn a_fitted_plot_takes_the_smallest_step_that_holds_it() {
    let mut traces = TimeTraces::default();
    feed(&mut traces, ProbeId(1), 3.0, |_| 3.0);
    let trace = one(&mut traces, want(vec![probe(1, BRIGHT)], None, 40), true);
    assert!(path(&trace, BRIGHT).points.iter().all(|p| (p[1] - 0.6).abs() < 1e-5));
}

/// A quiet signal never shrinks the plot below ±1, so a small wobble reads
/// as small.
#[test]
fn a_quiet_signal_stays_at_plus_and_minus_one() {
    assert_eq!(step_range(1.0, 0.05), 1.0);
    let mut traces = TimeTraces::default();
    feed(&mut traces, ProbeId(1), 3.0, |_| 0.05);
    let trace = one(&mut traces, want(vec![probe(1, BRIGHT)], None, 40), true);
    assert!(path(&trace, BRIGHT).points.iter().all(|p| (p[1] - 0.05).abs() < 1e-5));
}

/// The range grows at once and shrinks one step only once the whole window
/// fits in 80% of the step below.
#[test]
fn the_range_grows_at_once_and_shrinks_slowly() {
    assert_eq!(step_range(1.0, 1.2), 2.0);
    assert_eq!(step_range(1.0, 30.0), 50.0);
    assert_eq!(step_range(5.0, 1.7), 5.0, "1.7 is over 80% of 2");
    assert_eq!(step_range(5.0, 1.6), 2.0);
    assert_eq!(step_range(5.0, 0.1), 2.0, "one step at a time");
}

/// A mark that follows a line counts from that line, so a window round B
/// stays in view.
#[test]
fn a_window_round_its_line_stays_in_view() {
    let mut traces = TimeTraces::default();
    feed(&mut traces, ProbeId(1), 3.0, |_| 0.9);
    let mut face = want(vec![probe(1, PathLook::Threshold)], None, 40);
    face.marks = vec![TraceMark::edge(0, 0.5)];
    let trace = one(&mut traces, face, true);
    assert!(
        path(&trace, PathLook::Edge)
            .points
            .iter()
            .all(|p| p[1] <= 1.0 && (p[1] - 0.7).abs() < 1e-5)
    );
}

/// A frame clock that starts again, as a new engine's does, starts the
/// history again, so the trace does not freeze.
#[test]
fn a_clock_that_starts_again_starts_the_history_again() {
    let mut history = ColumnHistory::new(RATE);
    for start in (0..(3.0 * RATE) as u64).step_by(SCOPE_CHUNK) {
        history.push(&chunk(ProbeId(1), start, |_| 0.5));
    }
    history.push(&chunk(ProbeId(1), 0, |_| -0.5));
    assert_eq!(history.current, Some(0));
    assert_eq!(history.get(0).map(|c| c.low), Some(-0.5));
}

/// Only a face whose picture changed is sent again; a still one sends
/// nothing once it is sent.
#[test]
fn only_a_changed_face_is_sent() {
    let mut traces = TimeTraces::default();
    feed(&mut traces, ProbeId(1), 3.0, |_| 0.5);
    let wants = HashMap::from([((1, 0), want(vec![probe(1, BRIGHT)], Some([-1.0, 1.0]), 40))]);
    let first = traces.traces(&wants, true, false);
    assert_eq!(first.len(), 1);
    traces.sent(&first);
    assert!(traces.traces(&wants, true, false).is_empty());
    // A new step moves the line.
    let next = (3.0 * RATE) as u64;
    for start in (next..next + 2_400).step_by(SCOPE_CHUNK) {
        traces.push(&chunk(ProbeId(1), start, |_| -0.5), RATE);
    }
    assert_eq!(traces.traces(&wants, true, false).len(), 1);
}

/// A face that leaves the screen takes its history and its sent picture
/// with it.
#[test]
fn a_face_that_leaves_forgets_its_history() {
    let mut traces = TimeTraces::default();
    feed(&mut traces, ProbeId(1), 0.1, |_| 0.5);
    traces.retain(&HashMap::new());
    assert!(traces.histories.is_empty());
}

/// Each line reports its newest value, its peak in the window, and how many
/// times it rose over the gate threshold, two rises in one column counted
/// as two.
#[test]
fn each_line_reports_what_it_reads_now() {
    let mut traces = TimeTraces::default();
    // Two short pulses in each second, 10 frames apart: one column each pair.
    let pulses = |f: u64| {
        if matches!(f % 24_000, 100..105 | 115..120) {
            1.0
        } else {
            0.0
        }
    };
    feed(&mut traces, ProbeId(1), 3.0, pulses);
    let face = want(
        vec![probe(1, LANE), line(LineSource::Constant(0.3), FAINT, false)],
        None,
        40,
    );
    let trace = one(&mut traces, face, true);
    assert_eq!(trace.now[0].rises, 4, "two pairs of pulses in two seconds");
    assert_eq!(trace.now[0].value, Some(0.0));
    assert_eq!(trace.now[0].peak, Some(1.0));
    assert_eq!(trace.now[1].value, Some(0.3));
}

/// A face that has heard no sample from any probe sends no path: no lane,
/// no zero line, no normal's line, and no mark, even a flat one. So it reads as silent, with the
/// no-signal text, not as a gate held low.
#[test]
fn a_face_that_heard_nothing_is_empty() {
    let mut traces = TimeTraces::default();
    let mut face = want(
        vec![probe(1, LANE), line(LineSource::Constant(0.3), FAINT, false)],
        Some([-1.0, 1.0]),
        40,
    );
    face.marks = vec![TraceMark::span(-0.5, 0.5), TraceMark::at(0.5)];
    let wants = HashMap::from([((1, 0), face)]);
    let sent = traces.traces(&wants, true, true);
    assert!(sent.iter().all(|(_, trace)| trace.is_empty()), "{sent:?}");
}

/// A gate that is high and then goes missing for a while does not read as
/// high across the gap: each missing column is a low point in the lane.
#[test]
fn a_gap_after_a_high_gate_reads_low() {
    let mut traces = TimeTraces::default();
    let frames = (TRACE_SECONDS * RATE) as u64;
    // High for the first quarter, then no chunk until the last quarter.
    for start in (0..frames).step_by(SCOPE_CHUNK) {
        let quarter = start * 4 / frames;
        if quarter == 1 || quarter == 2 {
            continue;
        }
        traces.push(
            &chunk(ProbeId(1), start, |_| if quarter == 0 { 1.0 } else { 0.0 }),
            RATE,
        );
    }
    let trace = one(&mut traces, want(vec![probe(1, LANE)], Some([-1.0, 1.0]), 40), true);
    let lane = &path(&trace, LANE).points;
    let middle = lane
        .iter()
        .find(|p| (p[0] - 0.5).abs() < 0.03)
        .expect("a point mid-window");
    assert_eq!(middle[1], 0.0, "the gap is low: {lane:?}");
}

/// A line with an offset draws its probe moved by it, and says the moved
/// value, as Compare's level is B plus Threshold.
#[test]
fn an_offset_moves_a_probed_line_and_its_value() {
    let mut traces = TimeTraces::default();
    feed(&mut traces, ProbeId(1), 3.0, |_| 0.0);
    let mut moved = probe(1, PathLook::Threshold);
    moved.offset = 0.25;
    let trace = one(&mut traces, want(vec![moved], Some([-1.0, 1.0]), 40), true);
    assert!(
        path(&trace, PathLook::Threshold).points.iter().all(|p| p[1] == 0.25),
        "the line is at 0 plus 0.25"
    );
    assert_eq!(trace.now[0].value, Some(0.25));
}

/// Compare's level with no cable in B is its set Threshold, drawn solid
/// and dim; with a cable in B it is live, dashed, at B plus Threshold
/// (module-faces.md, The time trace).
#[test]
fn compares_level_is_set_with_no_cable_and_live_with_one() {
    use kudelma_core::{input, output, param};
    use kudelma_modules::{logic::COMPARE, math};
    let config = kudelma_core::EngineConfig::default();
    let mut parts = kudelma_core::create_engine(kudelma_modules::registry(), config);
    let c = &mut parts.controller;
    let compare = c.add_module(&COMPARE).unwrap();
    c.set(compare, param!(COMPARE, "threshold"), 0.5).unwrap();
    let level = |c: &kudelma_core::Controller| trace_faces(c, &[compare.0])[0].lines[1];
    let set = level(c);
    assert_eq!(set.source, Source::Constant(0.5));
    assert_eq!(set.look, PathLook::SetLevel);
    assert_eq!(set.offset, 0.0, "the constant holds the whole level");
    let b = c.add_module(&math::CONSTANT).unwrap();
    c.connect_ports(b, output!(math::CONSTANT, "out"), compare, input!(COMPARE, "b"))
        .unwrap();
    let live = level(c);
    assert!(matches!(live.source, Source::Output(_)));
    assert_eq!(live.look, PathLook::Threshold);
    assert_eq!(live.offset, 0.5);
}
