//! The name a module has wherever it is shown (canvas-accessibility.md,
//! rule 4): its type's name, and its number at its level when the level
//! shows more than one module of the type.

use super::{Hierarchy, ModulePath};
use crate::hierarchy::Hidden;
use kudelma_core::{Graph, ModuleId};
use std::collections::BTreeMap;

/// How many visible modules of each type each level has, so a module's name
/// says its number only where that tells it apart.
pub struct ModuleNumbers<'a> {
    graph: &'a Graph,
    hierarchy: &'a Hierarchy,
    hidden: Hidden<'a>,
    counts: BTreeMap<(ModulePath, &'a str), usize>,
}

impl<'a> ModuleNumbers<'a> {
    /// Counts the visible modules of each type at each level.
    pub fn new(graph: &'a Graph, hierarchy: &'a Hierarchy) -> Self {
        let hidden = hierarchy.hidden();
        let mut counts = BTreeMap::new();
        for (id, node) in graph.nodes().filter(|(id, _)| !hidden.contains(*id)) {
            *counts
                .entry((hierarchy.level_of(id), super::exposed::node_kind(node)))
                .or_default() += 1;
        }
        Self {
            graph,
            hierarchy,
            hidden,
            counts,
        }
    }

    /// A module's name without its number, and its number when its level
    /// shows another module of its type.
    pub fn parts(&self, module: ModuleId) -> (String, Option<u32>) {
        let Some(node) = self.graph.node(module) else {
            return (module.0.to_string(), None);
        };
        let name = node.unknown.as_ref().map_or(node.descriptor.name, |unknown| {
            node.label.as_deref().unwrap_or(&unknown.kind)
        });
        let key = (self.hierarchy.level_of(module), super::exposed::node_kind(node));
        let visible = self.counts.get(&key).copied().unwrap_or_default();
        let others = visible > usize::from(!self.hidden.contains(module));
        (name.to_string(), others.then(|| self.hierarchy.path_of(module).last()))
    }

    /// A module's whole name, such as "Filter" or "Envelope 5".
    pub fn name(&self, module: ModuleId) -> String {
        match self.parts(module) {
            (name, Some(number)) => format!("{name} {number}"),
            (name, None) => name,
        }
    }
}
