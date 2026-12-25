//! Edits surface parameters and follows them down to their targets.

#![expect(
    clippy::disallowed_methods,
    reason = "edge: the sub-patch hierarchy resolves the port and parameter names its files and edits hold (ADR-0080)"
)]

use super::*;
use kudelma_core::{ModuleDescriptor, Widget, WidgetKind};

/// What lies behind an exposure after following every nested surface and slot.
enum Binding {
    Parameter((ModuleId, String)),
    EmptySlot(ModuleId),
}

impl Binding {
    /// The parameter an edit can reach, while the binding has one.
    fn parameter(self) -> Option<(ModuleId, String)> {
        match self {
            Self::Parameter(target) => Some(target),
            Self::EmptySlot(_) => None,
        }
    }
}

/// The place of an item in its definition's exposed list. It is not the
/// index of a widget: a designed panel can show the items in another order
/// (panels.md, The panel editor). The app's widget index
/// is a type of its own, so one cannot be passed for the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ItemIndex(pub usize);

/// The thing a display widget of a module shows, when it can be exposed: a
/// display value for a light, a readout, and a meter bound to one, and an
/// output for a scope and any other meter. `None` for a control and for the
/// displays a surface cannot show (panels.md, Exposed controls in a
/// sub-patch).
pub fn shown_item(descriptor: &ModuleDescriptor, widget: &Widget) -> Option<ItemRef> {
    match widget.kind {
        WidgetKind::Light | WidgetKind::Readout { .. } => Some(ItemRef::display(widget.bind())),
        WidgetKind::Meter if descriptor.meter_display(widget).is_some() => Some(ItemRef::display(widget.bind())),
        // Audio Out's meter is on its input, which a surface cannot show
        // (module-faces.md, The meter in a port row).
        WidgetKind::Meter if descriptor.output_index(widget.bind()).is_none() => None,
        WidgetKind::Meter | WidgetKind::Scope => Some(ItemRef::output(widget.bind())),
        // A contour face stands for its module's level display, which it
        // shows as its dots, and a bar face for the display its cells show:
        // the Transport's beat, or a counter's step. So each can still be
        // exposed (module-faces.md, The contour form, The level; The bar
        // form; Counting steps).
        WidgetKind::Face { .. } => match widget.face_spec()?.draws {
            kudelma_core::FaceDraw::Contour(draw) => draw.level.map(ItemRef::display),
            kudelma_core::FaceDraw::Bar(draw) => draw.shown().map(ItemRef::display),
            // A lamp column stands for the display of the port in use, as
            // Step Select's `step` (module-faces.md, The lamp column).
            kudelma_core::FaceDraw::Lamps(draw) => Some(ItemRef::display(draw.lit.display())),
            _ => None,
        },
        // A ring draws its step out of its module's length parameter, which
        // a surface does not carry, so it is not exposed, as no control is.
        _ => None,
    }
}

/// A module's type ID, also for one this build does not have.
pub(super) fn node_kind(node: &kudelma_core::Node) -> &str {
    let unknown = node.unknown.as_ref().map(|unknown| unknown.kind.as_str());
    unknown.unwrap_or(node.descriptor.id)
}

impl Hierarchy {
    /// Every item the tile `instance` exposes, in the order exposed. Empty
    /// for a tile that is not an instance.
    pub fn exposed_items(&self, instance: ModuleId) -> impl Iterator<Item = (ItemIndex, &Exposed)> {
        self.surface_path(instance)
            .map_or(&[][..], |level| self.surface_items(level))
            .iter()
            .enumerate()
            .map(|(index, exposed)| (ItemIndex(index), exposed))
    }

    /// The item `index` of the tile `instance`.
    pub fn exposed_item(&self, instance: ModuleId, index: ItemIndex) -> Option<&Exposed> {
        self.surface_items(self.surface_path(instance)?).get(index.0)
    }

    /// The place of the item called `name` on the tile `instance`.
    pub fn exposed_index(&self, instance: ModuleId, name: &str) -> Option<ItemIndex> {
        self.exposed_items(instance)
            .find(|(_, exposed)| exposed.name == name)
            .map(|(index, _)| index)
    }

    /// The exposed name of `instance` that stands for the flat parameter
    /// `target`, through any depth of nesting.
    pub fn exposed_name_for(&self, instance: &ModulePath, target: &(ModuleId, String)) -> Option<String> {
        if self.member_target(instance).as_ref() == Some(target) {
            return Some(MEMBER_PARAM.to_string());
        }
        let definition = self.definition_at(instance)?;
        definition
            .exposed
            .iter()
            .find(|e| self.resolve_exposed(instance, e).as_ref() == Some(target))
            .map(|e| e.name.clone())
    }

    /// The flat module and parameter an exposed entry of the definition at
    /// `instance` stands for.
    pub fn resolve_exposed(&self, instance: &ModulePath, exposed: &Exposed) -> Option<(ModuleId, String)> {
        self.binding(instance, exposed)?.parameter()
    }

    /// The empty slot that prevents the surface widget from reaching a parameter.
    pub fn exposed_empty_slot(&self, instance: ModuleId, index: ItemIndex) -> Option<ModuleId> {
        let path = self.surface_path(instance)?;
        let exposed = self.surface_items(path).get(index.0)?;
        match self.binding(path, exposed)? {
            Binding::EmptySlot(slot) => Some(slot),
            Binding::Parameter(_) => None,
        }
    }

    /// Follows the same chain for reading, editing, and explaining an unavailable control.
    fn binding(&self, instance: &ModulePath, exposed: &Exposed) -> Option<Binding> {
        let member = instance.child(exposed.module);
        let param = exposed.param()?;
        if param == MEMBER_PARAM
            && let Some(target) = self.member_target(&member)
        {
            return Some(Binding::Parameter(target));
        }
        if let Some(definition) = self.definition_at(&member) {
            let inner = definition.exposed.iter().find(|e| e.name == param)?;
            return self.binding(&member, inner);
        }
        if self.slots.contains_key(&member) {
            return self.slot_binding(&member, param);
        }
        Some(Binding::Parameter((self.ids.get(&member)?, param.to_string())))
    }

    /// Resolves a role parameter, including an exposed parameter on a sub-patch part.
    fn slot_binding(&self, path: &ModulePath, param: &str) -> Option<Binding> {
        let state = self.slots.get(path)?;
        state.role.param(param)?;
        let Some(part) = state.part else {
            return Some(Binding::EmptySlot(self.ids.get(path)?));
        };
        let part_path = path.parent()?.child(part);
        if let Some(definition) = self.definition_at(&part_path) {
            let inner = definition.exposed.iter().find(|e| e.name == param)?;
            return self.binding(&part_path, inner);
        }
        Some(Binding::Parameter((self.ids.get(&part_path)?, state.own_param(param))))
    }

    /// The flat parameter a slot's current part supplies for a role parameter.
    pub(super) fn slot_param_target(&self, path: &ModulePath, param: &str) -> Option<(ModuleId, String)> {
        self.slot_binding(path, param)?.parameter()
    }

    /// The live value of an exposed parameter of the instance at `path`,
    /// read through any nesting and clamped to each level's range on the
    /// way in, outer first, as the flattener writes it (flattening rule 12).
    pub fn exposed_value(&self, graph: &Graph, instance: &ModulePath, exposed: &Exposed) -> Option<f32> {
        let (id, param) = self.resolve_exposed(instance, exposed)?;
        let node = graph.node(id)?;
        let value = match &node.unknown {
            Some(unknown) => unknown.params.get(&param)?.number()?,
            None => {
                let index = node.parameter_index(&param)?;
                node.descriptor.saved_values(&node.params)[index]
            }
        };
        Some(self.clamp_through(instance, exposed, value))
    }

    /// [`Hierarchy::exposed_value`] as the file holds it: a choice by its
    /// name, and what an unknown module was loaded with as it was.
    pub fn exposed_saved(&self, graph: &Graph, instance: &ModulePath, exposed: &Exposed) -> Option<SavedValue> {
        let (id, param) = self.resolve_exposed(instance, exposed)?;
        let node = graph.node(id)?;
        let value = self.exposed_value(graph, instance, exposed);
        match (value, node.parameter_index(&param)) {
            (Some(value), Some(index)) if node.unknown.is_none() => Some(node.descriptor.params[index].saved(value)),
            (Some(value), _) => Some(SavedValue::Number(value)),
            (None, _) => node.saved_param(&param),
        }
    }

    /// `value` clamped to each level's range on the way in to `exposed` of
    /// the instance at `instance`, outer first, as the flattener writes it
    /// (flattening rule 12). Every write of a value through levels uses
    /// this, so what plays is what a save and an open give.
    pub(super) fn clamp_through(&self, instance: &ModulePath, exposed: &Exposed, value: f32) -> f32 {
        self.range_chain(instance, exposed)
            .into_iter()
            .fold(value, |value, range| clamp_exposed(value, Some(range)))
    }

    /// Every finite range on the way from an exposed entry of the instance
    /// at `instance` to the flat parameter, outer first.
    fn range_chain(&self, instance: &ModulePath, exposed: &Exposed) -> Vec<(f32, f32)> {
        let own = exposed.range.filter(|r| is_span(*r));
        let mut chain: Vec<_> = own.into_iter().collect();
        chain.extend(self.further_ranges(instance, exposed));
        chain
    }

    /// The ranges of [`Hierarchy::range_chain`] a level further in, where
    /// the item is a nested sub-patch's, or that of one that fills a slot.
    pub(super) fn further_ranges(&self, instance: &ModulePath, exposed: &Exposed) -> Vec<(f32, f32)> {
        let mut member = instance.child(exposed.module);
        if let Some(slot) = self.slots.get(&member) {
            let Some(part) = slot.part else { return Vec::new() };
            member = instance.child(part);
        }
        self.definition_at(&member)
            .and_then(|definition| definition.exposed.iter().find(|e| e.name == exposed.item.name))
            .map_or_else(Vec::new, |through| self.range_chain(&member, through))
    }

    /// The range a surface control for `exposed` spans: the overlap of
    /// every level's range on the way in, or `None` when no level narrows
    /// it. Where the ranges overlap, clamping to each in turn (as
    /// [`Hierarchy::exposed_value`] does) gives the same value as clamping
    /// to the overlap, so the control and the saved value agree. Ranges
    /// that do not overlap, as another part in a slot can leave them, give
    /// the innermost one. A value clamped in turn then lands on the end of
    /// the innermost range nearest the outer ones, which clamping to this
    /// span alone does not give: 400 through 1000 to 3000, then 200 to 800,
    /// is 800. So a value to set is clamped with `clamp_through`, never to
    /// this span.
    pub fn exposed_range(&self, instance: &ModulePath, exposed: &Exposed) -> Option<(f32, f32)> {
        fold_ranges(self.range_chain(instance, exposed))
    }

    /// What the `index`th exposed entry of the instance tile `instance`
    /// stands for, or `None` when the tile is not an instance or has no
    /// such entry.
    pub fn exposed_target(&self, instance: ModuleId, index: ItemIndex) -> Option<ExposedTarget> {
        let path = self.surface_path(instance)?;
        let exposed = self.surface_items(path).get(index.0)?;
        let (module, param) = self.resolve_exposed(path, exposed)?;
        Some(ExposedTarget {
            module,
            param,
            range: self.exposed_range(path, exposed),
        })
    }

    /// The instance tile one level up that exposes `item` of the tile
    /// `member` (a module's, or a nested instance's by its exposed name),
    /// and the name it has on that surface. For a tile at the top level it
    /// is [`FRONT_PANEL`]. A whole control is found by its key, and its name
    /// is the control's, not a part's. `None` when it is not exposed.
    pub fn exposure_of(&self, member: ModuleId, item: &ItemRef) -> Option<(ModuleId, String)> {
        let path = self.ids.path_of(member)?;
        let level = path.parent()?;
        if item.kind == ItemKind::Control {
            let of = |e: &&Exposed| e.module == path.last() && e.grid.as_ref().is_some_and(|g| g.key == item.name);
            let grid = self.surface_items(&level).iter().find(of)?.grid.as_ref()?;
            return Some((self.surface_tile(&level)?, grid.name.clone()));
        }
        // A slot's part is exposed through the slot, by the role's name.
        let (lid, item) = match item.as_param() {
            Some(param) => {
                let (lid, param) = self.slot_end_for_param(&level, path.last(), param);
                (lid, ItemRef::param(param))
            }
            None => (path.last(), item.clone()),
        };
        let mut entries = self.surface_items(&level).iter();
        let entry = entries.find(|e| e.module == lid && e.item == item)?;
        Some((self.surface_tile(&level)?, entry.name.clone()))
    }

    /// The outermost surface that exposes `param` of the tile `member`,
    /// through every level above it: that instance tile, or
    /// [`FRONT_PANEL`], and the index of its surface item. `None` when nothing exposes it.
    pub fn outermost_surface(&self, member: ModuleId, param: &str) -> Option<(ModuleId, ItemIndex)> {
        let mut found = None;
        let mut at = (member, param.to_string());
        while let Some((instance, name)) = self.exposure_of(at.0, &ItemRef::param(&at.1)) {
            let index = self.exposed_index(instance, &name)?;
            found = Some((instance, index));
            at = (instance, name);
        }
        found
    }

    /// The instance tile on `level` whose exposures reach the flat
    /// parameter `target`, through any depth, and the index of the exposed
    /// entry on its surface. `None` when `target` is on `level` itself or
    /// no exposure reaches it. A parameter exposed twice resolves to the
    /// first entry.
    pub fn surface_for(&self, level: &ModulePath, target: &(ModuleId, String)) -> Option<(ModuleId, ItemIndex)> {
        let target_level = self.level_of(target.0);
        if target_level == *level || !target_level.starts_with(level) {
            return None;
        }
        let instance = target_level.prefix(level.0.len() + 1);
        let definition = self.definition_at(&instance)?;
        let index = definition
            .exposed
            .iter()
            .position(|e| self.resolve_exposed(&instance, e).as_ref() == Some(target))?;
        Some((self.ids.get(&instance)?, ItemIndex(index)))
    }

    /// Exposes `item` of the member `member` of `level` on the surface of
    /// that level (sub-patches.md, Exposing): a sub-patch's, or at the top
    /// the patch's front panel. The member
    /// is a module, or a nested instance, whose exposed names are its
    /// items. Returns the surface name: the item's label, with the member's
    /// name in front when that is taken, made unique. An
    /// item already exposed keeps its name and nothing changes. Refused for
    /// a port, for a transient parameter, for a display
    /// inside a slot or with no widget, and for a name the member does not
    /// have. The caller syncs and commits.
    pub fn expose(&mut self, graph: &Graph, level: &ModulePath, member: u32, item: &ItemRef) -> Result<String, String> {
        if !level.is_root() && !self.instances.contains_key(level) {
            return Err(EXPOSE_NO_LEVEL.to_string());
        }
        if item.kind == ItemKind::Control {
            return self
                .expose_control(graph, level, member, &item.name)
                .map(|exposed| exposed.name);
        }
        let Some(param) = item.as_param() else {
            let label = self.display_label(graph, level, member, item)?;
            self.check_room(graph, level, member, item)?;
            let tile = self.member_text(graph, level, member);
            let wanted = Exposed {
                hover: None,
                name: label,
                module: member,
                item: item.clone(),
                range: None,
                grid: None,
            };
            return Ok(self.expose_at(level, wanted, tile, Stored::default()));
        };
        // A slot's part is exposed through the slot, by the role's name;
        // a parameter only the part has is refused (sub-patches.md, Slots).
        let (member, param) = if let Some((slot_path, slot)) = self.slot_owning(level, member) {
            match slot.role_param_of(param) {
                Some(role_name) => (slot_path.last(), role_name.to_string()),
                None => {
                    let part_id = self.ids.get(&path_of_member(level, member));
                    let node = part_id.and_then(|id| graph.node(id));
                    let label = node
                        .and_then(|n| n.descriptor.params.iter().find(|p| p.name == param))
                        .map_or(param.to_string(), |p| p.label.to_string());
                    let part_name = node.map_or_else(
                        || {
                            self.definition_at(&level.child(member))
                                .map_or_else(String::new, |d| d.metadata.name.clone())
                        },
                        |n| n.descriptor.name.to_string(),
                    );
                    return Err(expose_role_only_text(slot.role, &label, &part_name));
                }
            }
        } else {
            (member, param.to_string())
        };
        let param = param.as_str();
        let path = level.child(member);
        let (label, stored) = if let Some(definition) = self.definition_at(&path) {
            let Some(through) = definition
                .exposed
                .iter()
                .find(|e| e.name == param && e.item.kind == item.kind)
                .cloned()
            else {
                return Err(format!("{} exposes no `{param}`", definition.metadata.name));
            };
            let value = self.exposed_saved(graph, &path, &through);
            (param.to_string(), Stored { value, range: None })
        } else if let Some(slot) = self.slots.get(&path) {
            let Some(role_param) = slot.role.param(param) else {
                return Err(format!("{} has no role parameter `{param}`", slot.role.name));
            };
            let stored = match self.slot_param_target(&path, param) {
                Some((id, own)) => {
                    let node = graph.node(id);
                    let index = node.and_then(|n| n.parameter_index(&own));
                    match (node, index) {
                        (Some(node), Some(index)) => Stored {
                            value: node.saved_param(&own),
                            range: stored_range(node, index),
                        },
                        _ => Stored::default(),
                    }
                }
                None => Stored::default(),
            };
            (role_param.label.to_string(), stored)
        } else if self.ports.contains_key(&path) {
            return Err("a port has no parameters".to_string());
        } else {
            let Some(node) = self.ids.get(&path).and_then(|id| graph.node(id)) else {
                return Err(format!("there is no module {member}"));
            };
            match &node.unknown {
                Some(unknown) => {
                    let Some(value) = unknown.params.get(param) else {
                        return Err(format!("{} has no parameter `{param}`", unknown.kind));
                    };
                    (
                        param.to_string(),
                        Stored {
                            value: Some(value.clone()),
                            range: None,
                        },
                    )
                }
                None => {
                    let Some(index) = node.parameter_index(param) else {
                        return Err(format!("{} has no parameter `{param}`", node.descriptor.name));
                    };
                    let spec = &node.descriptor.params[index];
                    if spec.is_transient() {
                        return Err(format!("{} is a live gesture, not a value to expose", spec.label));
                    }
                    (
                        spec.label.to_string(),
                        Stored {
                            value: node.saved_param(param),
                            range: stored_range(node, index),
                        },
                    )
                }
            }
        };
        let item = ItemRef::param(param);
        self.check_room(graph, level, member, &item)?;
        let tile = self.member_text(graph, level, member);
        let wanted = Exposed {
            hover: None,
            name: label,
            module: member,
            item,
            range: None,
            grid: None,
        };
        Ok(self.expose_at(level, wanted, tile, stored))
    }

    /// Exposes `wanted` on the surface of `level`, which has been checked.
    /// The front panel keeps no stored value: the module has it.
    fn expose_at(&mut self, level: &ModulePath, wanted: Exposed, tile: Option<String>, stored: Stored) -> String {
        match self.instances.get(level).map(|i| i.key.clone()) {
            Some(key) => self.expose_on(&key, wanted, tile, stored),
            None => add_item(&mut self.top.exposed, wanted, tile),
        }
    }

    /// The name the tile of the member `member` of `level` shows, which goes
    /// in front of an exposed name that is taken: "Multimode Filter 2" where the level
    /// shows more than one Multimode Filter.
    pub(super) fn member_text(&self, graph: &Graph, level: &ModulePath, member: u32) -> Option<String> {
        let id = self.ids.get(&level.child(member))?;
        self.tile_name(id)
            .or_else(|| Some(super::ModuleNumbers::new(graph, self).name(id)))
    }

    /// Refuses one more item on a designed panel that is full. An item that
    /// is exposed already takes no more room.
    fn check_room(&self, graph: &Graph, level: &ModulePath, member: u32, item: &ItemRef) -> Result<(), String> {
        let exposed = self
            .surface_items(level)
            .iter()
            .any(|e| e.module == member && e.item == *item);
        if exposed || self.panel_has_room(graph, level, member, item) {
            Ok(())
        } else {
            Err(PANEL_FULL.to_string())
        }
    }

    /// The label of a display of the member `member` of `level`, or why it
    /// cannot be exposed: the player must see it inside first, so it needs a
    /// widget there, and a slot's displays change with its part.
    fn display_label(&self, graph: &Graph, level: &ModulePath, member: u32, item: &ItemRef) -> Result<String, String> {
        let path = level.child(member);
        if self.slots.contains_key(&path) || self.slot_owning(level, member).is_some() {
            return Err(DISPLAY_IN_SLOT.to_string());
        }
        if let Some(definition) = self.definition_at(&path) {
            let through = definition
                .exposed
                .iter()
                .find(|e| e.name == item.name && e.item.kind == item.kind);
            return match through {
                Some(through) => Ok(through.name.clone()),
                None => Err(format!("{} exposes no {item}", definition.metadata.name)),
            };
        }
        if self.ports.contains_key(&path) {
            return Err("a port has no displays".to_string());
        }
        let Some(node) = self.ids.get(&path).and_then(|id| graph.node(id)) else {
            return Err(format!("there is no module {member}"));
        };
        let descriptor = node.descriptor;
        let shown = descriptor
            .panel
            .widgets
            .iter()
            .any(|w| shown_item(descriptor, w).as_ref() == Some(item));
        let label = match item.kind {
            ItemKind::Display => descriptor
                .displays
                .iter()
                .find(|d| d.name == item.name)
                .map(|d| d.label),
            ItemKind::Output => descriptor.outputs.iter().find(|o| o.name == item.name).map(|o| o.label),
            ItemKind::Param | ItemKind::Control => None,
        };
        match label {
            Some(label) if shown => Ok(label.to_string()),
            _ => Err(format!("{} shows no {item}", descriptor.name)),
        }
    }

    /// Takes `item` of the member `member` off the surface of `level`,
    /// and off every surface above that re-exposed
    /// it. Exposures below, inside a nested member, stay. Returns whether
    /// it was exposed. A part of a whole crossing grid is never taken off
    /// alone, and changes nothing (sub-patches.md, Exposing a whole crossing
    /// grid). The caller removes the assignments that reached it from other
    /// levels, syncs, and commits.
    pub fn unexpose(&mut self, level: &ModulePath, member: u32, item: &ItemRef) -> bool {
        let found = |e: &&Exposed| e.module == member && e.item == *item;
        if self.surface_items(level).iter().filter(found).any(|e| e.grid.is_some()) {
            return false;
        }
        let exposed = self.surface_items(level).iter().any(|e| found(&e));
        if exposed {
            self.drop_exposed(level, member, Some(std::slice::from_ref(item)));
        }
        exposed
    }

    /// [`Hierarchy::unexpose`] for the one item called `name`. A file can
    /// expose the same parameter or display under two names, and the other
    /// one stays.
    pub fn unexpose_name(&mut self, level: &ModulePath, name: &str) -> bool {
        let entry = |e: &&Exposed| e.name == name;
        let Some(gone) = self.surface_items(level).iter().find(entry).cloned() else {
            return false;
        };
        if gone.grid.is_some() {
            return false;
        }
        let same = |e: &&Exposed| e.module == gone.module && e.item == gone.item;
        let others = self.surface_items(level).iter().filter(same).count() > 1;
        if others {
            self.drop_entries(level, &|e| e.name == name);
        } else {
            self.drop_exposed(level, gone.module, Some(std::slice::from_ref(&gone.item)));
        }
        true
    }

    /// Drops the entries on the surface of `level` that name `member` (all
    /// of them, or only those on `items`), and the entries above that
    /// re-exposed them, level by level, the front panel's last, with the
    /// values stored for them.
    pub(super) fn drop_exposed(&mut self, level: &ModulePath, member: u32, items: Option<&[ItemRef]>) {
        self.drop_entries(level, &|e| {
            e.module == member && items.is_none_or(|items| items.contains(&e.item))
        });
        let key = self.instances.get(level).map(|i| i.key.clone());
        if let Some(definition) = key.and_then(|key| self.definitions.get_mut(&key)) {
            definition.defaults.retain(|(m, param), _| {
                !(*m == member && items.is_none_or(|items| items.contains(&ItemRef::param(param))))
            });
        }
    }

    /// Drops the entries on the surface of `level` that `goes` picks, and
    /// the entries above that re-exposed them, level by level. The values
    /// stored for them at `level` stay.
    fn drop_entries(&mut self, level: &ModulePath, goes: &dyn Fn(&Exposed) -> bool) {
        if level.is_root() {
            self.drop_front(goes);
            return;
        }
        let Some(key) = self.instances.get(level).map(|i| i.key.clone()) else {
            return;
        };
        let Some(definition) = self.definitions.get_mut(&key) else {
            return;
        };
        let gone: Vec<ItemRef> = definition
            .exposed
            .iter()
            .filter(|e| goes(e))
            .map(Exposed::outward)
            .collect();
        if gone.is_empty() {
            return;
        }
        // A whole control's widget is bound to the control's name.
        let controls = control_names(&definition.exposed, goes);
        definition.exposed.retain(|e| !goes(e));
        if let Some(panel) = &mut definition.panel {
            for name in gone.iter().map(|item| &item.name).chain(&controls) {
                panel.drop_item(name);
            }
        }
        // A spread names an exposed item, and a file with one that is gone
        // does not load.
        definition
            .modes
            .spread
            .retain(|name, _| !gone.iter().any(|item| item.name == *name));
        if let Some(parent) = level.parent() {
            self.drop_exposed(&parent, level.last(), Some(&gone));
        }
    }

    /// The same on the front panel. A widget goes with the last item of its
    /// name: a file can have two.
    fn drop_front(&mut self, goes: &dyn Fn(&Exposed) -> bool) {
        if !self.top.exposed.iter().any(goes) {
            return;
        }
        let Front { exposed, panel, .. } = &mut *self.top;
        let mut gone: Vec<String> = exposed.iter().filter(|e| goes(e)).map(|e| e.name.clone()).collect();
        gone.extend(control_names(exposed, goes));
        exposed.retain(|e| !goes(e));
        if let Some(panel) = panel {
            for name in gone.iter().filter(|name| !exposed.iter().any(|e| e.name == **name)) {
                panel.drop_item(name);
            }
        }
    }
}

/// The names of the whole controls whose parts `goes` picks among
/// `exposed`, once each: the names their widgets are bound to.
fn control_names(exposed: &[Exposed], goes: &dyn Fn(&Exposed) -> bool) -> Vec<String> {
    let mut names: Vec<String> = (exposed.iter().filter(|e| goes(e)))
        .filter_map(|e| e.grid.as_ref().map(|g| g.name.clone()))
        .collect();
    names.dedup();
    names
}

/// Adds `wanted` to the items of a surface, or finds its item already there,
/// and returns its name: the one wanted, with `tile`, the member's name, in
/// front when that is taken, made unique.
pub(super) fn add_item(exposed: &mut Vec<Exposed>, wanted: Exposed, tile: Option<String>) -> String {
    let same = |e: &&Exposed| e.module == wanted.module && e.item == wanted.item;
    if let Some(entry) = exposed.iter().find(same) {
        return entry.name.clone();
    }
    let label = wanted.name.as_str();
    let taken = |name: &str| exposed.iter().any(|e| e.name == name);
    let name = match tile {
        Some(tile) if taken(label) => unique_name(&format!("{tile} {label}"), taken),
        _ => unique_name(label, taken),
    };
    exposed.push(Exposed {
        name: name.clone(),
        ..wanted
    });
    name
}
