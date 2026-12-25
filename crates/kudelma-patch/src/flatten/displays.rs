//! Checks of exposed displays, which add nothing to the flat graph.

#![expect(
    clippy::disallowed_methods,
    reason = "edge: kudelma-patch works on the names a patch file saves (ADR-0080)"
)]

use super::*;

/// True when a module with this descriptor has the thing `item` names.
pub(crate) fn descriptor_has(descriptor: &ModuleDescriptor, item: &ItemRef) -> bool {
    match item.kind {
        ItemKind::Param => descriptor.param_index(&item.name).is_some(),
        ItemKind::Display => descriptor.displays.iter().any(|d| d.name == item.name),
        ItemKind::Output => descriptor.output_index(&item.name).is_some(),
        ItemKind::Control => descriptor.crossing_grid(&item.name).is_some(),
    }
}

/// Refuses an exposed display that stands for nothing: the module has no
/// such display value or output, the nested sub-patch exposes none, or the
/// member is a slot or a port.
pub(super) fn check_display(members: &BTreeMap<u32, Member>, exposed: &Exposed) -> Result<(), PatchError> {
    let item = &exposed.item;
    let reason = match members.get(&exposed.module) {
        // A placeholder cannot say what it has; the file says so
        // (unknown-modules.md, rule 1).
        Some(Member::Module(_, resolved))
            if resolved.unknown.is_some() || descriptor_has(resolved.descriptor, item) =>
        {
            return Ok(());
        }
        Some(Member::Module(..)) => format!("module {} has no {item}", exposed.module),
        Some(Member::Instance(child)) if child.shown.contains(item) => return Ok(()),
        Some(Member::Instance(_)) => format!("sub-patch {} exposes no {item}", exposed.module),
        Some(Member::Slot(_)) => format!(
            "module {} is a slot, and its displays cannot be exposed",
            exposed.module
        ),
        Some(Member::Input(_) | Member::Output(_)) => {
            format!("module {} is a port and has no displays", exposed.module)
        }
        None => format!("there is no module {}", exposed.module),
    };
    Err(PatchError::BadExposed {
        name: exposed.name.clone(),
        reason,
    })
}

/// Two items on one surface with one name.
pub(super) fn exposed_twice(exposed: &Exposed) -> PatchError {
    PatchError::BadExposed {
        name: exposed.name.clone(),
        reason: "it is exposed twice".to_string(),
    }
}
