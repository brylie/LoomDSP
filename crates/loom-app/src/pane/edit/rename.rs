//! A new name for an exposed item. What the player has on the item is held
//! by its name, so all of it follows: the selection, the focus, a text that
//! is typed, an open menu, and a clip light (panels.md, Edit, The same item).

use super::{Edit, Stop};
use crate::App;
use crate::pane::menu::PaneMenu;
use crate::undo::Renamed;
use loom_patch::arrange::PanelPart;
use loom_patch::data::name::shown;
use loom_patch::{ModulePath, RenameRefusal};

/// `part`, under its new name when it is the widget that has one.
fn follow(part: &mut PanelPart, from: &str, to: &str) {
    if let PanelPart::Widget(name) = part
        && name == from
    {
        *name = to.to_string();
    }
}

impl Edit {
    /// Keeps what is on the widget `from` on it, which is called `to` now.
    fn follow_rename(&mut self, from: &str, to: &str) {
        let parts = std::mem::take(&mut self.selected).into_iter();
        let renamed = |mut part| {
            follow(&mut part, from, to);
            part
        };
        self.selected = parts.map(renamed).collect();
        if let Some(Stop::Item(part)) = &mut self.focus {
            follow(part, from, to);
        }
        if let Some(draft) = &mut self.draft {
            follow(&mut draft.part, from, to);
        }
        for item in &mut self.items {
            follow(&mut item.part, from, to);
        }
    }
}

impl App {
    /// Gives the item called `from` on the panel shown the name that is
    /// typed, as one step of Undo. The same name makes no step.
    ///
    /// # Errors
    ///
    /// A name that cannot be given changes nothing.
    #[cfg_attr(not(test), expect(dead_code, reason = "the Name row calls it"))]
    pub(super) fn rename_widget(&mut self, from: &str, typed: &str) -> Result<(), RenameRefusal> {
        self.close_slider_gesture();
        let session = &self.session;
        let (controller, level) = (&session.controller, session.level.clone());
        let mut tried = session.hierarchy.clone();
        let Some(to) = tried.rename_exposed(controller.graph(), controller.registry(), &level, from, typed)? else {
            return Ok(());
        };
        // What came before, such as an undo, says nothing here.
        let _ = tried.take_panel_notes();
        self.session.step_name = Some(format!("rename {}", shown(from)));
        let mut done = false;
        let words = self.words_of(|app| {
            app.edit(|app| {
                done = app.change_hierarchy("rename", |hierarchy, _| {
                    *hierarchy = tried;
                    Ok(())
                });
                if done {
                    app.follow_rename(&level, from, &to);
                    let (from, to) = (from.to_string(), to.clone());
                    app.session.edits.note_renamed(Renamed { level, from, to });
                    app.commit();
                }
            });
        });
        self.session.step_name = None;
        if done {
            self.say_with(&format!("{} is now called {}.", shown(from), shown(&to)), words);
        } else if let Some((words, _)) = words {
            self.alerts.warn(words);
        }
        Ok(())
    }

    /// Keeps what the player has on the item called `from` on the surface of
    /// `level` on it: it is called `to` now. Before the pane and the clip
    /// lights are read again.
    pub(crate) fn follow_rename(&mut self, level: &ModulePath, from: &str, to: &str) {
        let session = &mut self.session;
        let hierarchy = &session.hierarchy;
        if let Some(tile) = hierarchy.surface_tile(level) {
            let outer = level.parent().and_then(|parent| hierarchy.surface_tile(&parent));
            let outer = outer.map(|outer| (outer.0, level.last()));
            session.clip_holds.rename(tile.0, outer, from, to);
        }
        if session.level != *level {
            return;
        }
        for name in session.pane.names.iter_mut().flatten() {
            if name == from {
                *name = to.to_string();
            }
        }
        session.pane.edit.follow_rename(from, to);
        match self.overlays.pane_menu_mut() {
            Some(PaneMenu::Item { part, .. }) => follow(part, from, to),
            Some(PaneMenu::Meter { item, .. }) if item == from => *item = to.to_string(),
            _ => {}
        }
    }
}
