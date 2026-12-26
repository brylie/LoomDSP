//! Delete and Unexpose: taking items off the panel (panels.md, Adding and
//! removing).

use crate::App;
use crate::outline::count;
use kudelma_core::ModuleId;
use kudelma_patch::arrange::{PanelPart, Refusal};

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
        let session = &self.session;
        let (graph, hierarchy, level) = (session.controller.graph(), &session.hierarchy, session.level.clone());
        let mut removed = hierarchy.clone().remove_parts(graph, &level, &parts);
        if (removed.controls, removed.labels, removed.frames) == (0, 0, 0) {
            return self.alerts.warn("Member stays on the panel of a select.");
        }
        let tile = hierarchy.surface_tile(&level);
        // A whole grid's widget is bound to the grid's name, and takes all
        // of its parts off.
        let named = |item: &kudelma_patch::Exposed| {
            let grid = item.grid.as_ref().map(|g| PanelPart::Widget(g.name.clone()));
            parts.contains(&PanelPart::Widget(item.name.clone())) || grid.is_some_and(|g| parts.contains(&g))
        };
        let targets: Vec<(ModuleId, usize)> = (hierarchy.surface_items(&level).iter().enumerate())
            .filter(|(_, item)| named(item))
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
