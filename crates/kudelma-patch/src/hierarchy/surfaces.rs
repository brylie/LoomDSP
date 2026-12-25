//! What each sub-patch tile's surface shows, worked out once for each edit.
//!
//! The canvas asks which widget shows which item, as what, and which module
//! is behind it, for every widget and at every telemetry message. Finding
//! that in the definitions takes a search for each widget, so the answers
//! are kept for the whole patch. Every sync renews them
//! ([`Hierarchy::refresh_surfaces`]).
//!
//! The answers say which hierarchy they are the answers of ([`Stamp`]). When
//! the hierarchy has changed since, they are not used, and a question is
//! answered from the definitions instead. So a kept answer is never wrong.

use super::panels::LiveKinds;
use super::*;
use crate::panel::kinds::{look, named_facts};
use kudelma_core::WidgetKind;
use std::collections::HashMap;
use std::ops::{Deref, DerefMut};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// Names one state of a value: two values with one stamp are equal, because
/// a copy keeps the stamp and a change takes a new one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stamp(u64);

impl Stamp {
    /// A stamp no value has.
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

/// A value that takes a new stamp whenever it is borrowed to change. Two are
/// equal when their values are.
#[derive(Debug, Clone)]
pub(super) struct Stamped<T> {
    value: T,
    stamp: Stamp,
}

impl<T> Stamped<T> {
    /// `value`, with a stamp of its own.
    pub fn new(value: T) -> Self {
        Self {
            value,
            stamp: Stamp::new(),
        }
    }
}

impl<T: PartialEq> PartialEq for Stamped<T> {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
}

impl<T> Deref for Stamped<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.value
    }
}

impl<T> DerefMut for Stamped<T> {
    fn deref_mut(&mut self) -> &mut T {
        self.stamp = Stamp::new();
        &mut self.value
    }
}

/// Which widget shows which item, on the surface of one definition.
#[derive(Debug, Default, PartialEq)]
pub struct SurfaceMap {
    /// The item of each widget, in the panel's order. `None` for a widget
    /// with no item, which a settled panel never has.
    items: Vec<Option<ItemIndex>>,
    /// The widget of each item, in the order exposed.
    widgets: Vec<Option<usize>>,
}

impl SurfaceMap {
    /// The map of a surface. A designed panel lists its widgets in focus
    /// order ([`DesignedPanel`]); a surface that lays itself out has one for
    /// each exposed item, in the order exposed. A whole grid that can be
    /// drawn, one `grids` gives a widget for, has one widget, shown by its
    /// first part, and every part of it has that widget: on a designed
    /// panel, the widget bound to the grid's own name (panels.md, A crossing
    /// grid on a designed panel).
    fn new(exposed: &[Exposed], panel: Option<&DesignedPanel>, grids: &[Option<WidgetKind>]) -> Self {
        let single = |item: &Exposed| item.grid.is_none() && !item.is_control();
        let draws_grid = |index: usize| grids.get(index).is_some_and(Option::is_some);
        let items: Vec<Option<ItemIndex>> = match panel {
            Some(panel) => {
                let mut names = HashMap::new();
                for (index, item) in exposed.iter().enumerate() {
                    let name = match &item.grid {
                        Some(grid) if draws_grid(index) => grid.name.as_str(),
                        _ if single(item) => item.name.as_str(),
                        _ => continue,
                    };
                    names.entry(name).or_insert(ItemIndex(index));
                }
                let bound = |w: &crate::PanelWidget| names.get(w.bind.as_str()).copied();
                panel.widgets.iter().map(bound).collect()
            }
            None => (exposed.iter().enumerate())
                .filter(|(index, item)| single(item) || draws_grid(*index))
                .map(|(index, _)| Some(ItemIndex(index)))
                .collect(),
        };
        let mut widgets = vec![None; exposed.len()];
        for (widget, item) in items.iter().enumerate() {
            if let Some(item) = item {
                widgets[item.0].get_or_insert(widget);
            }
        }
        for index in 0..exposed.len() {
            if let Some(first) = super::grids::first_of(exposed, index).filter(|_| widgets[index].is_none()) {
                widgets[index] = widgets[first];
            }
        }
        Self { items, widgets }
    }

    /// How many widgets the surface has.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// True for a surface with no widgets.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// The item the widget at `widget` shows.
    pub fn item(&self, widget: usize) -> Option<ItemIndex> {
        self.items.get(widget).copied().flatten()
    }

    /// The widget that shows `item`.
    pub fn widget(&self, item: ItemIndex) -> Option<usize> {
        self.widgets.get(item.0).copied().flatten()
    }
}

/// What the surface of one sub-patch tile, or the front panel, shows.
#[derive(Debug)]
struct Surface {
    map: Arc<SurfaceMap>,
    /// What each item is shown as, in the order exposed.
    kinds: Vec<WidgetKind>,
    /// What each display reads, in the order exposed. `None` for a control.
    displays: Vec<Option<(ModuleId, ItemRef)>>,
}

/// The surfaces of a whole patch, and the hierarchy they were read from.
#[derive(Debug)]
struct Read {
    of: [Stamp; 4],
    surfaces: BTreeMap<ModuleId, Surface>,
}

/// The surfaces read at the last sync. Bookkeeping, not state: two
/// hierarchies are equal whatever they have read.
#[derive(Debug, Clone, Default)]
pub(super) struct Surfaces(Option<Arc<Read>>);

impl PartialEq for Surfaces {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Hierarchy {
    /// The stamps of what a surface is read from.
    fn surface_stamps(&self) -> [Stamp; 4] {
        [
            self.ids.stamp,
            self.definitions.stamp,
            self.instances.stamp,
            self.top.stamp,
        ]
    }

    /// True when every surface is as last read.
    pub fn surfaces_are_read(&self) -> bool {
        self.surfaces
            .0
            .as_ref()
            .is_some_and(|read| read.of == self.surface_stamps())
    }

    /// Reads every surface again, if the hierarchy has changed since the
    /// last time.
    pub fn refresh_surfaces(&mut self, graph: &Graph) {
        if self.surfaces_are_read() {
            return;
        }
        let kinds = LiveKinds::new(self, graph);
        let mut maps: BTreeMap<&str, Arc<SurfaceMap>> = BTreeMap::new();
        let mut surfaces = BTreeMap::new();
        for (path, instance) in self.instances.iter() {
            let (Some(id), Some(definition)) = (self.ids.get(path), self.definitions.get(&instance.key)) else {
                continue;
            };
            let grids = self.drawn_grids(graph, path);
            // One map per definition: every instance of it draws the same
            // grids, since a grid entry reaches its module the same way in
            // each. A grid is never reached through a slot, whose part could
            // differ by instance: the reader refuses a grid on a slot, and
            // Make slot drops a whole grid (sub-patches.md, Exposing a whole
            // crossing grid).
            let map = maps
                .entry(&instance.key)
                .or_insert_with(|| Arc::new(SurfaceMap::new(&definition.exposed, definition.panel.as_ref(), &grids)));
            surfaces.insert(id, self.read_one(&kinds, path, Arc::clone(map), &grids));
        }
        let top = ModulePath::root();
        let grids = self.drawn_grids(graph, &top);
        let map = Arc::new(SurfaceMap::new(&self.top.exposed, self.top.panel.as_ref(), &grids));
        surfaces.insert(FRONT_PANEL, self.read_one(&kinds, &top, map, &grids));
        self.surfaces = Surfaces(Some(Arc::new(Read {
            of: self.surface_stamps(),
            surfaces,
        })));
    }

    /// The surface of `level`, whose widgets are `map`'s. `grids` gives the
    /// first part of each grid drawn its grid widget.
    fn read_one(
        &self,
        kinds: &LiveKinds<'_>,
        level: &ModulePath,
        map: Arc<SurfaceMap>,
        grids: &[Option<WidgetKind>],
    ) -> Surface {
        let exposed = self.surface_items(level);
        let facts = named_facts(kinds, level, exposed);
        let mut shown = vec![None; facts.len()];
        for (item, widget) in map.widgets.iter().enumerate() {
            let panel = self.panel_at(level);
            shown[item] = panel.zip(*widget).map(|(panel, widget)| &panel.widgets[widget]);
        }
        Surface {
            map,
            kinds: facts
                .iter()
                .zip(shown)
                .zip(grids.iter().chain(std::iter::repeat(&None)))
                .map(|(((_, facts), widget), grid)| {
                    grid.unwrap_or_else(|| widget.map_or(facts.own, |w| w.shown(facts)))
                })
                .collect(),
            displays: exposed
                .iter()
                .map(|exposed| self.display_behind(level, exposed, |key, item| kinds.entry(key, item)))
                .collect(),
        }
    }

    /// The surface of `instance` as last read, if it is as the hierarchy is
    /// now.
    fn read_surface(&self, instance: ModuleId) -> Option<&Surface> {
        if !self.surfaces_are_read() {
            return None;
        }
        self.surfaces.0.as_ref()?.surfaces.get(&instance)
    }

    /// Which widget shows which item on the sub-patch tile `instance`.
    pub fn surface_map(&self, instance: ModuleId) -> Arc<SurfaceMap> {
        match self.read_surface(instance) {
            Some(surface) => Arc::clone(&surface.map),
            None => Arc::new(
                self.surface_path(instance)
                    .map(|level| {
                        // With no graph, every grid counts as drawn. Only a
                        // grid on a missing module differs, until the sync
                        // reads the surfaces again.
                        let exposed = self.surface_items(level);
                        let grids: Vec<Option<WidgetKind>> = (0..exposed.len())
                            .map(|index| super::grids::first_part(exposed, index).then_some(WidgetKind::Knob))
                            .collect();
                        SurfaceMap::new(exposed, self.panel_at(level), &grids)
                    })
                    .unwrap_or_default(),
            ),
        }
    }

    /// The widget `item` has on the surface of `instance`: the one its
    /// designed panel gives it, or the one the inner tile shows for it
    /// (panels.md, The same widget on both sides). A member that cannot be
    /// found gets a knob; its control then moves nothing.
    pub fn shown_kind(&self, graph: &Graph, instance: ModuleId, item: ItemIndex) -> WidgetKind {
        if let Some(surface) = self.read_surface(instance) {
            return surface.kinds.get(item.0).copied().unwrap_or(WidgetKind::Knob);
        }
        self.find_kind(graph, instance, item)
    }

    /// [`Hierarchy::shown_kind`], from the definitions.
    pub(super) fn find_kind(&self, graph: &Graph, instance: ModuleId, item: ItemIndex) -> WidgetKind {
        let Some(exposed) = self.exposed_item(instance, item) else {
            return WidgetKind::Knob;
        };
        let Some(level) = self.surface_path(instance) else {
            return WidgetKind::Knob;
        };
        if let Some((_, spec)) = self.grid_at(graph, instance, item) {
            return WidgetKind::Crossings { spec };
        }
        let facts = self.item_facts(graph, level, exposed);
        self.panel_of(instance)
            .and_then(|panel| panel.widget(&exposed.name))
            .map_or(facts.own, |widget| widget.shown(&facts))
    }

    /// The flat module the display `index` of the instance tile `instance`
    /// reads, through any depth of nesting, and which of its display values
    /// or outputs that is. `None` for a parameter, and when the module is
    /// gone. In a stack it is copy 0, as for every display (ADR-0040).
    pub fn exposed_display(&self, instance: ModuleId, index: ItemIndex) -> Option<(ModuleId, ItemRef)> {
        match self.read_surface(instance) {
            Some(surface) => surface.displays.get(index.0)?.clone(),
            None => self.find_display(instance, index),
        }
    }

    /// [`Hierarchy::exposed_display`], from the definitions.
    pub(super) fn find_display(&self, instance: ModuleId, index: ItemIndex) -> Option<(ModuleId, ItemRef)> {
        let path = self.surface_path(instance)?;
        let exposed = self.surface_items(path).get(index.0)?;
        self.display_behind(path, exposed, |key, item| {
            let mut entries = self.definitions.get(key)?.exposed.iter();
            entries.find(|entry| {
                look(1);
                entry.is_outward(item)
            })
        })
    }

    /// The module and the display or output behind `exposed`, an item on the
    /// surface of `level`. `entry` finds, on the surface of the definition it
    /// is given, the entry an item names from outside.
    fn display_behind<'a>(
        &'a self,
        level: &ModulePath,
        mut exposed: &'a Exposed,
        entry: impl Fn(&str, &ItemRef) -> Option<&'a Exposed>,
    ) -> Option<(ModuleId, ItemRef)> {
        if exposed.param().is_some() {
            return None;
        }
        let mut path = level.clone();
        loop {
            path = path.child(exposed.module);
            let Some(instance) = self.instances.get(&path) else {
                return Some((self.ids.get(&path)?, exposed.item.clone()));
            };
            exposed = entry(&instance.key, &exposed.item)?;
        }
    }
}
