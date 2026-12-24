//! A seed of its own for each seeded module the app places, so two copies of
//! a random module differ from the start (p2-modules.md, rule 1).

use kudelma_core::{Controller, ModuleDescriptor, ModuleId};
use std::collections::BTreeSet;

/// The name of the parameter every seeded module keeps its seed in.
const SEED: &str = "seed";

/// The index of `descriptor`'s seed parameter, if it has one.
fn seed_index(descriptor: &ModuleDescriptor) -> Option<usize> {
    descriptor.params.iter().position(|p| p.name == SEED)
}

/// Gives each seeded module in `ids` a seed that no other module of its kind
/// in the patch uses, in order, so a later one also avoids an earlier one's
/// new seed. A module whose seed is already its own keeps it, so a pasted
/// module keeps a seed the player chose when nothing else uses it. The
/// lowest free seed is taken, and with no free seed the module is left as
/// it is. The seed is a parameter value, so the patch saves it and a load
/// gives the same seed back.
pub(crate) fn fresh_seeds(controller: &mut Controller, ids: &[ModuleId]) {
    for &id in ids {
        let graph = controller.graph();
        let Some(node) = graph.node(id).filter(|node| node.unknown.is_none()) else {
            continue;
        };
        let descriptor = node.descriptor;
        let Some(index) = seed_index(descriptor) else {
            continue;
        };
        let used: BTreeSet<u32> = graph
            .nodes()
            .filter(|(other, node)| *other != id && node.unknown.is_none() && node.descriptor.id == descriptor.id)
            .filter_map(|(_, node)| node.params.get(index).map(|&seed| whole(seed)))
            .collect();
        let current = node.params.get(index).map_or(0, |&seed| whole(seed));
        if !used.contains(&current) {
            continue;
        }
        let spec = &descriptor.params[index];
        let free = (whole(spec.min)..=whole(spec.max)).find(|seed| !used.contains(seed));
        if let Some(seed) = free {
            // The id and index come from the graph just read, so this
            // cannot fail; a failure would leave the copy's seed as it was.
            let _ = controller.set_param(id, index, seed as f32);
        }
    }
}

/// A seed value as the whole number it stands for.
fn whole(value: f32) -> u32 {
    value.round().max(0.0) as u32
}
