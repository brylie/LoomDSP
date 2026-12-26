//! A step grid's attribute picker: an app list of Value, Chance, Repeat,
//! and Accent whose choice is view state the data widgets keep, one for
//! each grid (panel-widgets.md, Step grid, Step attributes, and App list).

use super::DataWidgets;
use kudelma_canvas::{AppList, GridAttribute, HoverText, PanelValues, WidgetValue, WidgetViewKind};
use kudelma_core::Controller;
use kudelma_patch::Hierarchy;

#[cfg(test)]
mod tests;

/// The picker's caption.
pub(crate) const SHOW: &str = "Show";

/// What the picker's hover text says it does.
pub(crate) const SHOW_HOW: &str =
    "Changes what each cell shows and edits: its value, chance, repeat, or accent. Value is the normal view.";

/// The canvas view of an attribute picker: a select list of the
/// attributes, an app list that a double-click resets to Value.
pub(crate) fn picker_view() -> WidgetViewKind {
    WidgetViewKind::Select {
        icons: Vec::new(),
        held: &[],
        name: kudelma_canvas::NameSide::Above,
        options: GridAttribute::ALL.iter().map(|a| a.name().to_string()).collect(),
        app: Some(AppList {
            reset: Some(GridAttribute::Value.index()),
            ..AppList::default()
        }),
    }
}

/// An attribute picker's caption and hover text.
pub(crate) fn picker_words() -> (&'static str, HoverText) {
    (SHOW, HoverText::new(SHOW, SHOW_HOW, ""))
}

impl DataWidgets {
    /// What the step grid `grid` on `tile` shows: Value until its picker
    /// picks another.
    pub(crate) fn shown(&self, tile: u32, grid: usize) -> GridAttribute {
        self.shows.get(&(tile, grid)).copied().unwrap_or_default()
    }

    /// Makes the step grid `grid` on `tile` show `attribute`. True when it
    /// changed. It is view state: not saved and not undone, and New and
    /// Open start every grid at Value.
    pub(crate) fn show(&mut self, tile: u32, grid: usize, attribute: GridAttribute) -> bool {
        if self.shown(tile, grid) == attribute {
            return false;
        }
        if attribute == GridAttribute::Value {
            self.shows.remove(&(tile, grid));
        } else {
            self.shows.insert((tile, grid), attribute);
        }
        true
    }

    /// Writes each attribute picker's choice into `values`, under the tile
    /// that draws it, as its grid's shown attribute.
    pub(crate) fn fill_pickers(&self, values: &mut PanelValues, controller: &Controller, hierarchy: &Hierarchy) {
        for (id, node) in controller.graph().nodes() {
            let widgets = node.descriptor.panel.widgets;
            for (index, widget) in widgets.iter().enumerate() {
                let Some(slot) = widget.shows_grid() else {
                    continue;
                };
                let Some(grid) = widgets.iter().position(|w| w.data_slot() == Some(slot)) else {
                    continue;
                };
                let tile = crate::surface::drawn_tile(hierarchy, id.0);
                let shown = self.shown(tile, grid);
                values.set(
                    tile,
                    index,
                    WidgetValue {
                        position: shown.index() as f32,
                        text: shown.name().to_string(),
                        ..WidgetValue::default()
                    },
                );
            }
        }
    }
}
