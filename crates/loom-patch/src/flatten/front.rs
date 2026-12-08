//! What the front panel asks of the flat patch. It writes no value: the
//! modules have them (panels.md, Values on the front panel).

use super::*;
use crate::{MovedValue, PanelRepair};
use std::collections::HashMap;

/// What the front panel's items give the flat patch.
#[derive(Default)]
pub(super) struct Front {
    /// The range each parameter has there, for MIDI.
    pub limits: Vec<((ModuleId, String), (f32, f32))>,
    /// The items that stand for nothing, and the values outside their
    /// parameter's own range.
    pub warnings: Vec<LoadWarning>,
}

/// Reads `exposed`, what the top level exposes, against the members of that
/// level. An item that stands for nothing is never an error: the patch
/// always opens.
pub(super) fn read(members: &BTreeMap<u32, Member>, exposed: &[Exposed]) -> Front {
    let mut front = Front::default();
    let modules = flat_modules(members);
    let mut nothing = Vec::new();
    let mut values = Vec::new();
    let mut seen = BTreeSet::new();
    for item in exposed {
        let Some(param) = item.param() else {
            if check_display(members, item).is_err() {
                nothing.push(PanelRepair::Nothing(item.name.clone()));
            }
            continue;
        };
        let target = match exposed_target(members, item, param) {
            Ok(Some(target)) => target,
            Ok(None) => continue,
            Err(_) => {
                nothing.push(PanelRepair::Nothing(item.name.clone()));
                continue;
            }
        };
        let mut chain: Vec<(f32, f32)> = item.range.into_iter().filter(|r| is_span(*r)).collect();
        chain.extend(further_ranges(members, item.module, param));
        if let Some(limit) = fold_ranges(chain) {
            front.limits.push((target.clone(), limit));
        }
        if seen.insert(target.clone()) {
            values.extend(moved(&modules, item, &target));
        }
    }
    // A patch that is prepared was settled first, and has none.
    if !nothing.is_empty() {
        front.warnings.push(LoadWarning::PanelRepaired {
            name: None,
            repairs: nothing,
        });
    }
    if !values.is_empty() {
        front.warnings.push(LoadWarning::ValuesMoved(values));
    }
    front
}

/// Every module of the top level and of the sub-patches on it, by its id.
/// Built once, because a file can have thousands of modules and of items.
fn flat_modules(members: &BTreeMap<u32, Member>) -> HashMap<ModuleId, &ResolvedModule> {
    let mut modules = HashMap::new();
    for member in members.values() {
        match member {
            Member::Module(id, resolved) => {
                modules.insert(*id, resolved);
            }
            Member::Instance(child) => modules.extend(child.modules.iter().map(|m| (m.id, &m.module))),
            _ => {}
        }
    }
    modules
}

/// The note for a saved value outside its parameter's own range. The engine
/// takes the nearest end of it, as it does with every value.
fn moved(
    modules: &HashMap<ModuleId, &ResolvedModule>,
    item: &Exposed,
    target: &(ModuleId, String),
) -> Option<MovedValue> {
    let (id, param) = target;
    let resolved = *modules.get(id)?;
    if resolved.unknown.is_some() {
        return None;
    }
    let index = resolved.parameter_index(param)?;
    // At the module's values, so a value that reads in dB by a choice
    // reads with the span of the choice saved.
    let spec = resolved.descriptor.spec_at(index, &resolved.params)?;
    let saved = *resolved.params.get(index)?;
    let above = saved > spec.max;
    (above || saved < spec.min).then(|| MovedValue {
        name: item.name.clone(),
        saved: spec.value_text(saved),
        loaded: spec.value_text(spec.clamp(saved)),
        above,
    })
}

/// A module this build does not know takes the parameters the front panel
/// shows of it, so each can be shown and saved although the file holds no
/// value for it (unknown-modules.md, rule 1).
pub(super) fn name_unknown(members: &mut BTreeMap<u32, Member>, exposed: &[Exposed]) {
    let mut shown: BTreeMap<u32, BTreeSet<&str>> = BTreeMap::new();
    for item in exposed {
        if let Some(param) = item.param() {
            shown.entry(item.module).or_default().insert(param);
        }
    }
    for (member, params) in shown {
        if let Some(Member::Module(_, resolved)) = members.get_mut(&member)
            && let Some(unknown) = &mut resolved.unknown
        {
            let known: BTreeSet<String> = unknown.parameters.iter().cloned().collect();
            let new = params.into_iter().filter(|param| !known.contains(*param));
            unknown.parameters.extend(new.map(str::to_string));
        }
    }
}
