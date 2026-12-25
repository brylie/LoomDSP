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
pub(crate) fn now(controller: &kudelma_core::Controller, face: &FaceSpec, params: &[f32]) -> Option<usize> {
    let stand = face.stand()?;
    let tables = scale_in_force(controller, face);
    (stand.at)(params, &context(controller, &tables), None).map(|(mark, _)| mark)
}

/// Whether the standing handle of the face at `place` is lifted on screen,
/// when `param` is its parameter; `None` for any other parameter.
pub(crate) fn lift_of(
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
    shown.handles.get(index).map(|handle| handle.lifted)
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
    let plot = plot_size(d, face, params);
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
        lifted,
    };
    value.yields = vec![index];
    value.unlined = vec![index];
}

/// The size of a face's plot in px at 100% zoom, at the face's own size on
/// its panel: nothing where the panel has no such face.
pub(crate) fn plot_size(d: &ModuleDescriptor, face: &FaceSpec, params: &[f32]) -> kudelma_ui_core::Size {
    let mut faces = d.panel.widgets.iter();
    let Some(widget) = faces.find(|w| w.face_spec().is_some_and(|spec| std::ptr::eq(spec, face))) else {
        return kudelma_ui_core::Size::new(0.0, 0.0);
    };
    let (width, height) = d.widget_size(widget);
    let view = view(d, face, width, height, params);
    let grid = kudelma_style::DARK.canvas.tile.grid;
    let rect = kudelma_ui_core::Rect::new(
        kudelma_ui_core::Point::new(0.0, 0.0),
        kudelma_ui_core::Size::new(f32::from(width) * grid, f32::from(height) * grid),
    );
    let plot = kudelma_canvas::FaceLayout::new(rect, &view).plot;
    kudelma_ui_core::Size::new(plot.width, plot.height)
}

#[cfg(test)]
mod tests;
