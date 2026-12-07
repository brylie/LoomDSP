//! A step grid's selected cell, drawn over the scene every frame on a grid
//! with chord lists: a ring inside the edge of the cell the lists edit, the
//! grid's current cell, step 1 until one moves there (panel-widgets.md,
//! Step grid, The selected cell). It is an overlay, like the playing step,
//! so moving the cell rebuilds no cell picture.

use super::marks;
use crate::data_view::{GridPlace, GridView};
use crate::input::{CanvasInput, CanvasModel, Detail, Overlay};
use crate::scene::WidgetViewKind;
use loom_ui::paint::Shape;

#[cfg(test)]
mod tests;

/// The mark on cell `step` of lane `lane` of the grid `view` at `place`,
/// with `px` one screen pixel in world units: a ring in `roles.selection`
/// `canvas.selection.edge` wide, just inside the cell's edge, then a band
/// of tile colour inside it, so the ring touches tile colour on both sides,
/// on a filled cell too.
pub(crate) fn shapes(
    view: &GridView,
    place: GridPlace,
    lane: usize,
    step: usize,
    px: f32,
    style: &loom_style::Style,
) -> [Shape; 2] {
    let controls = &style.canvas.controls;
    let inner = view.cell_rect(place, lane, step).expand(-controls.cell_inset);
    let (width, band) = (style.canvas.selection.edge * px, controls.edge * px);
    let radius = controls.cell_radius;
    [
        marks::ring(inner, radius, width, style.roles.selection),
        marks::ring(
            inner.expand(-width),
            (radius - width).max(0.0),
            band,
            style.surfaces.tile,
        ),
    ]
}

impl CanvasModel<'_> {
    /// The selected cell of the grid `widget` on `module`, which shows
    /// `data`: its current cell, clamped to its lane's drawn length as the
    /// lists clamp it, or step 1 of the first lane for a grid never
    /// entered. `None` for a lane that draws no step.
    pub(in crate::input) fn selected_cell(
        &self,
        module: u32,
        widget: usize,
        data: &crate::GridData,
    ) -> Option<(usize, usize)> {
        let (lane, step) = self.current_cell(module, widget).unwrap_or((0, 0));
        let drawn = data.lanes.get(lane).map_or(0, Vec::len);
        drawn.checked_sub(1).map(|last| (lane, step.min(last)))
    }

    /// The selected cell of every grid with chord lists, at the Full and
    /// the Reduced step, where it is in view: the grid's current cell,
    /// clamped to its lane's drawn length as the lists clamp it, or step 1
    /// of the first lane for a grid never entered.
    pub(in crate::input) fn selected_marks(&self, state: &CanvasInput, px: f32, overlay: &mut Overlay) {
        let steps = self.steps(state);
        for module in self.scene.modules() {
            if steps.of(module.id) == Detail::HeaderAndJacks {
                continue;
            }
            for (index, widget) in module.panel.widgets.iter().enumerate() {
                if !matches!(&widget.kind, WidgetViewKind::Grid(view) if view.picker) {
                    continue;
                }
                let Some((view, place, data)) = self.grid_parts(module.id, index) else {
                    continue;
                };
                let Some((lane, step)) = self.selected_cell(module.id, index, data) else {
                    continue;
                };
                if view.in_view(place, data, lane).contains(&step) {
                    overlay.shapes.extend(shapes(view, place, lane, step, px, self.style));
                }
            }
        }
    }
}
