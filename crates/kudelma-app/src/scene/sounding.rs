//! The level each bar of a bars grid sounds at now, for the overlay's marks
//! and the words (panel-widgets.md, Step grid, The bars layout, Sounding
//! marks): the grid's own function of the module's parameters, at the values
//! it plays now, on the levels the grid draws.

use super::{LiveScope, LiveSource, live_shape};
use kudelma_canvas::{BAR_STEP, DataViews, PanelValues, bar_height};
use kudelma_core::{Controller, SoundingLevel, WidgetKind};
use kudelma_patch::Hierarchy;

/// How far a mark stands from its bar before it is told apart: half of the
/// tenth of a decibel the words round to.
const APART: f32 = BAR_STEP / 20.0;

/// The levels the bars `gains` sound at through `level`, at the parameter
/// values `params`, or none while each sounds as it is drawn.
fn levels(level: SoundingLevel, params: &[f32], gains: &[f32]) -> Option<Vec<f32>> {
    let sounding: Vec<f32> = (gains.iter().enumerate())
        .map(|(step, &gain)| level(params, step, gain))
        .collect();
    let apart = |(&drawn, &sounds): (&f32, &f32)| {
        // A level over full has no height of its own.
        sounds > 1.0 || (bar_height(drawn) - bar_height(sounds)).abs() >= APART
    };
    gains.iter().zip(&sounding).any(apart).then_some(sounding)
}

/// Works out the sounding levels of each bars grid in `scope` whose module
/// names a function for them, from the bars in `views`. Live values come
/// from `source`.
pub(crate) fn update_sounding(
    values: &mut PanelValues,
    controller: &Controller,
    hierarchy: &Hierarchy,
    scope: LiveScope<'_>,
    views: &DataViews,
    source: &mut LiveSource<'_>,
) {
    let graph = controller.graph();
    for (id, node) in graph.nodes() {
        if !scope.takes(id, hierarchy) {
            continue;
        }
        for (widget, w) in node.descriptor.panel.widgets.iter().enumerate() {
            let WidgetKind::Grid { spec } = w.kind else {
                continue;
            };
            let Some(level) = spec.sounding else {
                continue;
            };
            let tile = crate::surface::drawn_tile(hierarchy, id.0);
            let moved = (graph.assignments())
                .filter(|(_, a)| a.enabled && a.target == id)
                .map(|(_, a)| a.param);
            let live = live_shape::live_params(controller, (id, node), moved, source);
            let params = live.as_deref().unwrap_or(&node.params);
            let sounding = views
                .grid(tile, widget)
                .and_then(|data| levels(level, params, &data.gains));
            values.set_grid_sounding(tile, widget, sounding);
        }
    }
}

#[cfg(test)]
mod tests;
