//! The one look of a handle on a face (module-faces.md, The look of a
//! handle): a solid shape in the value colour, a gap in the well's colour
//! that keeps it clear of what it stands on, and a glow while the pointer is
//! over it or drags it. Every face draws its handles through here, and so
//! does a curve for the points a player drags.

use super::{FaceLayout, FacePicture, FaceValue, HandlePlace, Lift, wave::WaveMark};
use kudelma_style::{DARK, Style};
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point, Rect, Size};

/// A handle's shape: its solid part, without the gap.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Outline {
    pub rect: Rect,
    /// Its corners' radius: half its side for a dot.
    pub radius: f32,
}

impl Outline {
    /// A dot that fills `rect`.
    pub fn dot(rect: Rect) -> Self {
        Self {
            rect,
            radius: rect.width * 0.5,
        }
    }

    /// A box of `size` round `centre`.
    pub fn centred(centre: Point, [wide, high]: [f32; 2], radius: f32) -> Self {
        Self {
            rect: Rect::new(
                Point::new(centre.x - wide * 0.5, centre.y - high * 0.5),
                Size::new(wide, high),
            ),
            radius,
        }
    }

    /// A band `width` wide in `colour`, from `from` outside the shape
    /// outwards.
    fn band(self, from: f32, width: f32, colour: Color) -> Shape {
        let reach = from + width;
        // A square corner stays square, as a corner point's.
        let radius = if self.radius > 0.0 { self.radius + reach } else { 0.0 };
        Shape::new(self.rect.expand(reach), radius, Color::TRANSPARENT, colour, width)
    }

    /// The gap alone, round a handle with an empty centre.
    pub fn gap(self, well: Color, style: &Style) -> Shape {
        self.band(0.0, style.faces.handle.gap, well)
    }

    /// The handle: its gap in the colour `well`, then its solid part.
    pub fn mark(self, well: Color, style: &Style) -> [Shape; 2] {
        let gap = style.faces.handle.gap;
        let radius = if self.radius > 0.0 { self.radius + gap } else { 0.0 };
        [
            // Filled under the solid part, so no line shows through the seam.
            Shape::new(self.rect.expand(gap), radius, well, Color::TRANSPARENT, 0.0),
            Shape::new(self.rect, self.radius, style.roles.value, Color::TRANSPARENT, 0.0),
        ]
    }

    /// The outline of its focus ring, `reach` outside it: a circle round a
    /// dot, a rounded box round a bar.
    pub fn ring(self, reach: f32) -> Self {
        Self {
            rect: self.rect.expand(reach),
            radius: self.radius + reach,
        }
    }

    /// The glow of a handle under the pointer: a soft band outside its gap,
    /// so it needs no mark drawn over it again.
    pub fn glow(self, style: &Style) -> Shape {
        let handle = &style.faces.handle;
        self.band(handle.gap, handle.glow, style.handle_glow())
    }
}

/// The side an upright handle stands on for the point it moves: over it, or
/// under it where the plot has no room for a whole lift above. On a plot too
/// low for either, the side with more room. Every other lift is itself.
pub(crate) fn side(point: Point, plot: Rect, lift: Lift) -> Lift {
    if lift != Lift::Upright {
        return lift;
    }
    let (above, below) = (point.y - plot.y, plot.y + plot.height - point.y);
    if above >= DARK.faces.handle.lift.min(below) {
        Lift::Above
    } else {
        Lift::Below
    }
}

/// Where a lifted handle's centre is, for the point it moves.
///
/// - The swing stands straight over it. Within two lifts of the plot's top,
///   the dot swings to the right round its point, at the same distance,
///   until it stands beside a point at the top. It never changes sides, and
///   it moves no faster than the point does, so a drag at a limit cannot make
///   it jump. In the plot's top right corner it comes nearer to its point
///   instead of leaving the plot.
/// - The others stand straight over it or under it, and come nearer to it at
///   the plot's edge.
pub(crate) fn lifted(point: Point, plot: Rect, way: Lift) -> Point {
    let lift = DARK.faces.handle.lift;
    match side(point, plot, way) {
        way @ (Lift::Below | Lift::BelowTwice) => {
            let drop = if way == Lift::BelowTwice { 2.0 * lift } else { lift };
            let bottom = (plot.y + plot.height).max(point.y);
            Point::new(point.x, (point.y + drop).min(bottom))
        }
        Lift::Above => Point::new(point.x, (point.y - lift).max(plot.y.min(point.y))),
        Lift::Swing | Lift::Upright => {
            let room = ((point.y - plot.y) / (2.0 * lift)).clamp(0.0, 1.0);
            let (across, up) = ((1.0 - room) * std::f32::consts::FRAC_PI_2).sin_cos();
            let right = (plot.x + plot.width).max(point.x);
            Point::new((point.x + lift * across).min(right), point.y - lift * up)
        }
    }
}

/// Stands the dots of `handles` apart where two would touch: the earlier one
/// keeps its point, and the later one hangs below its own, one lift off, or
/// two where one is taken. With no room below it swings
/// (module-faces.md, The look of a handle, Handles that would touch). The
/// handle `bar`, a level, never leaves its point. A dot that finds no clear
/// place stays on its point.
pub fn stand_apart(handles: &mut [HandlePlace], bar: Option<usize>, layout: &FaceLayout) {
    let clear = DARK.faces.handle.size + DARK.faces.handle.gap;
    let mut taken: Vec<Point> = Vec::with_capacity(handles.len());
    for (index, handle) in handles.iter_mut().enumerate().filter(|(_, handle)| handle.shown) {
        let ways = [None, Some(Lift::Below), Some(Lift::BelowTwice), Some(Lift::Swing)];
        let free = ways.into_iter().find(|&lifted| {
            let centre = layout.handle_centre(HandlePlace { lifted, ..*handle });
            taken.iter().all(|other| other.distance(centre) >= clear)
        });
        if bar != Some(index) {
            handle.lifted = free.flatten();
        }
        taken.push(layout.handle_centre(*handle));
    }
}

/// Handle `index`'s shape at `place`: a short bar for one that moves one way
/// on a contour, a wave, a taps face, a stems face, or a hi-hat's top plate,
/// else a dot.
pub(crate) fn outline(
    layout: &FaceLayout,
    value: &FaceValue,
    index: usize,
    place: HandlePlace,
    style: &Style,
) -> Outline {
    let [long, short] = style.faces.handle.bar;
    let size = match &value.picture {
        FacePicture::Contour(picture) if picture.bar == Some(index) => [long, short],
        FacePicture::Body(picture) if matches!(picture.shape, crate::face::body::BodyShape::Plates { .. }) => {
            [long, short]
        }
        FacePicture::StateSpace(picture) if picture.bars.get(index) == Some(&true) => [long, short],
        FacePicture::Sweep(_) => [long, short],
        FacePicture::Wave(picture) => match picture.marks.get(index).copied().unwrap_or_default() {
            WaveMark::Level => [long, short],
            WaveMark::Sideways => [short, long],
            WaveMark::Both => return Outline::dot(layout.handle_rect(place)),
        },
        FacePicture::Taps(picture) => return super::taps::handle_shape(layout, picture, index, place, style),
        FacePicture::Stems(_) => [long, short],
        _ => return Outline::dot(layout.handle_rect(place)),
    };
    Outline::centred(layout.handle_centre(place), size, style.canvas.controls.handle_radius)
}

/// The thin line from a lifted handle to its point; none for one on it.
pub(crate) fn tie(layout: &FaceLayout, place: HandlePlace, style: &Style) -> Option<Shape> {
    let (point, centre) = (layout.handle_point(place), layout.handle_centre(place));
    let (along, width) = (point - centre, style.faces.handle.tie);
    let length = along.x.hypot(along.y);
    let middle = Point::new((point.x + centre.x) * 0.5, (point.y + centre.y) * 0.5);
    let line = Outline::centred(middle, [length, width], 0.0);
    place
        .lifted
        .map(|_| Shape::new(line.rect, 0.0, style.roles.value, Color::TRANSPARENT, 0.0).turned(along.y.atan2(along.x)))
}

/// Handle `index`'s mark: its tie, its gap, and its solid part. Nothing for
/// a handle not shown.
pub(crate) fn marks(layout: &FaceLayout, value: &FaceValue, index: usize, style: &Style) -> Vec<Shape> {
    let Some(&place) = value.handles.get(index).filter(|place| place.shown) else {
        return Vec::new();
    };
    let mark = outline(layout, value, index, place, style).mark(style.surfaces.face_well, style);
    tie(layout, place, style).into_iter().chain(mark).collect()
}

/// The glow of handle `index`, whatever the face draws it with, at `place`:
/// where its mark is drawn now. Nothing for a handle not shown.
pub(crate) fn glow(
    layout: &FaceLayout,
    value: &FaceValue,
    index: usize,
    place: HandlePlace,
    style: &Style,
) -> Option<Shape> {
    place
        .shown
        .then(|| outline(layout, value, index, place, style).glow(style))
}

#[cfg(test)]
mod tests;
