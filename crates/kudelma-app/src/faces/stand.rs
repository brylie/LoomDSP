//! The handle of a response curve whose parameter is no frequency, as the
//! Filter Bank's Spacing (module-faces.md, A handle on a distance).

use super::*;

/// A face's key while a drag holds its handle as `held` says: the same key
/// with nothing held.
pub(crate) fn key(key: u64, held: Option<HeldFace>) -> u64 {
    use std::hash::{Hash, Hasher};
    let Some(held) = held else {
        return key;
    };
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    (key, held.at.to_bits(), held.lifted).hash(&mut hasher);
    hasher.finish()
}

/// The mark `face`'s handle stands on now, by its number; `None` for a face
/// with no such handle, or while it is hidden.
fn now(controller: &kudelma_core::Controller, face: &FaceSpec, params: &[f32]) -> Option<usize> {
    let stand = face.stand()?;
    let tables = scale_in_force(controller, face);
    (stand.at)(params, &context(controller, &tables), None).map(|(mark, _)| mark)
}

/// Whether the standing handle of the face at `place` is lifted on screen,
/// when `param` is its parameter; `None` for any other parameter.
fn lift_of(
    values: &kudelma_canvas::PanelValues,
    (module, widget): (u32, usize),
    d: &ModuleDescriptor,
    face: &FaceSpec,
    param: usize,
) -> Option<bool> {
    let name = d.params.get(param)?.name;
    let stand = face.stand().filter(|stand| stand.param == name)?;
    let index = face.handles.iter().position(|handle| handle.along == stand.param)?;
    let shown = values.get(module, widget)?.face.as_ref()?;
    shown.handles.get(index).map(|handle| handle.lifted.is_some())
}

/// Puts the handle where it stands on the curve, as `held` says during a
/// drag. It gives way to the others on a tie, and has no line through it,
/// because it sets a distance and no place. Where it would cover another
/// handle it is lifted, but not while it is dragged: it then keeps the lift
/// it had when the drag began.
pub(crate) fn place(
    value: &mut FaceValue,
    d: &ModuleDescriptor,
    face: &FaceSpec,
    params: &[f32],
    context: &ResponseContext<'_>,
    held: Option<HeldFace>,
) {
    let Some(stand) = face.stand() else {
        return;
    };
    let Some(index) = face.handles.iter().position(|handle| handle.along == stand.param) else {
        return;
    };
    let at = (stand.at)(params, context, held.map(|held| held.at as usize));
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
    let lifted = held.and_then(|held| held.lifted).unwrap_or(covering);
    value.handles[index] = HandlePlace {
        x,
        y,
        shown: at.is_some(),
        lifted: lifted.then_some(kudelma_canvas::Lift::Swing),
    };
    value.yields = vec![index];
    value.unlined = vec![index];
}

impl crate::App {
    /// The mark and the lift that a drag of `param` holds of the standing
    /// handle on the face at `place`; `None` where the drag moves none.
    pub(super) fn standing(&self, place: (u32, usize), node: &Node, face: &FaceSpec, param: usize) -> Option<HeldFace> {
        let mark = now(&self.session.controller, face, &node.params)?;
        let lifted = lift_of(&self.session.values, place, node.descriptor, face, param)?;
        Some(HeldFace {
            at: mark as f32,
            lifted: Some(lifted),
        })
    }
}

#[cfg(test)]
mod tests;
