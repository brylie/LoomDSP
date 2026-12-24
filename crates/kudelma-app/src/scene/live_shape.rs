//! A shape preview at the live modulated values
//! (panel-widgets.md, Read-only shape preview). Why there are two lines:
//! `docs/learn/modulation-without-cables.md`, Two lines in one picture.

use super::LiveSource;
use kudelma_core::{Controller, ModuleId, Node};

/// Segments across a result preview: about one world unit per segment
/// across a wide preview keeps its line smooth at the Full step.
const SHAPE_SEGMENTS: usize = 128;

/// How far from the solid line, in logical pixels at 100% zoom, the live
/// shape must be at some place to be drawn. The two lines are equally wide,
/// so at any distance the dashed one's edge is outside the solid one's. A
/// tenth of a pixel of it is too little to see. At half a pixel a player
/// sees it, so a limit there would hide a difference, and the line would
/// blink as a value moved past it.
const SEEN: f32 = 0.1;

/// A shape preview's sampler (`WidgetKind::Shape`).
pub(super) type Sampler = fn(&[f32], f32, f32) -> f32;

/// The samples of a shape preview, left to right, from 0 to 1.
pub(super) fn samples(sample: Sampler, params: &[f32], sample_rate: f32) -> Vec<f32> {
    (0..=SHAPE_SEGMENTS)
        .map(|i| {
            let y = sample(params, i as f32 / SHAPE_SEGMENTS as f32, sample_rate);
            if y.is_finite() { y.clamp(0.0, 1.0) } else { 0.0 }
        })
        .collect()
}

/// The samples of a shape preview at the values the module plays now, or
/// none: when no parameter in `moved`, those with an enabled assignment, has
/// a live value, or when the line would look the same as `solid`, the shape
/// at the knobs' values. A parameter with no live value keeps its knob's.
pub(super) fn live_samples(
    controller: &Controller,
    (id, node): (ModuleId, &Node),
    sample: Sampler,
    moved: impl IntoIterator<Item = usize>,
    solid: &[f32],
    source: &mut LiveSource<'_>,
) -> Vec<f32> {
    let Some(params) = live_params(controller, (id, node), moved, source) else {
        return Vec::new();
    };
    let live = samples(sample, &params, controller.config().sample_rate);
    if kudelma_canvas::preview_distance(&live, solid, &kudelma_style::DARK) < SEEN {
        return Vec::new();
    }
    live
}

/// The module's parameters at the values it plays now: each in `moved`, those
/// with an enabled assignment, at its live value, the rest at their knobs'.
/// `None` when none of them has a live value.
pub(super) fn live_params(
    controller: &Controller,
    (id, node): (ModuleId, &Node),
    moved: impl IntoIterator<Item = usize>,
    source: &mut LiveSource<'_>,
) -> Option<Vec<f32>> {
    let mut params = None;
    for param in moved {
        // A live value is a position. The parameter maps it back to a value
        // and rounds a whole number or a choice, as the module does.
        let value = source
            .position(controller, id, param)
            .and_then(|position| Some(node.spec(param)?.denormalize(position)));
        if let Some(value) = value {
            params.get_or_insert_with(|| node.params.clone())[param] = value;
        }
    }
    params
}

#[cfg(test)]
mod tests;
