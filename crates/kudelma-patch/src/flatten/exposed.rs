//! Exposed entries as the flattener reads them: what an entry stands for,
//! and a whole crossing grid opened into one member for each of its
//! parameters (sub-patches.md, Exposing; Exposing a whole crossing grid).

use super::*;
use crate::GridOf;

/// The flat parameter `param` of the member that `exposed` names. `Ok(None)`
/// when the member has it and nothing is behind it: an empty slot, or a part
/// without the optional parameter.
pub(super) fn exposed_target(
    members: &BTreeMap<u32, Member>,
    exposed: &Exposed,
    param: &str,
) -> Result<Option<(ModuleId, String)>, PatchError> {
    match members.get(&exposed.module) {
        Some(Member::Module(id, resolved)) => {
            // A placeholder cannot say whether it has the parameter;
            // the file says so (unknown-modules.md, rule 1).
            if resolved.unknown.is_none() && resolved.parameter_index(param).is_none() {
                return Err(PatchError::BadExposed {
                    name: exposed.name.clone(),
                    reason: format!("module {} has no parameter `{}`", exposed.module, param),
                });
            }
            Ok(Some((*id, param.to_string())))
        }
        Some(Member::Instance(child)) => match child.exposed.get(param) {
            Some(target) => Ok(Some(target.clone())),
            None if child.chains.contains_key(param) => Ok(None),
            None => held_target(child, param)
                .map(Some)
                .ok_or_else(|| PatchError::BadExposed {
                    name: exposed.name.clone(),
                    reason: format!("sub-patch {} exposes no `{}`", exposed.module, param),
                }),
        },
        // A slot's role parameter, routed to its part. Nothing behind
        // it (an empty slot, or a part without the optional
        // parameter) makes no entry.
        Some(Member::Slot(slot)) => {
            if slot.role.param(param).is_none() {
                return Err(PatchError::BadExposed {
                    name: exposed.name.clone(),
                    reason: format!("slot {} has no role parameter `{}`", exposed.module, param),
                });
            }
            Ok(slot_param(members, slot, param))
        }
        Some(Member::Input(_) | Member::Output(_)) => Err(PatchError::BadExposed {
            name: exposed.name.clone(),
            reason: format!("module {} is a port and has no parameters", exposed.module),
        }),
        None => Err(PatchError::BadExposed {
            name: exposed.name.clone(),
            reason: format!("there is no module {}", exposed.module),
        }),
    }
}

/// The entries of a definition's `exposed` list with each grid opened into
/// its members. `grids` takes the parameters of each opened grid by its
/// name, for the level outside to open a grid of this one. A grid on a placeholder
/// stays one entry: its parameters are not known (unknown-modules.md).
/// Refuses a grid its module does not have, an entry whose name another
/// has, and a grid entry that sets a parameter another entry sets.
pub(super) fn open_grids(
    members: &BTreeMap<u32, Member>,
    exposed: &[Exposed],
    grids: &mut BTreeMap<String, GridParts>,
) -> Result<Vec<Exposed>, PatchError> {
    let mut opened = Vec::with_capacity(exposed.len());
    for entry in exposed {
        if !entry.is_control() {
            opened.push(entry.clone());
            continue;
        }
        let (params, nested) = match grid_params(members, entry)? {
            GridParts::Known(params, nested) => (params, nested),
            held @ GridParts::Held(_) => {
                opened.push(entry.clone());
                grids.insert(entry.name.clone(), held);
                continue;
            }
        };
        for param in &params {
            let inner = if nested {
                Exposed::member_name(&entry.item.name, param)
            } else {
                param.clone()
            };
            opened.push(member(entry, param, inner, params.len()));
        }
        grids.insert(entry.name.clone(), GridParts::Known(params, true));
    }
    check_names(exposed, &opened)?;
    check_overlap(members, &opened)?;
    Ok(opened)
}

/// The parts of a grid on a level's surface, for the level outside.
#[derive(Debug, Clone)]
pub(super) enum GridParts {
    /// The module's parameters behind it, and whether a nested surface is
    /// between.
    Known(Vec<String>, bool),
    /// A grid on a placeholder, whose parameters are not known: the flat
    /// placeholder. A value by a part's name is set on it by the module's
    /// parameter name, which ends the part's name (unknown-modules.md).
    Held(ModuleId),
}

/// The target of `param` on the surface of `child` through a grid held on
/// a placeholder: the part's name is the grid's name, a space, and the
/// module's own parameter name.
pub(super) fn held_target(child: &Inner, param: &str) -> Option<(ModuleId, String)> {
    let named = child.grids.iter().filter_map(|(name, parts)| {
        let own = param.strip_prefix(name.as_str())?.strip_prefix(' ')?;
        match parts {
            GridParts::Known(params, _) => params.iter().any(|p| p == own).then_some((name, None)),
            GridParts::Held(id) => Some((name, Some((*id, own.to_string())))),
        }
    });
    // The longest grid name that has the part, as [`Exposed::part_of`]
    // picks; a part of a known grid is found by its own name already.
    named.max_by_key(|(name, _)| name.len())?.1
}

/// The member of the grid `entry` for the module's parameter `param`, set
/// through `inner`, the parameter or nested name it reaches.
fn member(entry: &Exposed, param: &str, inner: String, parts: usize) -> Exposed {
    Exposed {
        name: Exposed::member_name(&entry.name, param),
        module: entry.module,
        item: ItemRef::param(inner),
        range: None,
        hover: None,
        grid: Some(GridOf {
            name: entry.name.clone(),
            key: entry.item.name.clone(),
            param: param.to_string(),
            parts,
        }),
    }
}

/// The module's parameters behind the grid entry `entry`, and whether they
/// are reached through a nested surface. `None` for a placeholder.
fn grid_params(members: &BTreeMap<u32, Member>, entry: &Exposed) -> Result<GridParts, PatchError> {
    let key = &entry.item.name;
    let id = entry.module;
    let reason = match members.get(&id) {
        Some(Member::Module(flat, resolved)) if resolved.unknown.is_some() => return Ok(GridParts::Held(*flat)),
        Some(Member::Module(_, resolved)) => match resolved.descriptor.crossing_grid(key) {
            Some(spec) => return Ok(GridParts::Known(spec.params().map(str::to_string).collect(), false)),
            None => format!(
                "names control `{key}`, which module {id} ({}) does not have",
                resolved.descriptor.name
            ),
        },
        Some(Member::Instance(child)) => match child.grids.get(key) {
            Some(GridParts::Known(params, _)) => return Ok(GridParts::Known(params.clone(), true)),
            Some(held @ GridParts::Held(_)) => return Ok(held.clone()),
            None => format!("names control `{key}`, which sub-patch {id} does not expose"),
        },
        Some(Member::Slot(_)) => {
            format!("module {id} is a slot, and a whole control inside a slot can't be exposed yet")
        }
        Some(Member::Input(_) | Member::Output(_)) => format!("module {id} is a port and has no grids"),
        None => format!("there is no module {id}"),
    };
    Err(PatchError::BadExposed {
        name: entry.name.clone(),
        reason,
    })
}

/// Refuses a grid's member whose name another entry has.
fn check_names(exposed: &[Exposed], opened: &[Exposed]) -> Result<(), PatchError> {
    for member in opened.iter().filter(|e| e.grid.is_some()) {
        if opened.iter().filter(|e| e.name == member.name).count() > 1 {
            let grid = member.grid.as_ref().map_or(&member.name, |grid| &grid.name);
            let entry = exposed.iter().find(|e| &e.name == grid).map_or(grid, |e| &e.name);
            return Err(PatchError::BadExposed {
                name: entry.clone(),
                reason: format!("it makes the name `{}`, which another item has", member.name),
            });
        }
    }
    Ok(())
}

/// Refuses two entries that set one inner parameter where one of them is a
/// grid's member. Two single entries may (sub-patches.md, Exposing).
fn check_overlap(members: &BTreeMap<u32, Member>, opened: &[Exposed]) -> Result<(), PatchError> {
    let origin = |e: &Exposed| e.grid.as_ref().map_or(e.name.clone(), |grid| grid.name.clone());
    for (i, first) in opened.iter().enumerate() {
        let Some(param) = first.param() else { continue };
        let later = opened[i + 1..]
            .iter()
            .filter(|e| e.module == first.module && e.param() == Some(param));
        for second in later {
            if first.grid.is_none() && second.grid.is_none() {
                continue;
            }
            let module = match members.get(&first.module) {
                Some(Member::Module(_, resolved)) => format!("module {} ({})", first.module, resolved.descriptor.name),
                _ => format!("sub-patch {}", first.module),
            };
            return Err(PatchError::ExposedOverlap {
                first: origin(first),
                second: origin(second),
                param: param.to_string(),
                module,
            });
        }
    }
    Ok(())
}

/// The entry that the instance value `name` sets: the single entry of that
/// name, or the member of a grid entry that `name` names, which a grid on
/// a placeholder keeps by the name it has. `modules` are the definition's.
pub(super) fn value_entry<'a>(
    ctx: &Context<'_>,
    modules: &[PatchModule],
    exposed: &'a [Exposed],
    name: &str,
) -> Option<Cow<'a, Exposed>> {
    if let Some(single) = exposed.iter().find(|e| e.name == name && !e.is_control()) {
        return Some(Cow::Borrowed(single));
    }
    // A placeholder keeps the value by its name (unknown-modules.md). A
    // grid the module does not have is refused, naming it, when the
    // definition is flattened.
    let has = |grid: &Exposed, param: &str| {
        crate::hierarchy::grid_params(ctx.registry, modules, ctx.table, grid)
            .map(|(params, _)| params.iter().any(|p| p == param))
    };
    let (entry, param) = Exposed::part_of(exposed, name, has)?;
    let module = modules.iter().find(|m| m.id == entry.module)?;
    if module.slot.is_some() {
        return None;
    }
    let inner = match module.subpatch {
        Some(_) => Exposed::member_name(&entry.item.name, param),
        None => param.to_string(),
    };
    // Only the value is read here, so the grid's size is not needed.
    Some(Cow::Owned(member(entry, param, inner, 0)))
}
