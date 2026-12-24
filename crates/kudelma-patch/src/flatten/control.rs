//! The control range of a parameter that a surface gives a narrower range
//! (sub-patches.md, Flattening, rule 12).

#![expect(
    clippy::disallowed_methods,
    reason = "edge: kudelma-patch works on the names a patch file saves (ADR-0080)"
)]

use super::{Flat, FlatModule, Limits};
use crate::hierarchy::{is_span, smallest_holding};
use crate::{LoadWarning, PatchModule, ResolvedModule};
use kudelma_core::{Graph, ModuleId, ParamRange, Registry};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// The parameters of `module` that load with the control range its file saves.
/// One that is not on the list, or does not hold the value, is not kept. On a
/// range widget both parameters must have it.
pub(super) fn kept(id: ModuleId, module: &PatchModule, resolved: &ResolvedModule) -> Vec<(ModuleId, String)> {
    let descriptor = resolved.descriptor;
    let loads = |name: &str| {
        let saved = module.ranges.get(name)?;
        let index = descriptor.param_index(name)?;
        let loaded = resolved.ranges.get(index).copied().flatten()?;
        ((loaded.min, loaded.max) == *saved).then_some(index)
    };
    let partner = |index: usize| descriptor.range_partner(index).map(|at| descriptor.params[at].name);
    let kept = |name: &&String| loads(name).is_some_and(|at| partner(at).is_none_or(|other| loads(other).is_some()));
    let names = module.ranges.keys().filter(kept);
    names.map(|name| (id, name.clone())).collect()
}

/// Makes the warnings name the control range that a parameter loads with.
/// They were made before the ranges around the module were known. `notes`
/// says which module each one is of, by its place.
pub(super) fn say_what_loads(warnings: &mut [LoadWarning], notes: &[(usize, ModuleId)], modules: &[FlatModule]) {
    if notes.is_empty() {
        return;
    }
    let modules: HashMap<ModuleId, &ResolvedModule> = modules.iter().map(|m| (m.id, &m.module)).collect();
    for (at, id) in notes {
        let (Some(mut warning), Some(module)) = (warnings.get_mut(*at), modules.get(id)) else {
            continue;
        };
        while let LoadWarning::InSubPatch { warning: inside, .. } = warning {
            warning = inside;
        }
        if let LoadWarning::RangeNotKept { param, loaded, .. } | LoadWarning::SharedRangeNotKept { param, loaded, .. } =
            warning
            && let Some(index) = module.descriptor.param_index(param)
            && let Some(range) = module.ranges.get(index).copied().flatten()
        {
            *loaded = range;
        }
    }
}

/// Widens each control range the loader chose, so that it holds the narrower
/// range too. One that the file saves and that is kept, for the parameter or
/// for the other one of its range widget, is in `kept` and stays as it is. A
/// module is resolved before the ranges around it are known, so this comes
/// last.
pub(super) fn hold_limits(modules: &mut [FlatModule], limits: &Limits, kept: &BTreeSet<(ModuleId, String)>) {
    for module in modules.iter_mut().filter(|module| module.module.unknown.is_none()) {
        let descriptor = module.module.descriptor;
        let key = |index: usize| (module.id, descriptor.params[index].name.to_string());
        for index in 0..descriptor.params.len() {
            let Some(chosen) = module.module.ranges[index] else {
                continue;
            };
            let mut pair = vec![index];
            pair.extend(descriptor.range_partner(index));
            if pair.iter().any(|&index| kept.contains(&key(index))) {
                continue;
            }
            let narrower: Vec<f32> = pair
                .iter()
                .filter_map(|&index| {
                    let spec = &descriptor.params[index];
                    let &(min, max) = limits.get(&key(index))?;
                    Some((min.max(spec.min), max.min(spec.max))).filter(|&span| is_span(span))
                })
                .flat_map(|(min, max)| [min, max])
                .collect();
            if narrower.iter().all(|&value| chosen.contains(value)) {
                continue;
            }
            let values = pair
                .iter()
                .map(|&index| descriptor.params[index].clamp(module.module.params[index]));
            let inside: Vec<f32> = narrower.iter().copied().chain(values).collect();
            module.module.ranges[index] = Some(smallest_holding(&descriptor.params[index], &inside));
        }
    }
}

/// Gives the modules of every stack copy the control ranges that copy 0 has
/// (sub-patches.md, Copies in the editor): the ones `live` gives for a module
/// of copy 0, or else the ones it opens with. The ranges around the stack
/// reach copy 0 only, so the copies cannot choose for themselves.
pub(super) fn follow_first_copy(
    modules: &mut [FlatModule],
    copies: &BTreeMap<ModuleId, Vec<(ModuleId, u32)>>,
    live: impl Fn(ModuleId) -> Option<Vec<Option<ParamRange>>>,
) {
    let mut ranges = HashMap::new();
    // A copy inside a stack that is inside another one is listed under the
    // module of the two copies 0 too.
    for module in modules.iter().filter(|module| !module.path.is_implied()) {
        let Some(copies) = copies.get(&module.id) else { continue };
        let first = live(module.id).unwrap_or_else(|| module.module.ranges.clone());
        if first.iter().any(Option::is_some) {
            ranges.extend(copies.iter().map(|(copy, _)| (*copy, first.clone())));
        }
    }
    for module in modules.iter_mut() {
        if let Some(first) = ranges.remove(&module.id)
            && first.len() == module.module.ranges.len()
        {
            module.module.ranges = first;
        }
    }
}

impl Flat {
    /// Gives the stack copies the control ranges that copy 0 has in `graph`
    /// now. A file does not keep all of them, so the ones that flattening
    /// chooses can be others.
    pub(crate) fn take_live_ranges(&mut self, graph: &Graph) {
        follow_first_copy(&mut self.modules, &self.copies, |id| {
            let node = graph.node(id)?;
            Some((0..node.params.len()).map(|index| node.range(index)).collect())
        });
    }
}

/// Gives each parameter in `written`, whose saved control range was dropped,
/// the one saved for the other parameter of its range widget. The two share
/// one (control-ranges.md, Ranges on a range widget), so the pair keeps it.
/// The dropped one is the definition's, which can be older than what the
/// player chose last, so it is never reported.
pub(super) fn take_partners_range(modules: &mut [PatchModule], written: &[(u32, String)], registry: &Registry) {
    for (id, param) in written {
        let Some(module) = modules.iter_mut().find(|module| module.id == *id) else {
            continue;
        };
        let Ok(descriptor) = registry.resolve(&module.kind) else {
            continue;
        };
        let partner = descriptor
            .param_index(param)
            .and_then(|index| descriptor.range_partner(index));
        let saved = partner.and_then(|partner| module.ranges.get(descriptor.params[partner].name).copied());
        if let Some(saved) = saved {
            module.ranges.insert(param.clone(), saved);
        }
    }
}
