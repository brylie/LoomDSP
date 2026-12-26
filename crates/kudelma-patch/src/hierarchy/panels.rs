//! Designed panels in the live patch: what each item is, and keeping every
//! panel matched to its surface (`docs/design/panels.md`, The panel editor).

use super::*;
use crate::panel::MAX_SIDE;
use crate::panel::kinds::{Behind, Indexes, ItemKinds, facts, panel_facts};
use crate::warning::LISTED_REPAIRS;
use crate::{ItemFacts, PanelItem, PanelRepair};

/// Why an item cannot be exposed on a designed panel with no room left.
pub const PANEL_FULL: &str = "The panel is full";

/// What to say of panels an edit outgrew. Bookkeeping, not state: two
/// hierarchies are equal whatever they have to say.
#[derive(Debug, Clone, Default)]
pub(super) struct PanelNotes {
    /// The first lines of what the edits since the last
    /// [`Hierarchy::take_panel_notes`] say.
    said: Vec<String>,
    /// How many more lines there are.
    more: usize,
    /// What each designed panel had no room for at the last sync, by its
    /// definition's key, or `None` for the front panel.
    no_room: BTreeMap<Option<String>, NoRoom>,
}

impl PanelNotes {
    /// Says `line`, or counts it when enough is said already: a patch can
    /// have thousands of items with no room.
    fn say(&mut self, line: impl FnOnce() -> String) {
        if self.said.len() < LISTED_REPAIRS {
            self.said.push(line());
        } else {
            self.more += 1;
        }
    }

    /// Takes the panel of the definition `key` as one that has just come:
    /// what brought it says what it has no room for.
    pub(super) fn arrived(&mut self, key: &str) {
        self.no_room.remove(&Some(key.to_string()));
    }
}

/// The items that have no widget on one panel. An item is known by what it
/// stands for, which a rename keeps, and by its name, which moving its
/// module into a sub-patch keeps.
#[derive(Debug, Clone, Default)]
struct NoRoom {
    items: BTreeSet<(u32, ItemRef)>,
    names: BTreeSet<String>,
}

impl NoRoom {
    /// True when `item` had no room already.
    fn knows(&self, item: &Exposed) -> bool {
        self.names.contains(&item.name) || self.items.contains(&(item.module, item.item.clone()))
    }
}

impl PartialEq for PanelNotes {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// The live patch, as [`ItemKinds`].
pub(super) struct LiveKinds<'a> {
    hierarchy: &'a Hierarchy,
    graph: &'a Graph,
    indexes: Indexes<'a>,
}

impl<'a> LiveKinds<'a> {
    /// The patch `hierarchy` of the modules in `graph`.
    pub(super) fn new(hierarchy: &'a Hierarchy, graph: &'a Graph) -> Self {
        Self {
            hierarchy,
            graph,
            indexes: Indexes::default(),
        }
    }
}

impl<'a> LiveKinds<'a> {
    /// The entry on the surface of the definition `key` that `item` names
    /// from outside, found by an index.
    pub(super) fn entry(&self, key: &str, item: &ItemRef) -> Option<&'a Exposed> {
        let (key, definition) = self.hierarchy.definitions.get_key_value(key)?;
        self.indexes
            .of(key, &definition.exposed, definition.panel.as_ref())
            .entry(item)
    }
}

impl ItemKinds for LiveKinds<'_> {
    type Level = ModulePath;

    /// Looks the member up in the hierarchy, and then in the graph. A module
    /// this build does not have says nothing about its items.
    fn behind(&self, level: &ModulePath, exposed: &Exposed) -> Behind<ModulePath> {
        let member = level.child(exposed.module);
        let definition = self.hierarchy.instances.get(&member);
        if let Some((key, definition)) = definition.and_then(|i| self.hierarchy.definitions.get_key_value(&i.key)) {
            let index = self.indexes.of(key, &definition.exposed, definition.panel.as_ref());
            // The surface inside has its grids opened: a whole grid is the
            // entry its parts close into.
            let entry = index.entry(&exposed.item).cloned().or_else(|| {
                (exposed.is_control())
                    .then(|| super::grids::close(&definition.exposed))
                    .and_then(|closed| {
                        closed
                            .into_iter()
                            .find(|e| e.is_control() && e.is_outward(&exposed.item))
                    })
            });
            return match entry {
                Some(entry) => {
                    let shown = index.shown(&entry.name);
                    Behind::Surface(member, entry, shown)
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
        let kinds = LiveKinds::new(self, graph);
        facts(&kinds, level, exposed)
    }

    /// Every item a panel of `level` has a widget for, by its name and in
    /// the order exposed, and what is known of it: a crossing grid is one
    /// item under its own name (`panel_facts`).
    pub fn item_facts_at(&self, graph: &Graph, level: &ModulePath) -> Vec<PanelItem> {
        let kinds = LiveKinds::new(self, graph);
        panel_facts(&kinds, level, self.surface_items(level))
    }

    /// The designed panel of the tile `instance`, or `None` for a surface
    /// that lays itself out and for a tile that is no instance.
    pub fn panel_of(&self, instance: ModuleId) -> Option<&DesignedPanel> {
        self.panel_at(self.surface_path(instance)?)
    }

    /// Width and height of the surface the tile `instance` shows, in grid
    /// units, or `None` for a tile that has none.
    pub fn surface_size(&self, graph: &Graph, instance: ModuleId) -> Option<(u8, u8)> {
        let level = self.surface_path(instance)?;
        let items = self.item_facts_at(graph, level);
        Some(crate::panel::surface_size(self.panel_at(level), &items))
    }

    /// The items on the surface of `level`, in the order exposed: a
    /// definition's, or the front panel's.
    pub fn surface_items(&self, level: &ModulePath) -> &[Exposed] {
        if level.is_root() {
            return &self.top.exposed;
        }
        self.definition_at(level).map_or(&[], |d| &d.exposed)
    }

    /// The designed panel of `level`, or `None` for a surface that lays
    /// itself out.
    pub fn panel_at(&self, level: &ModulePath) -> Option<&DesignedPanel> {
        if level.is_root() {
            return self.top.panel.as_ref();
        }
        self.definition_at(level)?.panel.as_ref()
    }

    /// The same, to change.
    pub(super) fn panel_mut(&mut self, level: &ModulePath) -> Option<&mut DesignedPanel> {
        if level.is_root() {
            return self.top.panel.as_mut();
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
        self.set_held_widgets_aside(graph);
        // Settling never changes what a saved kind is shown as, so every
        // surface is read before any is settled.
        let kinds = LiveKinds::new(self, graph);
        let items: Vec<(ModulePath, Vec<PanelItem>)> = levels
            .into_iter()
            .map(|level| {
                let items = panel_facts(&kinds, &level, self.surface_items(&level));
                (level, items)
            })
            .collect();
        for (level, items) in items {
            let Some(mut panel) = self.panel_at(&level).cloned() else {
                continue;
            };
            let repairs = panel.settle(&items);
            // Only a panel that changed is written: to borrow a definition
            // to change is to say that it did, and then every surface is
            // looked at again.
            if self.panel_at(&level) != Some(&panel)
                && let Some(saved) = self.panel_mut(&level)
            {
                *saved = panel;
            }
            if repairs.contains(&PanelRepair::Tall) {
                let name = self.panel_name(&level);
                self.panel_notes
                    .say(|| format!("{name} is now taller than {MAX_SIDE} rows."));
            }
        }
        self.give_mark_keys();
        self.note_no_room(graph, true);
    }

    /// Gives a key to each label and frame that has none, which has just
    /// come: from a file, a paste, or an insert.
    pub(super) fn give_mark_keys(&mut self) {
        let lacks = |panel: &Option<DesignedPanel>| panel.as_ref().is_some_and(DesignedPanel::lacks_keys);
        if lacks(&self.top.panel)
            && let Some(panel) = &mut self.top.panel
        {
            panel.give_keys();
        }
        if self.definitions.values().any(|d| lacks(&d.panel)) {
            for panel in self.definitions.values_mut().filter_map(|d| d.panel.as_mut()) {
                panel.give_keys();
            }
        }
    }

    /// Takes the items that have no widget as they are, so that only a
    /// later one is said: what opened the patch says the ones it found.
    pub(super) fn note_panels(&mut self, graph: &Graph) {
        self.note_no_room(graph, false);
    }

    /// Notes the items that have no widget on their panel. With `say`, each
    /// that had one, or was not there, at the last sync is said. One on a
    /// panel that was not there is not: what brought the panel says it.
    fn note_no_room(&mut self, graph: &Graph, say: bool) {
        let mut notes = std::mem::take(&mut self.panel_notes);
        let mut no_room = BTreeMap::new();
        for level in std::iter::once(ModulePath::root()).chain(self.instances.keys().cloned()) {
            let Some(panel) = self.panel_at(&level) else {
                continue;
            };
            let key = self.instances.get(&level).map(|instance| instance.key.clone());
            let before = notes.no_room.remove(&key);
            let shown: BTreeSet<&str> = panel.widgets.iter().map(|w| w.bind.as_str()).collect();
            let mut now = NoRoom::default();
            // A grid is one item, under its own name. One that cannot be
            // drawn has no widget for another reason (`ItemFacts::is_held`).
            for item in &grids::close(self.surface_items(&level)) {
                if shown.contains(item.name.as_str())
                    || (item.is_control() && self.item_facts(graph, &level, item).is_held())
                {
                    continue;
                }
                if say && before.as_ref().is_some_and(|before| !before.knows(item)) {
                    notes.say(|| format!("{} has no room for \"{}\".", self.panel_name(&level), item.name));
                }
                now.items.insert((item.module, item.item.clone()));
                now.names.insert(item.name.clone());
            }
            no_room.insert(key, now);
        }
        notes.no_room = no_room;
        self.panel_notes = notes;
    }

    /// The panel of `level`, as a sentence starts with it.
    fn panel_name(&self, level: &ModulePath) -> String {
        match self.definition_at(level) {
            Some(definition) => format!("The {} panel", definition.metadata.name),
            None => "The front panel".to_string(),
        }
    }

    /// What the edits since the last call have to say of panels they
    /// outgrew, the first three lines and then a count (panels.md, Saved
    /// format).
    pub fn take_panel_notes(&mut self) -> Vec<String> {
        let mut said = std::mem::take(&mut self.panel_notes.said);
        match std::mem::take(&mut self.panel_notes.more) {
            0 => {}
            more => said.push(format!("And {more} more.")),
        }
        said
    }

    /// True when the panel of `level` has room for `item` of `member`, or
    /// lays itself out.
    pub(super) fn panel_has_room(&self, graph: &Graph, level: &ModulePath, member: u32, item: &ItemRef) -> bool {
        let Some(panel) = self.panel_at(level) else {
            return true;
        };
        let kinds = LiveKinds::new(self, graph);
        let items = panel_facts(&kinds, level, self.surface_items(level));
        let new = Exposed {
            hover: None,
            name: String::new(),
            module: member,
            item: item.clone(),
            range: None,
            grid: None,
        };
        panel.has_room(&items, &facts(&kinds, level, &new))
    }
}
