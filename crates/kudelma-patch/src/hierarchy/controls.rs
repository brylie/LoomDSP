//! Exposing, unexposing and renaming a whole control: one surface item for
//! everything a control of a module's panel binds, today a crossing grid
//! (sub-patches.md, Exposing a whole crossing grid).
//!
//! On a surface a whole control is one part for each parameter it binds,
//! each with its [`GridOf`]. Exposing takes over the crossings already
//! exposed one by one, in the same edit, so no parameter has two surface
//! items. Unexposing and renaming act on every part at once, at every
//! level that exposes the control again.

use super::*;
use crate::GridOf;

/// The name a crossing grid has on a surface when its module's panel gives
/// it no caption.
pub const CONTROL_NAME: &str = "Crossings";

/// The name the whole control `key` of a module's panel is exposed by:
/// its widget's caption, or [`CONTROL_NAME`] when it has none or an empty
/// one, so a surface name is never empty. The one place every surface,
/// inspector row, and step name takes it from.
pub fn control_caption(descriptor: &kudelma_core::ModuleDescriptor, key: &str) -> &'static str {
    (descriptor.panel.widgets.iter())
        .find(|w| w.crossing_spec().is_some_and(|s| s.key == key))
        .and_then(|w| w.caption)
        .filter(|caption| !caption.trim().is_empty())
        .unwrap_or(CONTROL_NAME)
}

/// Why a whole control inside a slot is not exposed: a slot's part can
/// change, and its controls with it, as for a display.
pub const CONTROL_IN_SLOT: &str = "Grids inside a slot can't be exposed yet";

/// What exposing a whole control did, for the status line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExposedControl {
    /// The control's name on the surface.
    pub name: String,
    /// The surface names of the items it took over, in surface order: the
    /// crossings that were exposed one by one before.
    pub taken: Vec<String>,
    /// Of those, the ones whose narrower range was dropped.
    pub ranges_dropped: Vec<String>,
    /// Of those, the ones whose spread was dropped: a stack spreads a
    /// single item, never one part of a grid.
    pub spreads_dropped: Vec<String>,
}

/// One part of a control before it is exposed: the module's own parameter
/// name, the item the part sets on the member, and the value to store.
type Part = (String, ItemRef, Stored);

impl Hierarchy {
    /// Exposes the whole control `key` of the member `member` of `level` on
    /// that level's surface: a module's crossing grid by its key, or a
    /// nested instance's whole control by its name there. Single items of
    /// the same parameters are taken over: each one's name, its re-exposure
    /// outside, its assignments and its mappings move to the control's part,
    /// its value stays, and a narrower range is dropped. The name is the
    /// control's caption (or the inner name), then with the member's name in
    /// front, then with a number, until every name made from it is free. A
    /// control already exposed keeps its name and nothing changes. A full
    /// designed panel does not refuse it: the panel draws it once there is
    /// room, and the inspector says why until then. The caller syncs and
    /// commits, in one undo step.
    ///
    /// # Errors
    ///
    /// A level that is gone, a member inside a slot, a port, a module this
    /// build does not have, and a control the member does not have.
    pub fn expose_control(
        &mut self,
        graph: &Graph,
        level: &ModulePath,
        member: u32,
        key: &str,
    ) -> Result<ExposedControl, String> {
        if !level.is_root() && !self.instances.contains_key(level) {
            return Err(EXPOSE_NO_LEVEL.to_string());
        }
        if self.slot_owning(level, member).is_some() || self.slots.contains_key(&level.child(member)) {
            return Err(CONTROL_IN_SLOT.to_string());
        }
        let mine = |e: &&Exposed| e.module == member && e.grid.as_ref().is_some_and(|g| g.key == key);
        if let Some(grid) = self
            .surface_items(level)
            .iter()
            .find(mine)
            .and_then(|e| e.grid.as_ref())
        {
            return Ok(ExposedControl {
                name: grid.name.clone(),
                taken: Vec::new(),
                ranges_dropped: Vec::new(),
                spreads_dropped: Vec::new(),
            });
        }
        let (base, parts) = self.control_parts(graph, level, member, key)?;
        let takes =
            |e: &Exposed| e.module == member && e.grid.is_none() && parts.iter().any(|(_, item, _)| *item == e.item);
        let taken: Vec<Exposed> = self.surface_items(level).iter().filter(|e| takes(e)).cloned().collect();
        let tile = self.member_text(graph, level, member);
        let name = self.free_control_name(level, &base, tile.as_deref(), &parts, &taken);
        let part_name = |item: &ItemRef| {
            let (param, _, _) = parts.iter().find(|(_, i, _)| i == item).expect("a part of the control");
            Exposed::member_name(&name, param)
        };
        // Each single takes its part's name, so what names it outside
        // follows, as a rename does. A name of one single may be the part
        // name of another, so each goes through a name no item has first.
        for (n, single) in taken.iter().enumerate() {
            self.rename_item(level, &single.name, &format!("\u{0}{n}"));
        }
        for (n, single) in taken.iter().enumerate() {
            self.rename_item(level, &format!("\u{0}{n}"), &part_name(&single.item));
        }
        let key_here = self.instances.get(level).map(|i| i.key.clone());
        let spread = key_here
            .and_then(|k| self.definitions.get_mut(&k))
            .map(|d| &mut d.modes.spread);
        let spreads_dropped: Vec<String> = match spread {
            Some(spread) => (taken.iter())
                .filter(|single| spread.remove(&part_name(&single.item)).is_some())
                .map(|single| single.name.clone())
                .collect(),
            None => Vec::new(),
        };
        let entries: Vec<Exposed> = parts
            .iter()
            .map(|(param, item, _)| Exposed {
                hover: None,
                name: Exposed::member_name(&name, param),
                module: member,
                item: item.clone(),
                range: None,
                grid: Some(GridOf {
                    name: name.clone(),
                    key: key.to_string(),
                    param: param.clone(),
                    parts: parts.len(),
                }),
            })
            .collect();
        let SurfaceMut {
            exposed,
            panel,
            defaults,
        } = self.surface_mut(level).ok_or(EXPOSE_NO_LEVEL)?;
        // The control goes where the first single it takes over was.
        let at = exposed.iter().position(&takes).unwrap_or(exposed.len());
        exposed.retain(|e| !takes(e));
        let at = at.min(exposed.len());
        exposed.splice(at..at, entries.iter().cloned());
        // A single's widget, renamed with it, has no item now: the control
        // has one widget, bound to its name, which the panel settles.
        if let Some(panel) = panel {
            for entry in &entries {
                panel.drop_item(&entry.name);
            }
        }
        if let Some(defaults) = defaults {
            for (_, item, stored) in &parts {
                let Some(param) = item.as_param() else { continue };
                defaults
                    .entry((member, param.to_string()))
                    .or_insert_with(|| stored.clone());
            }
        }
        let mut names: Vec<String> = taken.iter().map(|e| e.name.clone()).collect();
        names.dedup();
        Ok(ExposedControl {
            name,
            ranges_dropped: taken
                .iter()
                .filter(|e| e.range.is_some())
                .map(|e| e.name.clone())
                .collect(),
            spreads_dropped,
            taken: names,
        })
    }

    /// The parts of the whole control `key` of the member `member` of
    /// `level`, and the name it is exposed by unless that is taken: a
    /// module's grid caption, or "Crossings"; on a nested instance, the name
    /// the control has there.
    fn control_parts(
        &self,
        graph: &Graph,
        level: &ModulePath,
        member: u32,
        key: &str,
    ) -> Result<(String, Vec<Part>), String> {
        let path = level.child(member);
        if let Some(definition) = self.definition_at(&path) {
            let parts: Vec<Part> = definition
                .exposed
                .iter()
                .filter_map(|e| {
                    let grid = e.grid.as_ref().filter(|g| g.name == key)?;
                    let value = self.exposed_saved(graph, &path, e);
                    Some((
                        grid.param.clone(),
                        ItemRef::param(&e.name),
                        Stored { value, range: None },
                    ))
                })
                .collect();
            if parts.is_empty() {
                return Err(format!("{} exposes no crossing grid `{key}`", definition.metadata.name));
            }
            return Ok((key.to_string(), parts));
        }
        if self.ports.contains_key(&path) {
            return Err("a port has no controls".to_string());
        }
        let Some(node) = self.ids.get(&path).and_then(|id| graph.node(id)) else {
            return Err(format!("there is no module {member}"));
        };
        if let Some(unknown) = &node.unknown {
            return Err(format!(
                "{} is not in this build, so its crossing grid is not known",
                unknown.kind
            ));
        }
        let Some(spec) = node.descriptor.crossing_grid(key) else {
            return Err(format!("{} has no crossing grid `{key}`", node.descriptor.name));
        };
        let caption = control_caption(node.descriptor, key);
        let parts = spec
            .params()
            .map(|param| {
                let value = node.saved_param(param);
                (param.to_string(), ItemRef::param(param), Stored { value, range: None })
            })
            .collect();
        Ok((caption.to_string(), parts))
    }

    /// The control's name on the surface of `level`: `base`, then `tile`
    /// and `base`, then that with a number, the first one free together
    /// with every part name made from it. The names of `leaving`, the items
    /// the control takes over, are free.
    fn free_control_name(
        &self,
        level: &ModulePath,
        base: &str,
        tile: Option<&str>,
        parts: &[Part],
        leaving: &[Exposed],
    ) -> String {
        let items = self.surface_items(level);
        let free = |name: &str| {
            let made = parts.iter().map(|(param, _, _)| Exposed::member_name(name, param));
            std::iter::once(name.to_string())
                .chain(made)
                .all(|n| leaving.iter().any(|e| e.name == n) || !items.iter().any(|e| e.name == n))
        };
        if free(base) {
            return base.to_string();
        }
        let base = tile.map_or_else(|| base.to_string(), |tile| format!("{tile} {base}"));
        unique_name(&base, |name| !free(name))
    }

    /// Takes the whole control `name` off the surface of `level`, every part
    /// at once, and off every surface above that exposes it again, with the
    /// values stored for it. The inner parameters keep the values that
    /// play. Returns whether it was exposed. The caller removes the
    /// assignments no surface reaches any more, syncs, and commits.
    pub fn unexpose_control(&mut self, level: &ModulePath, name: &str) -> bool {
        let parts: Vec<Exposed> = (self.surface_items(level).iter())
            .filter(|e| e.grid.as_ref().is_some_and(|g| g.name == name) || (e.is_control() && e.name == name))
            .cloned()
            .collect();
        let Some(module) = parts.first().map(|e| e.module) else {
            return false;
        };
        let items: Vec<ItemRef> = parts.iter().map(|e| e.item.clone()).collect();
        self.drop_exposed(level, module, Some(&items));
        true
    }

    /// Renames the whole control `from` on the surface of `level` to
    /// `typed`, cleaned: every part takes its name from the new one, its
    /// widget follows, and so does each surface outside that exposes it
    /// again. Values, assignments, and mappings follow, as for any rename.
    ///
    /// # Errors
    ///
    /// A name that cannot be given, or that makes a name another item has,
    /// changes nothing.
    pub fn rename_control(
        &mut self,
        level: &ModulePath,
        from: &str,
        typed: &str,
    ) -> Result<Option<String>, RenameRefusal> {
        let parts: Vec<Exposed> = (self.surface_items(level).iter())
            .filter(|e| e.grid.as_ref().is_some_and(|g| g.name == from))
            .cloned()
            .collect();
        if parts.is_empty() {
            return Err(RenameRefusal::Gone);
        }
        let to = clean_name(typed);
        if to.is_empty() {
            return Err(RenameRefusal::Empty(from.to_string()));
        }
        if to == from {
            return Ok(None);
        }
        if to.chars().count() > MAX_NAME {
            return Err(RenameRefusal::TooLong);
        }
        let param = |e: &Exposed| e.grid.as_ref().map_or(String::new(), |g| g.param.clone());
        let made: Vec<String> = parts.iter().map(|e| Exposed::member_name(&to, &param(e))).collect();
        let ours = |e: &Exposed| e.grid.as_ref().is_some_and(|g| g.name == from);
        let others = self.surface_items(level).iter().filter(|e| !ours(e));
        if let Some(clash) = others.into_iter().find(|e| e.name == to || made.contains(&e.name)) {
            return Err(RenameRefusal::Taken(clash.name.clone()));
        }
        for part in &parts {
            self.rename_item(level, &part.name, &Exposed::member_name(&to, &param(part)));
        }
        if let Some(SurfaceMut { exposed, panel, .. }) = self.surface_mut(level) {
            for grid in exposed
                .iter_mut()
                .filter_map(|e| e.grid.as_mut())
                .filter(|g| g.name == from)
            {
                grid.name = to.clone();
            }
            if let Some(panel) = panel {
                panel.rename(from, &to);
            }
        }
        // A surface outside names the control by its name here.
        if let Some(parent) = level.parent() {
            let member = level.last();
            if let Some(SurfaceMut { exposed: outer, .. }) = self.surface_mut(&parent) {
                let again = outer
                    .iter_mut()
                    .filter(|e| e.module == member)
                    .filter_map(|e| e.grid.as_mut());
                for grid in again.filter(|g| g.key == from) {
                    grid.key = to.clone();
                }
            }
        }
        Ok(Some(to))
    }

    /// The parts of `level`'s surface to change: `None` for a level that is
    /// gone.
    fn surface_mut(&mut self, level: &ModulePath) -> Option<SurfaceMut<'_>> {
        if level.is_root() {
            let front = &mut *self.top;
            return Some(SurfaceMut {
                exposed: &mut front.exposed,
                panel: front.panel.as_mut(),
                defaults: None,
            });
        }
        let key = self.instances.get(level)?.key.clone();
        let definition = self.definitions.get_mut(&key)?;
        Some(SurfaceMut {
            exposed: &mut definition.exposed,
            panel: definition.panel.as_mut(),
            defaults: Some(&mut definition.defaults),
        })
    }
}

/// One surface's parts, borrowed together to change.
struct SurfaceMut<'a> {
    /// Its items.
    exposed: &'a mut Vec<Exposed>,
    /// Its designed panel, if it has one.
    panel: Option<&'a mut DesignedPanel>,
    /// At a sub-patch, the values stored for its items.
    defaults: Option<&'a mut BTreeMap<(u32, String), Stored>>,
}
