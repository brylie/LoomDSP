//! Time trace faces in the app (module-faces.md, The time trace).
//!
//! On the UI thread, [`trace_faces`] finds each time trace on screen and
//! what each of its lines reads: an output's scope probe, an input's cable
//! source's probe, or an unpatched input's normal as a flat line
//! (ADR-0043). On the telemetry thread, [`TimeTraces`] keeps, for each
//! probe a face reads, the lowest and highest sample of each column of the
//! last [`TRACE_SECONDS`], and builds each face's [`kudelma_canvas::Trace`]
//! from them, decimated to the face's width in pixels. A slow signal draws
//! as its line, and an audio signal as the band it fills.

mod app;

use crate::monitor::DrawnSize;
use kudelma_canvas::{LineNow, PathLook, TracePath};
use kudelma_core::{
    Controller, InputRef, MarkLook, ModuleId, OutputRef, PortDefault, ProbeId, ScopeChunk, TRACE_SECONDS, TraceFrom,
    TraceLook, TraceMark,
};
use std::collections::{HashMap, VecDeque};

/// The columns each probe's history keeps over [`TRACE_SECONDS`]: the most
/// a face draws, so a face of any width up to it is one column a pixel.
pub const COLUMNS: usize = 480;

/// The fewest columns a face draws, however small it is drawn.
const FEWEST: usize = 32;

/// The columns a face draws before the app knows its drawn width: its
/// smallest width at 100% zoom (`faces.min.time_trace`).
const UNSIZED: usize = 160;

/// Where one line of a face comes from, as the UI finds it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Source {
    /// An output, read through its scope probe.
    Output(OutputRef),
    /// A fixed value: an unpatched input's normal.
    Constant(f32),
}

/// One line of a time trace: where it comes from, how it looks, and
/// whether it is one of the module's own outputs, which is all the face
/// draws at the Reduced step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line<S> {
    /// Where its values come from.
    pub source: S,
    /// How it is drawn.
    pub look: PathLook,
    /// True for a line from the module's own output.
    pub output: bool,
    /// What is added to every value it draws: the set value of the
    /// parameter its face line adds, or 0.
    pub offset: f32,
}

/// One time trace on screen, and what it reads.
#[derive(Debug, Clone, PartialEq)]
pub struct TraceFace {
    /// Module ID and widget index.
    pub widget: (u32, usize),
    /// Its lines, in the face's order.
    pub lines: Vec<Line<Source>>,
    /// The values its plot spans, or `None` to fit what it carries.
    pub range: Option<[f32; 2]>,
    /// Its marks, from its parameters.
    pub marks: Vec<TraceMark>,
}

impl TraceFace {
    /// The outputs it reads, which need scope probes.
    pub fn outputs(&self) -> impl Iterator<Item = OutputRef> + '_ {
        self.lines.iter().filter_map(|line| match line.source {
            Source::Output(output) => Some(output),
            Source::Constant(_) => None,
        })
    }
}

/// The time trace faces on the modules in `visible`. An input with a cable
/// reads its source; one without draws its normal, when the normal is a
/// value; an input normalled to the transport or to the module's own phase
/// draws no line.
pub fn trace_faces(controller: &Controller, visible: &[u32]) -> Vec<TraceFace> {
    let graph = controller.graph();
    let mut faces = Vec::new();
    for &module in visible {
        let id = ModuleId(module);
        let Some(node) = graph.node(id) else {
            continue;
        };
        let d = node.descriptor;
        for (index, w) in d.panel.widgets.iter().enumerate() {
            let Some(draw) = w.face_spec().and_then(|face| face.time_trace()) else {
                continue;
            };
            let mut lines = Vec::new();
            for line in draw.lines {
                let (source, signal) = match line.from {
                    TraceFrom::Output(name) => {
                        let Some(port) = d.outputs.iter().position(|p| p.name == name) else {
                            continue;
                        };
                        (Source::Output(OutputRef { module: id, port }), d.outputs[port].signal)
                    }
                    TraceFrom::Input(name) => {
                        let Some(port) = d.inputs.iter().position(|p| p.name == name) else {
                            continue;
                        };
                        let spec = &d.inputs[port];
                        let source = match graph.source_of(InputRef { module: id, port }) {
                            Some(from) => Source::Output(from),
                            None => match spec.default {
                                PortDefault::Value(value) => Source::Constant(value),
                                _ => continue,
                            },
                        };
                        (source, spec.signal)
                    }
                };
                let role = crate::scene::signal_role(signal);
                let offset = line
                    .plus
                    .and_then(|name| d.params.iter().position(|p| p.name == name))
                    .and_then(|index| node.params.get(index).copied())
                    .unwrap_or(0.0);
                let look = match (line.look, source) {
                    (TraceLook::Faint, _) => PathLook::Faint(role),
                    (TraceLook::Bright, _) => PathLook::Bright(role),
                    (TraceLook::Lane, _) => PathLook::Lane(role),
                    // A threshold with no cable is only its set value: a
                    // solid dim line, as dashes are for live values.
                    (TraceLook::Threshold, Source::Constant(_)) => PathLook::SetLevel,
                    (TraceLook::Threshold, Source::Output(_)) => PathLook::Threshold,
                };
                let source = match source {
                    Source::Constant(value) => Source::Constant(value + offset),
                    probed => probed,
                };
                lines.push(Line {
                    source,
                    look,
                    output: matches!(line.from, TraceFrom::Output(_)),
                    offset: if matches!(source, Source::Constant(_)) {
                        0.0
                    } else {
                        offset
                    },
                });
            }
            faces.push(TraceFace {
                widget: (module, index),
                lines,
                range: draw.range.map(|range| range(&node.params)),
                marks: (draw.marks)(&node.params),
            });
        }
    }
    faces
}

/// Where a line comes from, as the telemetry thread reads it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LineSource {
    /// A scope probe's samples.
    Probe(ProbeId),
    /// A fixed value.
    Constant(f32),
}

/// What one time trace on screen draws, for the telemetry thread.
#[derive(Debug, Clone, PartialEq)]
pub struct TimeTraceWant {
    /// Its lines, in the face's order.
    pub lines: Vec<Line<LineSource>>,
    /// The values its plot spans, or `None` to fit what it carries.
    pub range: Option<[f32; 2]>,
    /// Its marks.
    pub marks: Vec<TraceMark>,
    /// Its trace area's size as drawn, in physical pixels, which sets its
    /// columns; `None` until the app knows it.
    pub drawn: Option<DrawnSize>,
}

impl TimeTraceWant {
    /// The columns it draws: one a pixel across, within [`FEWEST`] and
    /// [`COLUMNS`].
    fn columns(&self) -> usize {
        self.drawn
            .map_or(UNSIZED, |drawn| drawn.width as usize)
            .clamp(FEWEST, COLUMNS)
    }

    /// The probes it reads.
    fn probes(&self) -> impl Iterator<Item = ProbeId> + '_ {
        self.lines.iter().filter_map(|line| match line.source {
            LineSource::Probe(probe) => Some(probe),
            LineSource::Constant(_) => None,
        })
    }
}

/// The lowest and highest sample of one column, and how many times the
/// signal rose over the gate threshold in it, so two edges in one column
/// still count as two.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Column {
    low: f32,
    high: f32,
    rises: u32,
}

impl Column {
    /// A column of one value, with no rise.
    fn of(value: f32) -> Self {
        Self {
            low: value,
            high: value,
            rises: 0,
        }
    }

    /// The two columns as one.
    fn join(self, other: Self) -> Self {
        Self {
            low: self.low.min(other.low),
            high: self.high.max(other.high),
            rises: self.rises + other.rises,
        }
    }
}

/// The last [`TRACE_SECONDS`] of one probe, as [`COLUMNS`] columns. Each
/// column is a fixed run of engine frames, so the columns of every probe
/// line up, and a column a dropped chunk left empty draws as a gap.
#[derive(Debug)]
pub struct ColumnHistory {
    column_frames: u64,
    /// The columns, oldest first, the last one still filling.
    columns: VecDeque<Option<Column>>,
    /// The number of the column still filling, counted in engine frames
    /// over `column_frames`.
    current: Option<u64>,
    /// The newest finite sample.
    last: Option<f32>,
    /// True while the signal is over the gate threshold, to count rises.
    over: bool,
}

impl ColumnHistory {
    /// An empty history at this sample rate.
    pub fn new(sample_rate: f32) -> Self {
        let frames = (TRACE_SECONDS * sample_rate / COLUMNS as f32).round() as u64;
        Self {
            column_frames: frames.max(1),
            columns: VecDeque::with_capacity(COLUMNS + 1),
            current: None,
            last: None,
            over: false,
        }
    }

    /// Files a chunk's samples by their frame stamps. A sample that is not
    /// finite counts for nothing; a chunk a little older than the column
    /// filling is dropped. A frame from before the whole window means the
    /// engine's clock started again, so the history starts again with it.
    pub fn push(&mut self, chunk: &ScopeChunk) {
        for (i, &sample) in chunk.samples().iter().enumerate() {
            let number = (chunk.frame + i as u64) / self.column_frames;
            if self.current.is_some_and(|current| number + COLUMNS as u64 <= current) {
                self.columns.clear();
                self.current = None;
                self.last = None;
                self.over = false;
            }
            match self.current {
                Some(current) if number < current => continue,
                Some(current) if number > current => {
                    let empty = (number - current).min(COLUMNS as u64 + 1);
                    self.columns.extend((0..empty).map(|_| None));
                }
                Some(_) => {}
                None => self.columns.push_back(None),
            }
            self.current = Some(number);
            let excess = self.columns.len().saturating_sub(COLUMNS + 1);
            self.columns.drain(..excess);
            if !sample.is_finite() {
                continue;
            }
            let over = sample > kudelma_core::signal::GATE_HIGH;
            let here = Column {
                rises: u32::from(over && !self.over),
                ..Column::of(sample)
            };
            self.over = over;
            self.last = Some(sample);
            if let Some(column) = self.columns.back_mut() {
                *column = Some(column.map_or(here, |c| c.join(here)));
            }
        }
    }

    /// The column numbered `number`, if it holds samples.
    fn get(&self, number: u64) -> Option<Column> {
        let current = self.current?;
        let back = current.checked_sub(number)?;
        let index = (self.columns.len() as u64).checked_sub(back + 1)?;
        self.columns.get(index as usize).copied().flatten()
    }

    /// The last finished column's number, if any.
    fn last_finished(&self) -> Option<u64> {
        self.current?.checked_sub(1)
    }
}

/// The time traces on screen, on the telemetry thread: a history for each
/// probe a face reads, and the trace each face was last sent.
#[derive(Debug, Default)]
pub struct TimeTraces {
    histories: HashMap<ProbeId, ColumnHistory>,
    shown: HashMap<(u32, usize), kudelma_canvas::Trace>,
    /// Each fitted face's range now, so it grows at once and shrinks only
    /// when the signal uses less than 40% of it.
    ranges: HashMap<(u32, usize), f32>,
}

impl TimeTraces {
    /// Forgets the histories and faces no longer watched.
    pub fn retain(&mut self, wants: &HashMap<(u32, usize), TimeTraceWant>) {
        self.histories
            .retain(|probe, _| wants.values().any(|want| want.probes().any(|p| p == *probe)));
        self.shown.retain(|face, _| wants.contains_key(face));
        self.ranges.retain(|face, _| wants.contains_key(face));
    }

    /// True when some face reads `probe`.
    pub fn reads(wants: &HashMap<(u32, usize), TimeTraceWant>, probe: ProbeId) -> bool {
        wants.values().any(|want| want.probes().any(|p| p == probe))
    }

    /// Files a chunk into its probe's history.
    pub fn push(&mut self, chunk: &ScopeChunk, sample_rate: f32) {
        self.histories
            .entry(chunk.probe)
            .or_insert_with(|| ColumnHistory::new(sample_rate))
            .push(chunk);
    }

    /// Each face's trace now, changed since it was last sent or, with
    /// `all`, every face's.
    pub fn traces(
        &mut self,
        wants: &HashMap<(u32, usize), TimeTraceWant>,
        full: bool,
        all: bool,
    ) -> Vec<((u32, usize), kudelma_canvas::Trace)> {
        let mut out = Vec::new();
        for (&face, want) in wants {
            let trace = self.trace(face, want, full);
            if all || self.shown.get(&face) != Some(&trace) {
                out.push((face, trace));
            }
        }
        out
    }

    /// Notes the traces the UI has.
    pub fn sent(&mut self, traces: &[((u32, usize), kudelma_canvas::Trace)]) {
        for (face, trace) in traces {
            self.shown.insert(*face, trace.clone());
        }
    }

    /// One face's trace from its histories now. At the Reduced step
    /// (`full` false) only the lines from the module's own outputs go.
    fn trace(&mut self, face: (u32, usize), want: &TimeTraceWant, full: bool) -> kudelma_canvas::Trace {
        let n = want.columns();
        // Every line ends at the newest finished column of any probe the
        // face reads, so the lines stay in step.
        let end = want
            .probes()
            .filter_map(|probe| self.histories.get(&probe)?.last_finished())
            .max();
        let probed: Vec<Vec<Option<Column>>> = want
            .probes()
            .map(|probe| match (self.histories.get(&probe), end) {
                (Some(history), Some(end)) => decimate(history, end, n),
                _ => vec![None; n],
            })
            .collect();
        // A fixed value is drawn over the moments the probes have, so every
        // line starts together.
        let heard: Vec<bool> = (0..n)
            .map(|i| probed.iter().any(|columns| columns[i].is_some()))
            .collect();
        let mut probed = probed.into_iter();
        let lines: Vec<Vec<Option<Column>>> = want
            .lines
            .iter()
            .map(|line| match line.source {
                LineSource::Constant(value) => heard.iter().map(|&h| h.then(|| Column::of(value))).collect(),
                LineSource::Probe(_) => {
                    let columns = probed.next().unwrap_or_else(|| vec![None; n]);
                    let o = line.offset;
                    columns
                        .into_iter()
                        .map(|c| {
                            c.map(|c| Column {
                                low: c.low + o,
                                high: c.high + o,
                                ..c
                            })
                        })
                        .collect()
                }
            })
            .collect();
        let [low, high] = match want.range {
            Some(range) => range,
            None => {
                let peak = peak(&lines, want);
                let current = self.ranges.get(&face).copied().unwrap_or(1.0);
                let range = step_range(current, peak);
                self.ranges.insert(face, range);
                [-range, range]
            }
        };
        let span = (high - low).max(f32::EPSILON);
        let y = |v: f32| 2.0 * (v - low) / span - 1.0;
        let x = |i: usize| i as f32 / (n - 1).max(1) as f32;
        // One pixel of the plot, which spans 2 from bottom to top; none
        // before the app knows the plot's height.
        let pixel = want.drawn.map_or(0.0, |drawn| 2.0 / drawn.height.max(1) as f32);
        let mut paths = Vec::new();
        // A face that has heard nothing sends no path at all, so it reads
        // as silent, not as a gate held low.
        let heard_any = heard.iter().any(|&h| h);
        if full && heard_any && low < 0.0 && high > 0.0 {
            paths.push(TracePath {
                points: vec![[0.0, y(0.0)], [1.0, y(0.0)]],
                look: PathLook::Zero,
            });
        }
        for (columns, line) in lines.iter().zip(&want.lines) {
            if !full && !line.output {
                continue;
            }
            let points = match line.look {
                // A missing column is low, so a gate never reads as high
                // across a gap; a face that heard nothing has no lane.
                PathLook::Lane(_) => columns
                    .iter()
                    .enumerate()
                    .filter(|_| heard_any)
                    .map(|(i, c)| {
                        let high = c.is_some_and(|c| c.high > kudelma_core::signal::GATE_HIGH);
                        [i as f32 / n as f32, if high { 1.0 } else { 0.0 }]
                    })
                    .collect(),
                _ => band(columns, &x, &y, pixel),
            };
            paths.push(TracePath {
                points,
                look: line.look,
            });
        }
        for mark in want.marks.iter().filter(|_| full && heard_any) {
            paths.push(mark_path(mark, &lines, n, &x, &y));
        }
        let now = lines
            .iter()
            .zip(&want.lines)
            .map(|(columns, line)| {
                let filled = columns.iter().flatten();
                LineNow {
                    value: match line.source {
                        LineSource::Constant(value) => Some(value),
                        LineSource::Probe(probe) => {
                            self.histories.get(&probe).and_then(|h| h.last).map(|v| v + line.offset)
                        }
                    },
                    peak: filled.clone().map(|c| c.low.abs().max(c.high.abs())).reduce(f32::max),
                    rises: filled.map(|c| c.rises).sum(),
                }
            })
            .collect();
        kudelma_canvas::Trace {
            paths,
            now,
            ..Default::default()
        }
    }
}

/// The largest value a fitted face draws: its lines' and its marks' reach,
/// a mark that follows a line counted from that line.
fn peak(lines: &[Vec<Option<Column>>], want: &TimeTraceWant) -> f32 {
    let drawn = lines
        .iter()
        .zip(&want.lines)
        .filter(|(_, line)| !matches!(line.look, PathLook::Lane(_)))
        .flat_map(|(columns, _)| columns.iter().flatten())
        .map(|c| c.low.abs().max(c.high.abs()));
    let marks = want.marks.iter().flat_map(|mark| {
        let [from, to] = mark.reach();
        let columns: Vec<Column> = match mark.follows.and_then(|line| lines.get(line)) {
            Some(columns) => columns.iter().flatten().copied().collect(),
            None => vec![Column::of(0.0)],
        };
        columns
            .into_iter()
            .map(move |c| (c.low + from).abs().max((c.high + to).abs()))
    });
    drawn.chain(marks).fold(0.0_f32, f32::max)
}

/// The steps a fitted face's plot spans, as plus and minus: ±1, ±2, ±5,
/// ±10, and so on, the steps of a bench scope.
fn steps() -> impl Iterator<Item = f32> {
    (0..).flat_map(|decade| [1.0, 2.0, 5.0].map(|step| step * 10.0_f32.powi(decade)))
}

/// A fitted face's range for `peak`, from the range it shows now. It grows
/// to the step that holds the peak at once. It shrinks one step only when
/// the whole window fits inside 80% of the step below, so it changes at most
/// once a window and a quiet signal does not make it flap.
fn step_range(current: f32, peak: f32) -> f32 {
    // The steps run out where `f32` does, so a peak past them all takes
    // the last.
    let fit = steps()
        .take_while(|step| step.is_finite())
        .find(|&step| step >= peak)
        .unwrap_or(f32::MAX);
    if fit > current {
        return fit;
    }
    let below = steps().take_while(|&step| step < current).last();
    match below {
        Some(below) if peak <= 0.8 * below => below,
        _ => current,
    }
}

/// A mark as the path it draws: a flat dashed line, a dashed edge or a
/// filled band that follows its line column by column, or a flat band.
fn mark_path(
    mark: &TraceMark,
    lines: &[Vec<Option<Column>>],
    n: usize,
    x: &impl Fn(usize) -> f32,
    y: &impl Fn(f32) -> f32,
) -> TracePath {
    let look = match mark.look {
        MarkLook::Threshold => PathLook::Threshold,
        MarkLook::Edge => PathLook::Edge,
        MarkLook::Zone { .. } => PathLook::Zone,
        MarkLook::Span { .. } => PathLook::Span,
    };
    let [from, to] = mark.reach();
    let banded = matches!(mark.look, MarkLook::Zone { .. } | MarkLook::Span { .. });
    let points = match (mark.follows.and_then(|line| lines.get(line)), banded) {
        (None, false) => vec![[0.0, y(mark.level)], [1.0, y(mark.level)]],
        (None, true) => vec![[0.0, y(from)], [1.0, y(to)]],
        (Some(columns), false) => columns
            .iter()
            .enumerate()
            .filter_map(|(i, c)| c.map(|c| [x(i), y(0.5 * (c.low + c.high) + mark.level)]))
            .collect(),
        (Some(columns), true) => {
            // One rectangle a run of columns at the same height, each
            // column reaching to the next one's left edge.
            let mut points: Vec<[f32; 2]> = Vec::new();
            for (i, c) in columns.iter().enumerate() {
                let Some(c) = c else {
                    continue;
                };
                let middle = 0.5 * (c.low + c.high);
                let (left, right) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
                let (bottom, top) = (y(middle + from), y(middle + to));
                match points.as_mut_slice() {
                    [.., a, b] if a[1] == bottom && b[1] == top && (b[0] - left).abs() < 1e-6 => b[0] = right,
                    _ => points.extend([[left, bottom], [right, top]]),
                }
            }
            points
        }
    };
    TracePath { points, look }
}

/// `n` columns of `history` ending at column `end`, each the join of the
/// history's columns it covers. Before the engine has run for the whole
/// window, the columns before its first frame are empty.
fn decimate(history: &ColumnHistory, end: u64, n: usize) -> Vec<Option<Column>> {
    let first = end as i64 + 1 - COLUMNS as i64;
    (0..n)
        .map(|i| {
            let from = (i * COLUMNS / n) as i64;
            let to = ((i + 1) * COLUMNS / n) as i64;
            (from..to)
                .filter_map(|k| u64::try_from(first + k).ok())
                .filter_map(|number| history.get(number))
                .reduce(Column::join)
        })
        .collect()
}

/// The points of a line through `columns`. A column the line only moves
/// across, its span no more than the move between it and its neighbours'
/// middles plus `pixel`, gives its middle, so a slope or a slow wave draws
/// as one smooth line. A column that spans more, an audio band or a step,
/// gives its low and its high, in the order that meets the line before it.
/// An empty column breaks nothing: the line goes on past it.
fn band(columns: &[Option<Column>], x: &impl Fn(usize) -> f32, y: &impl Fn(f32) -> f32, pixel: f32) -> Vec<[f32; 2]> {
    let middles: Vec<Option<f32>> = columns.iter().map(|c| c.map(|c| y(0.5 * (c.low + c.high)))).collect();
    let mut points: Vec<[f32; 2]> = Vec::new();
    for (i, column) in columns.iter().enumerate() {
        let (Some(c), Some(middle)) = (column, middles[i]) else {
            continue;
        };
        let (low, high) = (y(c.low), y(c.high));
        let near = [i.checked_sub(1), Some(i + 1)];
        let moves = near
            .into_iter()
            .flatten()
            .filter_map(|j| middles.get(j).copied().flatten())
            .map(|other| (other - middle).abs())
            .fold(0.0_f32, f32::max);
        if (high - low).abs() <= moves + pixel {
            points.push([x(i), middle]);
            continue;
        }
        let rising = points.last().is_none_or(|p| (p[1] - low).abs() <= (p[1] - high).abs());
        if rising {
            points.extend([[x(i), low], [x(i), high]]);
        } else {
            points.extend([[x(i), high], [x(i), low]]);
        }
    }
    points
}

#[cfg(test)]
mod tests;
