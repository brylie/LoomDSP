//! A note picture: the notes that go into a module as hollow bars, and the
//! notes that come out as filled ones (module-faces.md, The note picture).
//! Time runs across and pitch runs up. The app works the bars out from the
//! module's own functions and gives them as places on the axes.

use super::{FaceLayout, FaceValue, HandlePlace, Picture, WELL_PADDING, taps::Side};
use crate::controls::Pointing;
use crate::trace::Segment;
use kudelma_style::Style;
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point, Rect, Size};

/// What the row a key has of its own is called.
pub const IN: &str = "in";

/// What a note picture draws.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NotesPicture {
    /// The notes that go in, hollow.
    pub notes_in: Vec<NoteMark>,
    /// The notes that come out, filled, over the ones that go in.
    pub notes_out: Vec<NoteMark>,
    /// The box where the note out may land.
    pub landing: Option<LandingMark>,
    /// True where the key has a row of its own, which "in" names.
    pub rows: bool,
    /// True when more notes follow past the picture.
    pub goes_on: bool,
    /// How long the time axis is, in seconds.
    pub seconds: f32,
    /// Where the handle would stand at the value the module plays now, as
    /// one point in seconds, while an assignment moves it. Empty draws
    /// none.
    pub live: Vec<[f32; 2]>,
    /// The words under the picture.
    pub readout: String,
    /// How long the axis is, in words.
    pub span: String,
}

/// One note's bar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoteMark {
    /// Where it starts along the axis, from 0 to 1 and past it.
    pub from: f32,
    /// Where it ends. `None` for a note with no end.
    pub to: Option<f32>,
    /// Its height on the pitch axis, from 0 to 1.
    pub y: f32,
    /// Its velocity, from 0 to 1.
    pub velocity: f32,
}

impl NoteMark {
    /// Its end on the axis: the right end of the axis for a note that goes
    /// on past it.
    fn end(&self) -> f32 {
        self.to.unwrap_or(1.0).min(1.0)
    }

    /// True when it goes on past the axis.
    fn goes_on(&self) -> bool {
        self.to.is_none_or(|to| to > 1.0)
    }

    /// True when it sounds at some time that `other` does.
    fn meets(&self, other: &Self) -> bool {
        self.from < other.end() && other.from < self.end()
    }
}

/// The box where a note may land, from the start of the axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LandingMark {
    /// Its right edge along the axis.
    pub latest: f32,
    /// The lowest height a note may have.
    pub low: f32,
    /// The highest height a note may have.
    pub high: f32,
}

/// How high a bar at full velocity is: the token's height, or less where two
/// bars that sound together stand closer than that, and never under the
/// least height.
fn full_height(layout: &FaceLayout, picture: &NotesPicture, style: &Style) -> f32 {
    let notes = &style.faces.notes;
    let all: Vec<&NoteMark> = picture.notes_in.iter().chain(&picture.notes_out).collect();
    let closest = all
        .iter()
        .enumerate()
        .flat_map(|(i, a)| all[i + 1..].iter().map(move |b| (a, b)))
        .filter(|(a, b)| a.y != b.y && a.meets(b))
        .map(|(a, b)| (a.y - b.y).abs() * layout.plot.height)
        .fold(f32::INFINITY, f32::min);
    (closest - notes.apart).min(notes.bar).max(notes.thin)
}

/// The bar of `note`, on a picture whose bars at full velocity are `full`
/// high. A softer note's is lower, down to the least height.
fn bar(layout: &FaceLayout, note: &NoteMark, full: f32, style: &Style) -> Rect {
    let notes = &style.faces.notes;
    let height = notes.thin + (full - notes.thin) * note.velocity.clamp(0.0, 1.0);
    let from = layout.at(note.from, note.y);
    let to = layout.at(note.end(), note.y);
    let width = (to.x - from.x).max(notes.short);
    Rect::new(Point::new(from.x, from.y - height * 0.5), Size::new(width, height))
}

/// The bar of a note that goes in: hollow, so never lower than its two edges
/// and an opening as wide as one of them. *Why:* lower, its edges meet and it
/// reads as a filled bar.
fn hollow_bar(layout: &FaceLayout, note: &NoteMark, full: f32, style: &Style) -> Rect {
    let bar = bar(layout, note, full, style);
    let height = bar.height.max(style.faces.notes.hollow * 3.0);
    Rect::new(
        Point::new(bar.x, bar.center_y() - height * 0.5),
        Size::new(bar.width, height),
    )
}

/// The bar of a note that comes out, cut short where another of `notes`
/// follows it at the same pitch, so there is room between them. *Why:* end to
/// end, the last copies of a bounce read as one long note. Only the drawing
/// is cut, not the time. Closer than twice the room, the bars touch.
fn clear_bar(layout: &FaceLayout, note: &NoteMark, notes: &[NoteMark], full: f32, style: &Style) -> Rect {
    let clear = style.faces.notes.clear;
    let bar = bar(layout, note, full, style);
    let next = notes
        .iter()
        .filter(|other| other.y == note.y && other.from > note.from)
        .map(|other| layout.at(other.from, other.y).x)
        .fold(f32::INFINITY, f32::min);
    let width = bar.width.min((next - clear - bar.x).max(clear));
    Rect::new(Point::new(bar.x, bar.y), Size::new(width, bar.height))
}

/// The still picture, bottom to top: the box, the notes that go in, the
/// notes that come out, the live line, and the handle at the Full step.
pub(crate) fn build(
    layout: &FaceLayout,
    value: &FaceValue,
    picture: &NotesPicture,
    full: bool,
    style: &Style,
    pictures: &mut Picture<'_>,
) {
    let notes = &style.faces.notes;
    let height = full_height(layout, picture, style);
    if let Some(landing) = &picture.landing {
        // Half a bar more above and below, so a note at the box's edge is
        // inside it.
        let (from, to) = (layout.at(0.0, landing.high), layout.at(landing.latest, landing.low));
        let reach = height * 0.5 + notes.landing;
        pictures.shapes.push(Shape::new(
            Rect::new(
                Point::new(from.x, from.y - reach),
                Size::new((to.x - from.x).max(notes.landing), to.y - from.y + 2.0 * reach),
            ),
            notes.radius,
            Color::TRANSPARENT,
            style.surfaces.text_dim,
            notes.landing,
        ));
    }
    for note in picture.notes_in.iter().filter(|note| note.from < 1.0) {
        pictures.shapes.push(Shape::new(
            hollow_bar(layout, note, height, style),
            notes.radius,
            Color::TRANSPARENT,
            style.surfaces.text_dim,
            notes.hollow,
        ));
    }
    for note in picture.notes_out.iter().filter(|note| note.from < 1.0) {
        pictures.shapes.push(Shape::new(
            clear_bar(layout, note, &picture.notes_out, height, style),
            notes.radius,
            style.roles.pitch,
            Color::TRANSPARENT,
            0.0,
        ));
    }
    for y in on_marks(picture) {
        chevron(layout, y, style, pictures.lines);
    }
    if let Some(&[seconds, _]) = picture.live.first() {
        live_line(
            layout,
            seconds / picture.seconds.max(f32::MIN_POSITIVE),
            style,
            pictures,
        );
    }
    if full {
        pictures.over.extend(handle_marks(layout, value, style));
    }
}

/// The heights at which the picture says that notes go on past its end: one
/// for each note that starts on it and ends past it, and the last such
/// start's where more notes follow. *Why not one for each that follows:*
/// sixteen of them stand on top of each other.
fn on_marks(picture: &NotesPicture) -> Vec<f32> {
    let starts = || picture.notes_out.iter().filter(|note| note.from < 1.0);
    let mut heights: Vec<f32> = starts().filter(|note| note.goes_on()).map(|note| note.y).collect();
    let more = picture.goes_on || picture.notes_out.iter().any(|note| note.from >= 1.0);
    heights.extend(starts().next_back().filter(|_| more).map(|note| note.y));
    heights.sort_by(f32::total_cmp);
    heights.dedup();
    heights
}

/// The mark that notes go on: a chevron just past the right end of the axis,
/// in the notes' colour.
fn chevron(layout: &FaceLayout, y: f32, style: &Style, lines: &mut Vec<Segment>) {
    let [gap, width, height] = style.faces.notes.on;
    let end = layout.at(1.0, y);
    let tip = Point::new(end.x + gap + width, end.y);
    for side in [-0.5, 0.5] {
        let back = Point::new(end.x + gap, end.y + side * height);
        lines.push(Segment::with_width(
            back,
            tip,
            style.roles.pitch,
            layout.area,
            style.faces.notes.ring,
            style.canvas.trace.min_px,
        ));
    }
}

/// The line that shows where the handle's place is at the value the module
/// plays now: dashed, over the height of the plot, with a filled triangle at
/// its top. Dashes mean a live value, and the triangle says so without
/// colour.
fn live_line(layout: &FaceLayout, x: f32, style: &Style, pictures: &mut Picture<'_>) {
    let colour = style.roles.assignment;
    let head = style.faces.notes.head;
    let x = layout.at(x, 0.0).x;
    let top = layout.area.y + WELL_PADDING * 0.5;
    let bottom = layout.plot.y + layout.plot.height + style.faces.notes.bar * 0.5;
    let ends = [Point::new(x, top + head * 0.5), Point::new(x, bottom)];
    pictures.lines.extend(
        crate::controls::live_dashes(&ends, style)
            .into_iter()
            .map(|(from, to)| {
                Segment::with_width(
                    from,
                    to,
                    colour,
                    layout.area,
                    style.canvas.controls.live_shape_line,
                    style.canvas.trace.min_px,
                )
            }),
    );
    pictures.over.extend(crate::controls::wedge_in(
        Point::new(x, top + head * 0.25),
        Pointing::Down,
        [head, head * 0.5],
        colour,
        style,
    ));
}

/// Each shown handle's mark.
pub(crate) fn handle_marks(layout: &FaceLayout, value: &FaceValue, style: &Style) -> Vec<Shape> {
    value
        .handles
        .iter()
        .filter(|place| place.shown)
        .flat_map(|place| handle_mark(layout, *place, style))
        .collect()
}

/// The handle's mark: a raised square with a ring in the value colour. The
/// bars are in the pitch colour, which is close to the value colour, so the
/// disc of the other faces would be hard to find among them. A handle past
/// the end of the axis stays at the end, just clear of the tip of the mark
/// that its note goes on, which says so in place of the other faces' arrow.
pub(crate) fn handle_mark(layout: &FaceLayout, place: HandlePlace, style: &Style) -> Vec<Shape> {
    let controls = &style.canvas.controls;
    let mut rect = layout.handle_rect(place);
    if place.x > 1.0 {
        let [gap, width, _] = style.faces.notes.on;
        let tip = layout.at(1.0, place.y).x + gap + width;
        rect.x = rect.x.min(tip - style.faces.notes.clear - rect.width);
    }
    let radius = controls.handle_radius;
    let [shadow, body] = crate::controls::raised(rect, radius, style.surfaces.cap, style);
    let ring = Shape::new(
        rect,
        radius,
        Color::TRANSPARENT,
        style.roles.value,
        style.faces.notes.ring,
    );
    vec![shadow, body, ring]
}

/// The picture's words, each with its anchor and its side: "in" after the
/// key where the key has its own row, the readout, and the axis's length.
pub(crate) fn labels<'a>(layout: &FaceLayout, picture: &'a NotesPicture, style: &Style) -> Vec<(&'a str, Point, Side)> {
    let mut words = Vec::new();
    if let Some(key) = picture.notes_in.first().filter(|_| picture.rows) {
        let key = bar(layout, key, full_height(layout, picture, style), style);
        let room = Point::new(key.x + key.width + WELL_PADDING, key.center_y());
        words.push((IN, room, Side::Start));
    }
    if let Some(row) = layout.readouts {
        // Between the ends of the axis, so the length stands at its end.
        let (left, y) = (layout.plot.x, row.center_y());
        words.push((picture.readout.as_str(), Point::new(left, y), Side::Start));
        let right = Point::new(left + layout.plot.width, y);
        words.push((picture.span.as_str(), right, Side::End));
    }
    words
}

#[cfg(test)]
mod tests;
