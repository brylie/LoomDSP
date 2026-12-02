//! Module faces on the canvas (module-faces.md, ADR-0053): a face's view in
//! the scene, its values, its layout, and its still picture.
//!
//! A face is a panel widget. The app gives the canvas what the face shows as
//! plain data: its handles in the scene, and its curves, handle places, and
//! words in the panel values. The canvas only draws them, hit-tests the
//! handles, and reports what the player does, as it does for every control
//! (ADR-0010).
//!
//! **Layout, not look.** The well's padding, the handle's size and target,
//! the focus inset, and the readout row are read from the definition's
//! `DARK` at compile time, because hit-testing uses them; a restyle moves no
//! handle and no target. Colours and line widths come from the borrowed
//! style (visual-system.md, How the definition is built).

pub mod number_line;
pub mod phase_ring;

use crate::trace::Segment;
use loom_style::{DARK, Style};
use loom_ui::paint::Shape;
use loom_ui_core::{Color, Point, Rect, Size};

/// The frequency at the left end of every response curve's axis, in Hz: what
/// the picture means, so a behaviour constant, not a token
/// (module-faces.md, The frequency axis).
pub const AXIS_LOW_HZ: f32 = 20.0;
/// The frequency at the right end of the axis, in Hz.
pub const AXIS_HIGH_HZ: f32 = 20_000.0;

/// How far a face keeps its handles in from its edges, in world units at
/// 100% zoom: layout.
pub const HANDLE_MARGIN: f32 = DARK.face_handle_margin();
/// A handle's side: layout, since its target is round it.
pub const HANDLE_SIZE: f32 = DARK.faces.handle.size;
/// The side of the square round a handle's centre that takes a press.
pub const HANDLE_TARGET: f32 = DARK.faces.handle.target;
/// The height of the row of readouts under a response curve.
pub const READOUT_ROW: f32 = DARK.faces.readout_row;
/// The room between the well's edge and its text.
pub const WELL_PADDING: f32 = DARK.faces.well.padding;
/// How far a focused face's ring sits inside its area.
pub const FOCUS_INSET: f32 = DARK.faces.focus_inset;
/// A response curve's smallest size at 100% zoom, under which it shows its
/// spoken line as text.
pub const MIN_SIZE: [f32; 2] = DARK.faces.min.response_curve;

/// Which archetype a face draws (module-faces.md, the archetypes table).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Archetype {
    /// Magnitude on a log-frequency axis.
    #[default]
    ResponseCurve,
    /// An axis in the ports' units, or two rulers.
    NumberLine,
    /// A track ring, an arc, and a hand; two rings when it is true.
    PhaseRing(bool),
}

impl Archetype {
    /// Its smallest size at 100% zoom, under which it shows its spoken line
    /// as text: layout (module-faces.md, A face on a tile).
    pub const fn min_size(self) -> [f32; 2] {
        match self {
            Self::ResponseCurve => MIN_SIZE,
            Self::NumberLine => DARK.faces.min.number_line,
            Self::PhaseRing(false) => [DARK.faces.min.phase_ring_one; 2],
            Self::PhaseRing(true) => [DARK.faces.min.phase_ring_two; 2],
        }
    }
}

/// The part of a face a widget is: plain data the app fills from the
/// descriptor's `FaceSpec` in `loom-core`, so the canvas does not
/// depend on the engine.
#[derive(Debug, Clone, PartialEq)]
pub struct FaceView {
    /// Which archetype it draws.
    pub archetype: Archetype,
    /// Width in panel grid units.
    pub width: u8,
    /// Height in panel grid units.
    pub height: u8,
    /// Its handles, in the face's order.
    pub handles: Vec<HandleView>,
    /// How many rows of readouts sit under the curve: none on a face with
    /// no handle, one where every handle parameter fits on one, and else
    /// one per handle parameter (module-faces.md, G8).
    pub readout_rows: u8,
    /// True for a face that draws what it measures, as Spectrum's draws its
    /// output's spectrum from a probe, in the trace buffer (module-faces.md,
    /// Spectrum's face).
    pub measured: bool,
    /// The stable name a screen reader hears: its module, its kind of face,
    /// and its mode (module-faces.md, rule 2).
    pub name: String,
}

/// A handle on a face: one axis, or two.
#[derive(Debug, Clone, PartialEq)]
pub struct HandleView {
    /// Along the main axis first, then across, if it has one.
    pub axes: Vec<AxisView>,
}

/// One axis of a handle: the parameter it edits, through its knob twin.
#[derive(Debug, Clone, PartialEq)]
pub struct AxisView {
    /// The parameter's label, which names the handle: "Cutoff handle".
    pub label: String,
    /// The parameter's name, the last key of the axis's UI ID.
    pub param: String,
    /// The widget index of its knob twin on the same panel. The axis is
    /// shown exactly while its twin is, and moves exactly as an arrow on
    /// its twin does (module-faces.md, rule 1; ADR-0055).
    pub twin: usize,
    /// True when the twin is a range and this axis is its high piece, so
    /// the axis moves that piece.
    pub second: bool,
    /// The widest its value's text gets, in the face's format: the width
    /// of the box its readout's number sits in, so a number that changes
    /// keeps its place (module-faces.md, rule 8).
    pub widest: String,
}

/// What a face shows now, from the app: its curves, its handles' places,
/// and its words. Built when a parameter or a patched output changes, never
/// per frame.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FaceValue {
    /// The responses it draws, in output order.
    pub curves: Vec<FaceCurve>,
    /// Each handle's place, in [`FaceView::handles`] order.
    pub handles: Vec<HandlePlace>,
    /// The spoken line: drawn as text when the face is under its minimum
    /// size, and its hover text.
    pub line: String,
    /// Each handle axis's readout, its label and its value, ("Cutoff",
    /// "1.2 kHz"), in the order of the face's axes, in the face's one
    /// format per unit (rule 8).
    pub readouts: Vec<(String, String)>,
    /// What the app built this from, as a hash of the parameters, the
    /// patched outputs, and the sample rate: the app samples the curves
    /// again only when it changes. The canvas never reads it.
    pub key: u64,
    /// The spoken line in its sentences, in order: the name and the mode,
    /// then the settings, then the live values. A face under its minimum
    /// size drops them from the end, never the first (module-faces.md, A
    /// face on a tile).
    pub parts: Vec<String>,
    /// A number line's still picture: its rulers, ticks, zone, guard line,
    /// and notes. `None` on every other archetype.
    pub number_line: Option<number_line::LinePicture>,
    /// A phase ring's still picture: one ring or two, its steps, and its
    /// fire mark. `None` on every other archetype.
    pub phase_ring: Option<phase_ring::RingPicture>,
}

/// One response curve.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FaceCurve {
    /// The response's name, drawn at its feature or in the legend.
    pub name: String,
    /// The output it is the response of, by index.
    pub output: usize,
    /// Its height at evenly spaced places across the axis, from 0 at the
    /// bottom to 1 at the top, clamped.
    pub points: Vec<f32>,
    /// Where its name sits, in the same units: across and up.
    pub label: [f32; 2],
}

/// A handle's place on the face's axes, from 0 to 1 each way, and whether
/// any of its axes is shown.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct HandlePlace {
    /// Across, from the axis's low end: the `along` parameter in Hz on the
    /// log axis, at the end for a value outside it.
    pub x: f32,
    /// Up, from the bottom: the `across` parameter through its twin's
    /// mapping, or the curve's height at `x` for a handle with none.
    pub y: f32,
    /// False when every axis of the handle is hidden by a mode.
    pub shown: bool,
}

/// Where a face's parts lie inside its widget's rectangle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaceLayout {
    /// The whole face: its well.
    pub area: Rect,
    /// The axes: the area less the handle margin on each side and the
    /// readout row. Every curve and handle is placed in it.
    pub plot: Rect,
    /// The readout row, if the face has one.
    pub readouts: Option<Rect>,
    /// True when the area is at least the kind's minimum size, so the face
    /// draws its picture; otherwise it shows its spoken line as text.
    pub fits: bool,
    /// The archetype it lays out, which places its handles.
    pub archetype: Archetype,
}

impl FaceLayout {
    /// The layout of a face in `rect`.
    pub fn new(rect: Rect, face: &FaceView) -> Self {
        Self {
            archetype: face.archetype,
            ..Self::sized(rect, face.readout_rows, face.archetype.min_size())
        }
    }

    /// The layout of a response curve with `readout_rows` rows of readouts
    /// in `rect`.
    pub fn curve(rect: Rect, readout_rows: u8) -> Self {
        Self::sized(rect, readout_rows, MIN_SIZE)
    }

    /// The layout in `rect` of a face with `readout_rows` rows of readouts
    /// and a smallest size of `min`.
    fn sized(rect: Rect, readout_rows: u8, min: [f32; 2]) -> Self {
        let row = f32::from(readout_rows) * READOUT_ROW;
        let plot = Rect::new(
            Point::new(rect.x + HANDLE_MARGIN, rect.y + HANDLE_MARGIN),
            Size::new(
                (rect.width - 2.0 * HANDLE_MARGIN).max(0.0),
                (rect.height - 2.0 * HANDLE_MARGIN - row).max(0.0),
            ),
        );
        let readouts = (readout_rows > 0).then(|| {
            Rect::new(
                Point::new(rect.x + WELL_PADDING, rect.y + rect.height - WELL_PADDING - row),
                Size::new((rect.width - 2.0 * WELL_PADDING).max(0.0), row),
            )
        });
        Self {
            area: rect,
            plot,
            readouts,
            fits: rect.width >= min[0] && rect.height >= min[1],
            archetype: Archetype::ResponseCurve,
        }
    }

    /// The world point at `x` across and `y` up the axes, each from 0 to 1.
    pub fn at(&self, x: f32, y: f32) -> Point {
        Point::new(
            self.plot.x + x.clamp(0.0, 1.0) * self.plot.width,
            self.plot.y + (1.0 - y.clamp(0.0, 1.0)) * self.plot.height,
        )
    }

    /// The centre of a handle at `place`: on a phase ring, by its phase
    /// and its radius; else by its place on the axes.
    pub fn handle_centre(&self, place: HandlePlace) -> Point {
        match self.archetype {
            Archetype::PhaseRing(_) => phase_ring::handle_centre(self, place),
            _ => self.at(place.x, place.y),
        }
    }

    /// A handle's drawn square.
    pub fn handle_rect(&self, place: HandlePlace) -> Rect {
        square(self.handle_centre(place), HANDLE_SIZE)
    }

    /// The square round a handle that takes a press: at least 24 px at 100%
    /// zoom (visual-system.md, the floors).
    pub fn handle_target(&self, place: HandlePlace) -> Rect {
        square(self.handle_centre(place), HANDLE_TARGET)
    }
}

/// A square of side `side` round `centre`.
fn square(centre: Point, side: f32) -> Rect {
    Rect::new(
        Point::new(centre.x - side * 0.5, centre.y - side * 0.5),
        Size::new(side, side),
    )
}

/// The room round a legend name's backing, which keeps a curve's stroke
/// clear of its text: layout.
pub const LEGEND_PAD: f32 = DARK.faces.focus_inset;

/// What a face that measures shows with no signal, in `text_dim`.
pub const NO_SIGNAL: &str = "No signal";

/// The height of a line of a face's text, as a share of its size.
pub const LINE_HEIGHT: f32 = 1.2;

/// The spoken line's sentences as the lines that fit in `width` by `height`
/// at `size`: whole sentences from the front, wrapped at spaces, and "…"
/// where a sentence was dropped. The first sentence, the name and the mode,
/// is always kept, even when it does not fit (module-faces.md, A face on a
/// tile).
pub fn fit_line(parts: &[String], width: f32, height: f32, size: f32) -> Vec<String> {
    let rows = ((height / (size * LINE_HEIGHT)).floor() as usize).max(1);
    let wrap = |text: &str| -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        for word in text.split_whitespace() {
            match lines.last_mut() {
                Some(line) if crate::scene::text_width(&format!("{line} {word}"), size) <= width => {
                    line.push(' ');
                    line.push_str(word);
                }
                _ => lines.push(word.to_owned()),
            }
        }
        lines
    };
    let mut kept = 0;
    for count in 1..=parts.len() {
        let all = parts[..count].join(" ");
        let cut = count < parts.len();
        let text = if cut { format!("{all} …") } else { all };
        if count == 1 || wrap(&text).len() <= rows {
            kept = count;
        } else {
            break;
        }
    }
    let mut text = parts[..kept].join(" ");
    if kept < parts.len() {
        text.push_str(" …");
    }
    wrap(&text)
}

/// The readouts under the curve, in the knobs' words (G8), as the axes on
/// each row, indices into `value`'s readouts: each shown handle's axes, on
/// one row or one per axis as the face's rows say. A face with more than two handles, as
/// EQ's five, shows only the picked or hovered handle's, and nothing at
/// rest.
pub fn readouts(face: &FaceView, value: &FaceValue, picked: Option<usize>) -> Vec<Vec<usize>> {
    let handles: Vec<usize> = if face.handles.len() > 2 {
        picked.into_iter().collect()
    } else {
        (0..face.handles.len()).collect()
    };
    // Where each handle's axes start in the face's list of axes.
    let starts: Vec<usize> = face
        .handles
        .iter()
        .scan(0, |at, handle| {
            let start = *at;
            *at += handle.axes.len();
            Some(start)
        })
        .collect();
    let axes: Vec<usize> = handles
        .into_iter()
        .filter(|&h| value.handles.get(h).is_some_and(|place| place.shown))
        .flat_map(|h| starts[h]..starts[h] + face.handles[h].axes.len())
        .filter(|&a| a < value.readouts.len())
        .collect();
    if face.readout_rows > 1 {
        axes.into_iter().map(|a| vec![a]).collect()
    } else {
        vec![axes]
    }
}

/// The face's axes in order, across its handles: what an index into
/// [`FaceValue::readouts`] names.
pub fn axis(face: &FaceView, index: usize) -> Option<&AxisView> {
    face.handles.iter().flat_map(|handle| &handle.axes).nth(index)
}

/// The box a name takes, set at `anchor` with `align`, as the canvas
/// paints it: centred on its anchor, or ending at it for the legend.
pub fn name_box(text: &str, anchor: Point, align: loom_ui::paint::Align) -> Rect {
    let size = crate::tile_text::LABEL_SIZE;
    let width = crate::scene::text_width(text, size);
    let height = size * LINE_HEIGHT;
    let x = match align {
        loom_ui::paint::Align::Right => anchor.x - width,
        loom_ui::paint::Align::Center => anchor.x - width * 0.5,
        _ => anchor.x,
    };
    Rect::new(Point::new(x, anchor.y - height * 0.5), Size::new(width, height))
}

/// Where each response's name sits: just above its feature, as the app
/// gives it, or below where the top has no room, so its backing covers no
/// curve; beside a handle's cutoff line when that would meet the handle,
/// the line, or a curve; and when two names would still overlap, stacked
/// as a legend at the face's right edge in output order (module-faces.md,
/// SVF's responses, F7).
pub fn name_places<'a>(
    layout: &FaceLayout,
    curves: &'a [FaceCurve],
    handles: &[HandlePlace],
) -> Vec<(&'a str, Point, loom_ui::paint::Align)> {
    use loom_ui::paint::Align;
    let size = crate::tile_text::LABEL_SIZE;
    let curves: Vec<&FaceCurve> = curves.iter().filter(|curve| !curve.name.is_empty()).collect();
    let well = layout.area.expand(-WELL_PADDING);
    let inside = |b: &Rect| well.contains(b.position()) && well.contains(Point::new(b.x + b.width, b.y + b.height));
    let shown: Vec<HandlePlace> = handles.iter().copied().filter(|place| place.shown).collect();
    // A box is clear when it meets no handle's target and no cutoff line,
    // which runs the plot's height through each handle.
    let clear = |b: &Rect| {
        shown.iter().all(|place| {
            let target = layout.handle_target(*place);
            let line = layout.handle_centre(*place).x;
            b.intersection(target).is_none() && !(b.x <= line && line <= b.x + b.width)
        })
    };
    let pad = LEGEND_PAD;
    // Every curve's samples on the face, so no name's backing hides one.
    let samples: Vec<Point> = curves
        .iter()
        .flat_map(|curve| curve_points(layout, curve).map(|(from, _)| from))
        .collect();
    let off_curves = |b: &Rect| samples.iter().all(|p| !b.expand(pad).contains(*p));
    let clear = |b: &Rect| clear(b) && off_curves(b);
    let height = size * LINE_HEIGHT;
    let boxes: Vec<Rect> = curves
        .iter()
        .map(|curve| {
            let at = layout.at(curve.label[0], curve.label[1]);
            let lift = height * 0.5 + 2.0 * pad;
            let above = name_box(&curve.name, Point::new(at.x, at.y - lift), Align::Center);
            let below = name_box(&curve.name, Point::new(at.x, at.y + lift), Align::Center);
            if let Some(found) = [above, below].into_iter().find(|b| clear(b) && inside(b)) {
                return found;
            }
            let feature = above;
            // Beside the line it meets: to the right of the handle's
            // target, or else to its left.
            shown
                .iter()
                .flat_map(|place| {
                    let target = layout.handle_target(*place);
                    let right = Rect::new(Point::new(target.x + target.width + pad, feature.y), feature.size());
                    let left = Rect::new(Point::new(target.x - pad - feature.width, feature.y), feature.size());
                    [right, left]
                })
                .find(|b| clear(b) && inside(b))
                .unwrap_or(feature)
        })
        .collect();
    let apart = boxes
        .iter()
        .enumerate()
        .all(|(i, a)| inside(a) && clear(a) && boxes[i + 1..].iter().all(|b| a.intersection(*b).is_none()));
    if apart {
        return curves
            .iter()
            .zip(&boxes)
            .map(|(curve, b)| (curve.name.as_str(), b.center(), Align::Center))
            .collect();
    }
    let right = layout.area.x + layout.area.width - WELL_PADDING;
    curves
        .iter()
        .enumerate()
        .map(|(row, curve)| {
            let y = layout.area.y + WELL_PADDING + (row as f32 + 0.5) * size * LINE_HEIGHT;
            (curve.name.as_str(), Point::new(right, y), Align::Right)
        })
        .collect()
}

/// Where `hz` falls on the frequency axis, from 0 at 20 Hz to 1 at 20 kHz, by
/// its logarithm, clamped: a frequency outside the axis sits at its end
/// (module-faces.md, The frequency axis).
pub fn axis_position(hz: f32) -> f32 {
    if hz.is_nan() || hz <= 0.0 {
        return 0.0;
    }
    ((hz / AXIS_LOW_HZ).ln() / (AXIS_HIGH_HZ / AXIS_LOW_HZ).ln()).clamp(0.0, 1.0)
}

/// The frequency at `position` on the axis, the inverse of
/// [`axis_position`] inside the axis.
pub fn axis_hz(position: f32) -> f32 {
    AXIS_LOW_HZ * (AXIS_HIGH_HZ / AXIS_LOW_HZ).powf(position.clamp(0.0, 1.0))
}

/// The places of the octave grid's lines on the axis: one at each doubling
/// from 40 Hz up to the last below 20 kHz, nine in all (G12).
pub fn octave_lines() -> impl Iterator<Item = f32> {
    let octaves = (AXIS_HIGH_HZ / AXIS_LOW_HZ).log2();
    (1..).map(move |k| k as f32 / octaves).take_while(|&x| x < 1.0)
}

/// The face's picture, for the control buffer: the well, each band behind
/// the curves, the octave grid, each curve, each handle's cutoff line, and
/// each shown handle. The bands are live values, which already rebuild the
/// control buffer as lights do, and a band must lie behind the curve it
/// tints. The focus rings and the thicker curve under focus or hover are
/// the overlay's. A face under its minimum size draws its well only; its
/// words are text in the paint list. At the Reduced step (`full` false) it
/// draws only its main mark, the well and its curves (panel-widgets.md,
/// rule 9).
#[allow(clippy::too_many_arguments)]
pub(crate) fn build(
    rect: Rect,
    face: &FaceView,
    value: Option<&FaceValue>,
    bands: &[[f32; 2]],
    full: bool,
    style: &Style,
    shapes: &mut Vec<Shape>,
    lines: &mut Vec<Segment>,
) {
    let layout = FaceLayout::new(rect, face);
    shapes.push(Shape::new(
        rect,
        style.faces.well.radius,
        style.surfaces.face_well,
        Color::TRANSPARENT,
        0.0,
    ));
    let Some(value) = value.filter(|_| layout.fits) else {
        return;
    };
    if let Some(picture) = &value.number_line {
        number_line::build(&layout, picture, &value.handles, full, style, shapes);
        return;
    }
    if let Some(picture) = &value.phase_ring {
        phase_ring::build(&layout, picture, full, style, shapes);
        return;
    }
    let plot = layout.plot;
    let bands = if full { bands } else { &[] };
    for &[low, high] in bands {
        let (from, to) = (layout.at(low.min(high), 0.0).x, layout.at(low.max(high), 0.0).x);
        shapes.push(Shape::new(
            Rect::new(Point::new(from, plot.y), Size::new(to - from, plot.height)),
            0.0,
            style.face_band(),
            Color::TRANSPARENT,
            0.0,
        ));
        // A line in the full colour at each end: the band's reach is a mark
        // at 3:1 on the well, where the fill alone is not.
        let edge = style.faces.band_edge;
        for x in [from, to] {
            shapes.push(Shape::new(
                Rect::new(Point::new(x - edge * 0.5, plot.y), Size::new(edge, plot.height)),
                0.0,
                style.roles.assignment,
                Color::TRANSPARENT,
                0.0,
            ));
        }
    }
    for x in octave_lines().filter(|_| full) {
        let at = layout.at(x, 0.0);
        let width = style.faces.grid_width;
        shapes.push(Shape::new(
            Rect::new(Point::new(at.x - width * 0.5, plot.y), Size::new(width, plot.height)),
            0.0,
            style.faces.grid,
            Color::TRANSPARENT,
            0.0,
        ));
    }
    let audio = style.signal(loom_style::SignalRole::Audio);
    let (width, min_px) = (style.faces.curve.width, style.canvas.trace.min_px);
    for curve in &value.curves {
        for (from, to) in curve_points(&layout, curve) {
            lines.push(Segment::with_width(from, to, audio, layout.area, width, min_px));
        }
    }
    for place in value.handles.iter().filter(|place| full && place.shown) {
        cutoff_line(&layout, *place, style, shapes);
        let handle = layout.handle_rect(*place);
        shapes.push(Shape::new(
            handle,
            handle.width * 0.5,
            style.roles.value,
            style.canvas.controls.handle_edge,
            style.canvas.controls.handle_edge_width,
        ));
    }
}

/// Each piece of a curve's line, as world points.
pub(crate) fn curve_points<'a>(
    layout: &'a FaceLayout,
    curve: &'a FaceCurve,
) -> impl Iterator<Item = (Point, Point)> + 'a {
    let last = curve.points.len().saturating_sub(1).max(1) as f32;
    curve
        .points
        .windows(2)
        .enumerate()
        // A piece lying along the floor is not drawn: the response is
        // below the axis there, not a flat line on it.
        .filter(|(_, pair)| pair[0] > 0.0 || pair[1] > 0.0)
        .map(move |(i, pair)| {
            (
                layout.at(i as f32 / last, pair[0]),
                layout.at((i + 1) as f32 / last, pair[1]),
            )
        })
}

/// The thicker line over a curve while its face has focus and it is the
/// response the handles sit on, or while its output's row has focus or the
/// pointer (G13): one turned capsule per piece, for the overlay.
pub(crate) fn emphasis(layout: &FaceLayout, curve: &FaceCurve, style: &Style) -> Vec<Shape> {
    let width = style.faces.curve.focus_width;
    let audio = style.signal(loom_style::SignalRole::Audio);
    curve_points(layout, curve)
        .map(|(from, to)| {
            let delta = to - from;
            let length = delta.x.hypot(delta.y) + width;
            let centre = Point::new((from.x + to.x) * 0.5, (from.y + to.y) * 0.5);
            Shape::new(
                Rect::new(
                    Point::new(centre.x - length * 0.5, centre.y - width * 0.5),
                    Size::new(length, width),
                ),
                width * 0.5,
                audio,
                Color::TRANSPARENT,
                0.0,
            )
            .turned(delta.y.atan2(delta.x))
        })
        .collect()
}

/// The orange dashed line through a handle, the face's height, at its
/// frequency (G9). It ties the handle to its frequency when the handle sits
/// off the curve.
fn cutoff_line(layout: &FaceLayout, place: HandlePlace, style: &Style, shapes: &mut Vec<Shape>) {
    let x = layout.at(place.x, 0.0).x;
    let [dash, gap] = style.faces.cutoff_line.dash;
    let width = style.faces.cutoff_line.width;
    let (top, bottom) = (layout.area.y + WELL_PADDING, layout.plot.y + layout.plot.height);
    let mut y = top;
    while y < bottom && dash > 0.0 {
        let length = dash.min(bottom - y);
        shapes.push(Shape::new(
            Rect::new(Point::new(x - width * 0.5, y), Size::new(width, length)),
            0.0,
            style.roles.value,
            Color::TRANSPARENT,
            0.0,
        ));
        y += dash + gap;
    }
}

#[cfg(test)]
mod tests;
