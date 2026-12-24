//! Puts right what the front panel of a file exposes, before its panel is
//! settled on it (`docs/design/panels.md`, Saved format). Only an edited file
//! needs it.

use super::PanelRepair;
use super::kinds::surface_items;
use crate::flatten::descriptor_has;
use crate::hierarchy::is_span;
use crate::level::known_module;
use crate::{Exposed, ItemRef, Patch, PatchModule};
use kudelma_core::{ModuleKind, Registry};
use std::collections::{HashMap, HashSet};

impl Patch {
    /// Leaves out what stands for nothing in the patch, gives every item a
    /// name of its own, and clears a range that is none. Returns what
    /// changed. The widgets of an item that goes, go with it.
    ///
    /// A file can have any number of items and modules, so each is looked at
    /// once.
    pub(super) fn settle_front(&mut self, registry: &Registry) -> Vec<PanelRepair> {
        if self.exposed.is_empty() {
            return Vec::new();
        }
        let mut repairs = Vec::new();
        let behind = Behind::new(self, registry);
        let (kept, dead): (Vec<Exposed>, Vec<Exposed>) =
            self.exposed.iter().cloned().partition(|item| behind.has(item));
        self.exposed = kept;
        self.drop_widgets_of(&dead);
        repairs.extend(dead.into_iter().map(|item| PanelRepair::Nothing(item.name)));

        let mut taken: HashSet<String> = self.exposed.iter().map(|item| item.name.clone()).collect();
        let mut first: HashSet<String> = HashSet::new();
        // The last number a name was tried with, so a file with one name a
        // thousand times does not try each number a thousand times.
        let mut tried: HashMap<String, usize> = HashMap::new();
        for item in &mut self.exposed {
            if !first.insert(item.name.clone()) {
                let number = tried.entry(item.name.clone()).or_insert(1);
                let name = loop {
                    *number += 1;
                    let name = format!("{} {number}", item.name);
                    if taken.insert(name.clone()) {
                        break name;
                    }
                };
                first.insert(name.clone());
                let was = std::mem::replace(&mut item.name, name.clone());
                repairs.push(PanelRepair::Renamed(was, name));
            }
            if item.range.is_some_and(|range| !is_span(range)) {
                item.range = None;
                repairs.push(PanelRepair::Range(item.name.clone()));
            }
        }
        repairs
    }

    /// Takes the widgets of `dead` off the front panel, unless an item of the
    /// same name stays.
    fn drop_widgets_of(&mut self, dead: &[Exposed]) {
        let Some(panel) = self.panel.as_mut().filter(|_| !dead.is_empty()) else {
            return;
        };
        let stays: HashSet<&str> = self.exposed.iter().map(|item| item.name.as_str()).collect();
        let goes: HashSet<&str> = dead.iter().map(|item| item.name.as_str()).collect();
        panel
            .widgets
            .retain(|w| !goes.contains(w.bind.as_str()) || stays.contains(w.bind.as_str()));
    }
}

/// What the modules at the top of a file have for its front panel to show.
/// It answers as the flattener does ([`Patch::flatten`]).
struct Behind<'a> {
    registry: &'a Registry,
    modules: HashMap<u32, &'a PatchModule>,
    /// What each definition used at the top has on its surface.
    surfaces: HashMap<&'a str, HashSet<ItemRef>>,
}

impl<'a> Behind<'a> {
    /// What `patch` has at its top level.
    fn new(patch: &'a Patch, registry: &'a Registry) -> Self {
        let mut behind = Self {
            registry,
            modules: patch.modules.iter().map(|module| (module.id, module)).collect(),
            surfaces: HashMap::new(),
        };
        for key in patch.modules.iter().filter_map(|module| module.subpatch.as_deref()) {
            if let Some(definition) = patch.subpatches.get(key) {
                behind
                    .surfaces
                    .entry(key)
                    .or_insert_with(|| surface_items(definition).iter().map(Exposed::outward).collect());
            }
        }
        behind
    }

    /// True when `item` stands for something. A module this build does not
    /// know has whatever the file says it has (unknown-modules.md, rule 1),
    /// and a file that is broken in another way is refused later.
    fn has(&self, item: &Exposed) -> bool {
        let Some(module) = self.modules.get(&item.module) else {
            return false;
        };
        if let Some(key) = &module.subpatch {
            return self
                .surfaces
                .get(key.as_str())
                .is_none_or(|surface| surface.contains(&item.item));
        }
        if let Some(slot) = &module.slot {
            let role = self.registry.resolve_role(&slot.role);
            return item
                .param()
                .is_some_and(|param| role.is_ok_and(|role| role.param(param).is_some()));
        }
        ModuleKind::parse(&module.kind)
            .ok()
            .and_then(|kind| known_module(self.registry, &kind))
            .is_none_or(|descriptor| descriptor_has(descriptor, &item.item))
    }
}

#[cfg(test)]
mod tests;
