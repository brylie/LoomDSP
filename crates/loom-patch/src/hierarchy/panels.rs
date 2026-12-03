//! Designed panels in the live patch: what each item is, and keeping every
//! panel matched to its surface (`docs/design/panels.md`, The panel editor).

use super::*;
use crate::panel::kinds::{Behind, ItemKinds, facts, named_facts};
use crate::{ItemFacts, PanelItem};

/// Why an item cannot be exposed on a designed panel with no room left.
pub const PANEL_FULL: &str = "The panel is full";

/// The live patch, as [`ItemKinds`].
struct LiveKinds<'a> {
    hierarchy: &'a Hierarchy,
    graph: &'a Graph,
}

impl ItemKinds for LiveKinds<'_> {
    type Level = ModulePath;

    /// Looks the member up in the hierarchy, and then in the graph. A module
    /// this build does not have says nothing about its items.
    fn behind(&self, level: &ModulePath, exposed: &Exposed) -> Behind<ModulePath> {
        let member = level.child(exposed.module);
        if let Some(definition) = self.hierarchy.definition_at(&member) {
            let entry = definition.exposed.iter().find(|e| e.outward() == exposed.item);
            return match entry {
                Some(entry) => {
                    let shown = definition.panel.as_ref().and_then(|p| p.widget(&entry.name));
                    let shown = shown.map(|w| w.kind);
                    Behind::Surface(member, entry.clone(), shown)
                }
                None => Behind::Nothing,
            };
        }
        let node = self.hierarchy.ids.get(&member).and_then(|id| self.graph.node(id));
        match node {
            Some(node) if node.unknown.is_none() => Behind::Module(node.descriptor),
            _ => Behind::Nothing,
        }
    }
}

impl Hierarchy {
    /// What is known of `exposed`, an item on the surface of `level`.
    pub fn item_facts(&self, graph: &Graph, level: &ModulePath, exposed: &Exposed) -> ItemFacts {
        let kinds = LiveKinds { hierarchy: self, graph };
        facts(&kinds, level, exposed)
    }

    /// Every item on the surface of `level`, in the order exposed, by its
    /// name, and what is known of it.
    pub fn item_facts_at(&self, graph: &Graph, level: &ModulePath) -> Vec<PanelItem> {
        let kinds = LiveKinds { hierarchy: self, graph };
        named_facts(&kinds, level, self.surface_items(level))
    }

    /// The designed panel of the tile `instance`, or `None` for a surface
    /// that lays itself out and for a tile that is no instance.
    pub fn panel_of(&self, instance: ModuleId) -> Option<&DesignedPanel> {
        self.definition_of(instance)?.panel.as_ref()
    }

    /// The items on the surface of `level`, in the order exposed: a
    /// definition's, or the front panel's.
    pub fn surface_items(&self, level: &ModulePath) -> &[Exposed] {
        if level.is_root() {
            return &self.top_exposed;
        }
        self.definition_at(level).map_or(&[], |d| &d.exposed)
    }

    /// The designed panel of `level`, or `None` for a surface that lays
    /// itself out.
    pub fn panel_at(&self, level: &ModulePath) -> Option<&DesignedPanel> {
        if level.is_root() {
            return self.top_panel.as_ref();
        }
        self.definition_at(level)?.panel.as_ref()
    }

    /// The same, to change.
    pub(super) fn panel_mut(&mut self, level: &ModulePath) -> Option<&mut DesignedPanel> {
        if level.is_root() {
            return self.top_panel.as_mut();
        }
        let key = &self.instances.get(level)?.key;
        self.definitions.get_mut(key)?.panel.as_mut()
    }

    /// Settles every designed panel in the patch, so each shows what its
    /// surface exposes now: after an item came, went, or became another
    /// kind of widget, at this level or at one inside it. Every sync does
    /// this, so what an edit leaves is what loading the file would give.
    pub(super) fn settle_panels(&mut self, graph: &Graph) {
        let levels: Vec<ModulePath> = std::iter::once(ModulePath::root())
            .chain(self.instances.keys().cloned())
            .filter(|level| self.panel_at(level).is_some())
            .collect();
        for level in levels {
            let kinds = LiveKinds { hierarchy: self, graph };
            let items = named_facts(&kinds, &level, self.surface_items(&level));
            if let Some(panel) = self.panel_mut(&level) {
                panel.settle(&items);
            }
        }
    }

    /// True when the panel of `level` has room for `item` of `member`, or
    /// lays itself out.
    pub(super) fn panel_has_room(&self, graph: &Graph, level: &ModulePath, member: u32, item: &ItemRef) -> bool {
        let Some(panel) = self.panel_at(level) else {
            return true;
        };
        let kinds = LiveKinds { hierarchy: self, graph };
        let items = named_facts(&kinds, level, self.surface_items(level));
        let new = Exposed {
            name: String::new(),
            module: member,
            item: item.clone(),
            range: None,
        };
        panel.has_room(&items, &facts(&kinds, level, &new))
    }
}
