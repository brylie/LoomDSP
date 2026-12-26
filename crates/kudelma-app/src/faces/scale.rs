//! The patch's tuning and scale, for a face whose picture follows them, as
//! the Filter Bank's (module-faces.md, The curve's points).

use super::*;

/// Whether a face's picture follows the patch's tuning and scale, as the
/// Filter Bank's does.
pub(crate) fn follows_scale(face: &FaceSpec) -> bool {
    matches!(
        face.draws,
        FaceDraw::ResponseCurve {
            follows_scale: true,
            ..
        }
    )
}

/// The still picture of a response curve: with the phase axis's lines and
/// labels where the face draws a phase (module-faces.md, The phase axis).
pub(crate) fn response_picture(face: &FaceSpec) -> kudelma_canvas::FacePicture {
    match face.draws {
        FaceDraw::ResponseCurve {
            axis: kudelma_core::ResponseAxis::Phase,
            ..
        } => kudelma_canvas::FacePicture::Phase,
        _ => kudelma_canvas::FacePicture::Response,
    }
}

/// The patch's tuning and scales with the index of the scale in force, for a
/// face that follows the scale; `None` for every other face, which needs no
/// tables built.
pub(crate) fn scale_in_force(
    controller: &kudelma_core::Controller,
    face: &FaceSpec,
) -> Option<(kudelma_core::ScaleTables, usize)> {
    if !follows_scale(face) {
        return None;
    }
    // The display counts from 1; 0 before the engine runs.
    let active = patch_scale_now(controller).round().max(1.0) as usize;
    Some((controller.graph().scale_tables(), active - 1))
}

/// What a response curve is drawn for: the engine's sample rate, and the
/// scale [`scale_in_force`] gave.
pub(crate) fn context<'a>(
    controller: &kudelma_core::Controller,
    scale: &'a Option<(kudelma_core::ScaleTables, usize)>,
) -> ResponseContext<'a> {
    let context = ResponseContext::from(controller.config().sample_rate);
    match scale {
        Some((tables, active)) => ResponseContext {
            scale: tables.view(*active),
            ..context
        },
        None => context,
    }
}

/// The patch's active scale, counted from 1: 0 before the engine runs, or
/// with no Scale and Tuning module.
fn patch_scale_now(controller: &kudelma_core::Controller) -> f32 {
    let scale = controller.graph().scale_module();
    scale.map_or(0.0, |id| crate::chord_lists::active_scale(controller, id))
}

/// Puts the tuning and the scale of `view` in a face's key.
pub(super) fn hash(view: &kudelma_core::ScaleView<'_>, hasher: &mut impl std::hash::Hasher) {
    use std::hash::Hash;
    // One class an octave up gives the period.
    view.tuning.cents_of(0, 1).to_bits().hash(hasher);
    for cents in view.tuning.classes() {
        cents.to_bits().hash(hasher);
    }
    view.scale.hash(hasher);
}

#[cfg(test)]
mod tests;
