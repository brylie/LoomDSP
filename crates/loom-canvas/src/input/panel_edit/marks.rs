//! The marks on the items of a panel that is arranged, in the overlay
//! buffer, so a selection rebuilds no tile (visual-system.md, Selection and
//! focus). The three differ in shape: a dashed outline, a solid edge with
//! squares on its corners, and the focus ring outside the squares.

use super::super::overlay::marks::{ring, stroke};
use super::*;

/// The most dashes on one side of an outline. The overlay is built for
/// every frame drawn, and a panel can have 256 frames.
const MOST_DASHES: f32 = 12.0;

impl CanvasModel<'_> {
    /// Adds the marks of the items in `visible` to `overlay`.
    pub(in crate::input) fn panel_edit_marks(&self, state: &CanvasInput, visible: Rect, overlay: &mut Overlay) {
        let Some(edit) = &self.panel_edit else { return };
        let p = self.style;
        let tokens = &p.canvas.panel_edit;
        let px = 1.0 / state.camera.zoom;
        let margin = tokens.margin * px;
        let shown = |bounds: Rect| bounds.expand(margin).intersects(visible);
        for item in edit.items.iter().filter(|item| shown(item.bounds)) {
            let frame = item.kind == EditKind::Frame;
            let bounds = if frame {
                item.bounds.expand(tokens.frame_gap * px)
            } else {
                item.bounds
            };
            if item.selected {
                overlay
                    .shapes
                    .push(ring(bounds, 0.0, tokens.selected * px, p.roles.selection));
                let side = tokens.corner * px;
                for (x, y) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
                    let corner = Point::new(
                        bounds.x + bounds.width * x - side * 0.5,
                        bounds.y + bounds.height * y - side * 0.5,
                    );
                    overlay.shapes.push(Shape::new(
                        Rect::new(corner, Size::new(side, side)),
                        0.0,
                        p.roles.selection,
                        Color::TRANSPARENT,
                        0.0,
                    ));
                }
            } else if edit.editing {
                self.outline(bounds, px, &mut overlay.shapes);
            }
        }
        // A grip, then the ring, is over every item.
        if let Some((_, grip)) = self.item_grip(state.camera.zoom) {
            self.grip(state, grip, px, overlay);
        }
        if let Some(grip) = self.panel_grip(state.camera.zoom) {
            self.grip(state, grip, px, overlay);
            if edit.size_focused {
                let reach = p.chrome.focus.gap * px;
                let width = p.chrome.focus.width * px;
                // Inside the room round the panel, so it is never cut.
                overlay
                    .shapes
                    .push(ring(grip.expand(reach + width), 0.0, width, p.roles.focus));
            }
        }
        if let Some(item) = edit.items.iter().find(|item| item.focused && shown(item.bounds)) {
            let out = if item.kind == EditKind::Frame {
                tokens.frame_gap
            } else {
                0.0
            };
            let reach = out + tokens.corner * 0.5 + p.chrome.focus.gap + p.chrome.focus.width;
            overlay.shapes.push(ring(
                item.bounds.expand(reach * px),
                p.chrome.focus.gap * px,
                p.chrome.focus.width * px,
                p.roles.focus,
            ));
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
    /// its two long sides, and at most [`MOST_DASHES`] on each.
    fn outline(&self, bounds: Rect, px: f32, shapes: &mut Vec<Shape>) {
        let tokens = &self.style.canvas.panel_edit;
        let colour = self.style.surfaces.control_edge;
        let width = tokens.outline * px;
        let [dash, gap] = tokens.dash.map(|length| length * px);
        let run = |length: f32| {
            let count = ((length + gap) / (dash + gap)).floor().clamp(1.0, MOST_DASHES);
            let piece = ((length - gap * (count - 1.0)) / count).max(0.0);
            (0..count as usize).map(move |n| (n as f32 * (piece + gap), piece))
        };
        let mut add = |x: f32, y: f32, size: Size| {
            let rect = Rect::new(Point::new(x, y), size);
            shapes.push(Shape::new(rect, 0.0, colour, Color::TRANSPARENT, 0.0));
        };
        for (at, piece) in run(bounds.width) {
            add(bounds.x + at, bounds.y, Size::new(piece, width));
            add(bounds.x + at, bounds.y + bounds.height - width, Size::new(piece, width));
        }
        for (at, piece) in run(bounds.height) {
            add(bounds.x, bounds.y + at, Size::new(width, piece));
            add(bounds.x + bounds.width - width, bounds.y + at, Size::new(width, piece));
        }
    }

    /// A grip: two strokes across its corner, and the hover outline while
    /// the pointer is on it.
    fn grip(&self, state: &CanvasInput, grip: Rect, px: f32, overlay: &mut Overlay) {
        let p = self.style;
        let width = p.canvas.grip_width * px;
        let mark = grip.expand(-grip.width * 0.25);
        let (right, bottom) = (mark.x + mark.width, mark.y + mark.height);
        let middle = mark.center();
        overlay.shapes.push(stroke(
            Point::new(mark.x, bottom),
            Point::new(right, mark.y),
            width,
            p.canvas.grip,
        ));
        overlay.shapes.push(stroke(
            Point::new(middle.x, bottom),
            Point::new(right, middle.y),
            width,
            p.canvas.grip,
        ));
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
