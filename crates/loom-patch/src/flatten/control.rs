//! The control range of a parameter that a surface gives a narrower range
//! (sub-patches.md, Flattening, rule 12).

use super::{FlatModule, Limits};
use crate::PatchModule;
use crate::hierarchy::{is_span, smallest_holding};
use loom_core::{ModuleId, Registry};
use std::collections::BTreeSet;

/// Widens each control range the loader chose, so that it holds the narrower
/// range too. One that the file saves for the parameter, or for the other
/// one of its range widget, is in `saved` and stays as it is. A module is
/// resolved before the ranges around it are known, so this comes last.
pub(super) fn hold_limits(modules: &mut [FlatModule], limits: &Limits, saved: &BTreeSet<(ModuleId, String)>) {
    for module in modules.iter_mut().filter(|module| module.module.unknown.is_none()) {
        let descriptor = module.module.descriptor;
        let key = |index: usize| (module.id, descriptor.params[index].name.to_string());
        for index in 0..descriptor.params.len() {
            let Some(chosen) = module.module.ranges[index] else {
                continue;
            };
            let mut pair = vec![index];
            pair.extend(descriptor.range_partner(index));
            if pair.iter().any(|&index| saved.contains(&key(index))) {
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

/// A parameter that an instance gives its value, inside a definition.
pub(super) struct Written {
    /// The module's ID in the definition.
    pub(super) module: u32,
    /// The parameter's name.
    pub(super) param: String,
    /// The control range the definition saved for it, which was dropped.
    pub(super) saved: Option<(f32, f32)>,
}

/// Puts right the control ranges of range widgets with one parameter in
/// `written`, and a saved control range for the other one. The two share one
/// (control-ranges.md, Ranges on a range widget). A dropped one comes back,
/// so that a saved pair of different ranges is reported, and one that was not
/// saved is the other's.
pub(super) fn take_partners_range(modules: &mut [PatchModule], written: &[Written], registry: &Registry) {
    for Written { module, param, saved } in written {
        let Some(module) = modules.iter_mut().find(|m| m.id == *module) else {
            continue;
        };
        let Ok(descriptor) = registry.resolve(&module.kind) else {
            continue;
        };
        let partner = descriptor
            .param_index(param)
            .and_then(|index| descriptor.range_partner(index));
        let partners = partner.and_then(|partner| module.ranges.get(descriptor.params[partner].name).copied());
        if let Some(partners) = partners {
            module.ranges.insert(param.clone(), saved.unwrap_or(partners));
        }
    }
}
