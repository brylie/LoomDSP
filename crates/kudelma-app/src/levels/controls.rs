//! Expose and Unexpose of a whole control from the app, today a crossing
//! grid: one undo step each, said in the status line and to a screen
//! reader (sub-patches.md, Exposing a whole crossing grid).

use crate::App;
use crate::outline::count;
use kudelma_core::ModuleId;
use kudelma_patch::{ExposedControl, ItemIndex};

/// What the status line says after a whole control is exposed: where it
/// went, the single crossings it took over, and the ranges and spreads that
/// dropped,
/// as "Crossings is exposed on Voice, with In 1 to out 2 and 2 more. In 1
/// to out 2's range was dropped". `surface` is `None` on the front panel.
pub(crate) fn exposed_text(done: &ExposedControl, surface: Option<&str>) -> String {
    let mut text = match surface {
        Some(surface) => format!("{} is exposed on {surface}", done.name),
        None => format!("{} added to the panel", done.name),
    };
    match done.taken.as_slice() {
        [] => {}
        [one] => text += &format!(", with {one}"),
        [first, rest @ ..] => text += &format!(", with {first} and {} more", rest.len()),
    }
    match done.ranges_dropped.as_slice() {
        [] => {}
        [one] => text += &format!(". {one}'s range was dropped"),
        many => text += &format!(". {} were dropped", count(many.len(), "range")),
    }
    // A player must not lose a setting without a word.
    match done.spreads_dropped.as_slice() {
        [] => {}
        [one] => text += &format!(". {one}'s spread was dropped"),
        many => text += &format!(". {} were dropped", count(many.len(), "spread")),
    }
    text
}

impl App {
    /// Expose of the whole control `key` of the tile `tile`: on the
    /// enclosing sub-patch's surface, or on the front panel at the top, as
    /// one undo step. Crossings of it exposed one by one are taken over in
    /// the same step.
    pub(crate) fn expose_control(&mut self, tile: u32, key: &str) {
        self.close_slider_gesture();
        let hierarchy = &self.session.hierarchy;
        let id = ModuleId(tile);
        let (level, member) = (hierarchy.level_of(id), hierarchy.path_of(id).last());
        let surface = (hierarchy.definition_at(&level)).map(|d| crate::inspector::surface_name(&d.metadata.name));
        let label = self
            .display_target(tile, &kudelma_patch::ItemRef::control(key))
            .map(|(.., label)| label);
        self.session.step_name = Some(format!("expose {}", label.as_deref().unwrap_or(key)));
        let mut done = None;
        // What else the edit says, such as a tile that is now a copy, comes
        // after what was exposed, as one message.
        let words = self.words_of(|app| {
            app.edit(|app| {
                let changed = app.change_hierarchy("expose", |h, graph| {
                    done = Some(h.expose_control(graph, &level, member, key)?);
                    Ok(())
                });
                if !(changed && app.commit()) {
                    done = None;
                }
            });
        });
        self.session.step_name = None;
        if let Some(done) = done {
            // Spoken, as the result of what the player asked for (WCAG
            // 2.2, SC 4.1.3).
            self.say_with(&exposed_text(&done, surface.as_deref()), words);
        }
    }

    /// Unexpose of the whole control `name` on the surface of the tile
    /// `tile`, a sub-patch tile or the front panel: every part at once,
    /// and off every surface above that exposed it again, with the
    /// assignments no surface of their source's level reaches any more, as
    /// one undo step.
    pub(crate) fn unexpose_control(&mut self, tile: u32, name: &str) {
        self.close_slider_gesture();
        let hierarchy = &self.session.hierarchy;
        let Some(inside) = hierarchy.surface_path(ModuleId(tile)).cloned() else {
            return;
        };
        let graph = self.session.controller.graph();
        let ours = |e: &kudelma_patch::Exposed| e.grid.as_ref().is_some_and(|g| g.name == name);
        let targets: Vec<(ModuleId, usize)> = (hierarchy.surface_items(&inside).iter().enumerate())
            .filter(|(_, e)| ours(e))
            .filter_map(|(at, _)| crate::surface::item_target(graph, hierarchy, ModuleId(tile), ItemIndex(at)))
            .map(|target| (target.module, target.index))
            .collect();
        let surface = (hierarchy.definition_at(&inside))
            .filter(|_| !inside.is_root())
            .map(|d| crate::inspector::surface_name(&d.metadata.name));
        self.session.step_name = Some(format!("unexpose {name}"));
        let mut done = false;
        let words = self.words_of(|app| {
            app.edit(|app| {
                let mut gone = false;
                if !app.change_hierarchy("unexpose", |h, _| {
                    gone = h.unexpose_control(&inside, name);
                    Ok(())
                }) || !gone
                {
                    return;
                }
                app.drop_stranded(&targets);
                done = app.commit();
            });
        });
        self.session.step_name = None;
        if done {
            let text = match &surface {
                Some(surface) => format!("{name} is no longer exposed on {surface}"),
                None => format!("{name} removed from the panel"),
            };
            self.say_with(&text, words);
        }
    }
}

#[cfg(test)]
mod tests;
