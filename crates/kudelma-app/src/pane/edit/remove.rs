//! Delete and Unexpose: taking items off the panel (panels.md, Adding and
//! removing).

use crate::App;
use crate::outline::count;
use kudelma_core::ModuleId;
use kudelma_patch::arrange::{PanelPart, Refusal};

/// Why Delete and Unexpose leave a crossing grid on its panel: a whole grid
/// is taken off with its Matrix for now (panels.md, A crossing grid on a
/// designed panel).
pub(super) const GRID_STAYS: &str = "A crossing grid can't be unexposed yet.";

/// What was taken off: "Removed from the panel: 3 controls, 1 label."
fn removed_text(controls: usize, labels: usize, frames: usize) -> String {
    let kinds = [(controls, "control"), (labels, "label"), (frames, "frame")];
    let parts: Vec<String> = (kinds.iter())
        .filter(|(many, _)| *many > 0)
        .map(|(many, word)| count(*many, word))
        .collect();
    format!("Removed from the panel: {}.", parts.join(", "))
}

impl App {
    /// Takes the selected items off the panel, in one step of Undo.
    pub(super) fn remove_selected(&mut self) {
        self.close_slider_gesture();
        let parts: Vec<PanelPart> = self.session.pane.edit.selected.iter().cloned().collect();
        if parts.is_empty() {
            return self.alerts.warn(Refusal::SelectItem.to_string());
        }
        if parts.iter().any(|part| self.is_grid_widget(part)) {
            return self.alerts.warn(GRID_STAYS);
        }
        let session = &self.session;
        let (graph, hierarchy, level) = (session.controller.graph(), &session.hierarchy, session.level.clone());
        let mut removed = hierarchy.clone().remove_parts(graph, &level, &parts);
        if (removed.controls, removed.labels, removed.frames) == (0, 0, 0) {
            return self.alerts.warn("Member stays on the panel of a select.");
        }
        let tile = hierarchy.surface_tile(&level);
        let targets: Vec<(ModuleId, usize)> = (hierarchy.surface_items(&level).iter().enumerate())
            .filter(|(_, item)| parts.contains(&PanelPart::Widget(item.name.clone())))
            .filter_map(|(at, _)| {
                let item = kudelma_patch::ItemIndex(at);
                crate::surface::item_target(graph, hierarchy, tile?, item)
            })
            .map(|target| (target.module, target.index))
            .collect();
        let called = self.parts_called(&parts);
        self.session.step_name = Some(format!("remove {called}"));
        let mut done = false;
        let words = self.words_of(|app| {
            app.keeping_edit_focus(false, |app| {
                app.edit(|app| {
                    if app.change_hierarchy("remove", |hierarchy, graph| {
                        removed = hierarchy.remove_parts(graph, &level, &parts);
                        Ok(())
                    }) {
                        app.drop_stranded(&targets);
                        done = app.commit();
                    }
                });
            });
        });
        self.session.step_name = None;
        if !done {
            return;
        }
        let mut text = removed_text(removed.controls, removed.labels, removed.frames);
        if removed.moved > 0 {
            text = format!("{text} {} moved to fit.", count(removed.moved, "control"));
        }
        self.say_with(&text, words);
    }
}

impl App {
    /// True when `part` is the widget of a whole crossing grid on the panel
    /// being edited: it is bound to the grid's own name.
    pub(super) fn is_grid_widget(&self, part: &PanelPart) -> bool {
        let PanelPart::Widget(name) = part else {
            return false;
        };
        let items = self.session.hierarchy.surface_items(&self.session.level);
        items
            .iter()
            .any(|e| e.grid.as_ref().is_some_and(|grid| grid.name == *name))
    }
}
