//! A step grid's "+" cell, which adds a step after the last one
//! (panel-widgets.md, Step grid, The + cell).

use super::{CELL_UNITS, GridData, GridPlace, GridView};
use crate::scene::GRID;
use kudelma_style::Style;
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point, Rect, Size};

impl GridView {
    /// The square of the "+" cell, on a grid whose top left corner is at
    /// `origin` and that shows `data`: right after the last step, and from
    /// as many steps as the grid draws across on, in its own place right of
    /// them, so it never scrolls away. `None` on a grid with none, and while
    /// its lane cannot be longer.
    pub fn add_step(&self, origin: Point, data: &GridData) -> Option<Rect> {
        if !(self.adds && data.adds) {
            return None;
        }
        let column = data.drawn(0).min(usize::from(self.across));
        let side = f32::from(CELL_UNITS) * GRID;
        // The first column is step 0 here: the place does not scroll.
        let first = self.cell_rect(GridPlace::new(origin, 0), 0, 0);
        Some(Rect::new(
            Point::new(first.x + column as f32 * side, first.y),
            first.size(),
        ))
    }
}

/// The "+" cell's shapes: an outline in `control_edge` with no fill, so it
/// never looks like a step, and a plus in the text colour.
pub(super) fn shapes(view: &GridView, data: &GridData, origin: Point, style: &Style) -> Vec<Shape> {
    let Some(rect) = view.add_step(origin, data) else {
        return Vec::new();
    };
    let controls = &style.canvas.controls;
    let inner = rect.expand(-controls.cell_inset);
    let (edge, sign) = (style.surfaces.control_edge, style.surfaces.text);
    let (long, thick, centre) = (inner.width / 3.0, controls.curve_expand_width, inner.center());
    let line = |width: f32, height: f32| {
        let at = Point::new(centre.x - width / 2.0, centre.y - height / 2.0);
        Shape::new(Rect::new(at, Size::new(width, height)), 0.0, sign, sign, 0.0)
    };
    vec![
        Shape::new(inner, controls.cell_radius, Color::TRANSPARENT, edge, controls.edge),
        line(long, thick),
        line(thick, long),
    ]
}
