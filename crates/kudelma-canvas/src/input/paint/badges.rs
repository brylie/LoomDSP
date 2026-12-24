//! The numbers on output badges, drawn after every tile's own text
//! (visual-system.md, Jacks).

use super::{CanvasModel, one_line, weighted};
use crate::input::{Detail, Steps};
use kudelma_ui::paint::{Align, TextPainter};
use kudelma_ui_core::{Point, Rect};

impl CanvasModel<'_> {
    /// Each output badge's number, for the tiles in `visible` that show
    /// their port labels; `bounds` is the canvas, and its own clip.
    pub(super) fn paint_badge_numbers(
        &self,
        steps: &Steps,
        visible: Rect,
        (badge_px, zoom, bounds): (f32, f32, Rect),
        to_screen: &dyn Fn(Point) -> Point,
        painter: &mut dyn TextPainter,
    ) {
        // Badge numbers usually sit outside their tile, so they are checked
        // against their own bounds, not the tile's, and clip to the canvas.
        // They show exactly when their tile's port labels do (#249): with
        // its own threshold, a badge could show as an empty pill beside
        // labels. Zoomed out further, the pill alone shows.
        for module in self.scene.modules() {
            if steps.of(module.id) == Detail::HeaderAndJacks {
                continue;
            }
            // A badge reaches past its tile's right edge by at most this
            // much: the gap after the port and a pill with several digits.
            // A culling margin, on the behaviour list.
            const BADGE_REACH: f32 = 60.0;
            if !module.bounds().expand(BADGE_REACH).intersects(visible) {
                continue;
            }
            for (index, port) in module.outputs.iter().enumerate() {
                if let Some(rect) = self
                    .scene
                    .badge_bounds(module.id, index)
                    .filter(|r| r.intersects(visible))
                {
                    let label = port.badge.to_string();
                    painter.text(&weighted(
                        one_line(
                            &label,
                            badge_px,
                            rect.width * zoom,
                            Align::Center,
                            to_screen(rect.center()),
                            self.style.surfaces.canvas,
                            bounds,
                        ),
                        self.style.canvas.text.badge_weight,
                    ));
                }
            }
        }
    }
}
