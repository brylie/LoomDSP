//! The rows of a module's inspector for items that are not one parameter:
//! its displays, under **Displays**, and its whole crossing grids, at the
//! top of **Parameters** (sub-patches.md, Exposing a whole crossing grid).

use super::{DisplayRow, ids};
use crate::App;
use kudelma_core::ModuleId;
use kudelma_patch::{ItemKind, ItemRef};
use kudelma_ui_core::UiId;

/// What a whole grid's row says it is.
const GRID_TEXT: &str = "The whole crossing grid, every level and mute, as one control";

impl App {
    /// The rows under **Displays** for a module on the tile `id`, inside
    /// `parent`: one for each display value or output a widget on its panel
    /// shows.
    pub(super) fn module_displays(&self, id: u32, parent: &UiId) -> Vec<DisplayRow> {
        let Some(node) = self.session.controller.graph().node(ModuleId(id)) else {
            return Vec::new();
        };
        let d = node.descriptor;
        let mut shown: Vec<ItemRef> = Vec::new();
        for item in d.panel.widgets.iter().filter_map(|w| kudelma_patch::shown_item(d, w)) {
            if !shown.contains(&item) {
                shown.push(item);
            }
        }
        shown
            .into_iter()
            .filter_map(|item| {
                let exposure = self.item_exposure(id, 0, &item)?;
                let (label, description) = crate::surface::item_text(d, &item)?;
                let kind = match item.kind {
                    ItemKind::Output => "output",
                    _ => "display",
                };
                Some(DisplayRow {
                    label: label.to_string(),
                    description: description.to_string(),
                    own: None,
                    exposure: Some(exposure),
                    drag_tip: false,
                    ui: ids::display(parent, kind, &item.name),
                })
            })
            .collect()
    }

    /// The rows for the whole crossing grids on the panel of the module on
    /// tile `id`, inside `parent`: one each, called by its caption, with
    /// the Expose pin of the whole grid, so a keyboard or a screen reader
    /// exposes it as a drag does. A tile with no surface around it has
    /// none.
    pub(super) fn module_grids(&self, id: u32, parent: &UiId) -> Vec<DisplayRow> {
        let Some(node) = self.session.controller.graph().node(ModuleId(id)) else {
            return Vec::new();
        };
        let d = node.descriptor;
        let keys = d.panel.widgets.iter().filter_map(|w| Some(w.crossing_spec()?.key));
        keys.filter_map(|key| {
            let caption = kudelma_patch::control_caption(d, key);
            let exposure = self.grid_exposure(id, key, caption, false).pop()?.rows.pop()?;
            Some(DisplayRow {
                label: caption.to_string(),
                description: GRID_TEXT.to_string(),
                own: None,
                exposure: Some(exposure),
                drag_tip: false,
                ui: ids::grid_row(parent, key),
            })
        })
        .collect()
    }
}
