//! A transfer face: what comes in across and what leaves up, the static
//! curve the parameters set, and its handles. In its level form a white dot
//! stands where the input lands now; in its signal form the part of the
//! curve the sound uses now is white (module-faces.md, The level form, The
//! signal form). The app lays the curve out and gives
//! its points as the face's one curve; the live marks are drawn by the
//! overlay, so a playing signal builds no tile again.

use super::{FaceLayout, FaceValue, Picture};
use crate::trace::Segment;
use kudelma_style::{DARK, SignalRole, Style};
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point, Rect, Size};

/// What a transfer face draws beyond its curve.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TransferPicture {
    /// The curve at the values the module plays now, while a parameter is
    /// modulated, on the same axes: drawn dashed over the solid line. Empty
    /// draws none.
    pub live: Vec<[f32; 2]>,
    /// True when the face draws the 1:1 line, which a curve of the level
    /// that leaves bends away from; a curve of the gain has none.
    pub unity: bool,
    /// The axis's two ends, low then high, written under them: "−60 dB"
    /// and "0 dB" (module-faces.md, The level form).
    pub ends: [String; 2],
    /// What the axis across reads, written under its middle where it is
    /// not the input: "Sidechain". Empty for none.
    pub across: String,
    /// The place of 0 on both axes, from 0 to 1, where a faint line runs
    /// across and one up: a signal swings both ways from it. `None` for a
    /// level.
    pub zero: Option<f32>,
    /// A cross on the curve, from 0 to 1 on the axes: the point the signal
    /// rests on, which Bias moves. `None` for none.
    pub cross: Option<[f32; 2]>,
    /// The cross at the values the module plays now, while `live` is drawn.
    /// `None` for none.
    pub live_cross: Option<[f32; 2]>,
    /// The words beside the plot, one fact a line: the handles' values in
    /// their knobs' words, and the signal form's curve (module-faces.md,
    /// rule G8 on a transfer face). Empty for none.
    pub lines: Vec<String>,
}

impl TransferPicture {
    /// The curve the sound uses now: the live one while it is drawn, else
    /// `set`, the curve at the knobs' values.
    fn now<'a>(&'a self, set: &'a [super::FaceCurve]) -> Vec<&'a [[f32; 2]]> {
        if self.live.is_empty() {
            set.iter().map(|curve| curve.points.as_slice()).collect()
        } else {
            vec![self.live.as_slice()]
        }
    }

    /// The cross now: on the live curve while it is drawn, else at the
    /// knobs' values (module-faces.md, The signal form).
    fn cross_now(&self) -> Option<[f32; 2]> {
        if self.live.is_empty() {
            self.cross
        } else {
            self.live_cross
        }
    }
}

/// Where the input lands now, which the overlay draws.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TransferLive {
    /// The dot, `[x, y]` on the axes from 0 to 1: the input level across,
    /// the level that leaves up. `None` while the input is below the axis.
    pub dot: Option<[f32; 2]>,
    /// The two ends, across, of the part of the curve the sound uses now,
    /// from 0 to 1, in the signal form. `None` with no sound.
    pub reach: Option<[f32; 2]>,
}

/// The still picture: the 1:1 diagonal in the grid colour where it has
/// one, so the bend reads against it; the curve in the audio colour; the modulated curve
/// dashed; and the handles over them at the Full step.
pub(crate) fn build(
    layout: &FaceLayout,
    value: &FaceValue,
    picture: &TransferPicture,
    full: bool,
    style: &Style,
    out: &mut Picture<'_>,
) {
    let min_px = style.canvas.trace.min_px;
    if picture.unity {
        out.lines.push(Segment::with_width(
            layout.at(0.0, 0.0),
            layout.at(1.0, 1.0),
            style.faces.grid,
            layout.area,
            style.faces.grid_width,
            min_px,
        ));
    }
    if let Some(zero) = picture.zero {
        for (from, to) in [([0.0, zero], [1.0, zero]), ([zero, 0.0], [zero, 1.0])] {
            out.lines.push(Segment::with_width(
                layout.at(from[0], from[1]),
                layout.at(to[0], to[1]),
                style.faces.grid,
                layout.area,
                style.faces.grid_width,
                min_px,
            ));
        }
    }
    let (colour, line) = (style.signal(SignalRole::Audio), style.faces.curve.width);
    for curve in &value.curves {
        let points: Vec<Point> = curve.points.iter().map(|&[x, y]| layout.at(x, y)).collect();
        let pieces = turn_pieces(&points, style.faces.curve.turn_gap);
        for piece in &pieces {
            match *piece {
                Piece::Line(from, to) => {
                    out.lines
                        .push(Segment::with_width(from, to, colour, layout.area, line, min_px))
                }
                Piece::Band(rect) => out.shapes.push(band(rect, style.turn_band())),
            }
        }
    }
    if !picture.live.is_empty() {
        let points: Vec<Point> = picture.live.iter().map(|&[x, y]| layout.at(x, y)).collect();
        let controls = &style.canvas.controls;
        let (colour, width) = (style.roles.assignment, controls.live_shape_line);
        out.lines.extend(
            crate::controls::live_dashes(&points, style)
                .into_iter()
                .map(|(from, to)| Segment::with_width(from, to, colour, layout.area, width, min_px)),
        );
    }
    if full {
        if let Some([x, y]) = picture.cross_now() {
            out.over.extend(cross(layout.at(x, y), style));
        }
        out.over.extend(super::handle_marks(layout, value, style));
    }
}

/// A cross as wide as a handle, in the value colour, centred on `at`.
fn cross(at: Point, style: &Style) -> [Shape; 2] {
    let (long, thin) = (super::HANDLE_SIZE, style.faces.curve.width);
    [[long, thin], [thin, long]].map(|[width, height]| {
        Shape::new(
            Rect::new(
                Point::new(at.x - width * 0.5, at.y - height * 0.5),
                Size::new(width, height),
            ),
            0.0,
            style.roles.value,
            Color::TRANSPARENT,
            0.0,
        )
    })
}

/// A stretch of a drawn curve: a line between two points, or a band over
/// turns that come closer than the turn gap.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Piece {
    /// A line from the first point to the second.
    Line(Point, Point),
    /// The box from the stretch's lowest to its highest value, over its
    /// width.
    Band(Rect),
}

/// `points` cut into lines and bands: where the curve turns, from rising
/// to falling or back, and two turns stand closer across than `gap`, the
/// stretch from the first such turn to the last is one band, as close
/// stems merge (module-faces.md, The signal form). Lines that close would
/// alias into a ragged block that says nothing of the sound.
pub(crate) fn turn_pieces(points: &[Point], gap: f32) -> Vec<Piece> {
    let turns = turns_of(points);
    let mut dense: Vec<(usize, usize)> = Vec::new();
    for pair in turns.windows(2) {
        if points[pair[1]].x - points[pair[0]].x >= gap {
            continue;
        }
        match dense.last_mut() {
            Some((_, end)) if *end == pair[0] => *end = pair[1],
            _ => dense.push((pair[0], pair[1])),
        }
    }
    let mut pieces = Vec::new();
    let mut at = 0;
    for &(start, end) in &dense {
        pieces.extend(points[at..=start].windows(2).map(|pair| Piece::Line(pair[0], pair[1])));
        pieces.push(Piece::Band(span_of(&points[start..=end])));
        at = end;
    }
    if !points.is_empty() {
        pieces.extend(points[at..].windows(2).map(|pair| Piece::Line(pair[0], pair[1])));
    }
    pieces
}

/// The indices where a curve turns: a point whose step in from the left
/// rises and whose step out falls, or the other way round. Flat steps
/// keep the way it went before them.
fn turns_of(points: &[Point]) -> Vec<usize> {
    let mut turns = Vec::new();
    let mut rising: Option<bool> = None;
    for (index, pair) in points.windows(2).enumerate() {
        let step = pair[1].y - pair[0].y;
        if step == 0.0 {
            continue;
        }
        let up = step > 0.0;
        if rising.is_some_and(|was| was != up) {
            turns.push(index);
        }
        rising = Some(up);
    }
    turns
}

/// The box round `points`.
fn span_of(points: &[Point]) -> Rect {
    let (mut low, mut high) = (Point::new(f32::MAX, f32::MAX), Point::new(f32::MIN, f32::MIN));
    for point in points {
        low = Point::new(low.x.min(point.x), low.y.min(point.y));
        high = Point::new(high.x.max(point.x), high.y.max(point.y));
    }
    Rect::new(low, Size::new(high.x - low.x, high.y - low.y))
}

/// A band of turns as a shape: filled with `colour`, with clean edges and
/// nothing drawn inside it.
fn band(rect: Rect, colour: Color) -> Shape {
    Shape::new(rect, 0.0, colour, Color::TRANSPARENT, 0.0)
}

/// The part of a curve between two places across, `[from, to]`, cut where
/// it crosses them.
fn between(points: &[[f32; 2]], [from, to]: [f32; 2]) -> Vec<[f32; 2]> {
    let mut part = Vec::new();
    for pair in points.windows(2) {
        let ([ax, ay], [bx, by]) = (pair[0], pair[1]);
        if bx <= from || ax >= to || bx <= ax {
            continue;
        }
        let at = |x: f32| [x, ay + (by - ay) * (x - ax) / (bx - ax)];
        if part.is_empty() {
            part.push(at(ax.max(from)));
        }
        part.push(at(bx.min(to)));
    }
    part
}

/// The signal form's live marks: the part of the curve the sound uses, in
/// white over the line, and its span on the plot's floor. While a setting
/// is modulated that is the live curve, the one the sound plays. The handles are
/// drawn over it again, so the white never hides one.
pub(crate) fn reach_marks(
    layout: &FaceLayout,
    value: &FaceValue,
    ends: [f32; 2],
    full: bool,
    style: &Style,
) -> Vec<Shape> {
    let width = style.faces.curve.width;
    let super::FacePicture::Transfer(picture) = &value.picture else {
        return Vec::new();
    };
    let mut shapes: Vec<Shape> = picture
        .now(&value.curves)
        .into_iter()
        .flat_map(|curve| {
            let points: Vec<Point> = between(curve, ends).into_iter().map(|[x, y]| layout.at(x, y)).collect();
            turn_pieces(&points, style.faces.curve.turn_gap)
                .into_iter()
                .map(|piece| match piece {
                    Piece::Line(from, to) => super::capsule(from, to, width, style.faces.now),
                    Piece::Band(rect) => band(rect, style.turn_band_now()),
                })
                .collect::<Vec<_>>()
        })
        .collect();
    let [from, to] = ends.map(|x| layout.at(x, 0.0));
    shapes.push(super::capsule(from, to, width, style.faces.now));
    if full {
        if let Some([x, y]) = picture.cross_now() {
            shapes.extend(cross(layout.at(x, y), style));
        }
        shapes.extend(super::handle_marks(layout, value, style));
    }
    shapes
}

/// The live mark: a white dot where the input lands, ringed in the well's
/// colour so it reads over the line, as a contour's voice dot.
pub(crate) fn marks(layout: &FaceLayout, live: &TransferLive, style: &Style) -> Vec<Shape> {
    let Some([x, y]) = live.dot else {
        return Vec::new();
    };
    let size = style.faces.contour.dot;
    let centre = layout.at(x, y);
    vec![Shape::new(
        Rect::new(
            Point::new(centre.x - size * 0.5, centre.y - size * 0.5),
            Size::new(size, size),
        ),
        size * 0.5,
        style.faces.now,
        style.surfaces.face_well,
        style.faces.contour.dot_edge,
    )]
}

/// The row under a transfer plot for its axis's labels: half a handle,
/// since a handle on the floor hangs half below it, the gap two handles
/// keep, `faces.handle.apart` (4 px), then a line of `SMALL` text. So a
/// label never meets a handle at -60 dB (module-faces.md, The level form).
pub const LABEL_BAND: f32 =
    super::HANDLE_SIZE * 0.5 + DARK.faces.handle.apart + crate::tile_text::LABEL_SIZE * super::LINE_HEIGHT;

/// The words beside the plot, each with its anchor at its left end and the
/// middle of its line, in world units, top-aligned with the plot, one
/// `faces.curve.words_line` apart. A line that would pass the column's
/// foot is left out, so words never overlap the well's edge.
pub fn word_lines<'a>(layout: &FaceLayout, picture: &'a TransferPicture) -> Vec<(&'a str, Point)> {
    let Some(column) = layout.words else {
        return Vec::new();
    };
    let step = DARK.faces.curve.words_line;
    picture
        .lines
        .iter()
        .enumerate()
        .map(|(n, line)| (line.as_str(), column.y + (n as f32 + 0.5) * step))
        .take_while(|&(_, y)| y + step * 0.5 <= column.y + column.height + 0.5)
        .map(|(line, y)| (line, Point::new(column.x, y)))
        .collect()
}

/// The labels round the plot's foot, each with its text, its anchor in
/// world units, and its side: the axis's two ends under its corners, and
/// what the axis reads under its middle where the picture names it. With
/// a name, the ends move out beside the corners where the margins hold
/// them, so the name has the room under the plot; where they do not, the
/// name is left out unless it clears the ends by `faces.taps.label_room`
/// (module-faces.md, The level form).
pub fn labels<'a>(layout: &FaceLayout, picture: &'a TransferPicture) -> Vec<(&'a str, Point, super::taps::Side)> {
    use super::taps::Side;
    let size = crate::tile_text::LABEL_SIZE;
    let tick = DARK.faces.line.tick;
    let plot = layout.plot;
    let (left, right, bottom) = (plot.x, plot.x + plot.width, plot.y + plot.height);
    let under = bottom + LABEL_BAND - size * super::LINE_HEIGHT * 0.5;
    let width = |text: &str| crate::scene::text_width(text, size);
    if picture.ends.iter().all(String::is_empty) {
        return Vec::new();
    }
    let [low, high] = [picture.ends[0].as_str(), picture.ends[1].as_str()];
    let across = picture.across.as_str();
    let beside = !across.is_empty()
        && left - layout.area.x >= width(low) + tick
        && layout.area.x + layout.area.width - right >= width(high) + tick;
    if beside {
        let level = bottom - size * super::LINE_HEIGHT * 0.5;
        return vec![
            (low, Point::new(left - tick, level), Side::End),
            (high, Point::new(right + tick, level), Side::Start),
            (across, Point::new(plot.center_x(), under), Side::Centre),
        ];
    }
    let mut labels = vec![
        (low, Point::new(left, under), Side::Start),
        (high, Point::new(right, under), Side::End),
    ];
    let half = width(across) * 0.5;
    let room = DARK.faces.taps.label_room;
    let clear =
        plot.center_x() - half - room >= left + width(low) && plot.center_x() + half + room <= right - width(high);
    if !across.is_empty() && clear {
        labels.push((across, Point::new(plot.center_x(), under), Side::Centre));
    }
    labels
}

#[cfg(test)]
mod tests;
