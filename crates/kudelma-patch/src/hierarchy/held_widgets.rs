//! The widgets of crossing grids that cannot be drawn, set aside from their
//! designed panels while the patch is open and written back with it
//! (`docs/design/panels.md`, A crossing grid on a designed panel).
//!
//! A grid on a module this build does not have has no size and no cells to
//! draw. Its widget keeps its kind and its place in the file, so the panel
//! is as it was once the module is there again. While the patch is open the
//! widget is not on the panel at all: every widget on a panel has an item it
//! draws, so the surface, the panel editor and the reading order never meet
//! one that draws nothing.

use super::*;
use crate::PanelWidget;
use crate::panel::kinds::panel_facts;
use panels::LiveKinds;

/// The widgets set aside, by the key of their panel's definition (`None`
/// for the front panel), each with its place in the panel's list of widgets.
/// An entry is never dropped, also when its definition goes, as on
/// Dissolve: an Undo can bring the definition back, and its widget with it.
/// A definition that is gone writes nothing, so its entry is never written.
/// A copy is written through [`Hierarchy::with_held_widgets`], so a pasted
/// definition sets the widget aside again under its own key.
pub(super) type HeldWidgets = BTreeMap<Option<String>, Vec<(usize, PanelWidget)>>;

impl Hierarchy {
    /// Sets aside the widget of each grid on a designed panel that cannot
    /// be drawn ([`crate::ItemFacts::is_held`]). One that is aside already
    /// stays as it was first set aside. Loading and every sync do this
    /// before the surfaces are read.
    pub(super) fn set_held_widgets_aside(&mut self, graph: &Graph) {
        let levels: Vec<ModulePath> = std::iter::once(ModulePath::root())
            .chain(self.instances.keys().cloned())
            .filter(|level| self.panel_at(level).is_some())
            .collect();
        let kinds = LiveKinds::new(self, graph);
        let held: Vec<(ModulePath, BTreeSet<String>)> = levels
            .iter()
            .filter_map(|level| {
                let names: BTreeSet<String> = panel_facts(&kinds, level, self.surface_items(level))
                    .into_iter()
                    .filter(|(_, facts)| facts.is_held())
                    .map(|(name, _)| name)
                    .collect();
                (!names.is_empty()).then(|| (level.clone(), names))
            })
            .collect();
        for (level, names) in held {
            let binds = |panel: &DesignedPanel| panel.widgets.iter().any(|w| names.contains(&w.bind));
            // Only a panel with such a widget is borrowed to change: to
            // borrow it is to say that it changed.
            if !self.panel_at(&level).is_some_and(binds) {
                continue;
            }
            let key = self.instances.get(&level).map(|instance| instance.key.clone());
            let Some(panel) = self.panel_mut(&level) else {
                continue;
            };
            let mut aside = Vec::new();
            for (at, widget) in std::mem::take(&mut panel.widgets).into_iter().enumerate() {
                if names.contains(&widget.bind) {
                    aside.push((at, widget));
                } else {
                    panel.widgets.push(widget);
                }
            }
            let stored = self.held_widgets.entry(key).or_default();
            for (at, widget) in aside {
                if !stored.iter().any(|(_, kept)| kept.bind == widget.bind) {
                    stored.push((at, widget));
                }
            }
        }
    }

    /// `panel`, the panel of the definition `key` (`None` for the front
    /// panel) as it is written, with the widgets set aside from it put back
    /// at their places. Only the widget of a grid that `exposed`, the
    /// written list, still has, and that the panel has no widget for, goes
    /// back.
    pub(super) fn with_held_widgets(
        &self,
        key: Option<&str>,
        panel: Option<DesignedPanel>,
        exposed: &[Exposed],
    ) -> Option<DesignedPanel> {
        let mut panel = panel?;
        let Some(stored) = self.held_widgets.get(&key.map(str::to_string)) else {
            return Some(panel);
        };
        let mut back: Vec<&(usize, PanelWidget)> = stored
            .iter()
            .filter(|(_, widget)| exposed.iter().any(|e| e.is_control() && e.name == widget.bind))
            .filter(|(_, widget)| !panel.widgets.iter().any(|w| w.bind == widget.bind))
            .collect();
        back.sort_by_key(|(at, _)| *at);
        for (at, widget) in back {
            let at = (*at).min(panel.widgets.len());
            panel.widgets.insert(at, widget.clone());
        }
        Some(panel)
    }
}
