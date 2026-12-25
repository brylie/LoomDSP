//! Renames an exposed item (`docs/design/panels.md`, Edit, the Name row).

use super::*;
use crate::data::name::{is_hidden, shown};
use kudelma_core::RoleDescriptor;

/// The most Unicode characters a name can be given. A name that a file has
/// can be longer.
pub const MAX_NAME: usize = 80;

/// Why an exposed item keeps the name it has. The text is what the player
/// reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenameRefusal {
    /// The surface has no such item any more.
    Gone,
    /// The item is the Member control of a select, whose name is the mode's.
    Member,
    /// The item is a part of a whole crossing grid, whose name is the
    /// grid's.
    GridMember,
    /// The name has nothing to see. Holds the name the item keeps.
    Empty(String),
    /// Another item of the surface has the name.
    Taken(String),
    /// The name has more than [`MAX_NAME`] characters.
    TooLong,
    /// A slot finds the item by its name, which a role has. Holds the
    /// sub-patch, the role, and the name.
    RoleUses(String, &'static str, String),
    /// A role has the new name for another kind of control. Holds the
    /// sub-patch, the role, the new name, and the name the item keeps.
    RoleKind(String, &'static str, String, String),
}

impl std::fmt::Display for RenameRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Gone => write!(f, "That item is gone."),
            Self::Member => write!(f, "The Member control keeps its name."),
            Self::GridMember => write!(f, "A part of a crossing grid takes its name from the grid."),
            Self::Empty(kept) => write!(f, "A name needs text. Kept \"{}\".", shown(kept)),
            Self::Taken(name) => write!(f, "{} is on the panel already.", shown(name)),
            Self::TooLong => write!(f, "A name has at most {MAX_NAME} characters."),
            Self::RoleUses(part, role, name) => {
                let (part, name) = (shown(part), shown(name));
                write!(f, "{part} fills {role}, which uses \"{name}\". Kept \"{name}\".")
            }
            Self::RoleKind(part, role, name, kept) => write!(
                f,
                "{} fills {role}, where \"{}\" is another kind of control. Kept \"{}\".",
                shown(part),
                shown(name),
                shown(kept)
            ),
        }
    }
}

impl std::error::Error for RenameRefusal {}

/// `text` as a name: one line, with no space at its ends, one space where
/// there were several, and none of the characters that a player cannot see
/// or that change how the text around it reads. The two joiners stay, since
/// Persian, Indic scripts, and emoji need them. A name with nothing left to
/// see is empty.
pub fn clean_name(text: &str) -> String {
    let mut name = String::new();
    for c in text.chars() {
        match c {
            '\n' | '\r' | '\t' | '\u{2028}' | '\u{2029}' => name.push(' '),
            // The two joiners stay; every other mark no one sees goes,
            // a soft hyphen too (`is_hidden`).
            '\u{200c}' | '\u{200d}' => name.push(c),
            c if is_hidden(c) => {}
            c => name.push(c),
        }
    }
    let mut clean = String::with_capacity(name.len());
    for c in name.trim().chars() {
        if c != ' ' || !clean.ends_with(' ') {
            clean.push(c);
        }
    }
    let seen = clean.chars().any(|c| !c.is_whitespace() && !is_hidden(c));
    if seen { clean } else { String::new() }
}

impl Hierarchy {
    /// Renames the item called `from` on the surface of `level`, the front
    /// panel's at the root, to `typed`, cleaned ([`clean_name`]). Everything
    /// that names it follows (see `rename_item`). Returns the
    /// new name, or `None` when that is the name it has. The caller syncs
    /// and commits.
    ///
    /// # Errors
    ///
    /// A name that cannot be given changes nothing.
    pub fn rename_exposed(
        &mut self,
        graph: &Graph,
        registry: &Registry,
        level: &ModulePath,
        from: &str,
        typed: &str,
    ) -> Result<Option<String>, RenameRefusal> {
        let items = self.surface_items(level);
        // A whole control's widget is bound to the control's name.
        let control = |e: &Exposed| e.grid.as_ref().is_some_and(|g| g.name == from);
        if !items.iter().any(|e| e.name == from) && items.iter().any(control) {
            return self.rename_control(level, from, typed);
        }
        let item = items.iter().find(|e| e.name == from).ok_or(RenameRefusal::Gone)?;
        if !level.is_root() && Self::is_member_entry(item) {
            return Err(RenameRefusal::Member);
        }
        if item.grid.is_some() {
            return Err(RenameRefusal::GridMember);
        }
        // A name from a file is cleaned only when it is renamed.
        if typed == from {
            return Ok(None);
        }
        let to = clean_name(typed);
        if to.is_empty() {
            return Err(RenameRefusal::Empty(from.to_string()));
        }
        if to == from {
            return Ok(None);
        }
        if items.iter().any(|e| e.name == to) {
            return Err(RenameRefusal::Taken(to));
        }
        if to.chars().count() > MAX_NAME {
            return Err(RenameRefusal::TooLong);
        }
        let is_param = item.param().is_some();
        self.check_roles(graph, registry, level, (from, is_param), &to)?;
        self.rename_item(level, from, &to);
        Ok(Some(to))
    }

    /// Refuses a rename that a slot could not follow. A slot finds the
    /// controls of the sub-patch that fills it by the role's names
    /// (sub-patches.md, Roles), so while the sub-patch fits a role it
    /// declares, or fills a slot, an item with such a name keeps it, and
    /// none takes one that would end the fit. A role's names are parameters,
    /// so a display with one, where `is_param` is false, is free to change.
    fn check_roles(
        &self,
        graph: &Graph,
        registry: &Registry,
        level: &ModulePath,
        (from, is_param): (&str, bool),
        to: &str,
    ) -> Result<(), RenameRefusal> {
        let (Some(definition), Some(parent)) = (self.definition_at(level), level.parent()) else {
            return Ok(());
        };
        let filled = self.slot_owning(&parent, level.last()).map(|(_, slot)| slot.role);
        let declared = definition
            .roles
            .iter()
            .filter_map(|role| registry.resolve_role(role).ok());
        let mut roles: Vec<&'static RoleDescriptor> = filled.into_iter().chain(declared).collect();
        roles.dedup_by_key(|role| role.id);
        // Only these names are any role's business.
        roles.retain(|role| is_param && role.param(from).is_some() || role.param(to).is_some());
        if roles.is_empty() {
            return Ok(());
        }
        let part = &definition.metadata.name;
        let mismatches = |hierarchy: &Self, role: &RoleDescriptor| {
            let patch = hierarchy.unflatten(graph, |_| Layout::default());
            let key = &hierarchy.instances[level].key;
            let written = patch.subpatches.get(key);
            written.map(|d| d.role_mismatches(role, registry, &patch.subpatches))
        };
        let fits = |hierarchy: &Self, role: &RoleDescriptor| mismatches(hierarchy, role).is_some_and(|m| m.is_empty());
        // A filled role that no longer fits still binds its controls by
        // name, so a rename may not add one of another kind there.
        let kinds = |hierarchy: &Self, role: &RoleDescriptor| {
            let all = mismatches(hierarchy, role).unwrap_or_default();
            all.into_iter().filter(|m| m.reason.is_some()).collect::<Vec<_>>()
        };
        let unfit = filled.filter(|role| roles.iter().any(|r| r.id == role.id) && !fits(self, role));
        let kinds_before = unfit.map(|role| kinds(self, role));
        let fitting: Vec<_> = roles.into_iter().filter(|role| fits(self, role)).collect();
        let uses = |role: &&&RoleDescriptor| is_param && role.param(from).is_some();
        let in_slot = filled.iter().chain(&fitting).find(uses);
        if let Some(role) = in_slot {
            return Err(RenameRefusal::RoleUses(part.clone(), role.name, from.to_string()));
        }
        let mut renamed = self.clone();
        renamed.rename_item(level, from, to);
        let worse = unfit
            .zip(kinds_before)
            .filter(|(role, before)| kinds(&renamed, role).iter().any(|m| !before.contains(m)));
        match fitting
            .into_iter()
            .find(|role| !fits(&renamed, role))
            .or(worse.map(|(role, _)| role))
        {
            Some(role) => Err(RenameRefusal::RoleKind(
                part.clone(),
                role.name,
                to.to_string(),
                from.to_string(),
            )),
            None => Ok(()),
        }
    }

    /// Renames the item called `from` on the surface of `level` to `to`, and
    /// everything that names it follows: its spread, its widget, and, one
    /// level out, the surface that exposes it again with its stored value.
    /// Assignments and MIDI mappings follow by themselves, since the file
    /// writes them by the name the surface has. The Member control is not
    /// renamed. `to` must be free.
    pub(super) fn rename_item(&mut self, level: &ModulePath, from: &str, to: &str) {
        if level.is_root() {
            let front = &mut *self.top;
            if let Some(item) = front.exposed.iter_mut().find(|e| e.name == from) {
                item.name = to.to_string();
            }
            if let Some(panel) = &mut front.panel {
                panel.rename(from, to);
            }
            return;
        }
        let Some(key) = self.instances.get(level).map(|i| i.key.clone()) else {
            return;
        };
        let Some(definition) = self.definitions.get_mut(&key) else {
            return;
        };
        let renamed = definition
            .exposed
            .iter_mut()
            .filter(|e| e.name == from && !Self::is_member_entry(e));
        for exposed in renamed {
            exposed.name = to.to_string();
        }
        if let Some(amount) = definition.modes.spread.remove(from) {
            definition.modes.spread.insert(to.to_string(), amount);
        }
        if let Some(panel) = &mut definition.panel {
            panel.rename(from, to);
        }
        let Some(parent) = level.parent() else { return };
        let member = level.last();
        let follow = |exposed: &mut Vec<Exposed>| {
            for exposed in exposed.iter_mut().filter(|e| e.module == member && e.item.name == from) {
                exposed.item.name = to.to_string();
            }
        };
        if parent.is_root() {
            follow(&mut self.top.exposed);
            return;
        }
        let Some(key) = self.instances.get(&parent).map(|i| i.key.clone()) else {
            return;
        };
        let Some(outer) = self.definitions.get_mut(&key) else {
            return;
        };
        follow(&mut outer.exposed);
        if let Some(stored) = outer.defaults.remove(&(member, from.to_string())) {
            outer.defaults.insert((member, to.to_string()), stored);
        }
    }
}
