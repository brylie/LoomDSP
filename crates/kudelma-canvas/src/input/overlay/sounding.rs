//! The level each bar of a step grid sounds at now, drawn over the scene
//! every frame: a short line in the faces' white for now (panel-widgets.md,
//! Step grid, The bars layout, Sounding marks). The bar says what the player
//! set, and the line what the module's other parameters make of it.

use crate::data_view::{GridData, GridPlace, GridView, bar_height, bars};
use crate::input::{CanvasInput, CanvasModel, Detail, Overlay};
use kudelma_style::Style;
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Point, Rect, Size};

/// The marks at `levels`, plain gains, on the bars grid `view` at `place`
/// showing `data`. A bar that sounds at no level has none.
pub(super) fn shapes(view: &GridView, data: &GridData, place: GridPlace, levels: &[f32], style: &Style) -> Vec<Shape> {
    let (thick, colour) = (style.faces.levels.mark, style.faces.now);
    // A level over full has no place, so all the marks move down together
    // until the loudest is at the top.
    let loudest = levels.iter().copied().fold(1.0, f32::max);
    levels
        .iter()
        .take(data.drawn(0))
        .enumerate()
        .filter(|&(_, &level)| level > 0.0)
        .map(|(step, &level)| {
            let own = view.cell_rect(place, 0, step);
            let room = bars::room(own, style);
            // As wide as the bar's whole place but one gap, so it shows past
            // the bar it lies on.
            let beyond = (own.width - room.width) * 0.25;
            let top = bars::top_of(own, bar_height(level / loudest)).min(room.y + room.height - thick);
            let line = Rect::new(
                Point::new(room.x - beyond, top),
                Size::new(room.width + 2.0 * beyond, thick),
            );
            Shape::new(line, 0.0, colour, colour, 0.0)
        })
        .collect()
}

impl CanvasModel<'_> {
    /// Adds the marks of each bars grid whose levels sound elsewhere than
    /// they are drawn, on every tile that draws its widgets.
    pub(super) fn sounding_marks(&self, state: &CanvasInput, overlay: &mut Overlay) {
        let Some(values) = self.values else {
            return;
        };
        let steps = crate::Steps::new(state.camera.zoom, state.full_tile(self));
        for ((module, widget), levels) in values.grids_sounding() {
            if steps.of(module) == Detail::HeaderAndJacks {
                continue;
            }
            if let Some((view, place, data)) = self.grid_parts(module, widget).filter(|(.., data)| data.is_bars()) {
                overlay.shapes.extend(shapes(view, data, place, levels, self.style));
            }
        }
    }
}

#[cfg(test)]
mod tests;
