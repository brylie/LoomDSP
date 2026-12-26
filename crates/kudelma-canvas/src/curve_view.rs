//! The curve widget's picture (panel-widgets.md, Curve): where a curve's
//! points and line lie in its widget, and the shapes and line pieces that
//! draw them. The geometry takes a rectangle, not a tile, so the editor host
//! and pointer code can place a curve anywhere with the same mapping.

mod labels;

use crate::face::handle::{Outline, colour};
use crate::scene::GRID;
use crate::stats::{Counter, count};
use crate::trace::Segment;
use kudelma_style::{SignalRole, Style};
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point, Rect, Size};

pub use labels::label_places;

/// A curve widget on a panel: what stays the same while the panel does.
#[derive(Debug, Clone, PartialEq)]
pub struct CurveView {
    /// Width and height in grid units.
    pub size: (u8, u8),
    /// What `x` means, in plain lowercase words, for hover text and a
    /// screen reader ("time").
    pub x_word: String,
    /// What `y` means, in the same form ("level").
    pub y_word: String,
    /// How many steps a snapped point takes across and up the curve
    /// (panel-widgets.md, Curve, Snap): across follows the bar's beats on
    /// a curve that runs over bars, up stays even.
    pub snap: [u16; 2],
    /// The signal of the output that plays the curve, which colours its
    /// line as that output's cable is coloured, with its points drawn as
    /// handles. `None` draws both in the text colour (panel-widgets.md,
    /// Curve, On a tile).
    pub signal: Option<SignalRole>,
    /// True if the curve draws the expand mark that opens its larger view,
    /// at the right end of its caption row: on a tile, and not in the
    /// larger view itself (panel-widgets.md, Larger view).
    pub expands: bool,
    /// True if the curve draws a faint grid at its quarters, with the
    /// values there and its axis words beside it: in the larger view, where
    /// a player edits with precision (panel-widgets.md, Larger view).
    pub quarters: bool,
}

/// The grid units left of a curve with [`CurveView::quarters`], for its
/// values up the curve ("0.75"), and the rows above and below it, for its
/// axis words, each clear of the curve's focus ring.
pub const AXIS_UNITS: u8 = 3;

/// The places of a curve's quarter grid, each axis, from 0 to 1.
pub const QUARTERS: [f32; 5] = [0.0, 0.25, 0.5, 0.75, 1.0];

/// The words of [`QUARTERS`], as the larger view writes them.
pub const QUARTER_WORDS: [&str; 5] = ["0", "0.25", "0.5", "0.75", "1"];

/// How far a bend of 1 moves the middle of a segment's line, as a share of
/// the segment's height. The line's middle goes in a straight proportion to
/// the bend, so a drag of the middle needs no more of the bend's shape than
/// this. It is `kudelma_dsp::phase::warp::bend_within` at a half, which the
/// app checks (`the_bend_handle_lies_on_the_line_the_module_reads`).
pub const BEND_REACH: f32 = 7.0 / 18.0;

/// What a curve shows now. Both axes run from 0 to 1, with `y` up. The app
/// reads the curve, so the canvas needs no knowledge of how a bend shapes a
/// segment: it draws the line it is given.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CurveData {
    /// The points, left to right, as `[x, y]`.
    pub points: Vec<[f32; 2]>,
    /// The bend of the segment that starts at each point, from -1 to 1, so
    /// a drag on a segment starts from the bend it has. The last point's is
    /// 0.
    pub bends: Vec<f32>,
    /// Each point's kind. A point with none here is a corner.
    pub kinds: Vec<PointKind>,
    /// True while both ends are pinned, so no press moves them.
    pub pinned: bool,
    /// The line through them, each segment sampled along its bend, as
    /// `[x, y]`. Two points at one `x` give an upright piece: a jump.
    pub line: Vec<[f32; 2]>,
    /// What a screen reader and the hover text say of it, in its axis
    /// words: a summary, then its points when there are few.
    pub words: String,
    /// Its markers' flags, in the order the slot declares its markers.
    pub flags: Vec<CurveFlag>,
}

/// How a curve's line passes through a point (panel-widgets.md, Curve,
/// Smooth points).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PointKind {
    /// The line may turn sharply. The point can be made smooth.
    #[default]
    Corner,
    /// The line passes through with one slope.
    Smooth,
    /// An end of a curve that does not repeat: always a corner.
    End,
    /// Beside a jump: always a corner.
    Jump,
}

impl PointKind {
    /// Why the point is always a corner, for the menu, the status line, and a
    /// screen reader. `None` for one that can be smooth.
    pub fn always_corner(self) -> Option<&'static str> {
        match self {
            Self::Corner | Self::Smooth => None,
            Self::End => Some("End point, always a corner."),
            Self::Jump => Some("Beside a jump, always a corner."),
        }
    }
}

/// A marker's flag on a curve (panel-widgets.md, Curve, Markers).
#[derive(Debug, Clone, PartialEq)]
pub struct CurveFlag {
    /// The marker, counted in the order the slot declares its markers: what
    /// an edit that moves it names.
    pub marker: usize,
    /// What its flag says, such as "Loop start".
    pub label: String,
    /// The point it is attached to.
    pub point: usize,
    /// The flag's shape.
    pub shape: FlagShape,
}

/// The shape of a marker's flag: a square for a point the module reads, or
/// a pennant pointing into the span the marker bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlagShape {
    /// A square flag right of the stem.
    Point,
    /// A pennant right of the stem, pointing right: a span's start.
    Starts,
    /// A pennant left of the stem, pointing left: a span's end.
    Ends,
}

/// Where a marker's flag is drawn: its stem, from its point, and the flag
/// at the stem's far end.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlagPlace {
    /// Its flag, counted in `CurveData::flags`.
    pub index: usize,
    /// The stem.
    pub stem: Rect,
    /// The flag's box: the square, or the box round the pennant.
    pub flag: Rect,
    /// Whether the flag is left of its stem, so its label goes left of it.
    pub left: bool,
}

/// A pennant in `place`'s flag box, in `colour`: a band from the stem with
/// a notch `curve_pennant[1]` deep cut into its far end, built from upright
/// strips as the canvas's other slanted marks are.
fn pennant(place: FlagPlace, colour: Color, style: &Style) -> Vec<Shape> {
    let notch = style.canvas.controls.curve_pennant[1].min(place.flag.width);
    let strip = style.canvas.controls.arrow[1] / 2.0;
    let count = (notch / strip).round().max(1.0);
    let step = notch / count;
    let box_ = place.flag;
    let body = box_.width - notch;
    let half = box_.height * 0.5;
    let shape = |x: f32, y: f32, w: f32, h: f32| {
        Shape::new(
            Rect::new(Point::new(x, y), Size::new(w, h)),
            0.0,
            colour,
            Color::TRANSPARENT,
            0.0,
        )
    };
    // The body runs from the stem; the notch is at the end away from it.
    let (body_x, notch_x) = if place.left {
        (box_.x + notch, box_.x)
    } else {
        (box_.x, box_.x + body)
    };
    let mut shapes = vec![shape(body_x, box_.y, body, box_.height)];
    for i in 0..count as usize {
        // How far into the notch this strip's middle is, from 0 at the body.
        let deep = (i as f32 + 0.5) / count;
        let x = if place.left {
            notch_x + notch - (i as f32 + 1.0) * step
        } else {
            notch_x + i as f32 * step
        };
        let prong = half * (1.0 - deep);
        shapes.push(shape(x, box_.y, step, prong));
        shapes.push(shape(x, box_.y + box_.height - prong, step, prong));
    }
    shapes
}

/// Where each of `data`'s flags lies at `layout`, in the order of
/// `data.flags` (panel-widgets.md, Curve, Markers). A flag's foot stands
/// `curve_flag_stem` above its point, or its head as far below it where
/// the box has no room above. A pennant that starts a span is right of its
/// stem and one that ends a span left of it, so the two share one stem
/// back to back; a square is right of its stem. A flag with no room on
/// its side, at the box's edge, goes to the other side. A flag on a side
/// an earlier flag of its point already holds stands one flag's height
/// further out.
/// No flag leaves the curve's box. A flag whose point the curve lacks has
/// no place.
pub fn flag_places(data: &CurveData, layout: &CurveLayout, style: &Style) -> Vec<FlagPlace> {
    let controls = &style.canvas.controls;
    let ([square, high], [pennant, _]) = (controls.curve_flag, controls.curve_pennant);
    let (stem, width) = (controls.curve_flag_stem, controls.curve_flag_stem_width);
    let plot = layout.plot();
    let (right_edge, bottom) = (plot.x + plot.width, plot.y + plot.height);
    let mut places: Vec<(usize, FlagPlace)> = Vec::with_capacity(data.flags.len());
    for (index, flag) in data.flags.iter().enumerate() {
        let Some(&at) = data.points.get(flag.point) else {
            continue;
        };
        let at = layout.to_world(at);
        let side = if flag.shape == FlagShape::Point {
            square
        } else {
            pennant
        };
        // Left for an end, unless the box ends there; right for the rest,
        // unless the box ends there.
        let left = match flag.shape {
            FlagShape::Ends => at.x - side >= plot.x,
            FlagShape::Point | FlagShape::Starts => at.x + side > right_edge,
        };
        let shared = places
            .iter()
            .filter(|(point, place)| *point == flag.point && place.left == left)
            .count() as f32;
        // The flag's foot is `stem` from its point, above it where the box
        // has room, else below it.
        let out = stem + shared * high;
        let above = at.y - out - high >= plot.y;
        let (top, stem_rect) = if above {
            let top = at.y - out - high;
            (
                top,
                Rect::new(Point::new(at.x - width * 0.5, top), Size::new(width, at.y - top)),
            )
        } else {
            let top = (at.y + out).min(bottom - high);
            let end = top + high;
            (
                top,
                Rect::new(
                    Point::new(at.x - width * 0.5, at.y),
                    Size::new(width, (end - at.y).max(0.0)),
                ),
            )
        };
        let x = if left { at.x - side } else { at.x };
        places.push((
            flag.point,
            FlagPlace {
                index,
                stem: stem_rect,
                flag: Rect::new(
                    Point::new(x.clamp(plot.x, (right_edge - side).max(plot.x)), top),
                    Size::new(side, high),
                ),
                left,
            },
        ));
    }
    places.into_iter().map(|(_, place)| place).collect()
}

impl CurveView {
    /// The colour of the curve's line: its output's signal colour, or the
    /// text colour.
    pub(crate) fn line_colour(&self, style: &Style) -> Color {
        self.signal.map_or(style.surfaces.text, |role| style.signal(role))
    }

    /// The mark of point `point` of `data` at `centre`: a circle when it is
    /// smooth, and a square for a corner, in the line's colour with a gap
    /// round it; in the value colour while it is `lit` (module-faces.md, The
    /// look of a handle). A pinned end is no handle, so it is dim and has no
    /// gap.
    pub(crate) fn point_mark(
        &self,
        data: &CurveData,
        point: usize,
        centre: Point,
        lit: bool,
        style: &Style,
    ) -> Vec<Shape> {
        let outline = point_outline(centre, data.is_smooth(point), style);
        if data.is_pinned(point) {
            let dim = style.surfaces.text_dim;
            return vec![Shape::new(outline.rect, outline.radius, dim, dim, 0.0)];
        }
        outline
            .mark(colour(lit, self.line_colour(style), style), style.surfaces.well, style)
            .to_vec()
    }
}

impl CurveData {
    /// True for an end that is pinned.
    pub fn is_pinned(&self, point: usize) -> bool {
        self.pinned && (point == 0 || point + 1 == self.points.len())
    }

    /// "Pinned at 0. Unpin from the menu.": what the hover text and a screen
    /// reader say of an end that is pinned, so nobody needs its colour to
    /// know it (panel-widgets.md, Curve, Pinned ends). `None` for any
    /// other point.
    pub fn pinned_words(&self, point: usize) -> Option<String> {
        let [_, y] = self.points.get(point).filter(|_| self.is_pinned(point))?;
        // A file may hold -0.0, which would read as "-0".
        Some(format!("Pinned at {}. Unpin from the menu.", y + 0.0))
    }

    /// True for a smooth point.
    pub fn is_smooth(&self, point: usize) -> bool {
        self.kinds.get(point) == Some(&PointKind::Smooth)
    }

    /// True if a smooth point at either end shapes `section`.
    pub fn is_shaped(&self, section: usize) -> bool {
        self.is_smooth(section) || self.is_smooth(section + 1)
    }

    /// True if a bend changes the shape of `section`: not a jump, not a
    /// section with both ends at one height, and not one with a smooth end.
    pub fn bends_at(&self, section: usize) -> bool {
        if self.is_shaped(section) {
            return false;
        }
        match (self.points.get(section), self.points.get(section + 1)) {
            (Some(from), Some(to)) => from[0] < to[0] && from[1] != to[1],
            _ => false,
        }
    }

    /// The middle of `section`'s line, `[x, y]`, where its bend puts it.
    /// `None` for a section that a bend does not change.
    pub fn bend_middle(&self, section: usize) -> Option<[f32; 2]> {
        if !self.bends_at(section) {
            return None;
        }
        let ([x0, y0], [x1, y1]) = (self.points[section], self.points[section + 1]);
        let bend = self.bends.get(section)?.clamp(-1.0, 1.0);
        // A positive bend lies above the straight line, rising or falling.
        Some([(x0 + x1) * 0.5, (y0 + y1) * 0.5 + (y1 - y0).abs() * bend * BEND_REACH])
    }

    /// The places of the drawn line along `section`, from one point to the
    /// next. Empty for a section the curve lacks.
    pub(crate) fn section_line(&self, section: usize) -> &[[f32; 2]] {
        let (Some(from), Some(to)) = (self.points.get(section), self.points.get(section + 1)) else {
            return &[];
        };
        let start = self.line.iter().position(|at| at == from).unwrap_or(0);
        let rest = &self.line[start.min(self.line.len())..];
        let end = rest.iter().position(|at| at == to).map_or(rest.len(), |end| end + 1);
        &rest[..end]
    }

    /// The height of the drawn line at `x`, from 0 to 1 across: where a
    /// live position line meets it. At a jump it gives the height after
    /// the jump, as the module reads it. `None` for a curve with no line.
    pub fn height_at(&self, x: f32) -> Option<f32> {
        let x = x.clamp(0.0, 1.0);
        let pieces = self.line.windows(2);
        let found = pieces
            .rev()
            .find(|piece| piece[0][0] <= x && x <= piece[1][0] && piece[1][0] > piece[0][0])
            .map(|piece| {
                let t = (x - piece[0][0]) / (piece[1][0] - piece[0][0]);
                piece[0][1] + (piece[1][1] - piece[0][1]) * t
            });
        found.or_else(|| self.line.last().map(|end| end[1]))
    }
}

/// Where a curve lies in its widget's rectangle: the plot, a box above the
/// caption row, and the area inside it where `x` and `y` from 0 to 1 fall,
/// inset by half a point and a preview's margin, so a point at an edge is
/// drawn whole and clear of the box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurveLayout {
    plot: Rect,
    area: Rect,
    /// The square the expand mark is drawn in, at the right end of the
    /// caption row, outside the box. `None` with no caption row.
    expand: Option<Rect>,
}

impl CurveLayout {
    /// The layout of a curve widget at `rect`, in world units.
    pub fn new(rect: Rect, style: &Style) -> Self {
        let [side, top] = style.canvas.controls.plot_inset;
        let plot = Rect::new(
            Point::new(rect.x + side, rect.y + top),
            Size::new(
                (rect.width - 2.0 * side).max(0.0),
                (rect.height - GRID - top - side).max(0.0),
            ),
        );
        // The mark's right edge lines up with the box's, in the middle of
        // the caption row, so no point or flag can sit on it.
        let mark = style.canvas.controls.curve_expand;
        let expand = Rect::new(
            Point::new(
                plot.x + plot.width - mark,
                rect.y + rect.height - GRID * 0.5 - mark * 0.5,
            ),
            Size::new(mark, mark),
        );
        Self {
            expand: Some(expand),
            ..Self::in_plot(plot, style)
        }
    }

    /// The layout of a curve that fills `plot`, with no caption row: the
    /// form a larger view takes.
    pub fn in_plot(plot: Rect, style: &Style) -> Self {
        let controls = &style.canvas.controls;
        let inset = (controls.curve_point * 0.5 + controls.edge + controls.preview_inset)
            .min(plot.width * 0.5)
            .min(plot.height * 0.5);
        let area = Rect::new(
            Point::new(plot.x + inset, plot.y + inset),
            Size::new(plot.width - 2.0 * inset, plot.height - 2.0 * inset),
        );
        Self {
            plot,
            area,
            expand: None,
        }
    }

    /// The square the expand mark is drawn in, if the layout has a caption
    /// row for it.
    pub fn expand(&self) -> Option<Rect> {
        self.expand
    }

    /// The square round the expand mark that takes a press, of side
    /// `target`, centred on the mark.
    pub fn expand_target(&self, target: f32) -> Option<Rect> {
        self.expand.map(|mark| {
            let centre = mark.center();
            Rect::new(
                Point::new(centre.x - target * 0.5, centre.y - target * 0.5),
                Size::new(target, target),
            )
        })
    }

    /// True while the points lie far enough apart across, on average, for
    /// their marks to show and not merge.
    pub(crate) fn shows_points(&self, data: &CurveData, style: &Style) -> bool {
        let gaps = data.points.len().saturating_sub(1).max(1) as f32;
        self.area.width / gaps >= style.canvas.controls.curve_point_room
    }

    /// The box the curve draws in.
    pub fn plot(&self) -> Rect {
        self.plot
    }

    /// The area inside the box where `x` and `y` run from 0 to 1.
    pub fn area(&self) -> Rect {
        self.area
    }

    /// The world point of curve place `at`, `[x, y]` from 0 to 1.
    pub fn to_world(&self, at: [f32; 2]) -> Point {
        Point::new(
            self.area.x + self.area.width * at[0],
            self.area.y + self.area.height * (1.0 - at[1]),
        )
    }

    /// The curve place of world point `point`, held to 0 to 1 on each axis.
    pub fn to_curve(&self, point: Point) -> [f32; 2] {
        let along = |offset: f32, length: f32| {
            if length > 0.0 {
                (offset / length).clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        [
            along(point.x - self.area.x, self.area.width),
            1.0 - along(point.y - self.area.y, self.area.height),
        ]
    }
}

/// One curve's picture: its box and its points as shapes, its line as
/// pieces drawn like a scope trace, so the line stays smooth at every zoom.
#[derive(Debug, Clone, Default)]
pub(crate) struct CurvePicture {
    /// The box, under the line.
    pub shapes: Vec<Shape>,
    /// The line through the points.
    pub lines: Vec<Segment>,
    /// A dot or a handle on each point, then each marker's flag: drawn
    /// over the line, so the line never cuts a point a player drags.
    pub over: Vec<Shape>,
}

impl CurvePicture {
    /// How many shapes and pieces it holds: what the frame budget counts.
    pub fn len(&self) -> usize {
        self.shapes.len() + self.lines.len() + self.over.len()
    }
}

/// The picture of `data` at `layout`: a box as a display's, the line in
/// text colour, and a mark of the same colour on each point, while the
/// points lie at least `curve_point_room` apart across on average. Closer,
/// the dots would merge, and the line shows alone.
pub(crate) fn curve_picture(data: &CurveData, view: &CurveView, layout: &CurveLayout, style: &Style) -> CurvePicture {
    count(Counter::DataBuilds);
    let controls = &style.canvas.controls;
    let plot = layout.plot();
    let shapes = vec![crate::controls::sunk(plot, controls.display_radius, style)];
    let colour = view.line_colour(style);
    let (width, min_px) = (controls.curve_line, style.canvas.trace.min_px);
    // The quarter grid goes under the line, in the faces' grid colour.
    let mut lines: Vec<Segment> = if view.quarters {
        let grid = (style.faces.grid, style.faces.grid_width);
        QUARTERS[1..4]
            .iter()
            .flat_map(|&q| {
                [
                    (layout.to_world([q, 0.0]), layout.to_world([q, 1.0])),
                    (layout.to_world([0.0, q]), layout.to_world([1.0, q])),
                ]
            })
            .map(|(from, to)| Segment::with_width(from, to, grid.0, plot, grid.1, min_px))
            .collect()
    } else {
        Vec::new()
    };
    lines.extend(data.line.windows(2).map(|pair| {
        let (from, to) = (layout.to_world(pair[0]), layout.to_world(pair[1]));
        Segment::with_width(from, to, colour, plot, width, min_px)
    }));
    if let Some(mark) = layout.expand().filter(|_| view.expands) {
        lines.extend(expand_mark(mark, style));
    }
    // On a tile the line shows alone, and the overlay draws the points while a
    // player is in the picture. The larger view is open to edit, so its points
    // always show.
    let roomy = view.quarters && layout.shows_points(data, style);
    let mut over: Vec<Shape> = data
        .points
        .iter()
        .enumerate()
        .filter(|_| roomy)
        .flat_map(|(point, &at)| view.point_mark(data, point, layout.to_world(at), false, style))
        .collect();
    // Each marker's flag on its stem, in the dim text colour, over the line.
    let dim = style.surfaces.text_dim;
    for place in flag_places(data, layout, style) {
        let flag = &data.flags[place.index];
        over.push(Shape::new(place.stem, 0.0, dim, dim, 0.0));
        match flag.shape {
            FlagShape::Point => over.push(Shape::new(place.flag, 0.0, dim, dim, 0.0)),
            FlagShape::Starts | FlagShape::Ends => over.extend(pennant(place, dim, style)),
        }
    }
    CurvePicture { shapes, lines, over }
}

/// The shape of a point at `centre`: a square for a corner of the line, and a
/// circle for a `smooth` point.
pub(crate) fn point_outline(centre: Point, smooth: bool, style: &Style) -> Outline {
    let side = style.canvas.controls.curve_point;
    Outline::centred(centre, [side; 2], if smooth { side * 0.5 } else { 0.0 })
}

/// The expand mark in square `mark`: two arrows from the middle out to
/// opposite corners, top right and bottom left, in `surfaces.text_dim`
/// (panel-widgets.md, Larger view). Each arrow is its shaft and the two
/// strokes of its head along the square's edges.
pub(crate) fn expand_mark(mark: Rect, style: &Style) -> Vec<Segment> {
    let controls = &style.canvas.controls;
    let (width, min_px) = (controls.curve_expand_width, style.canvas.trace.min_px);
    let colour = style.surfaces.text_dim;
    let at = |x: f32, y: f32| Point::new(mark.x + mark.width * x, mark.y + mark.height * y);
    // The strokes may reach half their width past the square.
    let clip = Rect::new(
        Point::new(mark.x - width, mark.y - width),
        Size::new(mark.width + 2.0 * width, mark.height + 2.0 * width),
    );
    // Along each arrow: its shaft from inside, then its head's two strokes,
    // which meet at the corner.
    const ARROWS: [[[f32; 2]; 4]; 2] = [
        [[0.6, 0.4], [1.0, 0.0], [0.6, 0.0], [1.0, 0.4]],
        [[0.4, 0.6], [0.0, 1.0], [0.4, 1.0], [0.0, 0.6]],
    ];
    ARROWS
        .iter()
        .flat_map(|[inner, corner, head_a, head_b]| {
            let corner = at(corner[0], corner[1]);
            [
                (at(inner[0], inner[1]), corner),
                (at(head_a[0], head_a[1]), corner),
                (at(head_b[0], head_b[1]), corner),
            ]
        })
        .map(|(from, to)| Segment::with_width(from, to, colour, clip, width, min_px))
        .collect()
}

#[cfg(test)]
mod tests;
