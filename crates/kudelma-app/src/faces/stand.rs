//! The handle of a response curve whose parameter is no frequency, as the
//! Filter Bank's Spacing (module-faces.md, A handle on a distance).

use super::*;

/// A face's key while a drag holds its handle on the mark `held`, or holds its
/// handles' lifts: the same key with nothing held, so its picture is made
/// again when the drag ends.
pub(crate) fn key(key: u64, held: Option<f32>, lifts: bool) -> u64 {
    use std::hash::{Hash, Hasher};
    if held.is_none() && !lifts {
        return key;
    }
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    (key, held.map(f32::to_bits), lifts).hash(&mut hasher);
    hasher.finish()
}

/// The mark `face`'s handle stands on now, by its number, when `param` is its
/// parameter; `None` for any other parameter, for a face with no such handle,
/// or while it is hidden.
pub(super) fn mark(controller: &kudelma_core::Controller, face: &FaceSpec, node: &Node, param: usize) -> Option<usize> {
    let name = node.descriptor.params.get(param)?.name;
    let stand = face.stand().filter(|stand| stand.param == name)?;
    let tables = scale_in_force(controller, face);
    (stand.at)(&node.params, &context(controller, &tables), None).map(|(mark, _)| mark)
}

/// Puts the handle where it stands on the curve, on the mark `held` during its
/// own drag. It gives way to the others on a tie, and has no line through it,
/// because it sets a distance and no place. Where it would cover another
/// handle it is lifted. While a drag holds it, the panel's values keep the
/// lift it had when the drag began ([`kudelma_canvas::PanelValues::hold_sides`]).
pub(crate) fn place(
    value: &mut FaceValue,
    d: &ModuleDescriptor,
    face: &FaceSpec,
    params: &[f32],
    context: &ResponseContext<'_>,
    held: Option<f32>,
) {
    let Some(stand) = face.stand() else {
        return;
    };
    let Some(index) = face.handles.iter().position(|handle| handle.along == stand.param) else {
        return;
    };
    let at = (stand.at)(params, context, held.map(|mark| mark as usize));
    let x = at.map_or(0.0, |(_, hz)| axis_position(hz));
    let heights = value.curves.iter().map(|curve| height_at(&curve.points, x));
    let y = heights.reduce(f32::max).unwrap_or(0.5);
    let Some(plot) = own_layout(d, face, params).map(|layout| layout.plot) else {
        return;
    };
    let handle = kudelma_style::DARK.faces.handle;
    let covers = |other: &HandlePlace| {
        let across = (other.x - x) * plot.width;
        let up = (other.y.clamp(0.0, 1.0) - y.clamp(0.0, 1.0)) * plot.height;
        across.hypot(up) < handle.size + handle.apart
    };
    let others = value.handles.iter().enumerate().filter(|(i, _)| *i != index);
    let covering = others.filter(|(_, other)| other.shown).any(|(_, other)| covers(other));
    value.handles[index] = HandlePlace {
        x,
        y,
        shown: at.is_some(),
        lifted: covering.then_some(kudelma_canvas::Lift::Swing),
    };
    value.yields = vec![index];
    value.unlined = vec![index];
}

#[cfg(test)]
mod tests;
