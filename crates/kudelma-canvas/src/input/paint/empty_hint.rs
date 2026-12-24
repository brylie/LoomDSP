//! The empty level's hint: one line that says how to add a module, placed
//! so it never covers one (visual-system.md, The empty patch).

use super::{CanvasInput, CanvasModel};
use kudelma_ui::paint::{Align, TextPainter, TextRun, TextStyle, Vertical, Weight};
use kudelma_ui_core::{Point, Rect};

impl CanvasModel<'_> {
    /// Paints the empty level's hint while the app gives one
    /// (visual-system.md, The empty patch): centred on the canvas, or, when
    /// the level holds a module (a new patch's Transport), centred under
    /// the modules, a section's room below them, so it never covers one.
    /// With no room for its line under them it sits above them, and with
    /// no room there either it is not drawn: the canvas's description still
    /// says it. By the modules it is one line, moved in from a canvas edge
    /// so the whole line shows.
    pub(super) fn paint_empty_hint(&self, state: &CanvasInput, bounds: Rect, painter: &mut dyn TextPainter) {
        let Some(hint) = self.empty_hint else {
            return;
        };
        let scale = &self.style.type_scale;
        let line = scale.body * scale.line_height;
        let section = self.style.chrome.space.section;
        let style = TextStyle {
            size: scale.body,
            weight: Weight::Regular,
            line_height: scale.line_height,
        };
        let (anchor, vertical, wrap) = match self.scene.bounds() {
            None => (bounds.center(), Vertical::Center, true),
            Some(modules) => {
                let at = |y: f32| {
                    let point = state.camera.to_screen(Point::new(modules.center().x, y));
                    Point::new(bounds.x + point.x, bounds.y + point.y)
                };
                let foot = at(modules.y + modules.height);
                let under = Point::new(foot.x, foot.y + section);
                let head = at(modules.y);
                let over = Point::new(head.x, head.y - section - line);
                let mut anchor = if under.y + line <= bounds.y + bounds.height {
                    under
                } else if over.y >= bounds.y {
                    over
                } else {
                    return;
                };
                // Centred on the modules, but never past a canvas edge; a
                // line wider than the canvas is centred on it and cut.
                let half = painter.measure(hint, style, None).width / 2.0;
                anchor.x = if half * 2.0 >= bounds.width {
                    bounds.center().x
                } else {
                    anchor.x.clamp(bounds.x + half, bounds.x + bounds.width - half)
                };
                (anchor, Vertical::Top, false)
            }
        };
        painter.text(&TextRun {
            text: hint,
            anchor,
            bounds: bounds.size(),
            align: Align::Center,
            vertical,
            style,
            wrap,
            colour: self.style.chrome.quiet,
            clip: bounds,
        });
    }
}

#[cfg(test)]
mod tests;
