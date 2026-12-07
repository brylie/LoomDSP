//! Picks on app lists: select lists whose choices the app gives, bound to
//! no parameter (panel-widgets.md, App list). The app decides what a pick
//! changes: a step grid's attribute picker changes view state, which is not
//! saved and not undone.

use crate::App;
use loom_canvas::GridAttribute;
use loom_core::ModuleId;

#[cfg(test)]
mod tests;

impl App {
    /// Applies a pick of `choice` on the app list `widget` on `tile`, from
    /// the canvas, the Panel pane, or a screen reader. A pick on a list
    /// that is gone, or of a choice it does not have, does nothing.
    pub(crate) fn pick_app_list(&mut self, tile: u32, widget: usize, choice: usize) {
        let module = ModuleId(crate::surface::part_tile(&self.session.hierarchy, tile));
        let Some(node) = self.session.controller.graph().node(module) else {
            return;
        };
        let widgets = node.descriptor.panel.widgets;
        let Some(slot) = widgets.get(widget).and_then(loom_core::Widget::shows_grid) else {
            return;
        };
        let (Some(grid), Some(attribute)) = (
            widgets.iter().position(|w| w.data_slot() == Some(slot)),
            GridAttribute::from_index(choice),
        ) else {
            return;
        };
        if self.session.data_widgets.show(tile, grid, attribute) {
            let session = &mut self.session;
            session
                .data_widgets
                .fill_pickers(&mut session.values, &session.controller, &session.hierarchy);
            // Every cell shows and edits the picked attribute now.
            self.refresh_grids();
        }
    }
}
