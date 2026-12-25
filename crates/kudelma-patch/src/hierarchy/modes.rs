//! The editor's overlay for sub-patch modes (`docs/design/sub-patches.md`,
//! Modes; ADR-0040).
//!
//! Stack copies past the first and the modules the flattener adds for a
//! mode are implied: their paths hold a step no module id can take
//! ([`ModulePath::is_implied`]), they are never tiles, never in the file or
//! an undo snapshot, and [`Hierarchy::sync`] makes the controller's implied
//! modules, values, cables, and assignments the flattener's. The editor
//! shows and edits copy 0, and a parameter write reaches every copy through
//! [`Hierarchy::copies_of`].
//!
//! The mode edits here change only the overlay, as collapse and dissolve
//! do: the caller syncs and commits.

#![expect(
    clippy::disallowed_methods,
    reason = "edge: kudelma-patch works on the names a patch file saves (ADR-0080)"
)]

use super::*;
use crate::flatten::{ADDED_STEP, Added, Flat, MEMBER_STEP};

/// The level id of a select's Member module: the added step of its path,
/// so the surface entry for the Member control finds it as a member of the
/// level.
pub const MEMBER_LID: u32 = ADDED_STEP + MEMBER_STEP;
use crate::modes::{self, MEMBER_PARAM, MOST_MEMBERS, Mode};

/// What a select plays before an edit to its members
/// ([`Hierarchy::playing_members`]).
#[derive(Debug, Clone, PartialEq)]
pub struct PlayingMember {
    /// The select instance's path.
    pub instance: ModulePath,
    /// Its Member module.
    pub module: ModuleId,
    /// The member tile it plays, if any.
    pub playing: Option<ModuleId>,
    /// Its Member value.
    pub value: f32,
}

/// One assignment as the overlay compares them: source end, target end.
type AssignmentEnds = (End, End);

impl Hierarchy {
    /// The flat ids of every implied module: stack copies past the first,
    /// and every module the flattener added for a mode (ADR-0040).
    pub fn implied_ids(&self) -> BTreeSet<ModuleId> {
        self.ids
            .paths()
            .filter(|(path, _)| path.is_implied())
            .map(|(_, id)| id)
            .collect()
    }

    /// The modules an undo snapshot leaves out: [`Hierarchy::transient_ids`]
    /// less each select's Member module, whose value, assignments, and
    /// mappings are the player's and saved on the instance, so undo must
    /// restore them (sub-patches.md, Copies in the editor).
    pub fn undo_skip_ids(&self) -> BTreeSet<ModuleId> {
        let mut ids = self.transient_ids();
        for (id, added) in &self.added {
            if matches!(added, Added::Member { .. }) {
                ids.remove(id);
            }
        }
        ids
    }

    /// True for an implied module.
    pub fn is_implied_module(&self, id: ModuleId) -> bool {
        self.ids.path_of(id).is_some_and(ModulePath::is_implied)
    }

    /// The same module in every other copy of the stacks `id` is in, with
    /// the seed offset each adds, as of the last sync. Empty outside a
    /// stack. A parameter write to `id` reaches them all.
    pub fn copies_of(&self, id: ModuleId) -> &[(ModuleId, u32)] {
        self.copies.get(&id).map_or(&[], Vec::as_slice)
    }

    /// What an implied module the flattener added stands for, as of the
    /// last sync.
    pub fn added_module(&self, id: ModuleId) -> Option<&Added> {
        self.added.get(&id)
    }

    /// The Member module of the select instance at `instance`.
    pub fn member_module(&self, instance: &ModulePath) -> Option<ModuleId> {
        self.ids.get(&instance.added(MEMBER_STEP))
    }

    /// The module the flattener added behind the output `port` of the
    /// instance at `instance`, if its mode adds one.
    pub fn added_output(&self, instance: &ModulePath, port: &str) -> Option<ModuleId> {
        self.added.iter().find_map(|(id, added)| match added {
            Added::Output {
                instance: at,
                port: name,
            } if at == instance && name == port => Some(*id),
            _ => None,
        })
    }

    /// Keeps the Member control first on every select's surface, spanning 1
    /// to the member count, and off every other surface (sub-patches.md,
    /// The editor for modes). It is an exposed item of the Member module,
    /// named by its reserved level id ([`MEMBER_LID`]), so every surface
    /// path works on it unchanged; the file never holds it. A surface that
    /// is right is not written, so it is not looked at again.
    pub fn refresh_member_entries(&mut self) {
        let mut stale = Vec::new();
        for (key, definition) in self.definitions.iter() {
            let wanted = (definition.modes.mode == Mode::Select)
                .then(|| crate::panel::kinds::member_entry(definition.modes.members.len()));
            let mut held = definition
                .exposed
                .iter()
                .enumerate()
                .filter(|(_, e)| e.module == MEMBER_LID);
            if held.next() != wanted.as_ref().map(|entry| (0, entry)) || held.next().is_some() {
                stale.push((key.clone(), wanted));
            }
        }
        for (key, wanted) in stale {
            let definition = self.definitions.get_mut(&key).expect("it was just read");
            definition.exposed.retain(|e| e.module != MEMBER_LID);
            if let Some(entry) = wanted {
                definition.exposed.insert(0, entry);
            }
        }
    }

    /// True for the Member control's surface entry, which cannot be
    /// unexposed or renamed.
    pub fn is_member_entry(exposed: &Exposed) -> bool {
        exposed.module == MEMBER_LID
    }

    /// True when any sub-patch has a mode other than single, or implied
    /// modules are left from one (an undo back to single): only then does a
    /// commit need a sync for the copies and added modules to follow.
    pub fn has_modes(&self) -> bool {
        self.definitions.values().any(|d| !d.modes.mode.is_single()) || self.ids.paths().any(|(p, _)| p.is_implied())
    }

    /// The definition of the sub-patch tile `instance` as the file would
    /// write it, with every definition nested in it, mode fields included:
    /// what Add member copies (sub-patches.md, The editor for modes).
    pub fn whole_definition(
        &self,
        graph: &Graph,
        layout: impl Fn(u32) -> Layout,
        instance: ModuleId,
    ) -> Option<(SubPatch, BTreeMap<String, SubPatch>)> {
        let key = self.instances.get(self.ids.path_of(instance)?)?.key.clone();
        let patch = self.unflatten(graph, layout);
        let definition = patch.subpatches.get(&key)?.clone();
        let nested = crate::reachable_keys(&definition, &patch.subpatches)
            .into_iter()
            .filter(|k| *k != key)
            .filter_map(|k| patch.subpatches.get(&k).map(|d| (k, d.clone())))
            .collect();
        Some((definition, nested))
    }

    /// The mode settings of the definition shown at `level`.
    pub fn modes_at(&self, level: &ModulePath) -> Option<&ModeSettings> {
        self.definition_at(level).map(|d| &d.modes)
    }

    /// The mode settings of the sub-patch tile `instance`.
    pub fn modes_of(&self, instance: ModuleId) -> Option<&ModeSettings> {
        self.definition_of(instance).map(|d| &d.modes)
    }

    /// True when a stack with more than one copy holds `level` or a level
    /// above it.
    pub fn in_stack(&self, level: &ModulePath) -> bool {
        (1..=level.0.len()).any(|n| {
            self.modes_at(&level.prefix(n))
                .is_some_and(|m| m.mode == Mode::Stack && m.copy_count() > 1)
        })
    }

    /// The mode of the level `level` when it is a layer or select level,
    /// whose only tiles are its members.
    pub fn member_level(&self, level: &ModulePath) -> Option<Mode> {
        self.modes_at(level).map(|m| m.mode).filter(|m| m.has_members())
    }

    /// The breadcrumb name of the level at `level`: its name, with the copy
    /// count for a stack of more than one copy, `Voice ×4`.
    pub fn level_name(&self, level: &ModulePath) -> Option<String> {
        let definition = self.definition_at(level)?;
        let name = definition.metadata.name.clone();
        Some(match definition.modes.copy_count() {
            1 => name,
            n => format!("{name} ×{n}"),
        })
    }

    /// True when the last sync ran against the controller's current
    /// revision: nothing structural changed since, so a commit can skip
    /// another sync (ADR-0040).
    pub fn synced_with(&self, controller: &Controller) -> bool {
        self.synced_revision.0 == Some(controller.revision())
    }

    /// The copies of each assignment onto a parameter of copy 0, the same
    /// source onto the same parameter of every other copy: an edit to the
    /// assignment's depth, polarity, or on state reaches them too.
    pub fn assignment_copies(&self, graph: &Graph, id: AssignmentId) -> Vec<AssignmentId> {
        let Some(assignment) = graph.assignment(id) else {
            return Vec::new();
        };
        let targets: BTreeSet<ModuleId> = self.copies_of(assignment.target).iter().map(|(c, _)| *c).collect();
        if targets.is_empty() {
            return Vec::new();
        }
        graph
            .assignments()
            .filter(|(other, a)| {
                *other != id
                    && a.source == assignment.source
                    && a.param == assignment.param
                    && targets.contains(&a.target)
            })
            .map(|(other, _)| other)
            .collect()
    }

    /// Why the sub-patch tile `instance` cannot change to `mode`, or `None`
    /// when it can (sub-patches.md, The editor for modes, How modes meet
    /// the rest). `role_name` names a role kind for the player.
    pub fn mode_refusal(&self, instance: ModuleId, mode: Mode, role_name: &dyn Fn(&str) -> String) -> Option<String> {
        let path = self.ids.path_of(instance)?;
        let definition = self.definition_at(path)?;
        let name = definition.metadata.name.clone();
        let from = definition.modes.mode;
        if from == mode {
            return None;
        }
        if let Some(role) = definition.roles.first() {
            return Some(modes::fills_a_role(&name, &role_name(role)));
        }
        // Single and stack keep copy 0's paths, so a slot stays put; a
        // change to or from members moves the inside, and a slot with it.
        if from.has_members() != mode.has_members() && self.slots.keys().any(|slot| slot.starts_with(path)) {
            return Some(modes::mode_moves_slot(&name, mode));
        }
        if from.has_members() && !mode.has_members() && definition.modes.members.len() > 1 {
            return Some(modes::several_members(&name, mode));
        }
        // The one member's own mode would be lost when its inside moves up.
        if from.has_members() && !mode.has_members() {
            let member = definition.modes.members.first().map(|lid| path.child(*lid));
            if let Some(member) = member
                && let Some(inner) = self.definition_at(&member)
                && !inner.modes.mode.is_single()
            {
                return Some(modes::member_has_mode(&inner.metadata.name, &name, mode));
            }
        }
        None
    }

    /// Changes the mode of the sub-patch tile `instance` (sub-patches.md,
    /// The editor for modes). Never changes the sound by itself: single to
    /// layer or select makes the inside member 1, keeping its flat ids and
    /// exposed names; back takes the one member's inside up again; a stack
    /// starts at one copy, and leaving one clears Copies and spread. Only a
    /// select has a Member control, so one exposed on the surface around it
    /// goes: the name of that surface and of the items taken off it are
    /// returned.
    pub fn set_mode(
        &mut self,
        graph: &Graph,
        instance: ModuleId,
        mode: Mode,
        role_name: &dyn Fn(&str) -> String,
    ) -> Result<Option<TakenOff>, String> {
        if let Some(refusal) = self.mode_refusal(instance, mode, role_name) {
            return Err(refusal);
        }
        let Some(path) = self.ids.path_of(instance).cloned() else {
            return Err(modes::NOT_A_SUBPATCH.to_string());
        };
        let Some(key) = self.instances.get(&path).map(|i| i.key.clone()) else {
            return Err(modes::NOT_A_SUBPATCH.to_string());
        };
        let from = self.modes_at(&path).map(|m| m.mode).unwrap_or_default();
        if from == mode {
            return Ok(None);
        }
        let taken_off = (from == Mode::Select).then(|| self.take_member_off(&path)).flatten();
        if from.has_members() && !mode.has_members() {
            self.lift_member(graph, &path).map_err(|e| e.to_string())?;
        }
        if !from.has_members() && mode.has_members() {
            self.sink_into_member(graph, &path).map_err(|e| e.to_string())?;
        }
        // `member` is the Member control's name on a select's surface: an
        // item already called that takes the next free name, "member 2".
        if mode == Mode::Select {
            self.free_member_name(&path);
        }
        let settings = &mut self
            .definitions
            .get_mut(&key)
            .expect("an instance has a definition")
            .modes;
        settings.mode = mode;
        if mode != Mode::Stack {
            settings.copies = 0;
            settings.spread.clear();
            settings.stereo_spread = false;
        }
        Ok(taken_off)
    }

    /// Takes the Member control of the select at `path` off the surface
    /// around it, and off each surface above.
    fn take_member_off(&mut self, path: &ModulePath) -> Option<TakenOff> {
        let level = path.parent().unwrap_or_else(ModulePath::root);
        let member = ItemRef::param(MEMBER_PARAM);
        let names: Vec<String> = self
            .surface_items(&level)
            .iter()
            .filter(|e| e.module == path.last() && e.item == member)
            .map(|e| e.name.clone())
            .collect();
        if names.is_empty() {
            return None;
        }
        let surface = match self.definition_at(&level) {
            Some(definition) => definition.metadata.name.clone(),
            None => super::FRONT_PANEL_TEXT.to_string(),
        };
        self.drop_exposed(&level, path.last(), Some(&[member]));
        Some((surface, names))
    }

    /// Renames an exposed item called `member` on the surface of the instance
    /// at `path` to the next free name, with the outer surface's exposures
    /// of it and the instance's stored value, so the Member control can take
    /// the name. Assignments and mappings follow by themselves, since the
    /// file writes them by the name the surface has.
    fn free_member_name(&mut self, path: &ModulePath) {
        let key = self.instances[path].key.clone();
        let definition = &self.definitions[&key];
        if !definition
            .exposed
            .iter()
            .any(|e| e.name == MEMBER_PARAM && !Self::is_member_entry(e))
        {
            return;
        }
        let taken: BTreeSet<String> = definition.exposed.iter().map(|e| e.name.clone()).collect();
        let name = unique_name(MEMBER_PARAM, |n| taken.contains(n));
        self.rename_item(path, MEMBER_PARAM, &name);
    }

    /// Moves the inside of the instance at `path` into a new member
    /// instance, member 1: every tile keeps its flat id, the ports and
    /// exposed items move with it, and the definition exposes each of them
    /// again through the member under its own name.
    fn sink_into_member(&mut self, graph: &Graph, path: &ModulePath) -> Result<(), PatchError> {
        let key = self.instances[path].key.clone();
        let outer = self
            .definitions
            .get(&key)
            .expect("an instance has a definition")
            .clone();
        // The surface's values, read before anything moves.
        let values: Vec<(String, Option<SavedValue>)> = outer
            .exposed
            .iter()
            .filter(|e| e.param().is_some())
            .map(|e| (e.name.clone(), self.exposed_saved(graph, path, e)))
            .collect();
        let member_lid = self.next_level_id(path);
        let member_path = path.child(member_lid);
        let children: Vec<ModulePath> = self
            .ids
            .paths()
            .filter(|(p, _)| p.parent().as_ref() == Some(path) && !p.is_implied())
            .map(|(p, _)| p.clone())
            .collect();
        for child in children {
            self.rename_prefix(&child, &member_path.child(child.last()))?;
        }
        for link in std::mem::take(&mut self.links) {
            let mut link = link;
            if link.level == *path {
                link.level = member_path.clone();
            }
            self.links.insert(link);
        }
        let member_key = unique_name(&format!("{key} member"), |k| self.definitions.contains_key(k));
        self.ids.id_of(&member_path)?;
        self.instances.insert(
            member_path,
            Instance {
                key: member_key.clone(),
                label: None,
            },
        );
        self.definitions.insert(
            member_key,
            Definition {
                metadata: outer.metadata.clone(),
                exposed: outer.exposed.clone(),
                // The inside keeps the look the player gave it, and so does
                // the outside.
                panel: outer.panel.clone(),
                defaults: outer.defaults.clone(),
                library: None,
                roles: Vec::new(),
                modes: ModeSettings::default(),
                stored: None,
            },
        );
        let definition = self.definitions.get_mut(&key).expect("an instance has a definition");
        definition.exposed = outer
            .exposed
            .iter()
            .map(|e| Exposed {
                hover: e.hover.clone(),
                name: e.name.clone(),
                module: member_lid,
                item: e.outward(),
                range: None,
                // A grid's part goes through the member's grid, which has
                // the same name (sub-patches.md, Exposing a whole crossing
                // grid).
                grid: e.grid.clone().map(|grid| crate::GridOf {
                    key: grid.name.clone(),
                    ..grid
                }),
            })
            .collect();
        definition.defaults = values
            .into_iter()
            .map(|(name, value)| ((member_lid, name), Stored { value, range: None }))
            .collect();
        definition.modes.members = vec![member_lid];
        Ok(())
    }

    /// The reverse of [`Hierarchy::sink_into_member`]: the one member's
    /// inside moves up into the instance at `path`, keeping flat ids, and
    /// each exposed item through the member becomes the member's own.
    fn lift_member(&mut self, graph: &Graph, path: &ModulePath) -> Result<(), PatchError> {
        let key = self.instances[path].key.clone();
        let Some(&member_lid) = self.definitions[&key].modes.members.first() else {
            return Ok(());
        };
        let member_path = path.child(member_lid);
        let Some(member) = self.instances.remove(&member_path) else {
            return Ok(());
        };
        let inner = self.definitions.remove(&member.key).expect("a member has a definition");
        let outer = self.definitions[&key].clone();
        // The member's implied modules go; the next sync makes them again
        // where they belong.
        let implied: Vec<ModulePath> = self
            .ids
            .paths()
            .filter(|(p, _)| p.starts_with(&member_path) && p.is_implied())
            .map(|(p, _)| p.clone())
            .collect();
        for gone in implied {
            self.ids.forget(&gone);
        }
        self.ids.forget(&member_path);
        let children: Vec<ModulePath> = self
            .ids
            .paths()
            .filter(|(p, _)| p.parent().as_ref() == Some(&member_path))
            .map(|(p, _)| p.clone())
            .collect();
        for child in children {
            self.rename_prefix(&child, &path.child(child.last()))?;
        }
        for link in std::mem::take(&mut self.links) {
            let mut link = link;
            if link.level == member_path {
                link.level = path.clone();
            }
            self.links.insert(link);
        }
        let _ = graph;
        let definition = self.definitions.get_mut(&key).expect("an instance has a definition");
        definition.exposed = outer
            .exposed
            .iter()
            .filter_map(|e| {
                let through = inner.exposed.iter().find(|i| i.is_outward(&e.item))?;
                let mut lifted = Exposed {
                    hover: e.hover.clone().or_else(|| through.hover.clone()),
                    name: e.name.clone(),
                    module: through.module,
                    item: through.item.clone(),
                    range: through.range.or(e.range),
                    grid: e.grid.clone(),
                };
                super::grids::through(&mut lifted, through);
                Some(lifted)
            })
            .collect();
        definition.defaults = inner.defaults;
        definition.modes.members.clear();
        Ok(())
    }

    /// Sets the copy count of the stack tile `instance`, 1 to 16 (sub-patches.md,
    /// The editor for modes). A sub-patch that holds a slot may be a stack:
    /// a swap fades in every copy (ADR-0044).
    pub fn set_copies(&mut self, instance: ModuleId, copies: u32) -> Result<(), String> {
        let path = self.ids.path_of(instance).cloned().ok_or_else(String::new)?;
        self.definition_at(&path).ok_or_else(String::new)?;
        let copies = copies.clamp(1, MOST_MEMBERS as u32);
        let key = self.instances[&path].key.clone();
        let settings = &mut self.definitions.get_mut(&key).expect("checked above").modes;
        settings.copies = if copies <= 1 { 0 } else { copies };
        Ok(())
    }

    /// Sets the spread of the exposed item `name` of the stack tile
    /// `instance`, 0 to 1; 0 leaves it unspread. A part of a whole grid has
    /// no spread: the file names a spread by an item the definition
    /// exposes, and a grid is one, so a part's spread would stop the file
    /// from opening.
    pub fn set_spread(&mut self, instance: ModuleId, name: &str, amount: f32) {
        let Some(key) = self
            .ids
            .path_of(instance)
            .and_then(|p| self.instances.get(p))
            .map(|i| i.key.clone())
        else {
            return;
        };
        let Some(definition) = self.definitions.get_mut(&key) else {
            return;
        };
        let spreads = |e: &Exposed| e.name == name && e.param().is_some() && e.grid.is_none();
        if !definition.exposed.iter().any(spreads) {
            return;
        }
        let amount = if amount.is_finite() {
            amount.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if amount == 0.0 {
            definition.modes.spread.remove(name);
        } else {
            definition.modes.spread.insert(name.to_string(), amount);
        }
    }

    /// Turns stereo spread on or off for the stack tile `instance`.
    pub fn set_stereo_spread(&mut self, instance: ModuleId, on: bool) {
        let Some(key) = self
            .ids
            .path_of(instance)
            .and_then(|p| self.instances.get(p))
            .map(|i| i.key.clone())
        else {
            return;
        };
        if let Some(definition) = self.definitions.get_mut(&key) {
            definition.modes.stereo_spread = on;
        }
    }

    /// The member tiles of the layer or select tile `instance`, in order.
    pub fn members_of(&self, instance: ModuleId) -> Vec<ModuleId> {
        let Some(path) = self.ids.path_of(instance) else {
            return Vec::new();
        };
        self.modes_at(path)
            .map(|m| {
                m.members
                    .iter()
                    .filter_map(|lid| self.ids.get(&path.child(*lid)))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Moves member `member` of its layer or select one place earlier
    /// (`up`) or later. Returns false when it cannot move.
    pub fn move_member(&mut self, member: ModuleId, up: bool) -> bool {
        let Some(path) = self.ids.path_of(member).cloned() else {
            return false;
        };
        let Some(level) = path.parent() else { return false };
        let Some(key) = self.instances.get(&level).map(|i| i.key.clone()) else {
            return false;
        };
        let members = &mut self
            .definitions
            .get_mut(&key)
            .expect("an instance has a definition")
            .modes
            .members;
        let Some(at) = members.iter().position(|lid| *lid == path.last()) else {
            return false;
        };
        let to = if up {
            at.checked_sub(1)
        } else {
            Some(at + 1).filter(|to| *to < members.len())
        };
        match to {
            Some(to) => {
                members.swap(at, to);
                true
            }
            None => false,
        }
    }

    /// Why the tile `id` cannot be removed, or `None`: the last member of a
    /// layer or select stays (sub-patches.md, The editor for modes).
    pub fn remove_refusal(&self, id: ModuleId) -> Option<String> {
        let path = self.ids.path_of(id)?;
        let level = path.parent()?;
        let mode = self.member_level(&level)?;
        let members = &self.modes_at(&level)?.members;
        (members.len() <= 1 && members.contains(&path.last())).then(|| modes::last_member(mode))
    }

    /// Why the tiles `ids` cannot be removed together, or `None`: a layer
    /// or select keeps at least one member, however many go at once.
    pub fn removal_refusal(&self, ids: &[ModuleId]) -> Option<String> {
        let mut gone: BTreeMap<ModulePath, usize> = BTreeMap::new();
        for id in ids {
            let Some(path) = self.ids.path_of(*id) else { continue };
            let Some(level) = path.parent() else { continue };
            if self.modes_at(&level).is_some_and(|m| m.members.contains(&path.last())) {
                *gone.entry(level).or_default() += 1;
            }
        }
        gone.into_iter().find_map(|(level, count)| {
            let mode = self.member_level(&level)?;
            (count >= self.modes_at(&level)?.members.len()).then(|| modes::last_member(mode))
        })
    }

    /// Every select instance's path, its Member module, the member tile it
    /// plays, and its Member value, read before an edit to its members.
    pub fn playing_members(&self, graph: &Graph) -> Vec<PlayingMember> {
        self.instances
            .keys()
            .filter(|path| self.modes_at(path).is_some_and(|m| m.mode == Mode::Select))
            .filter_map(|path| {
                let module = self.member_module(path)?;
                let value = self.member_value(graph, path)?;
                let members = &self.modes_at(path)?.members;
                let n = (value.round().max(1.0) as usize).min(members.len().max(1));
                let playing = members.get(n - 1).and_then(|lid| self.ids.get(&path.child(*lid)));
                Some(PlayingMember {
                    instance: path.clone(),
                    module,
                    playing,
                    value,
                })
            })
            .collect()
    }

    /// The Member value each select of `before` takes after an edit to its
    /// members, so the member that played still plays: its new place, or,
    /// when it is gone, the place it had, held to the members left
    /// (sub-patches.md, The editor for modes). Only those that change.
    pub fn members_kept_playing(&self, before: &[PlayingMember]) -> Vec<(ModuleId, f32)> {
        before
            .iter()
            .filter_map(|was| {
                let members = &self.modes_at(&was.instance)?.members;
                let ids: Vec<ModuleId> = members
                    .iter()
                    .filter_map(|lid| self.ids.get(&was.instance.child(*lid)))
                    .collect();
                let value = match was.playing.and_then(|p| ids.iter().position(|id| *id == p)) {
                    Some(at) => (at + 1) as f32,
                    None => was.value.round().clamp(1.0, ids.len().max(1) as f32),
                };
                (value != was.value).then_some((was.module, value))
            })
            .collect()
    }

    /// Applies member changes to the candidate before any live writes. Copies
    /// created by this edit start at the same value as the original.
    pub(super) fn preserve_playing_members(&self, flat: &mut Flat, before: &[PlayingMember]) {
        let mut values = BTreeMap::new();
        for (id, value) in self.members_kept_playing(before) {
            values.insert(id, value);
            if let Some(copies) = flat.copies.get(&id) {
                values.extend(copies.iter().map(|&(copy, _)| (copy, value)));
            }
        }
        if !values.is_empty() {
            for module in &mut flat.modules {
                if let Some(&value) = values.get(&module.id)
                    && let Some(index) = module.module.descriptor.param_index(MEMBER_PARAM)
                {
                    module.module.params[index] = value;
                }
            }
        }
    }

    /// Why a tile other than a member cannot be added or moved into `level`,
    /// or `None` when `level` takes any tile.
    pub fn level_refusal(&self, level: &ModulePath) -> Option<String> {
        self.member_level(level).map(modes::only_members)
    }

    /// The value of the Member control of the select instance at `path`,
    /// from its Member module.
    pub fn member_value(&self, graph: &Graph, path: &ModulePath) -> Option<f32> {
        let node = graph.node(self.member_module(path)?)?;
        node.params.get(node.parameter_index(MEMBER_PARAM)?).copied()
    }

    /// The flat targets of the Member parameter, as an exposed item, for
    /// the instance at `instance`, when it is a select.
    pub(super) fn member_target(&self, instance: &ModulePath) -> Option<(ModuleId, String)> {
        (self.modes_at(instance)?.mode == Mode::Select)
            .then(|| self.member_module(instance))
            .flatten()
            .map(|id| (id, MEMBER_PARAM.to_string()))
    }
}

#[cfg(test)]
mod tests;

mod sync;
