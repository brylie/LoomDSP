//! What the front panel asks of the flat patch. It writes no value: the
//! modules have them (panels.md, Values on the front panel).

use super::*;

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
    let mut seen = BTreeSet::new();
    for item in exposed {
        let Some(param) = item.param() else {
            if check_display(members, item).is_err() {
                front.warnings.push(dropped(item));
            }
            continue;
        };
        let target = match exposed_target(members, item, param) {
            Ok(Some(target)) => target,
            Ok(None) => continue,
            Err(_) => {
                front.warnings.push(dropped(item));
                continue;
            }
        };
        let mut chain: Vec<(f32, f32)> = item.range.into_iter().filter(|r| is_span(*r)).collect();
        if let Some(Member::Instance(child)) = members.get(&item.module) {
            chain.extend(child.chains.get(param).into_iter().flatten());
        }
        if let Some(limit) = fold_ranges(chain) {
            front.limits.push((target.clone(), limit));
        }
        if seen.insert(target.clone()) {
            front.warnings.extend(moved(members, item, &target));
        }
    }
    front
}

/// The note for an item that stands for nothing.
fn dropped(item: &Exposed) -> LoadWarning {
    LoadWarning::FrontItemDropped {
        name: item.name.clone(),
    }
}

/// The note for a saved value outside its parameter's own range. The engine
/// takes the nearest end of it, as it does with every value.
fn moved(members: &BTreeMap<u32, Member>, item: &Exposed, target: &(ModuleId, String)) -> Option<LoadWarning> {
    let (id, param) = target;
    let resolved = members.values().find_map(|member| match member {
        Member::Module(flat, resolved) => (flat == id).then_some(resolved),
        Member::Instance(child) => child.modules.iter().find(|m| m.id == *id).map(|m| &m.module),
        _ => None,
    })?;
    if resolved.unknown.is_some() {
        return None;
    }
    let index = resolved.parameter_index(param)?;
    let spec = resolved.descriptor.params.get(index)?;
    let saved = *resolved.params.get(index)?;
    let above = saved > spec.max;
    (above || saved < spec.min).then(|| LoadWarning::ValueMoved {
        name: item.name.clone(),
        saved: spec.value_text(saved),
        loaded: spec.value_text(spec.clamp(saved)),
        above,
    })
}
