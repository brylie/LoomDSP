//! The marks on the items of a panel that is arranged, in the overlay
//! buffer, so a selection rebuilds no tile (visual-system.md, Selection and
//! focus). They differ in shape: a dashed outline, a solid edge with squares
//! on its corners, the same edge with no squares for an item whose menu is
//! open, and the focus ring outside the squares. A frame has its own border
//! in place of the dashes.

use super::super::overlay::marks::{ring, stroke};
use super::*;

/// The most dashes on one side of an outline. The overlay is built for
/// every frame drawn, and a panel can have 256 labels.
const MOST_DASHES: f32 = 12.0;

/// How far into the room round a text a line must reach to meet it, in
/// screen pixels. The edge of a selected item ends exactly where the room
/// round its own caption begins, and rounding must not make them meet.
const MEETING: f32 = 0.1;

/// The dashes on one side of a dashed outline `length` long, with `dash`
/// and `gap` on screen: each dash's start along the side and its length.
/// There are at most 12, and they are stretched to fill the
/// side exactly, so a longer side has longer dashes. The app's ghost of a
/// dragged control uses it too, so its outline matches the items'. They
/// come one at a time, so drawing a frame keeps no list of them.
pub fn outline_dashes(length: f32, [dash, gap]: [f32; 2]) -> impl Iterator<Item = (f32, f32)> {
    let count = ((length + gap) / (dash + gap)).floor().clamp(1.0, MOST_DASHES);
    let piece = ((length - gap * (count - 1.0)) / count).max(0.0);
    (0..count as usize).map(move |n| (n as f32 * (piece + gap), piece))
}

impl CanvasModel<'_> {
    /// Adds the marks of the items in `visible` to `overlay`. None of them
    /// crosses a text.
    pub(in crate::input) fn panel_edit_marks(&self, state: &CanvasInput, visible: Rect, overlay: &mut Overlay) {
        let Some(edit) = &self.panel_edit else { return };
        let p = self.style;
        let tokens = &p.canvas.panel_edit;
        let zoom = state.camera.zoom;
        let px = 1.0 / zoom;
        let margin = tokens.margin * px;
        let texts = Texts::of(edit, visible.expand(margin), tokens.clear * px, MEETING * px);
        let marked = |item: &EditItem| {
            let mark = item.mark(p, zoom);
            mark.expand(margin).intersects(visible).then_some(mark)
        };
        for (item, mark) in edit.items.iter().filter_map(|item| Some((item, marked(item)?))) {
            if item.selected || item.menu {
                let width = tokens.selected * px;
                texts.edge(mark, 0.0, width, p.roles.selection, &mut overlay.shapes);
            }
            if item.selected {
                let side = tokens.corner * px;
                let square = Size::new(side, side);
                let (right, bottom) = (mark.x + mark.width, mark.y + mark.height);
                for (x, y) in [
                    (mark.x - side, mark.y - side),
                    (right, mark.y - side),
                    (mark.x - side, bottom),
                    (right, bottom),
                ] {
                    let corner = Rect::new(Point::new(x, y), square);
                    if !texts.meet(corner) {
                        overlay
                            .shapes
                            .push(Shape::new(corner, 0.0, p.roles.selection, Color::TRANSPARENT, 0.0));
                    }
                }
            } else if edit.editing && !item.menu && item.kind != EditKind::Frame {
                // A frame's own border is its mark.
                self.outline(mark, px, &texts, &mut overlay.shapes);
            }
        }
        // A grip, then the ring, is over every item.
        if let Some((_, grip)) = self.item_grip(zoom) {
            self.grip(state, grip, px, &texts, overlay);
        }
        if let Some(grip) = self.panel_grip(zoom) {
            self.grip(state, grip, px, &texts, overlay);
            if edit.size_focused {
                let reach = p.chrome.focus.gap * px;
                let width = p.chrome.focus.width * px;
                // Inside the room round the panel, so it is never cut.
                overlay
                    .shapes
                    .push(ring(grip.expand(reach + width), 0.0, width, p.roles.focus));
            }
        }
        let focused = edit.items.iter().find(|item| item.focused);
        if let Some(mark) = focused.and_then(marked) {
            let width = p.chrome.focus.width * px;
            let around = mark.expand((tokens.corner + p.chrome.focus.gap) * px + width);
            let radius = p.chrome.focus.gap * px;
            texts.edge(around, radius, width, p.roles.focus, &mut overlay.shapes);
        }
        if let Some(press) = state.panel_edit.press.as_ref()
            && press.dragging
            && press.held == Held::Empty
        {
            let drawn = between(press.start, press.at);
            overlay
                .shapes
                .push(Shape::new(drawn, 0.0, p.canvas.marquee, Color::TRANSPARENT, 0.0));
            overlay.shapes.push(ring(
                drawn,
                0.0,
                p.canvas.marquee_edge_width * px,
                p.canvas.marquee_edge,
            ));
        }
    }

    /// The dashed outline of an item, inside `bounds`: the same dashes on
    /// its two long sides, and at most [`MOST_DASHES`] on each. A dash is
    /// cut where it would meet one of `texts`.
    fn outline(&self, bounds: Rect, px: f32, texts: &Texts, shapes: &mut Vec<Shape>) {
        let tokens = &self.style.canvas.panel_edit;
        let colour = self.style.surfaces.control_edge;
        let width = tokens.outline * px;
        let dashes = tokens.dash.map(|length| length * px);
        let run = |length: f32| outline_dashes(length, dashes);
        let [top, bottom, left, right] = sides(bounds, width);
        for (at, piece) in run(bounds.width) {
            for side in [top, bottom] {
                let dash = Rect::new(Point::new(side.x + at, side.y), Size::new(piece, width));
                texts.cut(dash, true, colour, shapes);
            }
        }
        for (at, piece) in run(bounds.height) {
            for side in [left, right] {
                let dash = Rect::new(Point::new(side.x, side.y + at), Size::new(width, piece));
                texts.cut(dash, false, colour, shapes);
            }
        }
    }

    /// A grip: two strokes across its corner, cut where they meet one of
    /// `texts`, and the hover outline while the pointer is on it.
    fn grip(&self, state: &CanvasInput, grip: Rect, px: f32, texts: &Texts, overlay: &mut Overlay) {
        let p = self.style;
        let width = p.canvas.grip_width * px;
        let mark = grip_strokes(grip);
        let (right, bottom) = (mark.x + mark.width, mark.y + mark.height);
        let middle = mark.center();
        for (from, to) in [
            (Point::new(mark.x, bottom), Point::new(right, mark.y)),
            (Point::new(middle.x, bottom), Point::new(right, middle.y)),
        ] {
            texts.cut_stroke(from, to, width, p.canvas.grip, &mut overlay.shapes);
        }
        if state.cursor.is_some_and(|world| grip.contains(world)) && state.panel_edit.press.is_none() {
            overlay.shapes.push(ring(
                grip,
                p.canvas.row_hover.radius,
                p.canvas.row_hover.width * px,
                p.surfaces.control_edge,
            ));
        }
    }
}

/// The four sides of an edge `width` wide, inside `bounds`: its top, its
/// bottom, its left, and its right.
fn sides(bounds: Rect, width: f32) -> [Rect; 4] {
    let across = Size::new(bounds.width, width);
    let down = Size::new(width, bounds.height);
    [
        Rect::new(bounds.position(), across),
        Rect::new(Point::new(bounds.x, bounds.y + bounds.height - width), across),
        Rect::new(bounds.position(), down),
        Rect::new(Point::new(bounds.x + bounds.width - width, bounds.y), down),
    ]
}

/// The texts in view with the room round them, by their top edges, so a
/// mark looks only at those on its lines.
struct Texts {
    /// The texts.
    by_top: Vec<Rect>,
    /// The height of the highest.
    tallest: f32,
    /// How far into one a mark must reach to meet it.
    meeting: f32,
}

impl Texts {
    /// The texts of `edit` in `visible`, with `clear` round each. A mark
    /// meets one where it is more than `meeting` inside that room.
    fn of(edit: &PanelEdit, visible: Rect, clear: f32, meeting: f32) -> Self {
        let texts = edit.texts.iter().map(|text| text.expand(clear));
        let mut by_top: Vec<Rect> = texts.filter(|text| text.intersects(visible)).collect();
        by_top.sort_by(|a, b| a.y.total_cmp(&b.y));
        let tallest = by_top.iter().map(|text| text.height).fold(0.0, f32::max);
        Self {
            by_top,
            tallest,
            meeting,
        }
    }

    /// The texts that `rect` meets.
    fn met(&self, rect: Rect) -> impl Iterator<Item = &Rect> {
        let first = self.by_top.partition_point(|text| text.y < rect.y - self.tallest);
        let bottom = rect.y + rect.height;
        let on = self.by_top[first..].iter().take_while(move |text| text.y < bottom);
        on.filter(move |text| text.expand(-self.meeting).intersects(rect))
    }

    /// True when `rect` meets a text.
    fn meet(&self, rect: Rect) -> bool {
        self.met(rect).next().is_some()
    }

    /// Adds an edge inside `bounds`: a ring, or where it meets a text its
    /// four sides, cut there.
    fn edge(&self, bounds: Rect, radius: f32, width: f32, colour: Color, shapes: &mut Vec<Shape>) {
        let sides = sides(bounds, width);
        if !sides.iter().any(|side| self.meet(*side)) {
            shapes.push(ring(bounds, radius, width, colour));
            return;
        }
        for (side, across) in sides.into_iter().zip([true, true, false, false]) {
            self.cut(side, across, colour, shapes);
        }
    }

    /// Adds the stroke from `from` to `to` in `colour`, less the parts of it
    /// that meet a text, as [`Texts::cut`] does for a line that runs across
    /// or down.
    fn cut_stroke(&self, from: Point, to: Point, width: f32, colour: Color, shapes: &mut Vec<Shape>) {
        let mut texts: Vec<(f32, f32)> = (self.met(between(from, to)))
            .filter_map(|text| along(from, to, *text))
            .collect();
        texts.sort_by(|a, b| a.0.total_cmp(&b.0));
        let point = |t: f32| from + (to - from) * t;
        let mut add = |start: f32, stop: f32| {
            if stop > start {
                shapes.push(stroke(point(start), point(stop), width, colour));
            }
        };
        let mut start = 0.0;
        for (enter, leave) in texts {
            add(start, enter);
            start = f32::max(start, leave);
        }
        add(start, 1.0);
    }

    /// Adds `line` in `colour`, less the parts of it that meet a text. It
    /// runs `across`, or down.
    fn cut(&self, line: Rect, across: bool, colour: Color, shapes: &mut Vec<Shape>) {
        let run = |rect: Rect| {
            if across {
                (rect.x, rect.x + rect.width)
            } else {
                (rect.y, rect.y + rect.height)
            }
        };
        let (mut from, end) = run(line);
        let mut texts: Vec<(f32, f32)> = self.met(line).map(|text| run(*text)).collect();
        texts.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut add = |from: f32, to: f32| {
            if to > from {
                let piece = if across {
                    Rect::new(Point::new(from, line.y), Size::new(to - from, line.height))
                } else {
                    Rect::new(Point::new(line.x, from), Size::new(line.width, to - from))
                };
                shapes.push(Shape::new(piece, 0.0, colour, Color::TRANSPARENT, 0.0));
            }
        };
        for (start, stop) in texts {
            add(from, start.min(end));
            from = from.max(stop);
        }
        add(from, end);
    }
}

/// Where the line from `from` to `to` is inside `rect`, as the part of it
/// between two fractions of its length, or `None` where it misses.
fn along(from: Point, to: Point, rect: Rect) -> Option<(f32, f32)> {
    let delta = to - from;
    let mut part = (0.0_f32, 1.0_f32);
    let sides = [
        (delta.x, from.x, rect.x, rect.x + rect.width),
        (delta.y, from.y, rect.y, rect.y + rect.height),
    ];
    for (step, at, low, high) in sides {
        if step == 0.0 {
            if at < low || at > high {
                return None;
            }
            continue;
        }
        let (a, b) = ((low - at) / step, (high - at) / step);
        part = (part.0.max(a.min(b)), part.1.min(a.max(b)));
    }
    (part.0 < part.1).then_some(part)
}
