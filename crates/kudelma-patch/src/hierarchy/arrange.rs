//! Arranging a designed panel in the live patch (`docs/design/panels.md`,
//! Arranging).

use super::*;
use crate::panel::arrange::{Arranging, PanelPart};

/// What [`Hierarchy::remove_parts`] took away.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RemovedParts {
    /// The widgets, each with its exposed item.
    pub controls: usize,
    /// The labels.
    pub labels: usize,
    /// The frames. What they held stays.
    pub frames: usize,
    /// The widgets that moved to fit, into a place that came free.
    pub moved: usize,
}

impl Hierarchy {
    /// The panel of `level`, to be changed: the designed one, or the derived
    /// one written out. `None` for a level that is gone.
    pub fn arranging(&self, graph: &Graph, level: &ModulePath) -> Option<Arranging> {
        if !level.is_root() {
            self.instances.get(level)?;
        }
        #[cfg(any(test, feature = "test-follows"))]
        crate::panel::test_support::arranging();
        let items = self.item_facts_at(graph, level);
        Some(Arranging::new(self.panel_at(level), items))
    }

    /// Gives `level` this panel, [`Arranging::to_save`] after a change, or
    /// `None` for the derived one. True when
    /// that changed the patch. A sync follows, as after any edit. A panel
    /// that is the same is not written, so a linked definition stays one.
    pub fn set_panel(&mut self, level: &ModulePath, panel: Option<DesignedPanel>) -> bool {
        let key = self.instances.get(level).map(|instance| instance.key.clone());
        if (key.is_none() && !level.is_root()) || self.panel_at(level) == panel.as_ref() {
            return false;
        }
        match key {
            Some(key) => {
                if let Some(definition) = self.definitions.get_mut(&key) {
                    definition.panel = panel;
                }
            }
            None => self.top.panel = panel,
        }
        true
    }

    /// Takes `parts` off the panel of `level`: a widget with its exposed
    /// item, and a label or a frame. What is gone already is not counted,
    /// and neither is a select's Member control, which stays.
    pub fn remove_parts(&mut self, graph: &Graph, level: &ModulePath, parts: &[PanelPart]) -> RemovedParts {
        let mut removed = RemovedParts::default();
        let stays = |e: &Exposed| e.module == MEMBER_LID;
        for part in parts {
            if let PanelPart::Widget(name) = part
                && !self.surface_items(level).iter().any(|e| e.name == *name && stays(e))
                && (self.unexpose_name(level, name) || self.unexpose_control(level, name))
            {
                removed.controls += 1;
            }
        }
        // A panel that lays itself out has no more to take away.
        let designed = self.panel_at(level).is_some();
        let Some(arranging) = self.arranging(graph, level).filter(|_| designed) else {
            return removed;
        };
        for part in parts.iter().filter(|part| arranging.panel().has(part)) {
            match part {
                PanelPart::Widget(_) => {}
                PanelPart::Label(_) => removed.labels += 1,
                PanelPart::Frame(_) => removed.frames += 1,
            }
        }
        if removed != RemovedParts::default() {
            let arranged = arranging.without_marks(parts);
            removed.moved = arranged.moved.len();
            self.set_panel(level, Some(arranged.panel().clone()));
        }
        removed
    }
}
