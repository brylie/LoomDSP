//! What the pointer is over or holds that glows: a face's handle, and a
//! curve's point (module-faces.md, The look of a handle).

use crate::PanelValues;
use crate::face::handle::glow;
use crate::face::phase_ring::{self, RingLive};
use crate::face::{FaceLayout, FaceValue};
use crate::input::curve_input::{CurveDrag, CurvePart};
use crate::input::{CanvasInput, CanvasModel, Interaction};
use crate::scene::Hit;
use kudelma_ui::paint::Shape;

/// The handle of the face `at` that the pointer is over, or holds in a
/// drag. While it drags one thing, nothing else glows.
pub(super) fn handle(state: &CanvasInput, at: (u32, usize)) -> Option<usize> {
    let (face, handle) = match (&state.interaction, state.hover) {
        (
            &Interaction::Handle {
                module, widget, handle, ..
            },
            _,
        )
        | (&Interaction::Idle, Some(Hit::Handle { module, widget, handle })) => ((module, widget), handle),
        _ => return None,
    };
    (face == at).then_some(handle)
}

/// The curve and its point that the pointer is over, or holds.
fn point(state: &CanvasInput) -> Option<(u32, usize, usize)> {
    match (&state.interaction, state.hover) {
        (
            &Interaction::Curve {
                module,
                widget,
                drag: CurveDrag::Point { point, .. },
                ..
            },
            _,
        ) => Some((module, widget, point)),
        (
            &Interaction::Idle,
            Some(Hit::Curve {
                module,
                widget,
                part: CurvePart::Point(point),
                ..
            }),
        ) => Some((module, widget, point)),
        _ => None,
    }
}

impl CanvasModel<'_> {
    /// The ring marks drawn now: those the frame budget or reduced motion
    /// holds, or else the newest.
    pub(super) fn ring_shown<'a>(
        state: &'a CanvasInput,
        values: &'a PanelValues,
        (module, widget): (u32, usize),
    ) -> Option<&'a RingLive> {
        let held = state.faces.ring((module, widget));
        held.or_else(|| values.ring_live(module, widget))
    }

    /// The glow of a face's handle, round the mark as it is drawn: a ring
    /// that holds its marks holds its handle's too.
    pub(super) fn handle_glow(
        &self,
        state: &CanvasInput,
        at: (u32, usize),
        layout: &FaceLayout,
        value: &FaceValue,
        handle: usize,
    ) -> Option<Shape> {
        let ring = self.values.and_then(|values| Self::ring_shown(state, values, at));
        let drawn = ring.and_then(phase_ring::drawn_handle);
        let place = drawn.or_else(|| value.handles.get(handle).copied())?;
        glow(layout, value, handle, place, self.style)
    }

    /// The glow of the curve point under the pointer, for a curve whose
    /// points are drawn as handles. A pinned end is none.
    pub(super) fn curve_point_glow(&self, state: &CanvasInput) -> Option<Shape> {
        let (module, widget, point) = point(state)?;
        let (view, layout, data) = self.curve_parts(module, widget)?;
        let held = data.is_pinned(point);
        let shown = view.signal.is_some() && !held && layout.shows_points(data, self.style);
        let &at = data.points.get(point).filter(|_| shown)?;
        let outline = crate::curve_view::point_outline(layout.to_world(at), data.is_smooth(point), self.style);
        Some(outline.glow(self.style))
    }
}

#[cfg(test)]
mod tests;
