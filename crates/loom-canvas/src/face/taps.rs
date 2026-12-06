//! The taps face (module-faces.md, The taps face): stems on a fixed
//! logarithmic time axis, for when a sound comes back and how loud.
//!
//! The app gives what it shows as plain data, as for every face: the axis's
//! end labels, its decade ticks, and the stems, each already placed on the
//! axis from 0 at its start to 1 at its end. The module's own function gives
//! the stems, so the canvas only draws them. They are the still picture, in
//! the control buffer, built on change: a taps face takes no part of the
//! frame budget (module-faces.md, Drawing).

use super::number_line::{End, head};
use super::{FaceLayout, HandlePlace};
use crate::trace::Segment;
use loom_style::{DARK, FaceLine, FaceTaps, SignalRole, Style};
use loom_ui::paint::Shape;
use loom_ui_core::{Color, Point, Rect, Size};

/// The axis and its ticks are the number line's: layout, read from `DARK`.
const LINE: FaceLine = DARK.faces.line;
/// The stems' width and the labels' room: layout.
const TAPS: FaceTaps = DARK.faces.taps;

/// The height of the row under the axis that holds its ticks and their
/// labels: layout, so the plot keeps room for them.
pub const LABEL_BAND: f32 = LINE.tick + crate::tile_text::LABEL_SIZE * super::LINE_HEIGHT;

/// The still picture of a taps face, from the module's own function: built
/// on change, never per frame.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EchoPicture {
    /// The axis's end labels, fixed strings such as "0.1 ms" and "2 s":
    /// what the axis spans, not a knob's text.
    pub ends: [String; 2],
    /// A tick at each power of ten of a second inside the axis.
    pub decades: Vec<Decade>,
    /// The echoes, in time order.
    pub stems: Vec<EchoStem>,
    /// The beat ticks' places along the axis, from the shortest note: each
    /// power of two of the beat from 1/16 to a whole note, and 1 bar, at
    /// the tempo, inside the axis. Empty on a face with no tempo.
    pub beats: Vec<f32>,
    /// The handle drawn as the hollow mark, by its place in the face's
    /// handles: a ring with an empty centre and a dashed guide down to the
    /// axis.
    pub hollow: Option<usize>,
    /// For each handle, in the face's order, the end of the axis its value
    /// is past, if it is: it sits at that end with an arrow pointing out.
    pub past: Vec<Option<End>>,
    /// The index in `stems` of the first echo, the first stem after time
    /// 0: 1 on the All-Pass when it draws its stem at 0, else 0. The
    /// Reduced step keeps it, so a face still says its time.
    pub first_echo: usize,
}

/// A decade tick: its place on the axis and the label it takes where there
/// is room for it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Decade {
    /// Its place, from 0 at the axis start to 1 at its end.
    pub at: f32,
    /// Its label, such as "10 ms".
    pub label: String,
}

/// One echo, placed on the axis.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct EchoStem {
    /// Its place, from 0 at the axis start to 1 at its end; a time past an
    /// end sits at that end.
    pub at: f32,
    /// Its level, linear, from 0 at the axis to 1 at the plot's top.
    pub level: f32,
    /// True for a later repeat, drawn in `text_dim`.
    pub faded: bool,
    /// True when a handle sits on it: it never merges into the falling
    /// line.
    pub holds_handle: bool,
}

/// The most stems a face draws; the rest are the falling line, so the
/// picture costs the same at every feedback (module-faces.md, Close stems
/// merge): behaviour, not style.
pub const MAX_STEMS: usize = 64;

/// True for a signed taps face, whose stems can hang below its axis.
fn signed(layout: &FaceLayout) -> bool {
    layout.archetype == super::Archetype::Taps(true)
}

/// The y of the axis: the plot's bottom, or its middle on a signed face,
/// at every setting, so the picture does not jump when a level changes
/// sign. The stems stand on it, and its ticks hang under it.
pub fn axis_y(layout: &FaceLayout) -> f32 {
    let share = if signed(layout) { 0.5 } else { 1.0 };
    layout.plot.y + layout.plot.height * share
}

/// The bottom of the plot, under which the labels hang in [`LABEL_BAND`],
/// whichever place the axis has.
fn plot_bottom(layout: &FaceLayout) -> f32 {
    layout.plot.y + layout.plot.height
}

/// Where a level sits on the plot, from 0 at its bottom to 1 at its top:
/// its size above the axis at the bottom, or, on a signed face, above or
/// below the axis at the middle, with 1 at the top and -1 at the bottom.
fn height(layout: &FaceLayout, level: f32) -> f32 {
    if signed(layout) {
        0.5 + 0.5 * level.clamp(-1.0, 1.0)
    } else {
        level.abs()
    }
}

/// A handle's centre on a taps face: at its place on the axes, kept one
/// handle radius inside the plot's part above the axis, so it stays clear
/// of the axis and its ticks and of the plot's top edge. The stems keep
/// their true heights (module-faces.md, Every handle stays inside the
/// plot).
pub fn handle_centre(layout: &FaceLayout, place: HandlePlace) -> Point {
    let at = layout.at(place.x, height(layout, place.y));
    let radius = super::HANDLE_SIZE * 0.5;
    let (top, bottom) = (layout.plot.y + radius, axis_y(layout) - radius);
    Point::new(
        at.x,
        if top <= bottom {
            at.y.clamp(top, bottom)
        } else {
            (top + bottom) * 0.5
        },
    )
}

/// A beat tick's length: half a decade tick's, so the two time marks
/// below the axis differ by their length, and only a decade has a label.
pub const BEAT_TICK: f32 = TAPS.beat_tick;

/// The x of each beat tick drawn: each at least `beat_gap` from the one
/// drawn before it, so the long notes near the axis end do not crowd
/// (module-faces.md, The taps face, Beat ticks).
pub fn beat_ticks(layout: &FaceLayout, beats: &[f32]) -> Vec<f32> {
    let mut drawn: Vec<f32> = Vec::new();
    for &at in beats {
        let x = layout.at(at, 0.0).x;
        if drawn.last().is_none_or(|last| x - last >= TAPS.beat_gap) {
            drawn.push(x);
        }
    }
    drawn
}

/// A rectangle from `x - width / 2` to `x + width / 2`, `from` down to `to`.
fn upright(x: f32, from: f32, to: f32, width: f32, colour: Color) -> Shape {
    let (top, bottom) = (from.min(to), from.max(to));
    Shape::new(
        Rect::new(Point::new(x - width * 0.5, top), Size::new(width, bottom - top)),
        0.0,
        colour,
        Color::TRANSPARENT,
        0.0,
    )
}

/// Which stems are drawn: each holding a handle, and each other whose
/// neighbours on both sides are at least [`FaceTaps::stem_gap`] away, up
/// to [`MAX_STEMS`]. The rest merge into the falling line. The gaps are in
/// world units, so the same stems merge at every zoom.
pub fn drawn_stems(layout: &FaceLayout, stems: &[EchoStem]) -> Vec<bool> {
    let xs: Vec<f32> = stems.iter().map(|stem| layout.at(stem.at, 0.0).x).collect();
    let mut count = 0;
    (0..stems.len())
        .map(|i| {
            let apart = |j: usize| (xs[i] - xs[j]).abs() >= TAPS.stem_gap;
            let alone = (i == 0 || apart(i - 1)) && (i + 1 == stems.len() || apart(i + 1));
            let drawn = stems[i].holds_handle || (alone && count < MAX_STEMS);
            count += usize::from(drawn);
            drawn
        })
        .collect()
}

/// The still picture, into the control buffer: under the stems, the bands,
/// the axis, and its decade ticks; the stems that stay apart, a negative
/// one hollow and below the axis; each run of merged stems as a dashed
/// falling line through their sizes, above the axis, and a cap at the last
/// echo; and over all, the shown handles. At the Reduced step (`full`
/// false) the axis and the first echo, with the All-Pass's stem at 0
/// before it, which shows the sign (rule 7).
pub(crate) fn build(
    layout: &FaceLayout,
    picture: &EchoPicture,
    handles: &[HandlePlace],
    bands: &[[f32; 2]],
    full: bool,
    style: &Style,
    out: &mut super::Picture<'_>,
) {
    let plot = layout.plot;
    let axis = axis_y(layout);
    let shapes = &mut *out.shapes;
    if full {
        super::band_shapes(layout, bands, style, shapes);
    }
    shapes.push(Shape::new(
        Rect::new(
            Point::new(plot.x, axis - LINE.axis_width * 0.5),
            Size::new(plot.width, LINE.axis_width),
        ),
        0.0,
        style.faces.line.axis,
        Color::TRANSPARENT,
        0.0,
    ));
    for decade in picture.decades.iter().filter(|_| full) {
        let x = layout.at(decade.at, 0.0).x;
        shapes.push(upright(
            x,
            axis,
            axis + LINE.tick,
            LINE.tick_width,
            style.surfaces.text_dim,
        ));
    }
    // The beat ticks hang below the axis beside the decade ticks, half as
    // long: every time mark is below the axis and every echo above it, so
    // a tick never reads as an echo, by its side and not its colour.
    for x in beat_ticks(layout, &picture.beats).into_iter().filter(|_| full) {
        shapes.push(upright(
            x,
            axis,
            axis + BEAT_TICK,
            LINE.tick_width,
            style.surfaces.text_dim,
        ));
    }
    let colour = |stem: &EchoStem| {
        if stem.faded {
            style.surfaces.text_dim
        } else {
            style.signal(SignalRole::Audio)
        }
    };
    let drawn = if full {
        drawn_stems(layout, &picture.stems)
    } else {
        (0..picture.stems.len())
            .map(|i| i == 0 || i == picture.first_echo)
            .collect()
    };
    for (stem, _) in picture.stems.iter().zip(&drawn).filter(|(_, drawn)| **drawn) {
        let top = layout.at(stem.at, height(layout, stem.level));
        if stem.level < 0.0 && signed(layout) {
            let width = TAPS.hollow_width;
            shapes.push(Shape::new(
                Rect::new(Point::new(top.x - width * 0.5, axis), Size::new(width, top.y - axis)),
                0.0,
                Color::TRANSPARENT,
                colour(stem),
                TAPS.hollow_edge,
            ));
        } else {
            shapes.push(upright(top.x, axis, top.y, TAPS.stem_width, colour(stem)));
        }
    }
    if full {
        falling_line(layout, picture, &drawn, style, out);
    }
    for (index, place) in handles.iter().enumerate().filter(|(_, place)| full && place.shown) {
        if picture.hollow == Some(index) {
            // A dashed guide in the dim token from the ring down to the
            // axis: the level the next pass comes back at.
            let centre = handle_centre(layout, *place);
            let pieces = [(
                Point::new(centre.x, centre.y + super::HANDLE_SIZE * 0.5),
                Point::new(centre.x, axis),
                true,
            )];
            out.lines.extend(
                super::cut(&pieces, &style.faces.curve.lines.dash, LINE.tick_width)
                    .into_iter()
                    .map(|(from, to)| {
                        Segment::with_width(
                            from,
                            to,
                            style.surfaces.text_dim,
                            layout.area,
                            LINE.tick_width,
                            style.canvas.trace.min_px,
                        )
                    }),
            );
        }
        out.over.extend(handle_mark(layout, picture, index, *place, style));
    }
}

/// Handle `index`'s mark at `place`: the orange disc, or the hollow mark's
/// ring with an empty centre; and the end arrow when its value lies past
/// the axis, on the handle's inner side, pointing out, so it stays inside
/// the plot. The overlay draws the hovered or focused handle's again, on
/// top (module-faces.md, Handles that meet).
pub(crate) fn handle_mark(
    layout: &FaceLayout,
    picture: &EchoPicture,
    index: usize,
    place: HandlePlace,
    style: &Style,
) -> Vec<Shape> {
    let centre = handle_centre(layout, place);
    let side = super::HANDLE_SIZE;
    let rect = Rect::new(
        Point::new(centre.x - side * 0.5, centre.y - side * 0.5),
        Size::new(side, side),
    );
    let mut shapes = vec![if picture.hollow == Some(index) {
        Shape::new(rect, side * 0.5, Color::TRANSPARENT, style.roles.value, TAPS.ring)
    } else {
        Shape::new(
            rect,
            side * 0.5,
            style.roles.value,
            style.canvas.controls.handle_edge,
            style.canvas.controls.handle_edge_width,
        )
    }];
    if let Some(end) = picture.past.get(index).copied().flatten() {
        let direction = match end {
            End::Low => -1.0,
            End::High => 1.0,
        };
        let tip = Point::new(centre.x - direction * (side * 0.5 + LINE.arrow_width), centre.y);
        head(tip, direction, style.roles.value, &mut shapes);
    }
    shapes
}

/// Each run of merged stems as one dashed line through their tops at
/// their sizes, |level|, so it never crosses the axis, in the colour of the
/// run's first stem; and an upright cap at the last merged echo. On the log
/// axis the line is a curve, since each top is at its true place.
fn falling_line(
    layout: &FaceLayout,
    picture: &EchoPicture,
    drawn: &[bool],
    style: &Style,
    out: &mut super::Picture<'_>,
) {
    let top = |stem: &EchoStem| layout.at(stem.at, height(layout, stem.level.abs()));
    let pattern = &style.faces.curve.lines.dash;
    let (width, min_px) = (TAPS.fall_width, style.canvas.trace.min_px);
    let mut last = None;
    let merged: Vec<usize> = (0..picture.stems.len()).filter(|&i| !drawn[i]).collect();
    for run in merged.chunk_by(|a, b| b - a == 1) {
        let stems = run.iter().map(|&i| &picture.stems[i]);
        let colour = if picture.stems[run[0]].faded {
            style.surfaces.text_dim
        } else {
            style.signal(SignalRole::Audio)
        };
        let points: Vec<Point> = stems.map(top).collect();
        let pieces: Vec<(Point, Point, bool)> = points.windows(2).map(|pair| (pair[0], pair[1], true)).collect();
        out.lines.extend(
            super::cut(&pieces, pattern, width)
                .into_iter()
                .map(|(from, to)| Segment::with_width(from, to, colour, layout.area, width, min_px)),
        );
        last = points.last().map(|&at| (at, colour));
    }
    if let Some((at, colour)) = last {
        out.over.push(upright(
            at.x,
            at.y - TAPS.cap * 0.5,
            at.y + TAPS.cap * 0.5,
            width,
            colour,
        ));
    }
}

/// Where a label sits against its anchor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// Its left edge at the anchor: the axis's start label.
    Start,
    /// Centred on the anchor: a decade label.
    Centre,
    /// Its right edge at the anchor: the axis's end label.
    End,
}

/// The labels under the axis, in world units, each with its text and its
/// side: the two end labels, always, and each decade label whose box lies
/// at least [`FaceTaps::label_room`] from the end labels' and from every
/// decade label already kept, left to right (module-faces.md, Decade
/// ticks).
pub fn labels<'a>(layout: &FaceLayout, picture: &'a EchoPicture) -> Vec<(&'a str, Point, Side)> {
    let size = crate::tile_text::LABEL_SIZE;
    let y = plot_bottom(layout) + LINE.tick + size * super::LINE_HEIGHT * 0.5;
    let (left, right) = (layout.plot.x, layout.plot.x + layout.plot.width);
    let width = |text: &str| crate::scene::text_width(text, size);
    let mut kept: Vec<[f32; 2]> = vec![
        [left, left + width(&picture.ends[0])],
        [right - width(&picture.ends[1]), right],
    ];
    let mut labels = vec![
        (picture.ends[0].as_str(), Point::new(left, y), Side::Start),
        (picture.ends[1].as_str(), Point::new(right, y), Side::End),
    ];
    for decade in &picture.decades {
        let x = layout.at(decade.at, 0.0).x;
        let half = width(&decade.label) * 0.5;
        let room = TAPS.label_room;
        let clear = kept
            .iter()
            .all(|&[from, to]| x + half + room <= from || x - half - room >= to);
        if clear {
            kept.push([x - half, x + half]);
            labels.push((decade.label.as_str(), Point::new(x, y), Side::Centre));
        }
    }
    labels
}

#[cfg(test)]
mod tests;
