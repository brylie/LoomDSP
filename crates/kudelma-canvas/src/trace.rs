//! Scope traces and other live displays inside their tiles
//! (`docs/design/panels.md`, Drawing the scope trace).
//!
//! The app gives the canvas each display's points in [`ScopeTraces`], apart
//! from the [`Scene`] and the panel values. A new trace rebuilds only the
//! trace's own small buffer, never the tiles, ports, cables, or controls
//! (ADR-0010). The frame around the trace is drawn with the controls, so a
//! still scope costs nothing per frame.

use crate::scene::{Scene, WidgetViewKind};
use bytemuck::{Pod, Zeroable};
use kudelma_style::SignalRole;
use kudelma_ui::paint::{Shape, packed};
use kudelma_ui_core::{Color, Point, Rect, Size};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

/// The most points one trace draws. More are reduced by the app, keeping
/// the lowest and highest sample of each group, so a short spike is never
/// skipped.
pub const MAX_POINTS: usize = 1024;

/// How far the trace area sits inside the scope widget's rectangle. Layout,
/// read from the definition at compile time, because the app places each
/// display's points by the area (`canvas.trace.inset`).
const INSET: f32 = kudelma_style::DARK.canvas.trace.inset;
/// How far a level history's column reaches over the next one, in world units.
const SEAM: f32 = 0.6;

/// The points of one scope trace.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Trace {
    /// The window contained samples, but none had drawable coordinates.
    pub invalid: bool,
    /// Points from left to right. `x` runs from 0 at the frame's left edge
    /// to 1 at its right edge, and may start a little below 0: the trace is
    /// shifted left by the fraction of a sample between the trigger and the
    /// first point, and the frame clips it. `y` runs from -1 at the bottom
    /// to 1 at the top, and is clamped to that.
    pub points: Vec<[f32; 2]>,
    /// A second, lighter line over the same frame: a level history's peak or
    /// a spectrum's hold. Drawn only close up.
    pub second: Vec<[f32; 2]>,
    /// The signal's level from 0 to 1 (-60 dB to 0 dB). At the Reduced step
    /// the scope is a flat line with this brightness.
    pub level: f32,
    /// A spectrum's peak: the frequency in Hz and the level in dB of the
    /// highest bin of the last analysis, as measured before the tilt.
    /// `None` before the first analysis and while no bin is above the
    /// floor (module-faces.md, Spectrum's face).
    pub peak: Option<[f32; 2]>,
    /// An XY scope that draws each point as a dot, not a line through them
    /// (panel-widgets.md, XY scope, Dots).
    pub dots: bool,
    /// A state space face's arms now, from the pivot to the point, each joint
    /// as in [`Trace::points`] (module-faces.md, The shape form). Empty on
    /// every other display.
    pub joints: Vec<[f32; 2]>,
    /// The place a state space face's words name, as in [`Trace::points`],
    /// where that is not the newest point.
    pub named: Option<[f32; 2]>,
    /// A state space face's shape as it is now, each point from 0 to 1 on
    /// both axes, for a shape that moves (module-faces.md, The shape form).
    /// Empty on every other display.
    pub runs: Vec<crate::face::state_space::ShapeRun>,
    /// A time trace's lines, lane, and marks, each with its look
    /// (module-faces.md, The time trace). Empty on every other display.
    pub paths: Vec<TracePath>,
    /// What each of a time trace's lines reads now, in its face's order,
    /// for its spoken line. Empty on every other display.
    pub now: Vec<LineNow>,
}

/// What one line of a time trace reads now, for the face's spoken line
/// (module-faces.md, The time trace).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LineNow {
    /// Its newest value; `None` before it has one.
    pub value: Option<f32>,
    /// The largest size it reached in the window; `None` while the window
    /// is empty.
    pub peak: Option<f32>,
    /// How many times it rose over the gate threshold in the window.
    pub rises: u32,
}

/// One path of a time trace: points as in [`Trace::points`], and how it is
/// drawn. A lane's points are one per column, `[x, 1]` where its gate is
/// high and `[x, 0]` where it is low. A zone's or a span's points come in
/// pairs, each pair two opposite corners of a rectangle it fills.
#[derive(Debug, Clone, PartialEq)]
pub struct TracePath {
    /// Its points, left to right.
    pub points: Vec<[f32; 2]>,
    /// How it is drawn.
    pub look: PathLook,
}

/// How a path of a time trace is drawn (module-faces.md, The time trace).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathLook {
    /// What goes in: its signal's colour, faint and thin.
    Faint(SignalRole),
    /// What comes out: its signal's colour, at a curve's width.
    Bright(SignalRole),
    /// A gate lit in the lane under the plot, in its signal's colour.
    Lane(SignalRole),
    /// What the input is measured against, or a range's end: dashed in the
    /// Modulation tint (G24).
    Threshold,
    /// A level that is only its set value, as Compare's Threshold with no
    /// cable in B: a solid thin line in the dim text colour. It is not
    /// dashed, as dashes are for live values, and not orange, as it has no
    /// handle.
    SetLevel,
    /// A band's edge: a thinner, shorter dash in the tint.
    Edge,
    /// A window or a hold zone, filled in the tint.
    Zone,
    /// The span the output can reach, filled more faintly than a zone.
    Span,
    /// The zero line, in the face's grid colour.
    Zero,
}

impl Trace {
    /// The words shared by hover text and the accessible description of the cross.
    pub const INVALID_LABEL: &'static str = "Not a number";

    /// The label on a display's still snapshot while motion is reduced. A
    /// snapshot is never more than a second behind what the display would
    /// draw, so the label does not count up (module-faces.md, Reduced
    /// motion, The age label).
    pub const SNAPSHOT_AGE: &'static str = "1 s ago";

    /// Why a display is still, and where to change it: the age label's
    /// hover text, and the end of the display's description.
    pub const REDUCED_MOTION: &'static str = "Reduced motion is on. Change it in Preferences.";

    /// The units its picture builds, for the frame budget: a segment for
    /// each of its points and of its lighter line's (`budget.rs`).
    pub fn units(&self) -> u32 {
        let paths: usize = self.paths.iter().map(|path| path.points.len()).sum();
        u32::try_from(self.points.len() + self.second.len() + paths).unwrap_or(u32::MAX)
    }

    /// True when it has nothing to draw: no points and no paths.
    pub fn is_empty(&self) -> bool {
        self.points.is_empty() && self.paths.iter().all(|path| path.points.is_empty())
    }
}

/// The traces of every scope, by module ID and widget index.
#[derive(Debug, Clone, Default)]
pub struct ScopeTraces {
    traces: HashMap<(u32, usize), Trace>,
    generation: u64,
}

static NEXT_GENERATION: AtomicU64 = AtomicU64::new(1);

impl ScopeTraces {
    /// No traces: every scope shows an empty frame.
    pub fn new() -> Self {
        Self {
            traces: HashMap::new(),
            generation: NEXT_GENERATION.fetch_add(1, Ordering::Relaxed),
        }
    }

    /// Sets a scope's trace. The generation changes only if the trace did,
    /// so setting the same trace does not redraw.
    pub fn set(&mut self, module: u32, widget: usize, trace: Trace) {
        if self.traces.get(&(module, widget)) != Some(&trace) {
            self.traces.insert((module, widget), trace);
            self.bump();
        }
    }

    /// Moves each trace to the scope `to` returns for it, and forgets one it
    /// returns none for.
    pub fn follow(&mut self, to: impl Fn((u32, usize)) -> Option<(u32, usize)>) {
        if self.traces.keys().any(|&scope| to(scope) != Some(scope)) {
            self.traces = std::mem::take(&mut self.traces)
                .into_iter()
                .filter_map(|(scope, trace)| Some((to(scope)?, trace)))
                .collect();
            self.bump();
        }
    }

    /// Keeps only the traces `keep` returns true for.
    pub fn retain(&mut self, mut keep: impl FnMut(u32, usize) -> bool) {
        let before = self.traces.len();
        self.traces.retain(|&(module, widget), _| keep(module, widget));
        if self.traces.len() != before {
            self.bump();
        }
    }

    /// A scope's trace, if set.
    pub fn get(&self, module: u32, widget: usize) -> Option<&Trace> {
        self.traces.get(&(module, widget))
    }

    /// Changes whenever a trace changes. Unique across all trace sets.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    fn bump(&mut self) {
        self.generation = NEXT_GENERATION.fetch_add(1, Ordering::Relaxed);
    }
}

/// One straight piece of a trace, as the GPU draws it: a capsule from one
/// point to the next, clipped to the scope's frame.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable, PartialEq)]
pub struct Segment {
    /// Start x, start y, end x, end y, in world units.
    ends: [f32; 4],
    colour: [f32; 4],
    /// The frame: x, y, width, height in world units. Nothing outside it is
    /// drawn.
    clip: [f32; 4],
    /// Width (world), minimum width (physical px), unused, unused.
    params: [f32; 4],
}

impl Segment {
    /// A piece of a trace, at the style's trace width.
    fn new(from: Point, to: Point, colour: Color, clip: Rect, style: &kudelma_style::Style) -> Self {
        Self::with_width(
            from,
            to,
            colour,
            clip,
            style.canvas.trace.width,
            style.canvas.trace.min_px,
        )
    }

    /// A piece `width` world units wide, never thinner than `min_px`
    /// physical pixels, the style's `canvas.trace.min_px`. Result previews and faces use it for
    /// their curves, so a curve is one anti-aliased line with round joins
    /// at every zoom (#455).
    pub(crate) fn with_width(from: Point, to: Point, colour: Color, clip: Rect, width: f32, min_px: f32) -> Self {
        Self {
            ends: [from.x, from.y, to.x, to.y],
            colour: packed(colour),
            clip: [clip.x, clip.y, clip.width, clip.height],
            params: [width, min_px, 0.0, 0.0],
        }
    }

    /// The colour, packed as the GPU reads it.
    #[cfg(test)]
    pub fn colour(&self) -> [f32; 4] {
        self.colour
    }

    /// The two ends in world units.
    #[cfg(test)]
    pub fn ends(&self) -> (Point, Point) {
        (
            Point::new(self.ends[0], self.ends[1]),
            Point::new(self.ends[2], self.ends[3]),
        )
    }

    /// The width in world units.
    #[cfg(test)]
    pub fn width(&self) -> f32 {
        self.params[0]
    }
}

/// The area inside a scope widget's rectangle that holds its trace.
pub(crate) fn trace_area(rect: Rect) -> Rect {
    rect.expand(-INSET)
}

/// The height of the row under a still snapshot's picture that says its
/// age: the line of text and the room round it.
const AGE_ROW: f32 = kudelma_style::DARK.canvas.text.label * crate::face::LINE_HEIGHT + 2.0 * crate::face::CORNER_PAD;

/// True when a display's `area` has room for an age row: the picture keeps
/// at least half of the height. In a smaller one the age lies over the
/// picture, on its backing.
pub(crate) fn has_age_row(area: Rect) -> bool {
    AGE_ROW <= area.height * 0.5
}

/// A display's `area` less its age row, if it shows its age and has room
/// for the row.
pub(crate) fn over_age_row(mut area: Rect, aged: bool) -> Rect {
    if aged && has_age_row(area) {
        area.height -= AGE_ROW;
    }
    area
}

/// The largest centred square in `area`, an XY scope's trace. Both axes then
/// have the same scale at any tile size, so a circle stays a circle
/// (panel-widgets.md, XY scope).
pub(crate) fn square_in(area: Rect) -> Rect {
    let side = area.width.min(area.height);
    Rect::new(
        Point::new(area.center_x() - side * 0.5, area.center_y() - side * 0.5),
        Size::new(side, side),
    )
}

/// The part of a trace widget that draws its data: its line, its zero line,
/// its grid, and an XY scope's frame, which is a centred square so both axes
/// have the same scale. A display that shows its snapshot's age (`aged`,
/// [`Steps::shows_age`](crate::Steps::shows_age)) leaves it a row.
pub fn trace_draw_area(rect: Rect, kind: &WidgetViewKind, aged: bool) -> Rect {
    match kind {
        WidgetViewKind::XyScope { .. } => square_in(over_age_row(trace_area(rect), aged)),
        // A measured face draws on the response curve's axes, and is the
        // only face with a snapshot.
        WidgetViewKind::Face(face) => crate::face::FaceLayout::drawn(rect, face, true, aged).plot,
        _ => over_age_row(trace_area(rect), aged),
    }
}

/// GPU instances for every scope trace in a scene.
#[derive(Debug, Default)]
pub(crate) struct TraceGeometry {
    /// The scene and trace generations this was built from, the step each
    /// tile drew at, and the style.
    pub key: crate::gpu::BuildKey,
    /// Every trace's pieces.
    pub segments: Vec<Segment>,
    /// Every filled shape under a trace, such as a level history's columns.
    /// In its own buffer, so a moving history uploads nothing else.
    pub fills: Vec<Shape>,
}

/// The generation the traces are built from: the app's traces and the
/// version of the moving faces' pictures, so either moving builds again.
pub(crate) fn traces_generation(traces: &ScopeTraces, faces: &crate::budget::MovingFaces) -> u64 {
    traces.generation() ^ faces.version().rotate_left(32)
}

/// The trace a widget draws now, when it has one. A moving face draws the
/// picture the frame budget let it, or, where it takes no ticks, its newest
/// as it stands; every other display draws the app's. The face's words read
/// it too, so they agree with the line (module-faces.md, Spectrum's face).
pub(crate) fn drawn_trace<'a>(
    module: u32,
    widget: usize,
    traces: &'a ScopeTraces,
    faces: &'a crate::budget::MovingFaces,
    newest: Option<&'a ScopeTraces>,
) -> Option<&'a Trace> {
    faces
        .picture((module, widget))
        .or_else(|| newest.and_then(|newest| newest.get(module, widget)))
        .or_else(|| traces.get(module, widget))
}

/// The cross an invalid trace draws in place of its line, in the text
/// colour, its arms a fixed share of the area's shorter side.
fn invalid_cross(area: Rect, style: &kudelma_style::Style) -> impl Iterator<Item = Segment> + '_ {
    let centre = area.center();
    let arm = 0.12 * area.width.min(area.height);
    [arm, -arm].into_iter().map(move |dy| {
        let from = Point::new(centre.x - arm, centre.y - dy);
        let to = Point::new(centre.x + arm, centre.y + dy);
        Segment::new(from, to, style.surfaces.text, area, style)
    })
}

/// A level history's columns in `area`: one flat column per point, because
/// a capsule has a round top. The columns meet, so they read as one shape.
fn history_columns(area: Rect, points: &[[f32; 2]], colour: Color) -> impl Iterator<Item = Shape> + '_ {
    let step = match points {
        [first, next, ..] => next[0] - first[0],
        _ => 0.0,
    };
    let column = area.width * step;
    points.iter().filter_map(move |&[x, y]| {
        let left = area.x + x * area.width;
        let top = area.center_y() - y.clamp(-1.0, 1.0) * area.height * 0.5;
        let height = area.y + area.height - top;
        // A little wider, so the soft edges of two columns do not leave a
        // seam between them.
        let width = (column + SEAM).min(area.x + area.width - left);
        let rect = Rect::new(Point::new(left, top), Size::new(width, height));
        (height > 0.0).then(|| Shape::new(rect, 0.0, colour, Color::TRANSPARENT, 0.0))
    })
}

impl TraceGeometry {
    /// Builds the traces, each tile's at its step in `steps`. At Full,
    /// each is a line through its points. At Reduced, each is a flat line
    /// across the frame's centre, as bright as its level.
    pub fn build<'s>(
        scene: &Scene,
        traces: &ScopeTraces,
        faces: &crate::budget::MovingFaces,
        newest: Option<&ScopeTraces>,
        steps: crate::Steps,
        style: impl Into<crate::gpu::Styled<'s>>,
    ) -> Self {
        let styled = style.into();
        let (style, style_key) = (styled.style(), styled.key());
        crate::stats::count(crate::stats::Counter::TraceBuilds);
        let mut segments = Vec::new();
        let mut fills = Vec::new();
        // Each tile draws its traces at its own step: in full at Full, in
        // their simple form at Reduced, and not at all at the
        // header-and-jacks step (visual-system.md, Level of detail).
        for module in scene.modules() {
            let full = match steps.of(module.id) {
                crate::Detail::Full => true,
                crate::Detail::Reduced => false,
                crate::Detail::HeaderAndJacks => continue,
            };
            for (index, widget) in module.panel.widgets.iter().enumerate() {
                if !widget.kind.draws_a_trace() {
                    continue;
                }
                let trace = drawn_trace(module.id, index, traces, faces, newest);
                let (Some(rect), Some(trace)) = (module.widget_bounds(index), trace) else {
                    continue;
                };
                let area = trace_draw_area(rect, &widget.kind, steps.shows_age(module.id));
                let at = |[x, y]: [f32; 2]| {
                    Point::new(
                        area.x + x * area.width,
                        area.center_y() - y.clamp(-1.0, 1.0) * area.height * 0.5,
                    )
                };
                // The lighter line: a level history's peak, or a spectrum's hold.
                let second_line = || {
                    let colour = style.trace_bright();
                    trace.second.windows(2).map(move |pair| {
                        let (width, min_px) = (style.canvas.trace.peak_width, style.canvas.trace.min_px);
                        Segment::with_width(at(pair[0]), at(pair[1]), colour, area, width, min_px)
                    })
                };
                if trace.invalid {
                    segments.extend(invalid_cross(area, style));
                } else if widget.kind == WidgetViewKind::LevelHistory {
                    fills.extend(history_columns(area, &trace.points, style.trace_dim()));
                    if full {
                        segments.extend(second_line());
                    }
                } else if let WidgetViewKind::XyScope { signal } = widget.kind {
                    // Older points fade, so the newest part is brightest. The
                    // app sends one point at the Reduced step, drawn as a dot.
                    if let [only] = trace.points.as_slice() {
                        segments.push(Segment::new(at(*only), at(*only), style.signal(signal), area, style));
                    } else if trace.dots {
                        // A map's points are a set, not a path: one dot each,
                        // a zero-length segment, and one dot for a run of the
                        // same point, as a held value repeats it.
                        let (fadest, dot) = (style.canvas.trace.xy_fadest, style.canvas.trace.xy_dot);
                        let last = trace.points.len().saturating_sub(1).max(1) as f32;
                        let mut previous = None;
                        for (i, &point) in trace.points.iter().enumerate() {
                            if previous == Some(point) {
                                continue;
                            }
                            previous = Some(point);
                            let colour = style.trace_fade(signal, fadest + (1.0 - fadest) * i as f32 / last);
                            let p = at(point);
                            segments.push(Segment::with_width(p, p, colour, area, dot, style.canvas.trace.min_px));
                        }
                        continue;
                    }
                    let last = trace.points.len().saturating_sub(2).max(1) as f32;
                    segments.extend(trace.points.windows(2).enumerate().map(|(i, pair)| {
                        let fadest = style.canvas.trace.xy_fadest;
                        let age = fadest + (1.0 - fadest) * i as f32 / last;
                        let colour = style.trace_fade(signal, age);
                        Segment::new(at(pair[0]), at(pair[1]), colour, area, style)
                    }));
                } else if let WidgetViewKind::Face(face) = &widget.kind
                    && matches!(face.archetype, crate::face::Archetype::TimeTrace { .. })
                {
                    crate::face::time_trace::geometry(area, trace, style, &mut segments, &mut fills);
                } else if let WidgetViewKind::Face(face) = &widget.kind
                    && let crate::face::Archetype::StateSpace { signal, path } = face.archetype
                {
                    // At the Reduced step the still shape stands alone, and
                    // a face too small for its picture shows its words.
                    if full && crate::face::FaceLayout::new(rect, face).fits {
                        let marks = (signal, path);
                        crate::face::state_space::path(area, rect, trace, marks, style, &mut segments, &mut fills);
                    }
                } else if widget.kind == WidgetViewKind::Spectrum || matches!(widget.kind, WidgetViewKind::Face(_)) {
                    // A face draws its own grid with its well.
                    let grid = widget.kind == WidgetViewKind::Spectrum;
                    if full {
                        for (_, hz) in crate::face::SPECTRUM_MARKS.into_iter().filter(|_| grid) {
                            let x = crate::face::axis_position(hz);
                            let (top, bottom) = (at([x, 1.0]), at([x, -1.0]));
                            segments.push(Segment::new(top, bottom, style.surfaces.tile_edge, area, style));
                        }
                        segments.extend(second_line());
                    }
                    segments.extend(
                        trace
                            .points
                            .windows(2)
                            .map(|pair| Segment::new(at(pair[0]), at(pair[1]), style.roles.light_on, area, style)),
                    );
                } else if let WidgetViewKind::Scope { signal } = widget.kind {
                    // A scope's line takes the colour of the signal it
                    // shows; green is a lamp's.
                    if full {
                        let colour = style.signal(signal);
                        segments.extend(
                            trace
                                .points
                                .windows(2)
                                .map(|pair| Segment::new(at(pair[0]), at(pair[1]), colour, area, style)),
                        );
                    } else if trace.level > 0.0 {
                        let colour = style.signal_level(signal, trace.level.clamp(0.0, 1.0));
                        segments.push(Segment::new(at([0.0, 0.0]), at([1.0, 0.0]), colour, area, style));
                    }
                }
            }
        }
        Self {
            // The moving faces' pictures are drawn too, so their version is
            // part of what this was built from (`budget.rs`).
            key: crate::gpu::BuildKey::new(scene.generation(), traces_generation(traces, faces), steps, style_key),
            segments,
            fills,
        }
    }
}

#[cfg(test)]
mod tests;
